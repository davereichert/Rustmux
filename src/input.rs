use std::io;
use std::time::Duration;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crate::app::{App, InputMode};
use crate::layout::{NavDirection, SplitDirection};

pub fn handle_key_event(app: &mut App, key: KeyEvent) {
    if key.kind != KeyEventKind::Press {
        return;
    }

    match app.input_mode {
        InputMode::Normal => {
            if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('b') {
                app.input_mode = InputMode::Prefix;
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
    if event::poll(Duration::from_millis(50))? {
        if let Event::Key(key) = event::read()? {
            handle_key_event(app, key);
        }
    }
    Ok(())
}
