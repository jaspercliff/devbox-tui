//! AI-assisted Git prompts (commit message / new branch name).
//!
//! Each request captures the repository diff, asks the local OpenCode CLI for
//! a draft, and sends the result back through the global `Action` channel so
//! the modal buffer can be filled without blocking the UI.

use tokio::sync::mpsc;

use super::GitModule;
use super::client;
use super::constants::AI_PROMPT_EMPTY;
use super::state::GitInputMode;
use crate::action::{Action, GitAction};
use crate::modules::ai::{self, constants as ai_c, prompts as ai_prompts};

/// Which explanatory AI viewer to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AiViewKind {
    Explain,
    Review,
    Pr,
}

impl AiViewKind {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Explain => super::constants::TITLE_AI_EXPLAIN,
            Self::Review => super::constants::TITLE_AI_REVIEW,
            Self::Pr => super::constants::TITLE_AI_PR,
        }
    }
}

impl GitModule {
    /// Ask the AI to explain / review a diff or draft a PR description and
    /// stream the answer into the scrollable Viewer modal.
    pub(crate) fn request_ai_view(&mut self, kind: AiViewKind, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let seq = self.begin_ai_request();
        self.input_mode = GitInputMode::Viewer {
            title: kind.title().to_string(),
            text: String::new(),
            scroll: 0,
        };
        let hash = self.selected_commit_hash();
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = generate_ai_text(kind, hash, seq, &tx).await;
            let _ = tx.send(Action::Git(GitAction::AiTextGenerated { seq, result }));
        });
    }

    /// Ask the AI for a commit message draft for the current Git changes.
    pub(crate) fn request_ai_commit_message(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let seq = self.begin_ai_request();
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = generate_commit_message().await;
            let _ = tx.send(Action::Git(GitAction::CommitMessageGenerated {
                seq,
                result,
            }));
        });
    }

    /// Ask the AI for a branch name draft based on the current Git changes.
    pub(crate) fn request_ai_branch_name(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let seq = self.begin_ai_request();
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = generate_branch_name().await;
            let _ = tx.send(Action::Git(GitAction::BranchNameGenerated { seq, result }));
        });
    }

    fn begin_ai_request(&mut self) -> u64 {
        self.ai_request_seq = self.ai_request_seq.wrapping_add(1);
        self.ai_pending = true;
        self.ai_request_seq
    }

    /// Invalidate any in-flight AI reply (modal closed or reset).
    pub(crate) fn cancel_ai(&mut self) {
        self.ai_pending = false;
        self.ai_request_seq = self.ai_request_seq.wrapping_add(1);
    }

    /// Accept a reply only when it belongs to the latest in-flight request.
    pub(crate) fn accept_ai_reply(&mut self, seq: u64) -> bool {
        if !self.ai_pending || seq != self.ai_request_seq {
            return false;
        }
        self.ai_pending = false;
        true
    }
}

async fn generate_commit_message() -> Result<String, String> {
    let diff = client::ai_context_diff().await?;
    let subjects = client::recent_commit_subjects(ai_c::AI_RECENT_COMMIT_COUNT).await;
    let prompt = ai_prompts::commit_message_prompt(&diff, &subjects);
    let raw = ai::generate(&client::repo_dir(), &prompt).await?;
    let message = ai_prompts::sanitize_commit_message(&raw);
    if message.is_empty() {
        return Err(ai_c::ERR_AI_EMPTY.to_string());
    }
    Ok(message)
}

async fn generate_branch_name() -> Result<String, String> {
    let diff = client::ai_context_diff().await?;
    let prefixes = crate::config::get().git_branch_prefixes.clone();
    let prompt = ai_prompts::diff_branch_prompt(&diff, &prefixes);
    let raw = ai::generate(&client::repo_dir(), &prompt).await?;
    let name = ai_prompts::sanitize_branch_name(&raw);
    if !name.contains(ai_c::SLASH_CHAR) || name.ends_with(ai_c::SLASH_CHAR) {
        return Err(ai_c::ERR_AI_INVALID_BRANCH.to_string());
    }
    if !client::is_valid_branch_name(&name).await {
        return Err(ai_c::ERR_AI_INVALID_BRANCH.to_string());
    }
    Ok(name)
}

async fn generate_ai_text(
    kind: AiViewKind,
    hash: Option<String>,
    seq: u64,
    tx: &mpsc::UnboundedSender<Action>,
) -> Result<String, String> {
    let prompt = match kind {
        AiViewKind::Explain => {
            let context = client::ai_explain_context(hash.as_deref()).await?;
            ai_prompts::explain_prompt(&context)
        }
        AiViewKind::Review => {
            let context = client::ai_explain_context(hash.as_deref()).await?;
            ai_prompts::review_prompt(&context)
        }
        AiViewKind::Pr => {
            let context = client::ai_pr_context().await?;
            ai_prompts::pr_prompt(&context)
        }
    };
    let chunk_tx = tx.clone();
    let raw = ai::generate_stream(&client::repo_dir(), &prompt, move |chunk| {
        let _ = chunk_tx.send(Action::Git(GitAction::AiTextChunk {
            seq,
            chunk: chunk.to_string(),
        }));
    })
    .await?;
    let text = raw.trim().to_string();
    if text.is_empty() {
        return Err(AI_PROMPT_EMPTY.to_string());
    }
    Ok(text)
}
