use std::io;
use ratatui::layout::Rect;
use rustmux::app::App;
use rustmux::input;
use rustmux::ui;

fn main() -> io::Result<()> {
    // Initialize color_eyre for structured panics/errors (already in Cargo.toml)
    color_eyre::install().ok();

    // Setup terminal (enters alternate screen & raw mode)
    let mut terminal = ratatui::init();
    let mut app = App::new();

    // Main event loop
    while !app.should_quit {
        // 1. Drain pending output from PTYs
        app.process_pane_output();

        // 2. Cleanup any dead panes (e.g. if user types 'exit' in powershell)
        app.cleanup_dead_panes();
        if app.should_quit {
            break;
        }

        // 3. Sync pane sizes with terminal geometry
        let size = terminal.size()?;
        app.sync_sizes(Rect::new(0, 0, size.width, size.height));

        // 4. Draw frame
        terminal.draw(|frame| ui::render(frame, &app))?;

        // 5. Poll and process input events
        input::handle_events(&mut app)?;
    }

    // Restore terminal safely (leaves alternate screen & disables raw mode)
    ratatui::restore();
    Ok(())
}
