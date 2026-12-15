use std::collections::HashMap;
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
    pub fn new() -> Self {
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

        self.panes.insert(new_id, Pane::new(new_id));

        if let Some(layout) = self.layout.take() {
            self.layout = Some(layout.split_pane(self.active_pane, new_id, direction));
        } else {
            self.layout = Some(LayoutNode::Pane(new_id));
        }
        self.active_pane = new_id;
    }

    pub fn close_active(&mut self) {
        let target_id = self.active_pane;
        self.panes.remove(&target_id);

        if let Some(layout) = self.layout.take() {
            let new_layout = layout.remove_pane(target_id);
            if let Some(ref l) = new_layout {
                let ids = l.pane_ids();
                if let Some(&first) = ids.first() {
                    self.active_pane = first;
                }
                self.layout = new_layout;
            } else {
                self.layout = None;
                self.should_quit = true;
            }
        } else {
            self.should_quit = true;
        }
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
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
