use std::time::{Duration, Instant};
use rustmux::terminal::{self, TerminalSession};

#[test]
fn test_default_shell_detection() {
    let shell = terminal::default_shell();
    assert!(!shell.is_empty(), "Shell path should not be empty");

    #[cfg(windows)]
    {
        let lower = shell.to_lowercase();
        assert!(
            lower.ends_with("pwsh.exe") || lower.ends_with("powershell.exe") || lower == "pwsh" || lower == "powershell",
            "Expected pwsh or powershell on Windows, got: {}",
            shell
        );
    }

    #[cfg(not(windows))]
    {
        assert!(
            shell.contains("sh") || shell.contains("bash") || shell.contains("zsh"),
            "Expected a Unix shell path, got: {}",
            shell
        );
    }
}

#[test]
fn test_terminal_session_spawn_and_is_alive() {
    let mut session = TerminalSession::spawn(80, 24).expect("Failed to spawn terminal session");
    assert!(session.is_alive(), "Newly spawned terminal session should be alive");
}

#[test]
fn test_terminal_session_resize() {
    let mut session = TerminalSession::spawn(80, 24).expect("Failed to spawn terminal session");
    let resize_res = session.resize(100, 30);
    assert!(resize_res.is_ok(), "Resize should succeed: {:?}", resize_res.err());
}

#[test]
fn test_terminal_session_try_recv_nonblocking() {
    let session = TerminalSession::spawn(80, 24).expect("Failed to spawn terminal session");
    // try_recv_output should return immediately without blocking
    let output = session.try_recv_output();
    // It's fine whether it has 0 or some initial bytes from shell startup, but it must not block
    let _ = output;
}

#[test]
fn test_terminal_session_write_and_recv() {
    let mut session = TerminalSession::spawn(80, 24).expect("Failed to spawn terminal session");

    // Write a marker command to the shell
    #[cfg(windows)]
    session
        .write_bytes(b"Write-Output 'HELLO_RUSTMUX_PTY'\r\n")
        .expect("write_bytes failed");

    #[cfg(not(windows))]
    session
        .write_bytes(b"echo 'HELLO_RUSTMUX_PTY'\n")
        .expect("write_bytes failed");

    let start = Instant::now();
    let mut received = Vec::new();
    let mut found = false;

    while start.elapsed() < Duration::from_secs(10) {
        let chunks = session.try_recv_output();
        for chunk in chunks {
            received.extend_from_slice(&chunk);
        }
        let s = String::from_utf8_lossy(&received);
        if s.contains("HELLO_RUSTMUX_PTY") {
            found = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let final_str = String::from_utf8_lossy(&received);
    assert!(
        found,
        "Expected output to contain 'HELLO_RUSTMUX_PTY'. Received so far:\n{}",
        final_str
    );
}

#[test]
fn test_terminal_session_exit_detects_dead() {
    let mut session = TerminalSession::spawn(80, 24).expect("Failed to spawn terminal session");
    assert!(session.is_alive(), "Session should be alive initially");

    // Send exit command
    #[cfg(windows)]
    session.write_bytes(b"exit\r\n").expect("write_bytes failed");

    #[cfg(not(windows))]
    session.write_bytes(b"exit\n").expect("write_bytes failed");

    let start = Instant::now();
    let mut exited = false;

    while start.elapsed() < Duration::from_secs(10) {
        if !session.is_alive() {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    assert!(exited, "Session should detect child process exit within timeout");
}
