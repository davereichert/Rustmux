use crate::pane::Pane;

pub struct App{
    pub should_quit: bool,
    pub panes: Vec<Pane>,
    pub active_pane: usize,
}

impl App{
    pub fn new() -> Self {
        Self{
            should_quit: false,
            panes: vec![Pane::new(1)],
            active_pane: 0,
        }
    }

    pub fn quit(&mut self){
        self.should_quit = true;
    }
}