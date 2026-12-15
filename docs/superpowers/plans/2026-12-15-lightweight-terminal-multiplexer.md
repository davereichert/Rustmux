# Lightweight Terminal Multiplexer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a lightweight terminal multiplexer in Rust supporting horizontal/vertical splits, keyboard navigation, safe pane closing, a shortcut help overlay, and live PTY-backed shells.

**Architecture:** A recursive binary tree layout (`LayoutNode`) drives screen splitting and collapsing. A prefix state machine (`Ctrl+B`) handles multiplexer commands (`%`/`v`, `"`/`s`, navigation, `x`, `?`, `q`) while forwarding regular keystrokes directly to the active pane's PTY. Each pane runs an isolated PTY shell (`powershell` / `pwsh`) whose ANSI stream is parsed into a screen buffer via `vt100` and rendered with Ratatui.

**Tech Stack:** Rust (edition 2024), `ratatui` (0.30), `crossterm` (0.29), `portable-pty` (0.8), `vt100` (0.15), `color-eyre`.

**Spec:** `docs/superpowers/specs/2026-12-15-lightweight-terminal-multiplexer-design.md`

## Global Constraints

- Must compile cleanly with `cargo check` and `cargo test` on Windows with zero warnings.
- Terminal raw mode and alternate screen must be cleanly restored on exit or panic (`ratatui::restore()` / `color_eyre`).
- All pane closing operations must safely collapse layout branches without leaving empty voids or panicking.
- Closing the last remaining pane must cleanly terminate the application.
- All non-prefix keys in `InputMode::Normal` must pass transparently to the active shell.
- The help popup dialog must be dismissible with `Esc`, `?`, or `q`.

## Review Focus

- Pane collapse when only 1 pane remains: calling `close_pane` or process exit on the sole pane must terminate the app rather than leaving an empty state.
- Splitting in constrained terminal dimensions: when available width or height is less than 4 columns/rows, prevent division by zero or panic in Ratatui chunks.
- Natural shell termination: typing `exit` in a pane's shell must trigger that pane's cleanup and collapse its split without freezing.
- Dynamic resize sync: terminal resize events must resize both the `vt100::Parser` and the PTY master without tearing or cursor offset bugs.
- Prefix timeout / cancellation: pressing `Ctrl+B` followed by an unbound key or `Esc` must cleanly revert to `InputMode::Normal` without eating subsequent keys.

---

### Task 1: Binary Tree Layout Engine (`src/layout.rs`)

**Files:**
- Create: `src/layout.rs`
- Modify: `src/main.rs`
- Test: `tests/layout_tests.rs`

**Interfaces:**
- Consumes: None (pure layout tree logic).
- Produces:
  - `pub enum SplitDirection { Horizontal, Vertical }`
  - `pub enum LayoutNode { Pane(usize), Split { direction: SplitDirection, ratio: u16, left: Box<LayoutNode>, right: Box<LayoutNode> } }`
  - `LayoutNode::split_pane(self, target_id: usize, new_id: usize, direction: SplitDirection) -> Self`
  - `LayoutNode::remove_pane(self, target_id: usize) -> Option<Self>`
  - `LayoutNode::pane_ids(&self) -> Vec<usize>`
  - `LayoutNode::find_adjacent(&self, current_id: usize, direction: NavDirection) -> Option<usize>`
  - `pub enum NavDirection { Left, Right, Up, Down }`

- [ ] **Step 1: Write the failing tests in `tests/layout_tests.rs`**
Write tests covering:
  - Splitting single pane vertically and horizontally.
  - Removing a pane from a split collapses the sibling into the parent node.
  - Removing the root pane returns `None`.
  - Pane ID collection `pane_ids()` returns all leaf IDs in order.
  - Navigation between adjacent panes.

- [ ] **Step 2: Run test to verify it fails**
Run: `cargo test --test layout_tests`
Expected: FAIL (unresolved module or types)

- [ ] **Step 3: Implement `src/layout.rs` and register module in `src/main.rs`**
Implement `SplitDirection`, `NavDirection`, `LayoutNode`, `split_pane`, `remove_pane`, `pane_ids`, and `find_adjacent`. Register `mod layout;` in `src/main.rs`.

- [ ] **Step 4: Run test to verify it passes**
Run: `cargo test --test layout_tests`
Expected: PASS

- [ ] **Step 5: Commit**
```bash
git add src/layout.rs src/main.rs tests/layout_tests.rs
git commit -m "feat(layout): implement binary tree split and collapse engine"
```

---

### Task 2: Prefix State Machine & App Actions (`src/app.rs` & `src/input.rs`)

**Files:**
- Modify: `src/app.rs`
- Modify: `src/input.rs`
- Test: `tests/app_state_tests.rs`

**Interfaces:**
- Consumes: `src/layout.rs` (`LayoutNode`, `SplitDirection`, `NavDirection`).
- Produces:
  - `pub enum InputMode { Normal, Prefix, Help }`
  - `App` fields: `pub input_mode: InputMode`, `pub layout: Option<LayoutNode>`, `pub active_pane: usize`, `pub should_quit: bool`
  - `App::split_active(&mut self, direction: SplitDirection)`
  - `App::close_active(&mut self)`
  - `App::cycle_pane(&mut self)`
  - `App::navigate(&mut self, direction: NavDirection)`
  - `App::toggle_help(&mut self)`
  - Input event handler reacting to `Ctrl+B`, `%`/`v`, `"`/`s`, arrow keys, `Tab`/`o`, `x`, `?`, `q`, `Esc`.

- [ ] **Step 1: Write the failing tests in `tests/app_state_tests.rs`**
Write tests covering:
  - Initial state has 1 pane, `active_pane == 1`, `input_mode == InputMode::Normal`.
  - Splitting creates a new pane and updates the layout tree.
  - Closing active pane collapses layout and switches focus to a surviving pane.
  - Closing the last pane sets `should_quit = true`.
  - Prefix key switching to `InputMode::Prefix`, and `?` switching to `InputMode::Help`.

- [ ] **Step 2: Run test to verify it fails**
Run: `cargo test --test app_state_tests`
Expected: FAIL

- [ ] **Step 3: Implement state and actions in `src/app.rs` and update `src/input.rs`**
Implement the `InputMode` enum, pane management methods on `App`, and the prefix key event matching in `src/input.rs`.

- [ ] **Step 4: Run test to verify it passes**
Run: `cargo test --test app_state_tests`
Expected: PASS

- [ ] **Step 5: Commit**
```bash
git add src/app.rs src/input.rs tests/app_state_tests.rs
git commit -m "feat(input): add prefix key state machine and pane action handlers"
```

---

### Task 3: Recursive UI Layout & Help Overlay Modal (`src/ui.rs`)

**Files:**
- Modify: `src/ui.rs`
- Test: `tests/ui_render_tests.rs`

**Interfaces:**
- Consumes: `src/app.rs` (`App`, `InputMode`), `src/layout.rs` (`LayoutNode`, `SplitDirection`).
- Produces:
  - `pub fn render(frame: &mut Frame, app: &App)`
  - Recursive `render_node(frame: &mut Frame, node: &LayoutNode, area: Rect, app: &App)`
  - Centered popup helper `render_help_popup(frame: &mut Frame, area: Rect)`
  - Status bar displaying `[NORMAL]`, `[PREFIX]`, or `[HELP]` along with active pane and split counts.

- [ ] **Step 1: Write unit tests verifying layout math and popup centering in `tests/ui_render_tests.rs`**
Write headless tests using `ratatui::backend::TestBackend` and `Terminal::new(TestBackend::new(80, 24))` to verify:
  - Multiple split panes render distinct bordered areas.
  - Active pane has distinct styling (Cyan or Yellow border).
  - When in `InputMode::Help`, the shortcut popup block titled ` RustMux Shortcuts ` renders in the center.

- [ ] **Step 2: Run test to verify it fails**
Run: `cargo test --test ui_render_tests`
Expected: FAIL

- [ ] **Step 3: Implement recursive rendering and help modal in `src/ui.rs`**
Replace flat single-pane rendering with recursive tree rendering. Add `render_help_popup` displaying shortcuts cheat-sheet. Update status bar with mode badge.

- [ ] **Step 4: Run test to verify it passes**
Run: `cargo test --test ui_render_tests`
Expected: PASS

- [ ] **Step 5: Commit**
```bash
git add src/ui.rs tests/ui_render_tests.rs
git commit -m "feat(ui): implement recursive layout rendering and help modal popup"
```

---

### Task 4: PTY Terminal Session Spawning & Concurrency (`src/terminal.rs`)

**Files:**
- Modify: `Cargo.toml`
- Create: `src/terminal.rs`
- Modify: `src/main.rs`
- Test: `tests/terminal_tests.rs`

**Interfaces:**
- Consumes: `portable-pty = "0.8.1"`
- Produces:
  - `pub struct TerminalSession`
  - `TerminalSession::spawn(cols: u16, rows: u16) -> anyhow::Result<TerminalSession>`
  - `TerminalSession::write_bytes(&mut self, bytes: &[u8]) -> std::io::Result<()>`
  - `TerminalSession::try_recv_output(&self) -> Vec<Vec<u8>>`
  - `TerminalSession::resize(&mut self, cols: u16, rows: u16) -> anyhow::Result<()>`
  - `TerminalSession::is_alive(&mut self) -> bool`

- [ ] **Step 1: Add dependencies to `Cargo.toml` and write test in `tests/terminal_tests.rs`**
Add `portable-pty = "0.8.1"` and `anyhow = "1.0"` to `Cargo.toml`.
Write a test that spawns a `TerminalSession`, writes `echo hello\r\n` (or OS equivalent), and reads back output within a timeout.

- [ ] **Step 2: Run test to verify it fails**
Run: `cargo test --test terminal_tests`
Expected: FAIL

- [ ] **Step 3: Implement `src/terminal.rs` and register module in `src/main.rs`**
Implement PTY spawning with shell detection (`pwsh` -> `powershell` on Windows, `$SHELL` -> `/bin/sh` on Unix), reader background thread with mpsc channel, write and resize methods, and alive status check.

- [ ] **Step 4: Run test to verify it passes**
Run: `cargo test --test terminal_tests`
Expected: PASS

- [ ] **Step 5: Commit**
```bash
git add Cargo.toml Cargo.lock src/terminal.rs src/main.rs tests/terminal_tests.rs
git commit -m "feat(terminal): implement PTY session management and background I/O"
```

---

### Task 5: Virtual Terminal Emulation (`vt100`) & Full Integration

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/pane.rs`
- Modify: `src/app.rs`
- Modify: `src/input.rs`
- Modify: `src/ui.rs`
- Modify: `src/main.rs`
- Test: `tests/integration_tests.rs`

**Interfaces:**
- Consumes: `vt100 = "0.15.2"`, `src/terminal.rs`, `src/layout.rs`, `src/ui.rs`, `src/input.rs`, `src/app.rs`.
- Produces:
  - `Pane` holding `TerminalSession` and `vt100::Parser`.
  - Non-blocking output draining in main event loop.
  - Transparent key forwarding in `InputMode::Normal`.
  - Automatic pane closing when child shell terminates.
  - Dynamic PTY and screen buffer dimension synchronization on resize.

- [ ] **Step 1: Add `vt100 = "0.15.2"` to `Cargo.toml` and write integration test in `tests/integration_tests.rs`**
Test that `Pane` processes PTY output chunks through `vt100::Parser` and renders screen cells without error.

- [ ] **Step 2: Run test to verify it fails**
Run: `cargo test --test integration_tests`
Expected: FAIL

- [ ] **Step 3: Integrate `Pane`, `vt100`, PTY forwarding, and automatic exit**
Wire `Pane` with `TerminalSession` and `vt100::Parser`. In `main.rs`, drain PTY output every frame, check for dead shells to auto-close panes, and forward keystrokes in `input.rs`. Update `ui.rs` to render `vt100` screen rows/colors and place terminal cursor.

- [ ] **Step 4: Run test to verify it passes**
Run: `cargo test`
Expected: All tests PASS with zero compiler warnings.

- [ ] **Step 5: Commit**
```bash
git add Cargo.toml Cargo.lock src/pane.rs src/app.rs src/input.rs src/ui.rs src/main.rs tests/integration_tests.rs
git commit -m "feat(multiplexer): integrate vt100 emulation, PTY forwarding, and auto-cleanup"
```
