use std::collections::HashMap;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::widgets::{Block, Borders};
use crate::layout::{LayoutNode, NavDirection, SplitDirection};
use crate::pane::Pane;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Prefix,
    Help,
}

pub struct App {
    pub should_quit: bool,
    pub input_mode: InputMode,
    pub layout: Option<LayoutNode>,
    pub panes: HashMap<usize, Pane>,
    pub active_pane: usize,
    next_pane_id: usize,
}

impl App {
    /// Creates a new App instance with a live PTY-backed initial pane.
    pub fn new() -> Self {
        let mut panes = HashMap::new();
        panes.insert(1, Pane::with_pty(1, 80, 24));

        Self {
            should_quit: false,
            input_mode: InputMode::Normal,
            layout: Some(LayoutNode::Pane(1)),
            panes,
            active_pane: 1,
            next_pane_id: 2,
        }
    }

    /// Creates a headless App instance (useful for automated testing without PTYs).
    pub fn new_headless() -> Self {
        let mut panes = HashMap::new();
        panes.insert(1, Pane::new(1));

        Self {
            should_quit: false,
            input_mode: InputMode::Normal,
            layout: Some(LayoutNode::Pane(1)),
            panes,
            active_pane: 1,
            next_pane_id: 2,
        }
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    pub fn split_active(&mut self, direction: SplitDirection) {
        let new_id = self.next_pane_id;
        self.next_pane_id += 1;

        let has_pty = self
            .panes
            .get(&self.active_pane)
            .and_then(|p| p.terminal.as_ref())
            .is_some();

        let new_pane = if has_pty {
            Pane::with_pty(new_id, 80, 24)
        } else {
            Pane::new(new_id)
        };

        self.panes.insert(new_id, new_pane);

        if let Some(layout) = self.layout.take() {
            self.layout = Some(layout.split_pane(self.active_pane, new_id, direction));
        } else {
            self.layout = Some(LayoutNode::Pane(new_id));
        }
        self.active_pane = new_id;
    }

    /// Closes a specific pane by ID, collapsing layout branches.
    pub fn close_pane(&mut self, target_id: usize) {
        self.panes.remove(&target_id);

        if let Some(layout) = self.layout.take() {
            let new_layout = layout.remove_pane(target_id);
            if let Some(ref l) = new_layout {
                let ids = l.pane_ids();
                if self.active_pane == target_id {
                    if let Some(&first) = ids.first() {
                        self.active_pane = first;
                    }
                }
                self.layout = new_layout;
            } else {
                self.layout = None;
                self.should_quit = true;
            }
        } else {
            self.should_quit = true;
        }

        if self.panes.is_empty() {
            self.should_quit = true;
        }
    }

    pub fn close_active(&mut self) {
        self.close_pane(self.active_pane);
    }

    pub fn cycle_pane(&mut self) {
        if let Some(ref layout) = self.layout {
            self.active_pane = layout.cycle_next(self.active_pane);
        }
    }

    pub fn navigate(&mut self, direction: NavDirection) {
        if let Some(ref layout) = self.layout {
            if let Some(adjacent) = layout.find_adjacent(self.active_pane, direction) {
                self.active_pane = adjacent;
            }
        }
    }

    pub fn toggle_help(&mut self) {
        self.input_mode = match self.input_mode {
            InputMode::Help => InputMode::Normal,
            _ => InputMode::Help,
        };
    }

    /// Drains PTY output chunks across all panes and feeds them to their vt100 parsers.
    pub fn process_pane_output(&mut self) {
        for pane in self.panes.values_mut() {
            pane.process_output();
        }
    }

    /// Cleans up panes whose shell process has terminated.
    pub fn cleanup_dead_panes(&mut self) {
        let dead_ids: Vec<usize> = self
            .panes
            .iter_mut()
            .filter_map(|(&id, pane)| if !pane.is_alive() { Some(id) } else { None })
            .collect();

        for dead_id in dead_ids {
            self.close_pane(dead_id);
            if self.should_quit {
                break;
            }
        }
    }

    /// Synchronizes pane and parser dimensions based on the terminal layout geometry.
    pub fn sync_sizes(&mut self, total_area: Rect) {
        let chunks = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(total_area);

        let main_area = chunks[0];
        if let Some(ref layout) = self.layout {
            let mut rects = Vec::new();
            collect_pane_rects(layout, main_area, &mut rects);

            for (id, outer_rect) in rects {
                if let Some(pane) = self.panes.get_mut(&id) {
                    let inner = Block::default().borders(Borders::ALL).inner(outer_rect);
                    pane.resize(inner.width, inner.height);
                }
            }
        }
    }
}

fn collect_pane_rects(node: &LayoutNode, area: Rect, out: &mut Vec<(usize, Rect)>) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    match node {
        LayoutNode::Pane(id) => out.push((*id, area)),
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

            collect_pane_rects(left, chunks[0], out);
            collect_pane_rects(right, chunks[1], out);
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
