//! Lightweight render snapshots to catch layout regressions.

use ratatui::{Terminal, backend::TestBackend};

use crate::modules::{Module, docker::DockerModule, github::GitHubModule, utils::UtilsModule};

fn render(module: &mut dyn Module, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| module.render(frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let area = buffer.area;
    let mut out = String::new();
    for y in area.y..area.y + area.height {
        let mut line = String::new();
        for x in area.x..area.x + area.width {
            line.push_str(buffer[(x, y)].symbol());
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

#[test]
fn snapshot_utils_json_default() {
    let mut module = UtilsModule::new();
    insta::assert_snapshot!(render(&mut module, 100, 28));
}

#[test]
fn snapshot_github_empty_pulls() {
    let mut module = GitHubModule::new();
    module.sub_tab = crate::modules::github::GitHubTab::Pulls;
    insta::assert_snapshot!(render(&mut module, 100, 28));
}

#[tokio::test]
async fn snapshot_docker_empty_containers() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let mut module = DockerModule::new(&tx);
    insta::assert_snapshot!(render(&mut module, 100, 28));
}
