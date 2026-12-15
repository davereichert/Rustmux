use std::io::{self, Read, Write};
use std::sync::mpsc::{self, Receiver};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize};

/// Detects the default system shell.
/// On Windows, prefers `pwsh.exe` if present on PATH, falling back to `powershell.exe`.
/// On Unix, uses the `$SHELL` environment variable or falls back to `/bin/sh`.
pub fn default_shell() -> String {
    #[cfg(windows)]
    {
        if let Some(paths) = std::env::var_os("PATH") {
            for mut dir in std::env::split_paths(&paths) {
                dir.push("pwsh.exe");
                if dir.is_file() {
                    return "pwsh.exe".to_string();
                }
            }
        }
        "powershell.exe".to_string()
    }

    #[cfg(not(windows))]
    {
        if let Ok(shell) = std::env::var("SHELL") {
            if !shell.trim().is_empty() {
                return shell;
            }
        }
        "/bin/sh".to_string()
    }
}

pub struct TerminalSession {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    receiver: Receiver<Vec<u8>>,
    alive: bool,
}

impl TerminalSession {
    /// Spawns a new pseudo-terminal (PTY) session with the default system shell
    /// and the specified initial dimensions.
    pub fn spawn(cols: u16, rows: u16) -> anyhow::Result<Self> {
        let pty_system = portable_pty::native_pty_system();
        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let shell = default_shell();
        let cmd = CommandBuilder::new(shell);

        let child = pair.slave.spawn_command(cmd)?;
        // Drop slave handle in parent so EOF is cleanly observed when child exits
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;

        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            master: pair.master,
            writer,
            child,
            receiver: rx,
            alive: true,
        })
    }

    /// Writes raw bytes to the PTY writer and flushes the stream.
    pub fn write_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.writer.write_all(bytes)?;
        self.writer.flush()?;
        Ok(())
    }

    /// Non-blocking drain of all pending byte chunks currently in the channel.
    pub fn try_recv_output(&self) -> Vec<Vec<u8>> {
        let mut chunks = Vec::new();
        while let Ok(chunk) = self.receiver.try_recv() {
            chunks.push(chunk);
        }
        chunks
    }

    /// Resizes the master PTY device to the given columns and rows.
    pub fn resize(&mut self, cols: u16, rows: u16) -> anyhow::Result<()> {
        self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
    }

    /// Checks if the child process is still running.
    pub fn is_alive(&mut self) -> bool {
        if !self.alive {
            return false;
        }

        match self.child.try_wait() {
            Ok(None) => true,
            _ => {
                self.alive = false;
                false
            }
        }
    }
}
