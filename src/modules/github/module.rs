use std::future::Future;
use std::path::{Path, PathBuf};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use ratatui::{Frame, layout::Rect};
use tokio::sync::mpsc;

use super::client::{
    self, GhContributionCalendar, GhError, GhIssue, GhIssueDetail, GhPr, GhPrDetail, GhRepo,
    GhRepoOverview, GhRun, GhRunDetail, MergeMethod,
};
use super::constants::*;
use super::state::*;
use super::ui;
use crate::action::{Action, GitAction, GitHubAction};
use crate::external_edit::ExternalEdit;
use crate::modules::Module;
use crate::modules::utils::tools::copy_to_clipboard;
use crate::theme::VimMode;

fn notify(tx: &mpsc::UnboundedSender<Action>, message: impl Into<String>, is_error: bool) {
    let _ = tx.send(Action::Notify {
        message: message.into(),
        is_error,
    });
}

impl GitHubModule {
    pub fn activate(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let cwd = Self::repo_context();
        if self.loaded_cwd.as_deref() == Some(cwd.as_path()) {
            if !self.started && self.fatal.is_none() {
                self.start_bootstrap(tx);
            }
            return;
        }
        self.reset_for_repo(&cwd);
        self.start_bootstrap(tx);
    }

    fn repo_context() -> PathBuf {
        crate::modules::git::client::repo_dir()
    }

    fn reset_for_repo(&mut self, cwd: &Path) {
        self.loaded_cwd = Some(cwd.to_path_buf());
        self.repo = None;
        self.fatal = None;
        self.started = false;
        self.bootstrap_seq = self.bootstrap_seq.wrapping_add(1);
        self.list_seq = self.list_seq.wrapping_add(1);
        self.detail_seq = self.detail_seq.wrapping_add(1);
        self.list_loading = false;
        self.list_error = None;
        self.pulls.clear();
        self.issues.clear();
        self.runs.clear();
        self.pull_state.select(None);
        self.issue_state.select(None);
        self.run_state.select(None);
        self.detail = None;
        self.detail_loading = false;
        self.detail_error = None;
        self.detail_scroll = 0;
        self.detail_max_scroll = 0;
        self.pending_g = false;
        self.contrib_seq = self.contrib_seq.wrapping_add(1);
        self.contrib_loading = false;
        self.contrib_error = None;
        self.contributions = None;
        self.contrib_selected = None;
        self.overview_seq = self.overview_seq.wrapping_add(1);
        self.overview_loading = false;
        self.overview_error = None;
        self.overview = None;
    }

    fn enter_fatal(&mut self, err: GhError) {
        self.fatal = Some(err);
        self.repo = None;
        self.started = false;
        self.list_loading = false;
        self.list_error = None;
        self.detail_loading = false;
        self.detail = None;
        self.detail_error = None;
        self.pending_g = false;
        self.bootstrap_seq = self.bootstrap_seq.wrapping_add(1);
        self.list_seq = self.list_seq.wrapping_add(1);
        self.detail_seq = self.detail_seq.wrapping_add(1);
        self.contrib_seq = self.contrib_seq.wrapping_add(1);
        self.contrib_loading = false;
        self.contrib_error = None;
        self.contributions = None;
        self.contrib_selected = None;
        self.overview_seq = self.overview_seq.wrapping_add(1);
        self.overview_loading = false;
        self.overview_error = None;
        self.overview = None;
        self.pulls.clear();
        self.issues.clear();
        self.runs.clear();
        self.pull_state.select(None);
        self.issue_state.select(None);
        self.run_state.select(None);
    }

    fn start_bootstrap(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.started {
            return;
        }
        self.started = true;
        self.fatal = None;
        self.bootstrap_seq = self.bootstrap_seq.wrapping_add(1);
        let seq = self.bootstrap_seq;
        self.pending += 1;
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = client::load_bootstrap().await;
            let _ = tx.send(Action::GitHub(GitHubAction::BootstrapLoaded {
                seq,
                result,
            }));
        });
    }

    fn reload_list(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.repo.is_none() {
            return;
        }
        if self.sub_tab == GitHubTab::Summary {
            self.reload_contributions(tx, false);
            self.reload_overview(tx, false);
            return;
        }
        self.list_seq = self.list_seq.wrapping_add(1);
        let seq = self.list_seq;
        self.list_loading = true;
        self.list_error = None;
        self.detail_seq = self.detail_seq.wrapping_add(1);
        self.detail = None;
        self.detail_loading = false;
        self.detail_error = None;
        self.detail_scroll = 0;
        self.detail_max_scroll = 0;
        self.pending += 1;
        let tx = tx.clone();
        match self.sub_tab {
            GitHubTab::Pulls => {
                let filter = self.pull_filter;
                tokio::spawn(async move {
                    let result = client::load_pulls(filter).await;
                    let _ = tx.send(Action::GitHub(GitHubAction::PullsLoaded { seq, result }));
                });
            }
            GitHubTab::Issues => {
                let filter = self.issue_filter;
                tokio::spawn(async move {
                    let result = client::load_issues(filter).await;
                    let _ = tx.send(Action::GitHub(GitHubAction::IssuesLoaded { seq, result }));
                });
            }
            GitHubTab::Actions => {
                tokio::spawn(async move {
                    let result = client::load_runs().await;
                    let _ = tx.send(Action::GitHub(GitHubAction::RunsLoaded { seq, result }));
                });
            }
            GitHubTab::Summary => {}
        }
    }

    fn reload_contributions(&mut self, tx: &mpsc::UnboundedSender<Action>, force: bool) {
        if self.repo.is_none() {
            return;
        }
        if !force
            && !self.contrib_loading
            && self.contrib_error.is_none()
            && self
                .contributions
                .as_ref()
                .is_some_and(|calendar| calendar.year == self.contrib_year)
        {
            return;
        }
        self.contrib_seq = self.contrib_seq.wrapping_add(1);
        let seq = self.contrib_seq;
        let year = self.contrib_year;
        self.contrib_loading = true;
        self.contrib_error = None;
        self.contributions = None;
        self.pending += 1;
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = client::load_contributions(year).await;
            let _ = tx.send(Action::GitHub(GitHubAction::ContributionsLoaded {
                seq,
                year,
                result,
            }));
        });
    }

    fn on_contributions_loaded(
        &mut self,
        seq: u64,
        year: i32,
        result: Result<GhContributionCalendar, GhError>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.contrib_seq || year != self.contrib_year {
            return;
        }
        self.contrib_loading = false;
        match result {
            Ok(calendar) => {
                self.contrib_error = None;
                let selection_valid = self
                    .contrib_selected
                    .as_deref()
                    .and_then(|date| calendar.day(date))
                    .is_some();
                if !selection_valid {
                    self.contrib_selected = calendar.default_selection();
                }
                self.contributions = Some(calendar);
            }
            Err(err) if err.is_environment_error() => self.enter_fatal(err),
            Err(err) => {
                self.contributions = None;
                self.contrib_selected = None;
                self.contrib_error = Some(err.message());
            }
        }
    }

    fn reload_overview(&mut self, tx: &mpsc::UnboundedSender<Action>, force: bool) {
        let Some(repo_name) = self.repo.as_ref().map(|repo| repo.name_with_owner.clone()) else {
            return;
        };
        if !force
            && !self.overview_loading
            && self.overview_error.is_none()
            && self.overview.is_some()
        {
            return;
        }
        self.overview_seq = self.overview_seq.wrapping_add(1);
        let seq = self.overview_seq;
        self.overview_loading = true;
        self.overview_error = None;
        self.overview = None;
        self.pending += 1;
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = client::load_repo_overview(&repo_name).await;
            let _ = tx.send(Action::GitHub(GitHubAction::RepoOverviewLoaded {
                seq,
                result,
            }));
        });
    }

    fn on_overview_loaded(&mut self, seq: u64, result: Result<GhRepoOverview, GhError>) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.overview_seq {
            return;
        }
        self.overview_loading = false;
        match result {
            Ok(overview) => {
                self.overview_error = None;
                self.overview = Some(overview);
            }
            Err(err) if err.is_environment_error() => self.enter_fatal(err),
            Err(err) => {
                self.overview = None;
                self.overview_error = Some(err.message());
            }
        }
    }

    fn apply_selection_after_load(&mut self, previous_key: Option<u64>) {
        let found = previous_key.and_then(|key| match self.sub_tab {
            GitHubTab::Pulls => self.pulls.iter().position(|pr| pr.number == key),
            GitHubTab::Issues => self.issues.iter().position(|issue| issue.number == key),
            GitHubTab::Actions => self.runs.iter().position(|run| run.id == key),
            GitHubTab::Summary => None,
        });
        let len = self.list_len();
        let state = self.list_state_mut();
        *state.offset_mut() = 0;
        if len == 0 {
            state.select(None);
        } else {
            state.select(Some(found.unwrap_or(0).min(len - 1)));
        }
    }

    fn load_selected_detail(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(key) = self.selected_key() else {
            self.detail = None;
            self.detail_error = None;
            self.detail_loading = false;
            self.detail_scroll = 0;
            self.detail_max_scroll = 0;
            return;
        };
        self.detail_seq = self.detail_seq.wrapping_add(1);
        let seq = self.detail_seq;
        self.detail = None;
        self.detail_error = None;
        self.detail_loading = true;
        self.detail_scroll = 0;
        self.detail_max_scroll = 0;
        self.pending += 1;
        let tx = tx.clone();
        match self.sub_tab {
            GitHubTab::Pulls => {
                tokio::spawn(async move {
                    let result = client::load_pr_detail(key).await;
                    let _ = tx.send(Action::GitHub(GitHubAction::PullDetailLoaded {
                        seq,
                        number: key,
                        result,
                    }));
                });
            }
            GitHubTab::Issues => {
                tokio::spawn(async move {
                    let result = client::load_issue_detail(key).await;
                    let _ = tx.send(Action::GitHub(GitHubAction::IssueDetailLoaded {
                        seq,
                        number: key,
                        result,
                    }));
                });
            }
            GitHubTab::Actions => {
                tokio::spawn(async move {
                    let result = client::load_run_detail(key).await;
                    let _ = tx.send(Action::GitHub(GitHubAction::RunDetailLoaded {
                        seq,
                        run_id: key,
                        result,
                    }));
                });
            }
            GitHubTab::Summary => {}
        }
    }

    fn spawn_operation<F>(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
        future: F,
        refresh: bool,
        refresh_git: bool,
    ) where
        F: Future<Output = Result<String, GhError>> + Send + 'static,
    {
        self.pending += 1;
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = future.await;
            let _ = tx.send(Action::GitHub(GitHubAction::OperationFinished {
                result,
                refresh,
                refresh_git,
            }));
        });
    }

    fn on_bootstrap_loaded(
        &mut self,
        seq: u64,
        result: Result<GhRepo, GhError>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.bootstrap_seq {
            return;
        }
        match result {
            Ok(repo) => {
                self.repo = Some(repo);
                self.fatal = None;
                self.started = true;
                self.reload_list(tx);
            }
            Err(err) => {
                self.fatal = Some(err);
                self.repo = None;
                self.started = false;
            }
        }
    }

    fn on_list_error(&mut self, err: GhError) {
        if err.is_environment_error() {
            self.enter_fatal(err);
            return;
        }
        self.list_error = Some(err.message());
        match self.sub_tab {
            GitHubTab::Pulls => {
                self.pulls.clear();
                self.pull_state.select(None);
                *self.pull_state.offset_mut() = 0;
            }
            GitHubTab::Issues => {
                self.issues.clear();
                self.issue_state.select(None);
                *self.issue_state.offset_mut() = 0;
            }
            GitHubTab::Actions => {
                self.runs.clear();
                self.run_state.select(None);
                *self.run_state.offset_mut() = 0;
            }
            GitHubTab::Summary => {}
        }
    }

    fn on_pulls_loaded(
        &mut self,
        seq: u64,
        result: Result<Vec<GhPr>, GhError>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.list_seq {
            return;
        }
        self.list_loading = false;
        match result {
            Ok(items) => {
                let previous = self.selected_key();
                self.pulls = items;
                self.apply_selection_after_load(previous);
                self.load_selected_detail(tx);
            }
            Err(err) => self.on_list_error(err),
        }
    }

    fn on_issues_loaded(
        &mut self,
        seq: u64,
        result: Result<Vec<GhIssue>, GhError>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.list_seq {
            return;
        }
        self.list_loading = false;
        match result {
            Ok(items) => {
                let previous = self.selected_key();
                self.issues = items;
                self.apply_selection_after_load(previous);
                self.load_selected_detail(tx);
            }
            Err(err) => self.on_list_error(err),
        }
    }

    fn on_runs_loaded(
        &mut self,
        seq: u64,
        result: Result<Vec<GhRun>, GhError>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.list_seq {
            return;
        }
        self.list_loading = false;
        match result {
            Ok(items) => {
                let previous = self.selected_key();
                self.runs = items;
                self.apply_selection_after_load(previous);
                self.load_selected_detail(tx);
            }
            Err(err) => self.on_list_error(err),
        }
    }

    fn on_detail_error(&mut self, err: GhError) {
        if err.is_environment_error() {
            self.enter_fatal(err);
        } else {
            self.detail = None;
            self.detail_error = Some(err.message());
        }
    }

    fn on_pull_detail_loaded(
        &mut self,
        seq: u64,
        number: u64,
        result: Result<GhPrDetail, GhError>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.detail_seq
            || self.sub_tab != GitHubTab::Pulls
            || self.selected_key() != Some(number)
        {
            return;
        }
        self.detail_loading = false;
        match result {
            Ok(detail) => {
                self.detail = Some(GitHubDetail::Pull(detail));
                self.detail_error = None;
                self.detail_scroll = 0;
            }
            Err(err) => self.on_detail_error(err),
        }
    }

    fn on_issue_detail_loaded(
        &mut self,
        seq: u64,
        number: u64,
        result: Result<GhIssueDetail, GhError>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.detail_seq
            || self.sub_tab != GitHubTab::Issues
            || self.selected_key() != Some(number)
        {
            return;
        }
        self.detail_loading = false;
        match result {
            Ok(detail) => {
                self.detail = Some(GitHubDetail::Issue(detail));
                self.detail_error = None;
                self.detail_scroll = 0;
            }
            Err(err) => self.on_detail_error(err),
        }
    }

    fn on_run_detail_loaded(
        &mut self,
        seq: u64,
        run_id: u64,
        result: Result<GhRunDetail, GhError>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        if seq != self.detail_seq
            || self.sub_tab != GitHubTab::Actions
            || self.selected_key() != Some(run_id)
        {
            return;
        }
        self.detail_loading = false;
        match result {
            Ok(detail) => {
                self.detail = Some(GitHubDetail::Run(detail));
                self.detail_error = None;
                self.detail_scroll = 0;
            }
            Err(err) => self.on_detail_error(err),
        }
    }

    fn on_logs_loaded(&mut self, seq: u64, run_id: u64, result: Result<String, GhError>) {
        self.pending = self.pending.saturating_sub(1);
        let matches_viewer = self
            .log_viewer
            .as_ref()
            .is_some_and(|viewer| viewer.seq == seq && viewer.run_id == run_id);
        if !matches_viewer {
            return;
        }
        match result {
            Ok(text) => {
                if let Some(viewer) = self.log_viewer.as_mut() {
                    viewer.loading = false;
                    viewer.error = None;
                    viewer.text = text;
                    viewer.scroll = 0;
                }
            }
            Err(err) if err.is_environment_error() => {
                self.log_viewer = None;
                self.enter_fatal(err);
            }
            Err(err) => {
                if let Some(viewer) = self.log_viewer.as_mut() {
                    viewer.loading = false;
                    viewer.error = Some(err.message());
                }
            }
        }
    }

    fn on_operation_finished(
        &mut self,
        result: Result<String, GhError>,
        refresh: bool,
        refresh_git: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.pending = self.pending.saturating_sub(1);
        match result {
            Ok(message) => {
                notify(tx, message, false);
                if refresh_git {
                    let _ = tx.send(Action::Git(GitAction::RefreshRequested));
                }
                if refresh && self.repo.is_some() {
                    // Repository counts / last merge may have changed.
                    self.overview = None;
                    self.overview_error = None;
                    self.reload_list(tx);
                }
            }
            Err(err) => {
                if err.is_environment_error() {
                    self.enter_fatal(err);
                } else {
                    self.error_modal = Some(GitHubErrorModal::new(err.message()));
                }
            }
        }
    }

    fn handle_action(&mut self, action: &GitHubAction, tx: &mpsc::UnboundedSender<Action>) {
        match action {
            GitHubAction::BootstrapLoaded { seq, result } => {
                self.on_bootstrap_loaded(*seq, result.clone(), tx);
            }
            GitHubAction::PullsLoaded { seq, result } => {
                self.on_pulls_loaded(*seq, result.clone(), tx);
            }
            GitHubAction::IssuesLoaded { seq, result } => {
                self.on_issues_loaded(*seq, result.clone(), tx);
            }
            GitHubAction::RunsLoaded { seq, result } => {
                self.on_runs_loaded(*seq, result.clone(), tx);
            }
            GitHubAction::ContributionsLoaded { seq, year, result } => {
                self.on_contributions_loaded(*seq, *year, result.clone());
            }
            GitHubAction::RepoOverviewLoaded { seq, result } => {
                self.on_overview_loaded(*seq, result.clone());
            }
            GitHubAction::PullDetailLoaded {
                seq,
                number,
                result,
            } => self.on_pull_detail_loaded(*seq, *number, result.clone()),
            GitHubAction::IssueDetailLoaded {
                seq,
                number,
                result,
            } => self.on_issue_detail_loaded(*seq, *number, result.clone()),
            GitHubAction::RunDetailLoaded {
                seq,
                run_id,
                result,
            } => self.on_run_detail_loaded(*seq, *run_id, result.clone()),
            GitHubAction::RunLogsLoaded {
                seq,
                run_id,
                result,
            } => self.on_logs_loaded(*seq, *run_id, result.clone()),
            GitHubAction::OperationFinished {
                result,
                refresh,
                refresh_git,
            } => self.on_operation_finished(result.clone(), *refresh, *refresh_git, tx),
            _ => {
                self.apply_ai_action(action);
            }
        }
    }

    // ── Selection & scrolling ──────────────────────────────────────────────

    fn move_selection(&mut self, delta: i32, tx: &mpsc::UnboundedSender<Action>) {
        let len = self.list_len();
        if len == 0 {
            return;
        }
        let current = self.selected_index().unwrap_or(0) as i32;
        let next = (current + delta).clamp(0, len as i32 - 1) as usize;
        let changed = self.selected_index() != Some(next);
        self.list_state_mut().select(Some(next));
        if changed {
            self.load_selected_detail(tx);
        }
    }

    fn jump_selection(&mut self, to_end: bool, tx: &mpsc::UnboundedSender<Action>) {
        let len = self.list_len();
        if len == 0 {
            return;
        }
        let next = if to_end { len - 1 } else { 0 };
        let changed = self.selected_index() != Some(next);
        self.list_state_mut().select(Some(next));
        if changed {
            self.load_selected_detail(tx);
        }
    }

    pub(super) fn select_row(&mut self, index: usize, tx: &mpsc::UnboundedSender<Action>) {
        if index >= self.list_len() {
            return;
        }
        let changed = self.selected_index() != Some(index);
        self.list_state_mut().select(Some(index));
        if changed {
            self.load_selected_detail(tx);
        }
    }

    fn scroll_detail(&mut self, delta: i32) {
        let max = self.detail_max_scroll as i32;
        let next = (self.detail_scroll as i32 + delta).clamp(0, max) as u16;
        self.detail_scroll = next;
    }

    fn scroll_detail_page(&mut self, forward: bool) {
        let step = self.detail_viewport_rows.saturating_sub(1).max(1) as i32;
        self.scroll_detail(if forward { step } else { -step });
    }

    fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            GitHubFocus::List => {
                if self.list_len() > 0 {
                    GitHubFocus::Detail
                } else {
                    GitHubFocus::List
                }
            }
            GitHubFocus::Detail => GitHubFocus::List,
        };
    }

    fn switch_tab(&mut self, tab: GitHubTab, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab == tab {
            return;
        }
        self.sub_tab = tab;
        self.focus = GitHubFocus::List;
        self.pending_g = false;
        self.detail_seq = self.detail_seq.wrapping_add(1);
        self.detail = None;
        self.detail_loading = false;
        self.detail_error = None;
        self.detail_scroll = 0;
        self.detail_max_scroll = 0;
        self.list_error = None;
        if self.repo.is_some() {
            self.reload_list(tx);
        }
    }

    fn cycle_filter(&mut self, forward: bool, tx: &mpsc::UnboundedSender<Action>) {
        match self.sub_tab {
            GitHubTab::Pulls => {
                self.pull_filter = if forward {
                    self.pull_filter.next()
                } else {
                    self.pull_filter.prev()
                };
            }
            GitHubTab::Issues => {
                self.issue_filter = if forward {
                    self.issue_filter.next()
                } else {
                    self.issue_filter.prev()
                };
            }
            GitHubTab::Actions | GitHubTab::Summary => return,
        }
        if self.repo.is_some() {
            self.reload_list(tx);
        }
    }

    fn refresh(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let cwd = Self::repo_context();
        if self.loaded_cwd.as_deref() != Some(cwd.as_path()) {
            self.reset_for_repo(&cwd);
            self.start_bootstrap(tx);
            return;
        }
        if self.fatal.is_some() || self.repo.is_none() {
            self.started = false;
            self.fatal = None;
            self.start_bootstrap(tx);
            return;
        }
        if self.sub_tab == GitHubTab::Summary {
            self.reload_contributions(tx, true);
            self.reload_overview(tx, true);
        } else {
            self.reload_list(tx);
        }
    }

    // ── Contributions view ─────────────────────────────────────────────────

    fn select_contrib_year(&mut self, year: i32, tx: &mpsc::UnboundedSender<Action>) {
        if self.contrib_year == year {
            return;
        }
        self.contrib_year = year;
        self.contrib_selected = None;
        self.contrib_error = None;
        self.contributions = None;
        if self.repo.is_some() {
            self.reload_contributions(tx, true);
        }
    }

    fn step_contrib_year(&mut self, older: bool, tx: &mpsc::UnboundedSender<Action>) {
        let Some(current) = self
            .contrib_years
            .iter()
            .position(|&year| year == self.contrib_year)
        else {
            return;
        };
        let next = if older {
            (current + 1).min(self.contrib_years.len().saturating_sub(1))
        } else {
            current.saturating_sub(1)
        };
        if next == current {
            return;
        }
        let year = self.contrib_years[next];
        self.select_contrib_year(year, tx);
    }

    fn move_contrib_selection(&mut self, delta_days: i64) {
        let Some(calendar) = self.contributions.as_ref() else {
            return;
        };
        let Some(current) = self.contrib_selected.as_deref() else {
            self.contrib_selected = calendar.default_selection();
            return;
        };
        let Ok(date) = chrono::NaiveDate::parse_from_str(current, CONTRIB_DATE_FMT) else {
            return;
        };
        let Some(next) = date.checked_add_signed(chrono::Duration::days(delta_days)) else {
            return;
        };
        let next_text = next.format(CONTRIB_DATE_FMT).to_string();
        if calendar.day(&next_text).is_some() {
            self.contrib_selected = Some(next_text);
        }
    }

    fn jump_contrib_selection(&mut self, to_end: bool) {
        let Some(calendar) = self.contributions.as_ref() else {
            return;
        };
        self.contrib_selected = if to_end {
            calendar.last_date()
        } else {
            calendar.first_date()
        };
    }

    fn select_contrib_cell(&mut self, week_index: usize, weekday: u16) {
        let Some(calendar) = self.contributions.as_ref() else {
            return;
        };
        let Some(week) = calendar.weeks.get(week_index) else {
            return;
        };
        if let Some(day) = week.days.iter().find(|day| day.weekday as u16 == weekday) {
            self.contrib_selected = Some(day.date.clone());
        }
    }

    fn handle_contributions_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return;
        }
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                self.jump_contrib_selection(false);
                return;
            }
        }
        match key.code {
            KeyCode::Char('1') => self.switch_tab(GitHubTab::Summary, tx),
            KeyCode::Char('2') => self.switch_tab(GitHubTab::Pulls, tx),
            KeyCode::Char('3') => self.switch_tab(GitHubTab::Issues, tx),
            KeyCode::Char('4') => self.switch_tab(GitHubTab::Actions, tx),
            KeyCode::Char('[') => {
                let tab = self.sub_tab.prev();
                self.switch_tab(tab, tx);
            }
            KeyCode::Char(']') => {
                let tab = self.sub_tab.next();
                self.switch_tab(tab, tx);
            }
            KeyCode::Char('h') | KeyCode::Left => self.move_contrib_selection(-1),
            KeyCode::Char('l') | KeyCode::Right => self.move_contrib_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_contrib_selection(-7),
            KeyCode::Char('j') | KeyCode::Down => self.move_contrib_selection(7),
            KeyCode::Char('y') => self.step_contrib_year(true, tx),
            KeyCode::Char('Y') => self.step_contrib_year(false, tx),
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => self.jump_contrib_selection(true),
            KeyCode::Char('r') => {
                self.reload_contributions(tx, true);
                self.reload_overview(tx, true);
            }
            _ => {}
        }
    }

    // ── Operations ─────────────────────────────────────────────────────────

    fn selected_pull(&self) -> Option<(u64, String)> {
        let idx = self.selected_index()?;
        self.pulls.get(idx).map(|pr| (pr.number, pr.title.clone()))
    }

    fn selected_issue(&self) -> Option<(u64, String)> {
        let idx = self.selected_index()?;
        self.issues
            .get(idx)
            .map(|issue| (issue.number, issue.title.clone()))
    }

    fn selected_run(&self) -> Option<(u64, String)> {
        let idx = self.selected_index()?;
        self.runs
            .get(idx)
            .map(|run| (run.id, run.display_title.clone()))
    }

    fn open_selected_web(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        match self.sub_tab {
            GitHubTab::Pulls => {
                if let Some(number) = self.selected_pull().map(|(n, _)| n) {
                    self.spawn_operation(tx, client::open_pr_web(number), false, false);
                }
            }
            GitHubTab::Issues => {
                if let Some(number) = self.selected_issue().map(|(n, _)| n) {
                    self.spawn_operation(tx, client::open_issue_web(number), false, false);
                }
            }
            GitHubTab::Actions => {
                if let Some(id) = self.selected_run().map(|(id, _)| id) {
                    self.spawn_operation(tx, client::open_run_web(id), false, false);
                }
            }
            GitHubTab::Summary => {}
        }
    }

    fn handle_checkout_pr(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab == GitHubTab::Pulls
            && let Some(number) = self.selected_pull().map(|(n, _)| n)
        {
            self.spawn_operation(tx, client::checkout_pr(number), true, true);
        }
    }

    fn handle_merge(&mut self) {
        if self.sub_tab == GitHubTab::Pulls
            && let Some((number, title)) = self.selected_pull()
        {
            self.confirm = Some(GitHubConfirm::MergePr { number, title });
        }
    }

    fn handle_close(&mut self) {
        match self.sub_tab {
            GitHubTab::Pulls => {
                if let Some((number, title)) = self.selected_pull() {
                    self.confirm = Some(GitHubConfirm::ClosePr { number, title });
                }
            }
            GitHubTab::Issues => {
                if let Some((number, title)) = self.selected_issue() {
                    self.confirm = Some(GitHubConfirm::CloseIssue { number, title });
                }
            }
            GitHubTab::Actions | GitHubTab::Summary => {}
        }
    }

    fn handle_reopen(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        match self.sub_tab {
            GitHubTab::Pulls => {
                if let Some(number) = self.selected_pull().map(|(n, _)| n) {
                    self.spawn_operation(tx, client::reopen_pr(number), true, false);
                }
            }
            GitHubTab::Issues => {
                if let Some(number) = self.selected_issue().map(|(n, _)| n) {
                    self.spawn_operation(tx, client::reopen_issue(number), true, false);
                }
            }
            GitHubTab::Actions | GitHubTab::Summary => {}
        }
    }

    fn handle_comment(&mut self) {
        if self.sub_tab == GitHubTab::Issues
            && let Some((number, _)) = self.selected_issue()
        {
            self.input = Some(GitHubInput::comment(number));
        }
    }

    fn handle_new_issue(&mut self) {
        if self.sub_tab == GitHubTab::Issues && self.repo.is_some() {
            self.input = Some(GitHubInput::new_issue());
        }
    }

    fn handle_rerun(&mut self) {
        if self.sub_tab == GitHubTab::Actions
            && let Some((run_id, title)) = self.selected_run()
        {
            self.confirm = Some(GitHubConfirm::RerunRun { run_id, title });
        }
    }

    fn handle_logs(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab != GitHubTab::Actions {
            return;
        }
        let Some(run_id) = self.selected_run().map(|(id, _)| id) else {
            return;
        };
        self.log_seq = self.log_seq.wrapping_add(1);
        let seq = self.log_seq;
        self.log_viewer = Some(GitHubLogViewer::new(run_id, seq));
        self.pending += 1;
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = client::load_run_logs(run_id).await;
            let _ = tx.send(Action::GitHub(GitHubAction::RunLogsLoaded {
                seq,
                run_id,
                result,
            }));
        });
    }

    // ── Modal key handling ─────────────────────────────────────────────────

    fn handle_modal_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if self.ai_viewer.is_some() {
            self.handle_ai_viewer_key(key, tx);
            return true;
        }
        if self.error_modal.is_some() {
            match key.code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.error_modal = None,
                KeyCode::Char('y') => {
                    if let Some(modal) = &self.error_modal {
                        let message = modal.message.clone();
                        match copy_to_clipboard(&message) {
                            Ok(()) => notify(tx, MSG_COPIED_ERROR, false),
                            Err(err) => notify(tx, err, true),
                        }
                    }
                }
                _ => {}
            }
            return true;
        }
        if let Some(confirm) = self.confirm.clone() {
            match &confirm {
                GitHubConfirm::MergePr { number, .. } => match key.code {
                    KeyCode::Char('y') => {
                        self.confirm = None;
                        self.spawn_operation(
                            tx,
                            client::merge_pr(*number, MergeMethod::Merge),
                            true,
                            false,
                        );
                    }
                    KeyCode::Char('s') => {
                        self.confirm = None;
                        self.spawn_operation(
                            tx,
                            client::merge_pr(*number, MergeMethod::Squash),
                            true,
                            false,
                        );
                    }
                    KeyCode::Char('r') => {
                        self.confirm = None;
                        self.spawn_operation(
                            tx,
                            client::merge_pr(*number, MergeMethod::Rebase),
                            true,
                            false,
                        );
                    }
                    KeyCode::Esc | KeyCode::Char('n') => self.confirm = None,
                    _ => {}
                },
                _ => match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.confirm = None;
                        match &confirm {
                            GitHubConfirm::ClosePr { number, .. } => {
                                self.spawn_operation(tx, client::close_pr(*number), true, false);
                            }
                            GitHubConfirm::CloseIssue { number, .. } => {
                                self.spawn_operation(tx, client::close_issue(*number), true, false);
                            }
                            GitHubConfirm::RerunRun { run_id, .. } => {
                                self.spawn_operation(tx, client::rerun_run(*run_id), true, false);
                            }
                            GitHubConfirm::MergePr { .. } => {}
                        }
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => self.confirm = None,
                    _ => {}
                },
            }
            return true;
        }
        if self.input.is_some() {
            let Some(mut input) = self.input.take() else {
                return true;
            };
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            let mut keep_open = true;
            match &mut input {
                GitHubInput::CommentIssue { number, editor } => {
                    if key.code == KeyCode::Esc {
                        keep_open = false;
                    } else if ctrl && key.code == KeyCode::Char(KEY_OPEN_EDITOR) {
                        let body = editor.lines().join("\n");
                        self.open_body_editor(GitHubEditTarget::CommentBody, &body, tx);
                    } else if ctrl && key.code == KeyCode::Char('s') {
                        let body = editor.lines().join("\n");
                        if body.trim().is_empty() {
                            notify(tx, MSG_COMMENT_REQUIRED, true);
                        } else {
                            let number = *number;
                            keep_open = false;
                            self.spawn_operation(
                                tx,
                                async move { client::comment_issue(number, &body).await },
                                true,
                                false,
                            );
                        }
                    } else {
                        editor.input(key);
                    }
                }
                GitHubInput::NewIssue { title, body, focus } => {
                    if key.code == KeyCode::Esc {
                        keep_open = false;
                    } else if ctrl && key.code == KeyCode::Char('s') {
                        let title_trimmed = title.trim().to_string();
                        if title_trimmed.is_empty() {
                            notify(tx, MSG_TITLE_REQUIRED, true);
                        } else {
                            let body_text = body.lines().join("\n");
                            keep_open = false;
                            self.spawn_operation(
                                tx,
                                async move { client::create_issue(&title_trimmed, &body_text).await },
                                true,
                                false,
                            );
                        }
                    } else {
                        match focus {
                            NewIssueField::Title => match key.code {
                                KeyCode::Backspace => {
                                    title.pop();
                                }
                                KeyCode::Tab | KeyCode::Enter => *focus = NewIssueField::Body,
                                KeyCode::Char(c)
                                    if !key.modifiers.contains(KeyModifiers::CONTROL) =>
                                {
                                    title.push(c);
                                }
                                _ => {}
                            },
                            NewIssueField::Body => {
                                if ctrl && key.code == KeyCode::Char(KEY_OPEN_EDITOR) {
                                    let text = body.lines().join("\n");
                                    self.open_body_editor(GitHubEditTarget::IssueBody, &text, tx);
                                } else if key.code == KeyCode::Tab {
                                    *focus = NewIssueField::Title;
                                } else {
                                    body.input(key);
                                }
                            }
                        }
                    }
                }
            }
            if keep_open {
                self.input = Some(input);
            } else {
                self.external_edit = None;
            }
            return true;
        }
        if self.log_viewer.is_some() {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('q')) {
                self.log_viewer = None;
                return true;
            }
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            if let Some(viewer) = self.log_viewer.as_mut() {
                if viewer.pending_g {
                    viewer.pending_g = false;
                    if key.code == KeyCode::Char('g') {
                        viewer.scroll = 0;
                        return true;
                    }
                }
                let page = viewer.viewport_rows.saturating_sub(1).max(1);
                match key.code {
                    KeyCode::Char('j') | KeyCode::Down => {
                        viewer.scroll = viewer.scroll.saturating_add(1).min(viewer.max_scroll);
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        viewer.scroll = viewer.scroll.saturating_sub(1);
                    }
                    KeyCode::Char('d') if ctrl => {
                        viewer.scroll = viewer.scroll.saturating_add(page).min(viewer.max_scroll);
                    }
                    KeyCode::Char('u') if ctrl => {
                        viewer.scroll = viewer.scroll.saturating_sub(page);
                    }
                    KeyCode::PageDown => {
                        viewer.scroll = viewer.scroll.saturating_add(page).min(viewer.max_scroll);
                    }
                    KeyCode::PageUp => viewer.scroll = viewer.scroll.saturating_sub(page),
                    KeyCode::Char('g') => viewer.pending_g = true,
                    KeyCode::Char('G') => viewer.scroll = viewer.max_scroll,
                    _ => {}
                }
            }
            return true;
        }
        false
    }

    // ── Normal-mode keys ───────────────────────────────────────────────────

    fn handle_normal_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab == GitHubTab::Summary {
            self.handle_contributions_key(key, tx);
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                match self.focus {
                    GitHubFocus::List => self.jump_selection(false, tx),
                    GitHubFocus::Detail => {
                        self.detail_scroll = 0;
                    }
                }
                return;
            }
        }
        if ctrl {
            match key.code {
                KeyCode::Char('d') if self.focus == GitHubFocus::Detail => {
                    self.scroll_detail_page(true);
                }
                KeyCode::Char('u') if self.focus == GitHubFocus::Detail => {
                    self.scroll_detail_page(false);
                }
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Char('1') => self.switch_tab(GitHubTab::Summary, tx),
            KeyCode::Char('2') => self.switch_tab(GitHubTab::Pulls, tx),
            KeyCode::Char('3') => self.switch_tab(GitHubTab::Issues, tx),
            KeyCode::Char('4') => self.switch_tab(GitHubTab::Actions, tx),
            KeyCode::Char('[') => {
                let tab = self.sub_tab.prev();
                self.switch_tab(tab, tx);
            }
            KeyCode::Char(']') => {
                let tab = self.sub_tab.next();
                self.switch_tab(tab, tx);
            }
            KeyCode::Tab | KeyCode::Enter => self.toggle_focus(),
            KeyCode::Esc => {
                if self.focus == GitHubFocus::Detail {
                    self.focus = GitHubFocus::List;
                }
            }
            KeyCode::Char('j') | KeyCode::Down => match self.focus {
                GitHubFocus::List => self.move_selection(1, tx),
                GitHubFocus::Detail => self.scroll_detail(1),
            },
            KeyCode::Char('k') | KeyCode::Up => match self.focus {
                GitHubFocus::List => self.move_selection(-1, tx),
                GitHubFocus::Detail => self.scroll_detail(-1),
            },
            KeyCode::PageDown => {
                if self.focus == GitHubFocus::Detail {
                    self.scroll_detail_page(true);
                }
            }
            KeyCode::PageUp => {
                if self.focus == GitHubFocus::Detail {
                    self.scroll_detail_page(false);
                }
            }
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => match self.focus {
                GitHubFocus::List => self.jump_selection(true, tx),
                GitHubFocus::Detail => self.detail_scroll = self.detail_max_scroll,
            },
            KeyCode::Char('f') => self.cycle_filter(true, tx),
            KeyCode::Char('F') => self.cycle_filter(false, tx),
            KeyCode::Char('r') => self.refresh(tx),
            KeyCode::Char('o') => self.open_selected_web(tx),
            KeyCode::Char('c') => match self.sub_tab {
                GitHubTab::Pulls => self.handle_checkout_pr(tx),
                GitHubTab::Issues => self.handle_comment(),
                GitHubTab::Actions | GitHubTab::Summary => {}
            },
            KeyCode::Char('x') => self.handle_close(),
            KeyCode::Char('X') => self.handle_reopen(tx),
            KeyCode::Char('m') => self.handle_merge(),
            KeyCode::Char('n') => self.handle_new_issue(),
            KeyCode::Char('l') => self.handle_logs(tx),
            KeyCode::Char('R') => self.handle_rerun(),
            KeyCode::Char('a') => self.request_ai_summary(tx),
            _ => {}
        }
    }
}

impl GitHubModule {
    /// Hand a multi-line input body over to the external editor (`Ctrl+E`).
    fn open_body_editor(
        &mut self,
        target: GitHubEditTarget,
        content: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match ExternalEdit::stage(target.file_name(), content) {
            Ok(edit) => {
                edit.open(tx);
                self.external_edit = Some(GitHubExternalEdit::new(target, edit));
            }
            Err(err) => notify(tx, err, true),
        }
    }

    /// Apply editor writes to the active input modal. Called on every `Tick`.
    fn poll_external_edit(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(session) = self.external_edit.as_mut() else {
            return;
        };
        let Some(text) = session.edit.poll() else {
            return;
        };
        let target = session.target;
        let Some(input) = self.input.as_mut() else {
            self.external_edit = None;
            return;
        };
        match (target, input) {
            (GitHubEditTarget::CommentBody, GitHubInput::CommentIssue { editor, .. }) => {
                *editor = text_area_with(COMMENT_PLACEHOLDER, &text);
                notify(tx, target.updated_message(), false);
            }
            (GitHubEditTarget::IssueBody, GitHubInput::NewIssue { body, .. }) => {
                *body = text_area_with(NEW_ISSUE_BODY_PLACEHOLDER, &text);
                notify(tx, target.updated_message(), false);
            }
            _ => {
                // The modal closed or switched target while the editor was open.
                self.external_edit = None;
            }
        }
    }
}

impl Module for GitHubModule {
    fn title(&self) -> &'static str {
        MODULE_TITLE
    }

    fn is_capturing_input(&self) -> bool {
        self.error_modal.is_some()
            || self.confirm.is_some()
            || self.input.is_some()
            || self.log_viewer.is_some()
            || self.ai_viewer.is_some()
    }

    fn vim_mode(&self) -> VimMode {
        if self.input.is_some() {
            VimMode::Insert
        } else if self.error_modal.is_some()
            || self.confirm.is_some()
            || self.log_viewer.is_some()
            || self.ai_viewer.is_some()
        {
            VimMode::Command
        } else {
            VimMode::Normal
        }
    }

    fn status_context(&self) -> String {
        if let Some(fatal) = &self.fatal {
            return match fatal {
                GhError::MissingCli => STATUS_GH_MISSING.to_string(),
                GhError::NotAuthenticated(_) => STATUS_GH_AUTH.to_string(),
                GhError::Failed(_) => STATUS_GH_ERROR.to_string(),
            };
        }
        match &self.repo {
            Some(repo) => STATUS_VIEW_FORMAT
                .replace(PH_REPO, &repo.name_with_owner)
                .replace(PH_VIEW, self.sub_tab.view_lower())
                .replace(PH_COUNT, &self.active_count().to_string()),
            None => STATUS_LOADING.to_string(),
        }
    }

    fn focus_context(&self) -> Option<String> {
        if self.sub_tab == GitHubTab::Summary {
            return Some(format!(
                "{}{CONTEXT_SEPARATOR}{}",
                VIEW_SUMMARY_LOWER, self.contrib_year
            ));
        }
        let focus = match self.focus {
            GitHubFocus::List => FOCUS_LIST,
            GitHubFocus::Detail => FOCUS_DETAIL,
        };
        Some(format!(
            "{}{CONTEXT_SEPARATOR}{focus}",
            self.sub_tab.view_lower()
        ))
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        match cmd {
            VIEW_COMMAND_REFRESH => {
                self.refresh(tx);
                true
            }
            VIEW_COMMAND_PULLS | VIEW_COMMAND_PRS => {
                self.switch_tab(GitHubTab::Pulls, tx);
                true
            }
            VIEW_COMMAND_ISSUES => {
                self.switch_tab(GitHubTab::Issues, tx);
                true
            }
            VIEW_COMMAND_ACTIONS | VIEW_COMMAND_RUNS => {
                self.switch_tab(GitHubTab::Actions, tx);
                true
            }
            VIEW_COMMAND_SUMMARY | VIEW_COMMAND_CONTRIBUTIONS | VIEW_COMMAND_CONTRIB => {
                self.switch_tab(GitHubTab::Summary, tx);
                true
            }
            "ai" => {
                self.request_ai_summary(tx);
                true
            }
            _ => false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.handle_modal_key(key, tx) {
            return;
        }
        self.handle_normal_key(key, tx);
    }

    fn handle_mouse(&mut self, _mouse: MouseEvent, _tx: &mpsc::UnboundedSender<Action>) {}

    fn handle_click(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        _double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match kind {
            click_kind::SUB_TAB => {
                if let Some(tab) = GitHubTab::from_index(a) {
                    self.switch_tab(tab, tx);
                }
            }
            click_kind::PANE => {
                self.focus = if a == click_kind::PANE_DETAIL {
                    GitHubFocus::Detail
                } else {
                    GitHubFocus::List
                };
            }
            click_kind::ROW => self.select_row(a as usize, tx),
            click_kind::CONTRIB_YEAR => {
                if let Some(&year) = self.contrib_years.get(a as usize) {
                    self.select_contrib_year(year, tx);
                }
            }
            click_kind::CONTRIB_CELL => self.select_contrib_cell(a as usize, b),
            _ => {}
        }
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        match action {
            Action::Tick => {
                if self.pending > 0 {
                    self.spinner_frame = self.spinner_frame.wrapping_add(1);
                }
                self.poll_external_edit(tx);
            }
            Action::SwitchTab(idx) if *idx == super::TAB_INDEX => self.activate(tx),
            Action::GitHub(action) => self.handle_action(action, tx),
            _ => {}
        }
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_github(self, frame, area);
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        match self.sub_tab {
            GitHubTab::Pulls => KEYBINDINGS_PULLS,
            GitHubTab::Issues => KEYBINDINGS_ISSUES,
            GitHubTab::Actions => KEYBINDINGS_ACTIONS,
            GitHubTab::Summary => KEYBINDINGS_SUMMARY,
        }
    }
}
