pub struct Pane {
    pub id: usize,
    pub title: String,
}

impl Pane {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            title: format!("Pane {id}"),
        }
    }
}