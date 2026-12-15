# Design: Lightweight Terminal Multiplexer in Rust (RustMux)

**Date:** 2026-12-15  
**Status:** Approved  

## Intent & The "Why"
The user needs a lightweight, reliable terminal multiplexer written in Rust that allows splitting a terminal horizontally and vertically, navigating between splits via keyboard shortcuts, closing individual splits without terminating the overall session or parent shell, and bringing up a command shortcut cheat-sheet with a single key combination.

## Goals
- **Interactive Pane Splits:** Support both vertical (side-by-side) and horizontal (stacked) splits dividing the active pane's allocated area.
- **PTY-Backed Real Shells:** Each pane runs its own live shell (`pwsh.exe` if available, falling back to `powershell.exe` on Windows; standard shell on Unix) without taking down the multiplexer when an individual shell exits.
- **Prefix-Based Shortcuts:** Tmux-style prefix workflow (`Ctrl+B`) ensuring all regular keystrokes pass transparently to the active shell.
  - Split Vertical: `Ctrl+B` then `%` or `v`
  - Split Horizontal: `Ctrl+B` then `"` or `s`
  - Navigate: `Ctrl+B` then Arrow keys (`Left`, `Right`, `Up`, `Down`) or `Tab` / `o`
  - Close Pane: `Ctrl+B` then `x` (or typing `exit` in the pane's shell)
  - Shortcut Help Overlay: `Ctrl+B` then `?`
  - Quit RustMux: `Ctrl+B` then `q`
- **Dynamic Layout Collapse:** Closing a pane dynamically collapses that split branch and gives its screen space back to neighboring panes.
- **Help Modal Overlay:** A centered modal dialog titled `RustMux Shortcuts` detailing all available prefix commands and their keys.
- **Graceful Lifecycle:** RustMux exits cleanly only when the last pane closes or when `Ctrl+B` -> `q` is pressed, restoring terminal cooked mode and alternate screen.

## Non-Goals & Anti-Goals
- **Non-Goals:**
  - Multi-window / tab management (saved for future phases).
  - Session persistence or daemon/client detachment (not lightweight).
  - Custom scripting or configuration file parser (keep zero-config defaults).
- **Anti-Goals:**
  - Freezing UI loop while reading PTY output (I/O must be non-blocking or threaded).
  - Leaving the user's terminal broken or in raw mode upon crash or exit (RAII / panic hooks required).

## Approaches Considered
1. **Phased Approach (Selected):**
   - Phase A: Binary tree layout engine (`LayoutNode`), prefix state machine (`Normal`, `Prefix`, `Help`), pane focus/navigation, help modal popup, and collapse logic with comprehensive unit tests.
   - Phase B: `portable-pty` process spawning and background I/O threads coupled with `vt100` virtual screen parsing to render live shells in each pane.
   - *Why chosen:* Isolates pure algorithmic layout logic and state management from OS-level asynchronous PTY concurrency and ConPTY quirks, making verification clean and deterministic.
2. **Direct Full-Stack Approach:**
   - Implement layout tree, PTYs, ANSI parsing, and input handling in a single pass.
   - *Why rejected:* High risk of hard-to-diagnose regressions when concurrent I/O, resizing signals, and binary tree mutations interleave.

## Architecture & Component Design
- **`LayoutNode` (Binary Tree):**
  - `Leaf(pane_id)`: Represents a visible pane.
  - `Split { direction, ratio, left, right }`: Represents a split with `Horizontal` or `Vertical` orientation and ratio (default 50%).
  - Methods: `split(target_id, new_id, direction)`, `remove(target_id) -> Option<LayoutNode>`, `find_pane(id)`.
- **`App` State:**
  - `panes: HashMap<usize, Pane>` or `Vec<Pane>`
  - `active_pane: usize`
  - `layout: LayoutNode`
  - `input_mode: InputMode` (`Normal`, `Prefix`, `Help`)
  - `should_quit: bool`
- **`Pane`:**
  - Holds `id`, `title`, `terminal: Option<TerminalSession>`, `parser: vt100::Parser`.
- **`InputMode` State Machine:**
  - `Normal`: Passes bytes directly to the active pane's PTY writer, unless `Ctrl+B` is received.
  - `Prefix`: Listens for the command key (`v`/`%`, `s`/`"`, arrows, `x`, `?`, `q`, `Esc`). Returns to `Normal` (or transitions to `Help`).
  - `Help`: Renders shortcut cheat-sheet. Closes on `Esc`, `?`, or `q`, returning to `Normal`.
- **UI & Layout:**
  - Recursively splits `Rect` according to the `LayoutNode` hierarchy.
  - Highlights active pane border (Cyan/Yellow) vs inactive borders (DarkGray).
  - Renders popup block when `input_mode == InputMode::Help`.
- **PTY & Concurrency:**
  - Background thread per PTY reading stdout/stderr and sending chunks over an `mpsc::channel`.
  - Main loop polls Crossterm events and non-blockingly drains PTY channels, feeding bytes into `vt100::Parser`.
