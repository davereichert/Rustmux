use crate::terminal::TerminalSession;

pub struct Pane {
    pub id: usize,
    pub title: String,
    pub terminal: Option<TerminalSession>,
    pub parser: vt100::Parser,
    pub last_size: (u16, u16),
}

impl Pane {
    /// Creates a headless pane (without PTY session).
    pub fn new(id: usize) -> Self {
        Self {
            id,
            title: format!("Pane {id}"),
            terminal: None,
            parser: vt100::Parser::new(24, 80, 0),
            last_size: (80, 24),
        }
    }

    /// Creates a pane backed by a live PTY session.
    pub fn with_pty(id: usize, cols: u16, rows: u16) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        let terminal = TerminalSession::spawn(cols, rows).ok();
        Self {
            id,
            title: format!("Pane {id}"),
            terminal,
            parser: vt100::Parser::new(rows, cols, 0),
            last_size: (cols, rows),
        }
    }

    /// Drains any pending output chunks from the PTY reader and processes them in vt100.
    pub fn process_output(&mut self) {
        if let Some(ref terminal) = self.terminal {
            for chunk in terminal.try_recv_output() {
                self.parser.process(&chunk);
            }
        }
    }

    /// Resizes both the vt100 parser screen and the PTY session if dimensions changed.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        if self.last_size != (cols, rows) {
            self.last_size = (cols, rows);
            self.parser.set_size(rows, cols);
            if let Some(ref mut terminal) = self.terminal {
                let _ = terminal.resize(cols, rows);
            }
        }
    }

    /// Sends raw keyboard/input bytes to the PTY session.
    pub fn write_input(&mut self, bytes: &[u8]) {
        if let Some(ref mut terminal) = self.terminal {
            let _ = terminal.write_bytes(bytes);
        }
    }

    /// Returns true if the underlying shell process is still alive (or if headless).
    pub fn is_alive(&mut self) -> bool {
        if let Some(ref mut terminal) = self.terminal {
            terminal.is_alive()
        } else {
            true
        }
    }
}
