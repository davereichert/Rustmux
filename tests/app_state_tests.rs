use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use rustmux::app::{App, InputMode};
use rustmux::input::handle_key_event;
use rustmux::layout::{LayoutNode, NavDirection, SplitDirection};

fn make_key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::empty(),
    }
}

#[test]
fn test_initial_state() {
    let app = App::new();
    assert!(!app.should_quit);
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.active_pane, 1);
    assert_eq!(app.panes.len(), 1);
    assert!(app.panes.contains_key(&1));
    assert_eq!(app.layout, Some(LayoutNode::Pane(1)));
}

#[test]
fn test_split_active_vertical() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical);

    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&1));
    assert!(app.panes.contains_key(&2));
    assert_eq!(app.active_pane, 2);
    assert_eq!(
        app.layout,
        Some(LayoutNode::Split {
            direction: SplitDirection::Vertical,
            ratio: 50,
            left: Box::new(LayoutNode::Pane(1)),
            right: Box::new(LayoutNode::Pane(2)),
        })
    );
}

#[test]
fn test_split_active_horizontal() {
    let mut app = App::new();
    app.split_active(SplitDirection::Horizontal);

    assert_eq!(app.panes.len(), 2);
    assert!(app.panes.contains_key(&1));
    assert!(app.panes.contains_key(&2));
    assert_eq!(app.active_pane, 2);
    assert_eq!(
        app.layout,
        Some(LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 50,
            left: Box::new(LayoutNode::Pane(1)),
            right: Box::new(LayoutNode::Pane(2)),
        })
    );
}

#[test]
fn test_split_multiple_times() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical); // splits 1 -> creates 2, focus 2
    app.split_active(SplitDirection::Horizontal); // splits 2 -> creates 3, focus 3

    assert_eq!(app.panes.len(), 3);
    assert_eq!(app.active_pane, 3);
    let layout = app.layout.as_ref().expect("Layout should exist");
    assert_eq!(layout.pane_ids(), vec![1, 2, 3]);
}

#[test]
fn test_close_active_pane_collapses_and_switches_focus() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical); // creates 2, active_pane = 2
    assert_eq!(app.active_pane, 2);

    app.close_active(); // closes 2, collapses to 1

    assert_eq!(app.panes.len(), 1);
    assert!(!app.panes.contains_key(&2));
    assert!(app.panes.contains_key(&1));
    assert_eq!(app.active_pane, 1);
    assert_eq!(app.layout, Some(LayoutNode::Pane(1)));
    assert!(!app.should_quit);
}

#[test]
fn test_close_last_pane_quits() {
    let mut app = App::new();
    assert_eq!(app.panes.len(), 1);

    app.close_active();

    assert!(app.should_quit);
    assert!(app.panes.is_empty());
    assert_eq!(app.layout, None);
}

#[test]
fn test_cycle_pane() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical); // creates 2, active 2
    app.split_active(SplitDirection::Horizontal); // creates 3, active 3

    assert_eq!(app.active_pane, 3);
    app.cycle_pane();
    assert_eq!(app.active_pane, 1);
    app.cycle_pane();
    assert_eq!(app.active_pane, 2);
    app.cycle_pane();
    assert_eq!(app.active_pane, 3);
}

#[test]
fn test_navigate_panes() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical); // [Pane 1 | Pane 2], active 2

    assert_eq!(app.active_pane, 2);
    app.navigate(NavDirection::Left);
    assert_eq!(app.active_pane, 1);

    // Navigating further left should stay on pane 1
    app.navigate(NavDirection::Left);
    assert_eq!(app.active_pane, 1);

    app.navigate(NavDirection::Right);
    assert_eq!(app.active_pane, 2);
}

#[test]
fn test_toggle_help() {
    let mut app = App::new();
    assert_eq!(app.input_mode, InputMode::Normal);

    app.toggle_help();
    assert_eq!(app.input_mode, InputMode::Help);

    app.toggle_help();
    assert_eq!(app.input_mode, InputMode::Normal);
}

#[test]
fn test_input_normal_ctrl_b_enters_prefix() {
    let mut app = App::new();
    let key = make_key(KeyCode::Char('b'), KeyModifiers::CONTROL);
    handle_key_event(&mut app, key);
    assert_eq!(app.input_mode, InputMode::Prefix);
}

#[test]
fn test_input_normal_unbound_key_does_nothing() {
    let mut app = App::new();
    let keys = vec![
        make_key(KeyCode::Char('a'), KeyModifiers::NONE),
        make_key(KeyCode::Char('x'), KeyModifiers::NONE),
        make_key(KeyCode::Char('q'), KeyModifiers::NONE),
        make_key(KeyCode::Enter, KeyModifiers::NONE),
    ];

    for key in keys {
        handle_key_event(&mut app, key);
        assert_eq!(app.input_mode, InputMode::Normal);
        assert!(!app.should_quit);
    }
}

#[test]
fn test_input_prefix_split_vertical() {
    let mut app = App::new();

    // Split via 'v'
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert_eq!(app.input_mode, InputMode::Prefix);
    handle_key_event(&mut app, make_key(KeyCode::Char('v'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.panes.len(), 2);
    assert_eq!(app.active_pane, 2);

    // Split via '%'
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert_eq!(app.input_mode, InputMode::Prefix);
    handle_key_event(&mut app, make_key(KeyCode::Char('%'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.panes.len(), 3);
    assert_eq!(app.active_pane, 3);
}

#[test]
fn test_input_prefix_split_horizontal() {
    let mut app = App::new();

    // Split via 's'
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert_eq!(app.input_mode, InputMode::Prefix);
    handle_key_event(&mut app, make_key(KeyCode::Char('s'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.panes.len(), 2);
    assert_eq!(app.active_pane, 2);

    // Split via '"'
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert_eq!(app.input_mode, InputMode::Prefix);
    handle_key_event(&mut app, make_key(KeyCode::Char('"'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.panes.len(), 3);
    assert_eq!(app.active_pane, 3);
}

#[test]
fn test_input_prefix_close_pane() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical);
    assert_eq!(app.panes.len(), 2);

    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    handle_key_event(&mut app, make_key(KeyCode::Char('x'), KeyModifiers::NONE));

    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.panes.len(), 1);
    assert_eq!(app.active_pane, 1);
}

#[test]
fn test_input_prefix_quit() {
    let mut app = App::new();
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    handle_key_event(&mut app, make_key(KeyCode::Char('q'), KeyModifiers::NONE));

    assert!(app.should_quit);
}

#[test]
fn test_input_prefix_cycle_pane() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical); // active 2

    // Tab cycles
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    handle_key_event(&mut app, make_key(KeyCode::Tab, KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.active_pane, 1);

    // 'o' cycles
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    handle_key_event(&mut app, make_key(KeyCode::Char('o'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.active_pane, 2);
}

#[test]
fn test_input_prefix_navigate() {
    let mut app = App::new();
    app.split_active(SplitDirection::Vertical); // [1 | 2], active 2

    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    handle_key_event(&mut app, make_key(KeyCode::Left, KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.active_pane, 1);

    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    handle_key_event(&mut app, make_key(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.active_pane, 2);
}

#[test]
fn test_input_prefix_help() {
    let mut app = App::new();
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    handle_key_event(&mut app, make_key(KeyCode::Char('?'), KeyModifiers::NONE));

    assert_eq!(app.input_mode, InputMode::Help);
}

#[test]
fn test_input_prefix_cancel_esc_or_unbound() {
    let mut app = App::new();

    // Cancel via Esc
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert_eq!(app.input_mode, InputMode::Prefix);
    handle_key_event(&mut app, make_key(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);

    // Cancel via unbound key
    handle_key_event(&mut app, make_key(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert_eq!(app.input_mode, InputMode::Prefix);
    handle_key_event(&mut app, make_key(KeyCode::Char('z'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);
    assert_eq!(app.panes.len(), 1);
}

#[test]
fn test_input_help_dismiss() {
    let mut app = App::new();
    app.input_mode = InputMode::Help;

    // Dismiss with 'q'
    handle_key_event(&mut app, make_key(KeyCode::Char('q'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);

    // Dismiss with 'Esc'
    app.input_mode = InputMode::Help;
    handle_key_event(&mut app, make_key(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);

    // Dismiss with '?'
    app.input_mode = InputMode::Help;
    handle_key_event(&mut app, make_key(KeyCode::Char('?'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Normal);

    // Other keys do not dismiss help
    app.input_mode = InputMode::Help;
    handle_key_event(&mut app, make_key(KeyCode::Char('a'), KeyModifiers::NONE));
    assert_eq!(app.input_mode, InputMode::Help);
}
