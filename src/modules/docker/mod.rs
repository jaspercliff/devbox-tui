pub mod client;
mod input;
mod keys;
mod logic_actions;
mod logic_backend;
mod logic_browser;
mod logic_click;
mod logic_compose;
mod logic_filters;
mod logic_logs;
mod state;
mod ui;
mod update;

pub use state::*;

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(super) mod click_kind {
    pub const SUB_TAB: u16 = 1; // a = DockerSubTab index
    pub const PANE: u16 = 2; // a = FocusPane index (0 List, 1 Detail)
    pub const ROW: u16 = 3; // a = visible row index
    pub const DETAIL_TAB: u16 = 4; // a = DetailTab index
    pub const CONFIRM: u16 = 5; // a = 1 confirm, 0 cancel
    pub const INPUT: u16 = 6; // a = 255 submit, otherwise focus Run form field
    pub const FILE_ROW: u16 = 7; // a = visible file browser row index
    pub const BACKEND_ROW: u16 = 8; // a = connection index
    pub const MODAL_ACTION: u16 = 9; // a = 0 close, 1 copy, 2 up, 3 down, 4 restart, 5 logs, 6 goto, 7 edit
    pub const COMPOSE_CONFIG: u16 = 10; // a = config file index in the selected compose project
    pub const MODAL_CLOSE: u16 = 0;
    pub const MODAL_COPY: u16 = 1;
    pub const MODAL_UP: u16 = 2;
    pub const MODAL_DOWN: u16 = 3;
    pub const MODAL_RESTART: u16 = 4;
    pub const MODAL_LOGS: u16 = 5;
    pub const MODAL_GOTO: u16 = 6;
    pub const MODAL_EDIT: u16 = 7;
}

use std::collections::VecDeque;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Frame, layout::Rect, widgets::TableState};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::{
    action::{Action, DockerAction},
    modules::Module,
    modules::docker::client::*,
    modules::utils::tools::copy_to_clipboard,
    theme::VimMode,
};

impl Module for DockerModule {
    fn title(&self) -> &'static str {
        "Docker"
    }

    fn is_capturing_input(&self) -> bool {
        self.filter_mode
            || self.log_search_mode
            || self.confirm_modal.is_some()
            || self.ai_viewer.is_some()
            || !matches!(self.modal, DockerModal::None)
    }

    fn vim_mode(&self) -> VimMode {
        if self.ai_viewer.is_some() {
            VimMode::Command
        } else if self.filter_mode || self.log_search_mode {
            VimMode::Search
        } else if matches!(
            self.modal,
            DockerModal::Pull { .. }
                | DockerModal::Exec { .. }
                | DockerModal::FileBrowserPath { .. }
                | DockerModal::SaveLogs { .. }
                | DockerModal::Run { .. }
        ) {
            VimMode::Insert
        } else if matches!(
            self.modal,
            DockerModal::ExecOutput { .. }
                | DockerModal::ComposeOutput { .. }
                | DockerModal::FileBrowser
                | DockerModal::BackendSelector { .. }
        ) || self.confirm_modal.is_some()
        {
            VimMode::Command
        } else {
            VimMode::Normal
        }
    }

    fn status_context(&self) -> String {
        match self.sub_tab {
            DockerSubTab::Containers => self
                .selected_container()
                .map(|c| format!("{} [{}]", c.name, c.state))
                .or_else(|| {
                    let idx = self.container_table_state.selected()?;
                    match self.container_tree_rows().get(idx) {
                        Some(ContainerTreeRow::Group {
                            name,
                            running,
                            total,
                            ..
                        }) => Some(format!("{name} [{running}/{total}]")),
                        _ => None,
                    }
                })
                .unwrap_or_else(|| "containers".to_string()),
            DockerSubTab::Images => self
                .selected_image()
                .map(|i| i.repo_tags.clone())
                .unwrap_or_else(|| "images".to_string()),
            DockerSubTab::Networks => self
                .selected_network()
                .map(|n| format!("{} [{}]", n.name, n.driver))
                .unwrap_or_else(|| "networks".to_string()),
            DockerSubTab::Volumes => self
                .selected_volume()
                .map(|v| format!("{} [{}]", v.name, v.driver))
                .unwrap_or_else(|| "volumes".to_string()),
            DockerSubTab::Compose => self
                .selected_compose_project()
                .map(|p| format!("{} [{}/{}]", p.name, p.running_count(), p.containers.len()))
                .unwrap_or_else(|| "compose projects".to_string()),
        }
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        self.handle_command(cmd, tx)
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        self.handle_key(key, tx);
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        self.update(action, tx);
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_docker(self, frame, area);
    }

    fn handle_click(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.handle_click_event(kind, a, b, double, tx);
    }

    fn focus_context(&self) -> Option<String> {
        let mut parts = vec![self.sub_tab_key().to_string()];
        if self.confirm_modal.is_some() {
            parts.push("Confirm".to_string());
        } else if !matches!(self.modal, DockerModal::None) {
            parts.push("Modal".to_string());
        } else if self.filter_mode || self.log_search_mode {
            parts.push("Search".to_string());
        } else {
            parts.push(
                match self.focus {
                    FocusPane::List => "List",
                    FocusPane::Detail => "Detail",
                }
                .to_string(),
            );
        }
        Some(parts.join(" · "))
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("j/k gg/G", "移动/首尾"),
            ("[/]", "子标签/详情视图"),
            ("C-hl Tab", "焦点"),
            ("/ n/N", "过滤或日志搜索/匹配"),
            ("dd/x", "删除（Compose 页为 down）"),
            ("c/i/n/V/m", "容器/镜像/网络/卷/Compose"),
            ("s/R/p", "启停/重启/暂停"),
            ("e/E", "Shell/Exec（Compose 页 e 编辑 compose 文件）"),
            ("f/w/F", "文件/保存日志/跟随"),
            ("a", "AI 总结日志"),
            ("v", "Compose 目录树分组"),
            ("b/X/N", "后端/Prune/运行容器"),
            ("r/C", "刷新/清空日志"),
            ("l/i/s（详情焦点）", "日志/Inspect/Stats"),
            ("u/R", "Compose：up/restart"),
        ]
    }
}
