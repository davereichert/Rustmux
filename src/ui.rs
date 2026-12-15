use ratatui::{
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use crate::app::App;

pub fn render(frame: &mut Frame, app: &App) {
    // Split vertical: Main content (fills available space) and Status bar (1 line)
    let chunks = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(frame.area());

    // 1. Render the active pane if available
    let pane_title = if let Some(pane) = app.panes.get(&app.active_pane) {
        pane.title.clone()
    } else {
        "No Active Pane".to_string()
    };

    let pane_block = Block::default()
        .borders(Borders::ALL)
        .title(format!(" {pane_title} "));
    frame.render_widget(pane_block, chunks[0]);

    // 2. Render the status bar (rustmux left, pane name right)
    let left_text = Span::styled(" RustMux ", Style::default().add_modifier(Modifier::BOLD));
    let right_text = Span::raw(format!("{pane_title} "));
    let spacer_len = chunks[1].width as usize
        - left_text.width()
        - right_text.width();
    let spacer = " ".repeat(spacer_len.max(0));

    let status_line = Line::from(vec![
        left_text,
        Span::raw(spacer),
        right_text,
    ]);

    let status_bar = Paragraph::new(status_line)
        .style(Style::default().bg(Color::DarkGray).fg(Color::White));

    frame.render_widget(status_bar, chunks[1]);
}
