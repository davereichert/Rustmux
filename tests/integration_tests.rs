use std::time::{Duration, Instant};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use ratatui::{backend::TestBackend, layout::Rect, style::Color, Terminal};
use rustmux::{
    app::{App, InputMode},
    input::{self, handle_key_event},
    layout::SplitDirection,
    pane::Pane,
    ui,
};

fn make_key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::empty(),
    }
}

#[test]
fn test_pane_vt100_parser_processing() {
    let mut pane = Pane::new(1);
    assert_eq!(pane.id, 1);
    assert_eq!(pane.title, "Pane 1");

    // Feed ANSI escape sequence for colored bold text
    pane.parser.process(b"\x1b[1;32mHELLO VT100\x1b[0m");

    let screen = pane.parser.screen();
    let row_text: String = (0..80)
        .map(|col| screen.cell(0, col).map(|c| c.contents()).unwrap_or_default())
        .collect();

    assert!(
        row_text.starts_with("HELLO VT100"),
        "Screen row should contain 'HELLO VT100', got: {:?}",
        row_text
    );

    // Verify cell style: bold and green fg
    let cell = screen.cell(0, 0).expect("cell 0,0");
    assert!(cell.bold(), "First cell should be bold");
    assert_eq!(
        cell.fgcolor(),
        vt100::Color::Idx(2),
        "First cell fg should be Green (Idx 2)"
    );
}

#[test]
fn test_key_event_to_bytes() {
    // Printable characters
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Char('a'), KeyModifiers::NONE)),
        Some(b"a".to_vec())
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Char('Z'), KeyModifiers::SHIFT)),
        Some(b"Z".to_vec())
    );

    // Control combinations
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Char('c'), KeyModifiers::CONTROL)),
        Some(vec![0x03]) // SIGINT
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Char('d'), KeyModifiers::CONTROL)),
        Some(vec![0x04]) // EOF
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Char('a'), KeyModifiers::CONTROL)),
        Some(vec![0x01]) // SOH
    );

    // Enter, Backspace, Tab, Esc
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Enter, KeyModifiers::NONE)),
        Some(vec![b'\r'])
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Backspace, KeyModifiers::NONE)),
        Some(vec![0x08])
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Tab, KeyModifiers::NONE)),
        Some(vec![b'\t'])
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Esc, KeyModifiers::NONE)),
        Some(vec![0x1b])
    );

    // Arrow keys
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Up, KeyModifiers::NONE)),
        Some(b"\x1b[A".to_vec())
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Down, KeyModifiers::NONE)),
        Some(b"\x1b[B".to_vec())
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Right, KeyModifiers::NONE)),
        Some(b"\x1b[C".to_vec())
    );
    assert_eq!(
        input::key_event_to_bytes(make_key(KeyCode::Left, KeyModifiers::NONE)),
        Some(b"\x1b[D".to_vec())
    );
}

#[test]
fn test_pane_resize() {
    let mut pane = Pane::new(1);
    pane.resize(100, 40);
    assert_eq!(pane.parser.screen().size(), (40, 100));

    // Clamping to at least 1x1
    pane.resize(0, 0);
    assert_eq!(pane.parser.screen().size(), (1, 1));
}

#[test]
fn test_app_sync_sizes() {
    let mut app = App::new_headless();
    app.split_active(SplitDirection::Vertical);

    // Total area: 80 cols x 24 rows
    // Main area: 80 x 23 (1 row for status bar)
    // Vertical split at 50%:
    // Left pane outer: 40x23, inner: 38x21
    // Right pane outer: 40x23, inner: 38x21
    let total_area = Rect::new(0, 0, 80, 24);
    app.sync_sizes(total_area);

    let p1 = app.panes.get(&1).expect("pane 1");
    let p2 = app.panes.get(&2).expect("pane 2");

    assert_eq!(p1.parser.screen().size(), (21, 38));
    assert_eq!(p2.parser.screen().size(), (21, 38));
}

#[test]
fn test_pane_pty_live_roundtrip() {
    let mut pane = Pane::with_pty(1, 80, 24);
    if pane.terminal.is_none() {
        // In headless / unsupported PTY environment, skip gracefully
        return;
    }

    assert!(pane.is_alive());

    #[cfg(windows)]
    pane.write_input(b"Write-Output 'RUSTMUX_INT_TEST'\r\n");
    #[cfg(not(windows))]
    pane.write_input(b"echo 'RUSTMUX_INT_TEST'\n");

    let start = Instant::now();
    let mut found = false;

    while start.elapsed() < Duration::from_secs(10) {
        pane.process_output();

        let screen = pane.parser.screen();
        let (rows, cols) = screen.size();
        let mut full_text = String::new();
        for r in 0..rows {
            for c in 0..cols {
                if let Some(cell) = screen.cell(r, c) {
                    full_text.push_str(&cell.contents());
                }
            }
            full_text.push('\n');
        }

        if full_text.contains("RUSTMUX_INT_TEST") {
            found = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    assert!(found, "vt100 screen buffer should receive shell output");
}

#[test]
fn test_app_cleanup_dead_pane_on_exit() {
    let mut app = App::new();
    if app.panes.get(&1).and_then(|p| p.terminal.as_ref()).is_none() {
        return;
    }

    app.split_active(SplitDirection::Vertical);
    assert_eq!(app.panes.len(), 2);
    assert_eq!(app.active_pane, 2);

    // Send exit to active pane (pane 2)
    #[cfg(windows)]
    app.panes.get_mut(&2).unwrap().write_input(b"exit\r\n");
    #[cfg(not(windows))]
    app.panes.get_mut(&2).unwrap().write_input(b"exit\n");

    let start = Instant::now();
    let mut cleaned_up = false;

    while start.elapsed() < Duration::from_secs(10) {
        app.process_pane_output();
        app.cleanup_dead_panes();

        if app.panes.len() == 1 && !app.panes.contains_key(&2) {
            cleaned_up = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    assert!(cleaned_up, "Exited pane 2 should be cleaned up automatically");
    assert_eq!(app.active_pane, 1, "Focus should switch back to pane 1");
    assert!(!app.should_quit, "App should not quit while pane 1 is alive");
}

#[test]
fn test_app_cleanup_last_pane_exits_app() {
    let mut app = App::new();
    if app.panes.get(&1).and_then(|p| p.terminal.as_ref()).is_none() {
        return;
    }

    assert_eq!(app.panes.len(), 1);

    #[cfg(windows)]
    app.panes.get_mut(&1).unwrap().write_input(b"exit\r\n");
    #[cfg(not(windows))]
    app.panes.get_mut(&1).unwrap().write_input(b"exit\n");

    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        app.process_pane_output();
        app.cleanup_dead_panes();

        if app.should_quit {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    assert!(app.should_quit, "When the only pane exits, app.should_quit must be true");
}

#[test]
fn test_ui_renders_vt100_screen_cells() {
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut app = App::new_headless();

    // Populate active pane's vt100 parser with sample content
    let pane = app.panes.get_mut(&1).unwrap();
    pane.parser.process(b"\x1b[31mRED TEXT\x1b[0m and \x1b[34mBLUE TEXT\x1b[0m");

    terminal.draw(|f| ui::render(f, &app)).unwrap();

    let buffer = terminal.backend().buffer();

    // Check that characters rendered inside the pane border (inner starts at x=1, y=1)
    let cell_r = buffer.cell((1, 1)).expect("cell (1,1)");
    assert_eq!(cell_r.symbol(), "R");
    assert_eq!(cell_r.style().fg, Some(Color::Indexed(1))); // vt100 Idx(1) -> Color::Indexed(1) (Red)

    let cell_e = buffer.cell((2, 1)).expect("cell (2,1)");
    assert_eq!(cell_e.symbol(), "E");

    let cell_d = buffer.cell((3, 1)).expect("cell (3,1)");
    assert_eq!(cell_d.symbol(), "D");
}

#[test]
fn test_normal_mode_forwarding_to_pane() {
    let mut app = App::new_headless();
    // Initially normal mode
    assert_eq!(app.input_mode, InputMode::Normal);

    // Keystrokes in normal mode that are not Ctrl+B should be written to active pane
    // Since this is headless, write_input won't crash even with no PTY
    let key_a = make_key(KeyCode::Char('a'), KeyModifiers::NONE);
    handle_key_event(&mut app, key_a);

    // Still in normal mode
    assert_eq!(app.input_mode, InputMode::Normal);
}
