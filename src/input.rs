use std::io;
use std::time::Duration;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crate::app::App;

pub fn handle_events(app: &mut App) -> io::Result<()> {
    // Poll with timeout so the UI loop stays responsive without 100% CPU usage
    if event::poll(Duration::from_millis(50))? {
        if let Event::Key(key) = event::read()? {
            // Crossterm on Windows sends Press, Release, and Repeat events; only handle Press
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('q') => app.quit(),
                    _ => {}
                }
            }
        }
    }
    Ok(())
}