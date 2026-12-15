use std::io;
use std::time::Duration;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crate::app::{App, InputMode};
use crate::layout::{NavDirection, SplitDirection};

/// Converts a crossterm KeyEvent into the corresponding terminal raw byte sequence.
pub fn key_event_to_bytes(key: KeyEvent) -> Option<Vec<u8>> {
    if key.kind != KeyEventKind::Press {
        return None;
    }

    match key.code {
        KeyCode::Char(c) => {
            if key.modifiers.contains(KeyModifiers::CONTROL) {
                let ascii = c.to_ascii_lowercase() as u8;
                if ascii.is_ascii_lowercase() {
                    Some(vec![ascii - b'a' + 1])
                } else {
                    match c {
                        '@' => Some(vec![0x00]),
                        '[' => Some(vec![0x1b]),
                        '\\' => Some(vec![0x1c]),
                        ']' => Some(vec![0x1d]),
                        '^' => Some(vec![0x1e]),
                        '_' => Some(vec![0x1f]),
                        _ => Some(c.to_string().into_bytes()),
                    }
                }
            } else {
                let mut buf = [0u8; 4];
                let s = c.encode_utf8(&mut buf);
                Some(s.as_bytes().to_vec())
            }
        }
        KeyCode::Enter => Some(vec![b'\r']),
        KeyCode::Backspace => Some(vec![0x08]),
        KeyCode::Tab => Some(vec![b'\t']),
        KeyCode::BackTab => Some(b"\x1b[Z".to_vec()),
        KeyCode::Esc => Some(vec![0x1b]),
        KeyCode::Up => Some(b"\x1b[A".to_vec()),
        KeyCode::Down => Some(b"\x1b[B".to_vec()),
        KeyCode::Right => Some(b"\x1b[C".to_vec()),
        KeyCode::Left => Some(b"\x1b[D".to_vec()),
        KeyCode::Home => Some(b"\x1b[H".to_vec()),
        KeyCode::End => Some(b"\x1b[F".to_vec()),
        KeyCode::PageUp => Some(b"\x1b[5~".to_vec()),
        KeyCode::PageDown => Some(b"\x1b[6~".to_vec()),
        KeyCode::Delete => Some(b"\x1b[3~".to_vec()),
        KeyCode::Insert => Some(b"\x1b[2~".to_vec()),
        _ => None,
    }
}

pub fn handle_key_event(app: &mut App, key: KeyEvent) {
    if key.kind != KeyEventKind::Press {
        return;
    }

    match app.input_mode {
        InputMode::Normal => {
            if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('b') {
                app.input_mode = InputMode::Prefix;
            } else if let Some(bytes) = key_event_to_bytes(key) {
                if let Some(pane) = app.panes.get_mut(&app.active_pane) {
                    pane.write_input(&bytes);
                }
            }
        }
        InputMode::Prefix => {
            app.input_mode = InputMode::Normal;
            match key.code {
                KeyCode::Char('%') | KeyCode::Char('v') => {
                    app.split_active(SplitDirection::Vertical);
                }
                KeyCode::Char('"') | KeyCode::Char('s') => {
                    app.split_active(SplitDirection::Horizontal);
                }
                KeyCode::Char('x') => {
                    app.close_active();
                }
                KeyCode::Char('q') => {
                    app.quit();
                }
                KeyCode::Tab | KeyCode::Char('o') => {
                    app.cycle_pane();
                }
                KeyCode::Left => {
                    app.navigate(NavDirection::Left);
                }
                KeyCode::Right => {
                    app.navigate(NavDirection::Right);
                }
                KeyCode::Up => {
                    app.navigate(NavDirection::Up);
                }
                KeyCode::Down => {
                    app.navigate(NavDirection::Down);
                }
                KeyCode::Char('?') => {
                    app.input_mode = InputMode::Help;
                }
                KeyCode::Esc => {}
                _ => {}
            }
        }
        InputMode::Help => {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => {
                    app.input_mode = InputMode::Normal;
                }
                _ => {}
            }
        }
    }
}

pub fn handle_events(app: &mut App) -> io::Result<()> {
    if event::poll(Duration::from_millis(20))? {
        if let Event::Key(key) = event::read()? {
            handle_key_event(app, key);
        }
    }
    Ok(())
}
