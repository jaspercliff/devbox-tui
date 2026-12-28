use super::*;

#[test]
fn test_highlight_search_span() {
    let span = Span::styled("  \"note\": \"needle here\",".to_string(), Style::default());
    let out = highlight_search_span(&span, "needle");
    let texts: Vec<&str> = out.iter().map(|s| s.content.as_ref()).collect();
    assert_eq!(texts, vec!["  \"note\": \"", "needle", " here\","]);
    assert_eq!(out[1].style.bg, Some(theme::orange()));

    // Multiple occurrences within one span.
    let span = Span::raw("needle-needle");
    let out = highlight_search_span(&span, "needle");
    let texts: Vec<&str> = out.iter().map(|s| s.content.as_ref()).collect();
    assert_eq!(texts, vec!["needle", "-", "needle"]);
}

#[test]
fn test_request_pane_renders_doc_content() {
    let mut module = HttpModule::new();
    module.workspace = crate::modules::http::workspace::HttpWorkspace::empty(
        std::env::temp_dir().join(format!("xdeck_http_ui_test_{}", std::process::id())),
    );
    module.collections.clear();
    module.folders.clear();
    module.current.name = "Demo".to_string();
    module.current.method = HttpMethod::Post;
    module.current.url = "https://example.com/demo".to_string();
    module.current.docs = "123\n345".to_string();

    let backend = ratatui::backend::TestBackend::new(160, 60);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render_http(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text: String = buffer.content().iter().map(|c| c.symbol()).collect();
    assert!(text.contains(" doc "));
    assert!(text.contains("123"));
    assert!(text.contains("345"));
    // The pane renders only the doc body, not Bru DSL blocks or a `.bru` title.
    assert!(!text.contains(".bru"));
    assert!(!text.contains("meta {"));
    assert!(!text.contains("body:json"));
}

#[test]
fn test_doc_pane_renders_code_binding_not_raw_marker() {
    let mut module = HttpModule::new();
    module.workspace = crate::modules::http::workspace::HttpWorkspace::empty(
        std::env::temp_dir().join(format!("xdeck_http_ui_code_test_{}", std::process::id())),
    );
    module.collections.clear();
    module.folders.clear();
    module.current.name = "getById".to_string();
    module.current.docs = crate::modules::http::code_link::attach_doc_link(
        "## 用户详情\n按 id 查询",
        &crate::modules::http::code_link::CodeLink::new(
            "spring-boot-third/mybatis-spring-boot-starter/src/main/java/com/jasper/controller/SysUserController.java",
            Some(31),
            Some("getById".to_string()),
            false,
        ),
    );

    let backend = ratatui::backend::TestBackend::new(160, 60);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render_http(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text: String = buffer.content().iter().map(|c| c.symbol()).collect();
    let compact: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    assert!(compact.contains("用户详情"));
    assert!(compact.contains("SysUserController.java:31"));
    assert!(text.contains(" code "));
    assert!(text.contains("SysUserController.java:31"));
    assert!(text.contains("getById"));
    assert!(text.contains("gd:jump"));
    assert!(text.contains("gl:relink"));
    assert!(text.contains("gd:jump"));
    assert!(!text.contains("x-code"));
}

#[test]
fn test_code_picker_modal_renders_candidates_and_preview() {
    let mut module = HttpModule::new();
    module.workspace = crate::modules::http::workspace::HttpWorkspace::empty(
        std::env::temp_dir().join(format!("xdeck_http_ui_picker_test_{}", std::process::id())),
    );
    module.collections.clear();
    module.folders.clear();
    module.current.name = "list".to_string();
    module.code_picker.active = true;
    module.code_picker.query = "list".to_string();
    module.code_picker.candidates = vec![crate::modules::http::code_picker::CodeCandidate {
        file: "src/main/java/com/demo/DemoController.java".to_string(),
        line: 12,
        symbol: "list".to_string(),
    }];
    module.code_picker.filtered = vec![0];
    module.code_picker.selected = 0;
    module.code_picker.preview = vec![
        "public class DemoController {".to_string(),
        "    public List<String> list() {".to_string(),
        "    }".to_string(),
    ];
    module.code_picker.preview_target = 1;

    let backend = ratatui::backend::TestBackend::new(160, 60);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render_http(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text: String = buffer.content().iter().map(|c| c.symbol()).collect();
    assert!(text.contains("Link Code"));
    assert!(text.contains("DemoController.java:12"));
    assert!(text.contains("public List<String> list()"));
    assert!(text.contains("Enter:Bind"));
}
