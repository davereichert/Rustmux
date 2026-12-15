use ratatui::{
    backend::TestBackend,
    buffer::Buffer,
    layout::Rect,
    style::Color,
    Terminal,
};
use rustmux::{
    app::{App, InputMode},
    layout::{LayoutNode, SplitDirection},
    ui,
};

fn buffer_to_string(buffer: &Buffer) -> String {
    let mut s = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            if let Some(cell) = buffer.cell((x, y)) {
                s.push_str(cell.symbol());
            }
        }
        s.push('\n');
    }
    s
}

fn find_text_coords(buffer: &Buffer, text: &str) -> Option<(u16, u16)> {
    for y in 0..buffer.area.height {
        let mut row_str = String::new();
        for x in 0..buffer.area.width {
            if let Some(cell) = buffer.cell((x, y)) {
                row_str.push_str(cell.symbol());
            }
        }
        if let Some(pos) = row_str.find(text) {
            return Some((pos as u16, y));
        }
    }
    None
}

#[test]
fn test_render_single_pane() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let app = App::new();

    terminal
        .draw(|frame| {
            ui::render(frame, &app);
        })
        .unwrap();

    let buffer = terminal.backend().buffer();
    let rendered = buffer_to_string(buffer);

    // Pane 1 should be visible
    assert!(rendered.contains("Pane 1"), "Rendered screen should contain 'Pane 1'");

    // Status bar should show RustMux brand, [NORMAL] badge, active pane, and help shortcut
    assert!(rendered.contains("RustMux"), "Status bar should contain brand 'RustMux'");
    assert!(rendered.contains("[NORMAL]"), "Status bar should show '[NORMAL]' badge");
    assert!(
        rendered.contains("Active: Pane 1 | Total: 1"),
        "Status bar should display active pane and count"
    );
    assert!(
        rendered.contains("Ctrl+B ? for help"),
        "Status bar should display help shortcut"
    );

    // Active pane border should be Cyan
    let _coords = find_text_coords(buffer, "Pane 1").expect("Pane 1 text should be found");
    // Find top-left border cell (0, 0)
    let border_cell = buffer.cell((0, 0)).expect("top-left border cell");
    assert_eq!(
        border_cell.style().fg,
        Some(Color::Cyan),
        "Active pane border should be Cyan"
    );
}

#[test]
fn test_render_vertical_split() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical);

    terminal
        .draw(|frame| {
            ui::render(frame, &app);
        })
        .unwrap();

    let buffer = terminal.backend().buffer();
    let rendered = buffer_to_string(buffer);

    // Both panes must be visible
    assert!(rendered.contains("Pane 1"), "Pane 1 must be rendered in split layout");
    assert!(rendered.contains("Pane 2"), "Pane 2 must be rendered in split layout");

    // Check status bar info
    assert!(
        rendered.contains("Active: Pane 2 | Total: 2"),
        "Status bar should show Active: Pane 2 | Total: 2"
    );

    // Verify side-by-side positioning: Pane 1 on left, Pane 2 on right
    let p1_coords = find_text_coords(buffer, "Pane 1").expect("Pane 1 should be found");
    let p2_coords = find_text_coords(buffer, "Pane 2").expect("Pane 2 should be found");
    assert!(
        p1_coords.0 < p2_coords.0,
        "Pane 1 (x={}) should be to the left of Pane 2 (x={})",
        p1_coords.0,
        p2_coords.0
    );
    assert!(
        p1_coords.0 < 40,
        "Pane 1 should be in the left half (x={})",
        p1_coords.0
    );
    assert!(
        p2_coords.0 >= 40,
        "Pane 2 should be in the right half (x={})",
        p2_coords.0
    );

    // Inactive pane (Pane 1) border should be DarkGray
    let p1_border = buffer.cell((0, 0)).expect("p1 border cell");
    assert_eq!(
        p1_border.style().fg,
        Some(Color::DarkGray),
        "Inactive pane border should be DarkGray"
    );

    // Active pane (Pane 2) border should be Cyan
    let p2_border = buffer.cell((40, 0)).expect("p2 border cell");
    assert_eq!(
        p2_border.style().fg,
        Some(Color::Cyan),
        "Active pane border should be Cyan"
    );
}

#[test]
fn test_render_horizontal_split() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    app.split_active(SplitDirection::Horizontal);

    terminal
        .draw(|frame| {
            ui::render(frame, &app);
        })
        .unwrap();

    let buffer = terminal.backend().buffer();
    let rendered = buffer_to_string(buffer);

    assert!(rendered.contains("Pane 1"), "Pane 1 must be rendered");
    assert!(rendered.contains("Pane 2"), "Pane 2 must be rendered");

    // Verify stacked positioning: Pane 1 on top, Pane 2 on bottom
    let p1_coords = find_text_coords(buffer, "Pane 1").expect("Pane 1 coords");
    let p2_coords = find_text_coords(buffer, "Pane 2").expect("Pane 2 coords");
    assert!(
        p1_coords.1 < p2_coords.1,
        "Pane 1 (y={}) should be above Pane 2 (y={})",
        p1_coords.1,
        p2_coords.1
    );
}

#[test]
fn test_render_nested_splits() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical);
    app.split_active(SplitDirection::Horizontal);

    terminal
        .draw(|frame| {
            ui::render(frame, &app);
        })
        .unwrap();

    let buffer = terminal.backend().buffer();
    let rendered = buffer_to_string(buffer);

    assert!(rendered.contains("Pane 1"));
    assert!(rendered.contains("Pane 2"));
    assert!(rendered.contains("Pane 3"));
    assert!(rendered.contains("Total: 3"));
}

#[test]
fn test_status_bar_badges() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();

    // Normal mode badge
    app.input_mode = InputMode::Normal;
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let s_normal = buffer_to_string(terminal.backend().buffer());
    assert!(s_normal.contains("[NORMAL]"), "Must show [NORMAL] in normal mode");

    // Prefix mode badge
    app.input_mode = InputMode::Prefix;
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let s_prefix = buffer_to_string(terminal.backend().buffer());
    assert!(s_prefix.contains("[PREFIX]"), "Must show [PREFIX] in prefix mode");

    // Help mode badge
    app.input_mode = InputMode::Help;
    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let s_help = buffer_to_string(terminal.backend().buffer());
    assert!(s_help.contains("[HELP]"), "Must show [HELP] in help mode");
}

#[test]
fn test_help_modal_hidden_in_normal_mode() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    app.input_mode = InputMode::Normal;

    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let rendered = buffer_to_string(terminal.backend().buffer());

    assert!(
        !rendered.contains("RustMux Shortcuts"),
        "Help modal must not be visible in Normal mode"
    );
}

#[test]
fn test_help_modal_visible_in_help_mode() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    app.input_mode = InputMode::Help;

    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let rendered = buffer_to_string(terminal.backend().buffer());

    // Title and content requirements
    assert!(
        rendered.contains("RustMux Shortcuts"),
        "Modal must have title 'RustMux Shortcuts'"
    );
    assert!(rendered.contains("Ctrl+B"), "Modal must mention prefix key Ctrl+B");
    assert!(rendered.contains("Split vertically"), "Modal must list split vertical");
    assert!(rendered.contains("Split horizontally"), "Modal must list split horizontal");
    assert!(rendered.contains("Focus adjacent pane"), "Modal must list focus navigation");
    assert!(rendered.contains("Cycle next pane"), "Modal must list cycling");
    assert!(rendered.contains("Close active pane"), "Modal must list closing active pane");
    assert!(rendered.contains("Toggle shortcut help"), "Modal must list help toggle");
    assert!(rendered.contains("Quit RustMux"), "Modal must list quit command");
    assert!(
        rendered.contains("Press Esc, ?, or q to dismiss"),
        "Modal must show dismissal hint"
    );
}

#[test]
fn test_help_modal_centered() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    app.input_mode = InputMode::Help;

    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let buffer = terminal.backend().buffer();

    let title_coords = find_text_coords(buffer, "RustMux Shortcuts")
        .expect("RustMux Shortcuts title must be found");

    // Modal should be roughly centered horizontally on 80-col screen
    assert!(
        title_coords.0 >= 10 && title_coords.0 <= 45,
        "Help modal title (x={}) should be centered",
        title_coords.0
    );
    // Modal should be vertically centered (y between 2 and 8)
    assert!(
        title_coords.1 >= 2 && title_coords.1 <= 8,
        "Help modal title (y={}) should be vertically centered",
        title_coords.1
    );
}

#[test]
fn test_centered_rect_helper() {
    let full = Rect::new(0, 0, 80, 24);
    let centered = ui::centered_rect(50, 14, full);
    assert_eq!(centered.width, 50);
    assert_eq!(centered.height, 14);
    assert_eq!(centered.x, 15);
    assert_eq!(centered.y, 5);

    // Constrained bounds: when requested size exceeds area, it clamps without panic
    let small = Rect::new(10, 10, 20, 10);
    let clamped = ui::centered_rect(50, 30, small);
    assert_eq!(clamped.width, 20);
    assert_eq!(clamped.height, 10);
    assert_eq!(clamped.x, 10);
    assert_eq!(clamped.y, 10);
}

#[test]
fn test_render_constrained_dimensions_no_panic() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical);
    app.split_active(SplitDirection::Horizontal);
    app.input_mode = InputMode::Help;

    let sizes = [(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (10, 5), (80, 24)];

    for &(w, h) in &sizes {
        let backend = TestBackend::new(w, h);
        let mut terminal = Terminal::new(backend).unwrap();
        // Must not panic on constrained dimensions
        terminal.draw(|f| ui::render(f, &app)).unwrap();
    }
}

#[test]
fn test_render_missing_pane_fallback() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    // Layout points to pane 99 which does not exist in app.panes
    app.layout = Some(LayoutNode::Pane(99));

    terminal.draw(|f| ui::render(f, &app)).unwrap();
    let rendered = buffer_to_string(terminal.backend().buffer());
    assert!(
        rendered.contains("Pane 99"),
        "Should display fallback 'Pane 99' for missing pane"
    );
}

#[test]
fn test_render_empty_layout() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new();
    app.layout = None;

    // Must not panic
    terminal.draw(|f| ui::render(f, &app)).unwrap();
}
