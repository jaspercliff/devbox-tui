//! AI-assisted subtask splitting for one todo.

use super::super::constants::*;
use super::super::*;
use crate::action::TodoAction;
use crate::modules::ai::{self, AiViewer, prompts as ai_prompts};
use crate::modules::git::client;

impl TodoModule {
    /// Start streaming AI-generated subtasks for the selected todo.
    pub(crate) fn request_ai_subtasks(&mut self, id: u64, tx: &mpsc::UnboundedSender<Action>) {
        let Some(item) = self.store.items.iter().find(|i| i.id == id) else {
            Self::notify(tx, MSG_AI_NO_ITEMS.to_string(), true);
            return;
        };
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let title = item.title.clone();
        let notes = item.notes.clone();
        let existing: Vec<String> = item.subtasks.iter().map(|s| s.title.clone()).collect();
        self.ai_request_seq = self.ai_request_seq.wrapping_add(1);
        self.ai_pending = true;
        let seq = self.ai_request_seq;
        self.modal = TodoModal::AiSubtasks {
            id,
            viewer: AiViewer::new(MSG_AI_SUBTASKS_TITLE, seq).with_hint(MSG_AI_SUBTASKS_HINT),
        };
        let tx = tx.clone();
        tokio::spawn(async move {
            let prompt = ai_prompts::subtasks_prompt(&title, notes.as_deref(), &existing);
            let chunk_tx = tx.clone();
            let result = ai::generate_stream(&client::repo_dir(), &prompt, move |chunk| {
                let _ = chunk_tx.send(Action::Todo(TodoAction::AiChunk {
                    seq,
                    chunk: chunk.to_string(),
                }));
            })
            .await;
            let _ = tx.send(Action::Todo(TodoAction::AiFinished { seq, result }));
        });
    }

    /// Append parsed subtask lines from an AI reply to the todo, skipping
    /// titles that already exist. Returns how many were added.
    pub(crate) fn apply_ai_subtasks(&mut self, id: u64, text: &str) -> usize {
        let parsed = ai_prompts::parse_subtask_lines(text);
        if parsed.is_empty() {
            return 0;
        }
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return 0;
        };
        let would_add = parsed
            .iter()
            .filter(|title| {
                let title = title.trim();
                !title.is_empty()
                    && !self.store.items[index]
                        .subtasks
                        .iter()
                        .any(|s| s.title.trim() == title)
            })
            .count();
        if would_add == 0 {
            return 0;
        }
        self.record_undo();
        for title in parsed {
            let title = title.trim().to_string();
            if title.is_empty()
                || self.store.items[index]
                    .subtasks
                    .iter()
                    .any(|s| s.title.trim() == title)
            {
                continue;
            }
            self.store.items[index]
                .subtasks
                .push(Subtask { title, done: false });
        }
        self.persist();
        would_add
    }

    /// Key handling for [`TodoModal::AiSubtasks`].
    pub(crate) fn handle_ai_subtasks_key(
        &mut self,
        id: u64,
        mut viewer: AiViewer,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        if viewer.handle_key(key, tx) {
            self.cancel_ai();
            self.modal = TodoModal::None;
            return true;
        }
        if key.code == KeyCode::Enter {
            if viewer.loading {
                Self::notify(tx, MSG_AI_STILL_RUNNING.to_string(), true);
                self.modal = TodoModal::AiSubtasks { id, viewer };
                return true;
            }
            if let Some(err) = &viewer.error {
                Self::notify(tx, err.clone(), true);
                self.modal = TodoModal::AiSubtasks { id, viewer };
                return true;
            }
            let added = self.apply_ai_subtasks(id, &viewer.text.clone());
            if added == 0 {
                Self::notify(tx, MSG_AI_NO_SUBTASKS.to_string(), true);
                self.modal = TodoModal::AiSubtasks { id, viewer };
                return true;
            }
            Self::notify(
                tx,
                format!("{MSG_AI_SUBTASKS_ADDED_PREFIX}{added}{MSG_AI_SUBTASKS_ADDED_SUFFIX}"),
                false,
            );
            self.cancel_ai();
            self.modal = TodoModal::Subtasks { id, selected: 0 };
            return true;
        }
        self.modal = TodoModal::AiSubtasks { id, viewer };
        true
    }
}
