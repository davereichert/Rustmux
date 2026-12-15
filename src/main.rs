mod app;
mod input;
pub mod layout;
mod pane;
mod ui;

use std::io;
use app::App;

fn main() -> io::Result<()> {
    // Initialize color_eyre for structured panics/errors (already in Cargo.toml)
    color_eyre::install().ok();

    // Setup terminal (enters alternate screen & raw mode)
    let mut terminal = ratatui::init();
    let mut app = App::new();

    // Main event loop
    while !app.should_quit {
        terminal.draw(|frame| ui::render(frame, &app))?;
        input::handle_events(&mut app)?;
    }

    // Restore terminal safely (leaves alternate screen & disables raw mode)
    ratatui::restore();
    Ok(())
}