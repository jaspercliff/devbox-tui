//! Todo × Git integration: per-repository collection and branch name generation.

use super::super::constants::*;
use super::super::git_bridge;
use super::super::*;
use crate::action::{GitAction, TodoAction};
use crate::modules::ai::{self, constants as ai_c, prompts as ai_prompts};
use crate::modules::git::client;
use crate::modules::utils::tools::copy_to_clipboard;

impl TodoModule {
    /// Create (once) and select a Todo collection named after the active Git
    /// repository. Called on startup before the session is restored.
    pub(crate) fn ensure_repo_collection(&mut self) {
        if let Some(name) = git_bridge::repo_collection_name() {
            self.ensure_repo_collection_named(&name);
        }
    }

    /// Filesystem-independent variant used by unit tests. Every repository the
    /// app has been started in keeps its own collection in the repository group
    /// below `归档`; the active repository's collection is selected by default.
    /// Returns true when the store changed (created or migrated a collection).
    pub(crate) fn ensure_repo_collection_named(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || Self::is_reserved_collection_name(name) {
            return false;
        }
        self.repo_collection = Some(name.to_string());
        let mut changed = false;
        // Older versions kept the auto-created collection in the user group;
        // adopt it into the repository group without touching its todos.
        if let Some(pos) = self.store.collections.iter().position(|c| c == name) {
            self.store.collections.remove(pos);
            changed = true;
        }
        if !self.store.repo_collections.iter().any(|c| c == name) {
            self.store.repo_collections.push(name.to_string());
            changed = true;
        }
        if changed {
            self.persist();
        }
        let target = SidebarEntry::RepoCollection(name.to_string());
        if let Some(idx) = self.sidebar_entries().iter().position(|e| *e == target) {
            self.select_sidebar(idx);
            self.focus = TodoFocus::List;
        }
        changed
    }

    /// `b` generates directly for English titles; `B` always opens the dialog
    /// so the prefix and the name can be adjusted.
    pub(crate) fn open_branch_dialog(&mut self, force: bool, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_TODO.to_string(), true);
            return;
        };
        let Some(title) = self.item_title(id) else {
            Self::notify(tx, MSG_NO_TODO.to_string(), true);
            return;
        };
        let prefixes = git_bridge::branch_prefixes();
        let prefix_index = git_bridge::suggested_prefix_index(&title, &prefixes);
        if !force && git_bridge::is_ascii_title(&title) {
            let prefix = prefixes
                .first()
                .map(String::as_str)
                .unwrap_or(DEFAULT_BRANCH_PREFIX);
            let name = git_bridge::branch_name(prefix, &git_bridge::slugify(&title));
            if git_bridge::validate_branch_name(&name).is_ok() {
                self.finalize_branch(id, name, false, tx);
            } else {
                // Unusual titles (e.g. only punctuation) fall back to the dialog.
                self.open_branch_modal(id, &title, prefixes, prefix_index);
            }
            return;
        }
        self.open_branch_modal(id, &title, prefixes, prefix_index);
    }

    fn open_branch_modal(
        &mut self,
        id: u64,
        title: &str,
        prefixes: Vec<String>,
        prefix_index: usize,
    ) {
        self.cancel_ai();
        let buffer = if git_bridge::is_ascii_title(title) {
            git_bridge::slugify(title)
        } else {
            String::new()
        };
        self.modal = TodoModal::BranchName {
            id,
            prefixes,
            prefix_index,
            buffer,
            candidates: git_bridge::candidate_names(title),
            selected: None,
            create_repo: client::active_repo_name().is_some(),
        };
    }

    /// Apply a clicked suggested name to the dialog buffer.
    pub(crate) fn select_branch_candidate(&mut self, idx: usize) {
        if let TodoModal::BranchName {
            candidates,
            buffer,
            selected,
            ..
        } = &mut self.modal
            && let Some(candidate) = candidates.get(idx)
        {
            *buffer = candidate.clone();
            *selected = Some(idx);
        }
    }

    /// Apply a clicked prefix chip to the dialog selection.
    pub(crate) fn select_branch_prefix(&mut self, idx: usize) {
        if let TodoModal::BranchName {
            prefixes,
            prefix_index,
            ..
        } = &mut self.modal
            && idx < prefixes.len()
        {
            *prefix_index = idx;
        }
    }

    /// Copy the generated name to the clipboard and, when inside a Git
    /// repository and explicitly requested, create/checkout the branch.
    /// Also links the branch to the todo and moves `Todo` items to `InProgress`.
    pub(crate) fn finalize_branch(
        &mut self,
        id: u64,
        name: String,
        create: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let in_repo = client::active_repo_name().is_some();
        let hint = if create { "" } else { MSG_BRANCH_INPUT_HINT };
        let suffix = if create && !in_repo {
            format!("{MSG_SEPARATOR}{MSG_BRANCH_NO_REPO}")
        } else {
            String::new()
        };
        let (linked, moved) = self.link_branch_to_todo(id, &name);
        let linked_msg = if linked { MSG_BRANCH_LINKED_SUFFIX } else { "" };
        let status_msg = if moved {
            MSG_BRANCH_STATUS_IN_PROGRESS
        } else {
            ""
        };
        let message = match copy_to_clipboard(&name) {
            Ok(()) => {
                format!("{MSG_BRANCH_GENERATED}: {name}{hint}{linked_msg}{status_msg}{suffix}")
            }
            Err(err) => {
                format!("{MSG_COPY_FAILED}: {err}{MSG_SEPARATOR}{name}{linked_msg}{status_msg}")
            }
        };
        Self::notify(tx, message, false);

        if create && in_repo && tokio::runtime::Handle::try_current().is_ok() {
            let tx = tx.clone();
            let branch = name.clone();
            let created = format!("{MSG_BRANCH_CREATED} {branch}");
            tokio::spawn(async move {
                let result = client::create_branch(&branch).await.map(|_| created);
                let _ = tx.send(Action::Git(GitAction::OperationFinished(result)));
            });
        }
    }

    /// Store `branch` on the todo and move it from `Todo` to `InProgress`.
    /// Returns true when the todo changed.
    fn link_branch_to_todo(&mut self, id: u64, branch: &str) -> (bool, bool) {
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return (false, false);
        };
        let needs_status = self.store.items[index].status == TodoStatus::Todo;
        if self.store.items[index].branch.as_deref() == Some(branch) && !needs_status {
            return (false, false);
        }
        self.record_undo();
        let item = &mut self.store.items[index];
        item.branch = Some(branch.to_string());
        let moved = if item.status == TodoStatus::Todo {
            item.status = TodoStatus::InProgress;
            item.completed_at = None;
            true
        } else {
            false
        };
        self.persist();
        (true, moved)
    }

    /// Refresh the cached current Git branch (called periodically / on demand).
    pub(crate) fn refresh_current_branch(&mut self) {
        self.current_branch = git_bridge::current_branch();
    }

    /// Create (or jump to) a todo linked to the current Git branch (`Space f`).
    pub(crate) fn create_todo_from_branch(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.refresh_current_branch();
        let Some(branch) = self.current_branch.clone() else {
            Self::notify(tx, MSG_NO_GIT_BRANCH.to_string(), true);
            return;
        };
        if let Some(existing) = self
            .store
            .items
            .iter()
            .find(|i| !i.is_archived() && i.branch.as_deref() == Some(branch.as_str()))
        {
            let id = existing.id;
            self.select_item(id);
            Self::notify(tx, MSG_FROM_BRANCH_FOUND.to_string(), false);
            return;
        }
        let title = git_bridge::branch_to_title(&branch);
        let tags: Vec<String> = branch
            .split_once(BRANCH_NAME_SEPARATOR)
            .map(|(prefix, _)| prefix.to_string())
            .filter(|prefix| !prefix.is_empty())
            .into_iter()
            .collect();
        let collection = self
            .repo_collection
            .clone()
            .or_else(|| self.default_new_collection());
        self.record_undo();
        let id = self.store.next_id.max(1);
        self.store.next_id = id + 1;
        self.store.items.push(TodoItem {
            id,
            title: title.clone(),
            status: TodoStatus::InProgress,
            tags,
            created_at: now_stamp(),
            completed_at: None,
            archived_at: None,
            collection: collection.clone(),
            remind_at: None,
            remind_fired: false,
            remind_repeat: None,
            priority: None,
            due_at: None,
            notes: None,
            subtasks: Vec::new(),
            branch: Some(branch.clone()),
            task_repeat: None,
            repeat_until: None,
            repeat_times: None,
            remind_anchor_day: None,
            due_anchor_day: None,
        });
        if let Some(name) = &collection {
            self.store.last_collection = Some(name.clone());
        }
        self.persist();
        self.select_item(id);
        Self::notify(
            tx,
            format!("{MSG_FROM_BRANCH_CREATED_PREFIX}{title} ({branch})"),
            false,
        );
    }

    /// Ask the local OpenCode CLI for a branch name based on the todo title.
    pub(crate) fn request_ai_branch_name(
        &mut self,
        id: u64,
        prefixes: Vec<String>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(title) = self.item_title(id) else {
            return;
        };
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        self.ai_request_seq = self.ai_request_seq.wrapping_add(1);
        self.ai_pending = true;
        let seq = self.ai_request_seq;
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = generate_branch_name(&title, &prefixes).await;
            let _ = tx.send(Action::Todo(TodoAction::BranchNameGenerated {
                id,
                seq,
                result,
            }));
        });
    }

    /// Accept an AI reply only when it belongs to the latest in-flight request.
    pub(crate) fn accept_ai_reply(&mut self, seq: u64) -> bool {
        if !self.ai_pending || seq != self.ai_request_seq {
            return false;
        }
        self.ai_pending = false;
        true
    }

    /// Invalidate any in-flight AI reply (dialog closed or reopened).
    pub(crate) fn cancel_ai(&mut self) {
        self.ai_pending = false;
        self.ai_request_seq = self.ai_request_seq.wrapping_add(1);
    }

    /// Apply a generated branch name to the open branch dialog, keeping the
    /// chosen prefix in sync when the model returned `prefix/slug`.
    pub(crate) fn apply_ai_branch_name(&mut self, id: u64, name: &str) -> bool {
        let TodoModal::BranchName {
            id: modal_id,
            prefixes,
            prefix_index,
            buffer,
            selected,
            ..
        } = &mut self.modal
        else {
            return false;
        };
        if *modal_id != id {
            return false;
        }
        let Some((idx, slug)) = git_bridge::split_generated_branch(prefixes, *prefix_index, name)
        else {
            return false;
        };
        if git_bridge::branch_from_parts(prefixes, idx, &slug).is_err() {
            return false;
        }
        *prefix_index = idx;
        *buffer = slug;
        *selected = None;
        true
    }
}

async fn generate_branch_name(title: &str, prefixes: &[String]) -> Result<String, String> {
    let prompt = ai_prompts::todo_branch_prompt(title, prefixes);
    let raw = ai::generate(&client::repo_dir(), &prompt).await?;
    let name = ai_prompts::sanitize_branch_name(&raw);
    if !name.contains(ai_c::SLASH_CHAR) || name.ends_with(ai_c::SLASH_CHAR) {
        return Err(ai_c::ERR_AI_INVALID_BRANCH.to_string());
    }
    git_bridge::validate_branch_name(&name).map_err(|_| ai_c::ERR_AI_INVALID_BRANCH.to_string())?;
    Ok(name)
}
