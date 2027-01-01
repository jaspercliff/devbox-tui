use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, List, ListItem, Paragraph, Row, Table, Wrap},
};

use super::click_kind::*;
use super::{
    CollectionRow, DeleteTarget, HttpFocus, HttpModule, InputMode, RequestTab, ResponseTab,
    SidebarTab,
    client::{AuthConfig, BodyType, FormField, HttpMethod, KeyValuePair, format_size},
};
use crate::click::{self, Click};
use crate::theme;
mod code_picker;
mod doc;
mod modals;
mod request;
mod response;
mod sidebar;
#[cfg(test)]
mod tests;
mod workspace_picker;

use code_picker::*;
use doc::*;
use modals::*;
use request::*;
use response::*;
use sidebar::*;
use workspace_picker::*;

pub fn render_http(module: &mut HttpModule, frame: &mut Frame, area: Rect) {
    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(24), Constraint::Percentage(76)])
        .split(area);

    render_sidebar(module, frame, main_chunks[0]);

    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),      // URL Bar
            Constraint::Percentage(38), // Request Builder
            Constraint::Min(8),         // Response Viewer
        ])
        .split(main_chunks[1]);

    render_url_bar(module, frame, right_chunks[0]);
    render_request_pane(module, frame, right_chunks[1]);
    render_response_pane(module, frame, right_chunks[2]);

    if module.input_mode != InputMode::Normal {
        // Any modal is dismissed by clicking outside its buttons.
        click::add(area, Click::Module(INPUT, 254, 0));
    }
    match &module.input_mode {
        InputMode::NamingSave { buffer } => {
            render_save_modal(frame, area, buffer, &module.current.name)
        }
        InputMode::RenamingRequest { buffer, .. } => render_input_modal(
            frame,
            area,
            " ✎ Rename Request ",
            theme::cyan(),
            buffer,
            "request name",
            "Rename",
        ),
        InputMode::NewFolder { buffer } => render_input_modal(
            frame,
            area,
            " ✎ New Folder ",
            theme::cyan(),
            buffer,
            "folder name (a/b for nesting)",
            "Create",
        ),
        InputMode::SearchingSidebar { buffer, .. } => render_input_modal(
            frame,
            area,
            " ⌕ Filter Collections / History ",
            theme::orange(),
            buffer,
            "method / name / url / status",
            "Keep",
        ),
        InputMode::SaveResponse { buffer } => render_input_modal(
            frame,
            area,
            " ⇩ Save Response to File ",
            theme::green(),
            buffer,
            "response.json",
            "Save",
        ),
        InputMode::EnvModal {
            var_idx,
            editing_kv,
        } => {
            render_env_modal(module, frame, area, *var_idx, editing_kv.as_ref());
        }
        InputMode::EnvNamePrompt { is_new, buffer } => {
            render_env_name_modal(frame, area, *is_new, buffer);
        }
        InputMode::ConfirmDelete { target } => {
            render_delete_confirm_modal(frame, area, target);
        }
        InputMode::ImportCurl { buffer } => render_input_modal(
            frame,
            area,
            " ⌘ Import from cURL ",
            theme::magenta(),
            buffer,
            "curl -X POST https://...",
            "Import",
        ),
        _ => {}
    }

    if module.code_picker.active {
        click::add(area, Click::ModalOverlay);
        render_code_picker(module, frame, area);
    }

    if module.workspace_picker.active {
        render_workspace_picker(module, frame, area);
    }

    if let Some(viewer) = &module.ai_viewer {
        viewer.render(frame, area);
    }
}

/// Register a modal's confirm/cancel button hit regions.
pub(super) fn register_modal_buttons(
    modal_area: Rect,
    button_line: &Line<'_>,
    button_y: u16,
    confirm_marker: &str,
    on_confirm: Click,
    on_cancel: Click,
) {
    click::add(modal_area, on_cancel);
    let inner = theme::rounded_block().inner(modal_area);
    let mut x = inner.x;
    for span in &button_line.spans {
        let width = span.content.chars().count() as u16;
        if span.content.contains(confirm_marker) {
            click::add(
                Rect {
                    x,
                    y: button_y,
                    width,
                    height: 1,
                },
                on_confirm,
            );
            break;
        }
        x = x.saturating_add(width);
    }
}

pub(super) fn method_color(method: HttpMethod) -> Color {
    match method {
        HttpMethod::Get => theme::green(),
        HttpMethod::Post => theme::blue(),
        HttpMethod::Put => theme::yellow(),
        HttpMethod::Patch => theme::cyan(),
        HttpMethod::Delete => theme::red(),
        HttpMethod::Head => theme::magenta(),
    }
}

pub(super) fn pill(label: String, active: bool) -> Span<'static> {
    Span::styled(format!(" {label} "), theme::pill_style(active))
}
