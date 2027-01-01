//! Streaming AI summaries for GitHub issues and pull requests.

use std::path::PathBuf;

use crossterm::event::KeyEvent;
use tokio::sync::mpsc;

use super::client::{GhIssueDetail, GhPrDetail};
use super::state::{GitHubDetail, GitHubModule};
use crate::action::{Action, GitHubAction};
use crate::modules::ai::{self, AiViewer, prompts as ai_prompts};

const MSG_AI_TITLE: &str = " AI 摘要 ";
const MSG_AI_NO_DETAIL: &str = "请先打开 Issue 或 PR 的详情";
const KIND_ISSUE: &str = "GitHub Issue";
const KIND_PULL: &str = "GitHub Pull Request";
const LABEL_BODY: &str = "正文";
const LABEL_COMMENTS: &str = "评论";
const LABEL_CHECKS: &str = "Checks";

impl GitHubModule {
    fn summary_context(&self) -> Option<(String, String)> {
        match (self.detail.as_ref(), self.sub_tab) {
            (Some(GitHubDetail::Issue(detail)), super::state::GitHubTab::Issues) => {
                Some((KIND_ISSUE.to_string(), issue_context(detail)))
            }
            (Some(GitHubDetail::Pull(detail)), super::state::GitHubTab::Pulls) => {
                Some((KIND_PULL.to_string(), pr_context(detail)))
            }
            _ => None,
        }
    }

    pub(super) fn request_ai_summary(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some((kind, context)) = self.summary_context() else {
            let _ = tx.send(Action::Notify {
                message: MSG_AI_NO_DETAIL.to_string(),
                is_error: true,
            });
            return;
        };
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        self.ai_seq = self.ai_seq.wrapping_add(1);
        let seq = self.ai_seq;
        self.ai_viewer = Some(AiViewer::new(MSG_AI_TITLE, seq));
        let cwd = self
            .loaded_cwd
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let tx = tx.clone();
        tokio::spawn(async move {
            let prompt = ai_prompts::github_summary_prompt(&kind, &context);
            let chunk_tx = tx.clone();
            let result = ai::generate_stream(&cwd, &prompt, move |chunk| {
                let _ = chunk_tx.send(Action::GitHub(GitHubAction::AiChunk {
                    seq,
                    chunk: chunk.to_string(),
                }));
            })
            .await;
            let _ = tx.send(Action::GitHub(GitHubAction::AiFinished { seq, result }));
        });
    }

    pub(super) fn handle_ai_viewer_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        let Some(mut viewer) = self.ai_viewer.take() else {
            return false;
        };
        if !viewer.handle_key(key, tx) {
            self.ai_viewer = Some(viewer);
        }
        true
    }

    pub(super) fn apply_ai_action(&mut self, action: &GitHubAction) -> bool {
        match action {
            GitHubAction::AiChunk { seq, chunk } => {
                if let Some(viewer) = &mut self.ai_viewer
                    && viewer.seq == *seq
                    && viewer.loading
                {
                    viewer.append_chunk(chunk);
                }
                true
            }
            GitHubAction::AiFinished { seq, result } => {
                if let Some(viewer) = &mut self.ai_viewer
                    && viewer.seq == *seq
                {
                    viewer.finish(result.clone());
                }
                true
            }
            _ => false,
        }
    }
}

fn issue_context(detail: &GhIssueDetail) -> String {
    let mut out = format!(
        "#{} {}\n作者：@{} · 状态：{}\n",
        detail.number, detail.title, detail.author, detail.state
    );
    if !detail.labels.is_empty() {
        out.push_str(&format!("标签：{}\n", detail.labels.join(", ")));
    }
    out.push_str(&format!("\n{LABEL_BODY}：\n{}\n", detail.body));
    if !detail.comments.is_empty() {
        out.push_str(&format!("\n{LABEL_COMMENTS}：\n"));
        for comment in &detail.comments {
            out.push_str(&format!(
                "@{} ({}):\n{}\n\n",
                comment.author, comment.created_at, comment.body
            ));
        }
    }
    out
}

fn pr_context(detail: &GhPrDetail) -> String {
    let mut out = format!(
        "#{} {}\n作者：@{} · 状态：{} · {} → {}\n变更：+{} -{} · {} files\n",
        detail.number,
        detail.title,
        detail.author,
        detail.state,
        detail.head_ref,
        detail.base_ref,
        detail.additions,
        detail.deletions,
        detail.changed_files
    );
    if !detail.labels.is_empty() {
        out.push_str(&format!("标签：{}\n", detail.labels.join(", ")));
    }
    if !detail.checks.is_empty() {
        out.push_str(&format!("\n{LABEL_CHECKS}：\n"));
        for check in &detail.checks {
            out.push_str(&format!("- {} ({})\n", check.name, check.raw));
        }
    }
    out.push_str(&format!("\n{LABEL_BODY}：\n{}\n", detail.body));
    if !detail.comments.is_empty() {
        out.push_str(&format!("\n{LABEL_COMMENTS}：\n"));
        for comment in &detail.comments {
            out.push_str(&format!(
                "@{} ({}):\n{}\n\n",
                comment.author, comment.created_at, comment.body
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::client::GhComment;
    use super::*;

    #[test]
    fn issue_context_includes_body_comments_and_labels() {
        let detail = GhIssueDetail {
            number: 7,
            title: "Crash on start".to_string(),
            body: "stack trace".to_string(),
            author: "ada".to_string(),
            state: "OPEN".to_string(),
            labels: vec!["bug".to_string()],
            assignees: vec![],
            created_at: String::new(),
            updated_at: String::new(),
            url: String::new(),
            comments: vec![GhComment {
                author: "bob".to_string(),
                body: "same here".to_string(),
                created_at: "2026-01-01".to_string(),
            }],
        };
        let text = issue_context(&detail);
        assert!(text.contains("#7 Crash on start"));
        assert!(text.contains("bug"));
        assert!(text.contains("stack trace"));
        assert!(text.contains("same here"));
    }

    #[test]
    fn pr_context_includes_checks_and_branch_info() {
        let detail = GhPrDetail {
            number: 9,
            title: "Add login".to_string(),
            body: "body".to_string(),
            author: "ada".to_string(),
            state: "OPEN".to_string(),
            head_ref: "feat/login".to_string(),
            base_ref: "main".to_string(),
            additions: 10,
            deletions: 2,
            changed_files: 3,
            labels: vec![],
            checks: vec![super::super::client::GhCheck {
                name: "ci".to_string(),
                state: super::super::client::CheckState::Success,
                raw: "SUCCESS".to_string(),
            }],
            ..Default::default()
        };
        let text = pr_context(&detail);
        assert!(text.contains("#9 Add login"));
        assert!(text.contains("feat/login → main"));
        assert!(text.contains("ci (SUCCESS)"));
    }
}
