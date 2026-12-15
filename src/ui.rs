use ratatui::{
    layout::{Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};
use crate::app::{App, InputMode};
use crate::layout::{LayoutNode, SplitDirection};

/// Calculates a centered rectangle inside `area`, clamping to area boundaries.
pub fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let actual_w = width.min(area.width);
    let actual_h = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(actual_w)) / 2;
    let y = area.y + (area.height.saturating_sub(actual_h)) / 2;
    Rect::new(x, y, actual_w, actual_h)
}

fn convert_vt100_color(color: vt100::Color) -> Option<Color> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Idx(i) => Some(Color::Indexed(i)),
        vt100::Color::Rgb(r, g, b) => Some(Color::Rgb(r, g, b)),
    }
}

/// Recursively renders the layout tree nodes onto the frame.
pub fn render_node(frame: &mut Frame, node: &LayoutNode, area: Rect, app: &App) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    match node {
        LayoutNode::Pane(id) => {
            let is_active = *id == app.active_pane;
            let pane_title = if let Some(pane) = app.panes.get(id) {
                pane.title.clone()
            } else {
                format!("Pane {id}")
            };

            let (border_color, title_style) = if is_active {
                (
                    Color::Cyan,
                    Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                )
            } else {
                (
                    Color::DarkGray,
                    Style::default().fg(Color::DarkGray),
                )
            };

            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color))
                .title(Line::from(Span::styled(format!(" {pane_title} "), title_style)));

            let inner_area = block.inner(area);
            frame.render_widget(block, area);

            if let Some(pane) = app.panes.get(id) {
                if inner_area.width > 0 && inner_area.height > 0 {
                    let screen = pane.parser.screen();
                    let (screen_rows, screen_cols) = screen.size();
                    let rows = (inner_area.height as usize).min(screen_rows as usize);
                    let cols = (inner_area.width as usize).min(screen_cols as usize);

                    let buf = frame.buffer_mut();
                    for row in 0..rows {
                        for col in 0..cols {
                            if let Some(cell) = screen.cell(row as u16, col as u16) {
                                let contents = cell.contents();
                                if !contents.is_empty() {
                                    let x = inner_area.x + col as u16;
                                    let y = inner_area.y + row as u16;
                                    if let Some(target_cell) = buf.cell_mut((x, y)) {
                                        target_cell.set_symbol(&contents);
                                        if let Some(fg) = convert_vt100_color(cell.fgcolor()) {
                                            target_cell.set_fg(fg);
                                        }
                                        if let Some(bg) = convert_vt100_color(cell.bgcolor()) {
                                            target_cell.set_bg(bg);
                                        }
                                        let mut modifier = Modifier::empty();
                                        if cell.bold() {
                                            modifier |= Modifier::BOLD;
                                        }
                                        if cell.italic() {
                                            modifier |= Modifier::ITALIC;
                                        }
                                        if cell.underline() {
                                            modifier |= Modifier::UNDERLINED;
                                        }
                                        if !modifier.is_empty() {
                                            target_cell.set_style(target_cell.style().add_modifier(modifier));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if is_active && !screen.hide_cursor() {
                        let (c_row, c_col) = screen.cursor_position();
                        if c_row < inner_area.height && c_col < inner_area.width {
                            frame.set_cursor_position(Position::new(
                                inner_area.x + c_col,
                                inner_area.y + c_row,
                            ));
                        }
                    }
                }
            }
        }
        LayoutNode::Split {
            direction,
            ratio,
            left,
            right,
        } => {
            let dir = match direction {
                SplitDirection::Vertical => Direction::Horizontal,
                SplitDirection::Horizontal => Direction::Vertical,
            };

            let clamped_ratio = (*ratio).clamp(1, 99);
            let chunks = Layout::default()
                .direction(dir)
                .constraints([
                    Constraint::Percentage(clamped_ratio),
                    Constraint::Percentage(100 - clamped_ratio),
                ])
                .split(area);

            render_node(frame, left, chunks[0], app);
            render_node(frame, right, chunks[1], app);
        }
    }
}

/// Renders the help overlay modal popup centered on screen.
pub fn render_help_popup(frame: &mut Frame, area: Rect) {
    let popup_area = centered_rect(56, 15, area);
    if popup_area.width == 0 || popup_area.height == 0 {
        return;
    }

    frame.render_widget(Clear, popup_area);

    let key_style = Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD);
    let desc_style = Style::default().fg(Color::White);
    let dim_style = Style::default().fg(Color::DarkGray);

    let help_text = vec![
        Line::from(vec![
            Span::styled(" Prefix key: ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::styled("Ctrl+B", key_style),
            Span::styled(" (press then command key)", dim_style),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("   % ", key_style),
            Span::styled("or", dim_style),
            Span::styled(" v ", key_style),
            Span::styled(": Split vertically", desc_style),
        ]),
        Line::from(vec![
            Span::styled("   \" ", key_style),
            Span::styled("or", dim_style),
            Span::styled(" s ", key_style),
            Span::styled(": Split horizontally", desc_style),
        ]),
        Line::from(vec![
            Span::styled("   Arrows  ", key_style),
            Span::styled(": Focus adjacent pane", desc_style),
        ]),
        Line::from(vec![
            Span::styled("   Tab / o ", key_style),
            Span::styled(": Cycle next pane", desc_style),
        ]),
        Line::from(vec![
            Span::styled("   x       ", key_style),
            Span::styled(": Close active pane", desc_style),
        ]),
        Line::from(vec![
            Span::styled("   ?       ", key_style),
            Span::styled(": Toggle shortcut help", desc_style),
        ]),
        Line::from(vec![
            Span::styled("   q       ", key_style),
            Span::styled(": Quit RustMux", desc_style),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("   [ Press Esc, ?, or q to dismiss ]", dim_style),
        ]),
    ];

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .title(Line::from(Span::styled(
            " RustMux Shortcuts ",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )));

    let popup = Paragraph::new(help_text).block(block);
    frame.render_widget(popup, popup_area);
}

pub fn render(frame: &mut Frame, app: &App) {
    // Split vertical: Main content (fills available space) and Status bar (1 line)
    let chunks = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(frame.area());

    // 1. Render layout nodes
    if let Some(ref root) = app.layout {
        render_node(frame, root, chunks[0], app);
    } else {
        let empty_block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" No Panes ");
        frame.render_widget(empty_block, chunks[0]);
    }

    // 2. Render status bar (1 line)
    if chunks[1].height > 0 && chunks[1].width > 0 {
        let (badge_text, badge_style) = match app.input_mode {
            InputMode::Normal => (
                "[NORMAL]",
                Style::default().fg(Color::Gray),
            ),
            InputMode::Prefix => (
                "[PREFIX]",
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ),
            InputMode::Help => (
                "[HELP]",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
        };

        let brand = Span::styled(" RustMux ", Style::default().add_modifier(Modifier::BOLD));
        let badge = Span::styled(badge_text, badge_style);
        let active_info = if app.panes.contains_key(&app.active_pane) {
            format!("  Active: Pane {} | Total: {}  ", app.active_pane, app.panes.len())
        } else {
            format!("  Active: None | Total: {}  ", app.panes.len())
        };
        let info = Span::raw(active_info);
        let help_hint = Span::raw("Ctrl+B ? for help ");

        let left_width = brand.width() + badge.width() + info.width();
        let right_width = help_hint.width();
        let bar_width = chunks[1].width as usize;

        let spacer_len = bar_width.saturating_sub(left_width + right_width);
        let spacer = Span::raw(" ".repeat(spacer_len));

        let status_line = Line::from(vec![
            brand,
            badge,
            info,
            spacer,
            help_hint,
        ]);

        let status_bar = Paragraph::new(status_line)
            .style(Style::default().bg(Color::DarkGray).fg(Color::White));

        frame.render_widget(status_bar, chunks[1]);
    }

    // 3. Render help modal overlay if in Help mode
    if app.input_mode == InputMode::Help {
        render_help_popup(frame, frame.area());
    }
}
