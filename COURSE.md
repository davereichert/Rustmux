# Building RustMux: Hands-On Rust Systems & TUI Course

Welcome to the **RustMux Course**. This guide is crafted specifically for developers who already understand programming primitives (variables, structs, enums, loops, functions), can read code, but struggle with **writing code from scratch** in Rust.

Instead of providing copy-paste solutions, this course provides **architectural blueprints, mental models, Rust ownership strategies, and guided exercises** designed to force you to think in Rust and build muscle memory.

---

## Pedagogical Method

Every module in this course follows a four-part structure:
1. **The Mental Model:** How the underlying system (OS, Terminal, PTY, or Memory) actually works.
2. **Thinking in Rust:** Which Rust idioms and ownership patterns apply, and the compiler errors you will likely trigger.
3. **The Specification:** The exact contracts, types, and behaviors you must implement.
4. **Self-Check & Verification:** How to test and verify your implementation before moving forward.

---

## Roadmap Overview

```text
[Phase 1: Terminal Lifecycle & Event Loop]
               │
               ▼
[Phase 2: App State & Pane Data Modeling]
               │
               ▼
[Phase 3: Prefix State Machine (Ctrl+B)]
               │
               ▼
[Phase 4: Recursive Layout Trees (Splits)]
               │
               ▼
[Phase 5: OS Concurrency & Real PTYs (portable-pty)]
               │
               ▼
[Phase 6: Virtual Terminal Emulation (ANSI/VT)]
               │
               ▼
[Phase 7: Layout Resizing & Dynamic Math]
               │
               ▼
[Phase 8: Multi-Workspace Tabs]
```

---

## Phase 1: Terminal Lifecycle, Raw Mode & The Event Loop

### 1. The Mental Model
Standard terminals operate in **canonical mode** (often called "cooked mode"):
- The terminal driver buffers keystrokes until the user hits `Enter`.
- Characters are echoed back to the screen automatically.
- Control keys like `Ctrl+C` send interrupt signals (`SIGINT` or `CTRL_C_EVENT`) directly to the process.

A Terminal Multiplexer cannot function in cooked mode. It must operate in **raw mode**:
- Keystrokes are delivered to your application byte-by-byte, immediately upon pressing them.
- Characters are **not** echoed.
- Control keystrokes (`Ctrl+B`, `Ctrl+C`) are delivered as raw byte streams.
- The screen switches to an **Alternate Screen Buffer** so that when the multiplexer exits, the user's previous shell session is completely untouched.

> [!CAUTION]
> If a program crashes while in raw mode without restoring the terminal, the user's terminal will stay broken (no line feeds, hidden cursor, no echo). In Rust, cleanup must be guaranteed even on panic.

### 2. Thinking in Rust: RAII and Result
- **`Result<T, E>` and `?` operator:** Functions that talk to the operating system or terminal can fail (e.g. invalid file descriptor, missing IO handles). Your functions should return `io::Result<()>` or `color_eyre::Result<()>`. Use `?` to propagate errors up to `main`.
- **RAII (Resource Acquisition Is Initialization):** Modern Ratatui provides `ratatui::init()` and `ratatui::restore()`. Under the hood, `init()` configures the panic hook so that if your code panics, the terminal is restored to cooked mode before the panic message is printed.

### 3. Architecture Blueprint

```text
src/
├── main.rs   # Entry point: terminal setup, cleanup, main loop
├── app.rs    # App struct: lifecycle flags (should_quit)
├── input.rs  # Keyboard polling and crossterm event matching
├── pane.rs   # Placeholder pane definition
└── ui.rs     # Frame rendering logic
```

### 4. Step-by-Step Implementation Mission

#### Step 1.1: Project Dependencies
Ensure your `Cargo.toml` contains:
```toml
[dependencies]
crossterm = "0.29.0"
ratatui = "0.30.2"
color-eyre = "0.6.5"
```

#### Step 1.2: Define `App` in `src/app.rs`
Create a struct that encapsulates the state of the application:
- Field `pub should_quit: bool`.
- Implement `pub fn new() -> Self`.
- Implement `pub fn quit(&mut self)` to set `should_quit = true`.

*Self-Prompt:* Why is `should_quit` a field on `App` instead of a local variable inside the loop? Because different parts of the application (like input handlers or signal handlers) need to trigger a shutdown.

#### Step 1.3: Define `Pane` in `src/pane.rs`
Create a minimal placeholder struct:
- Fields: `pub id: usize`, `pub title: String`.
- Constructor: `pub fn new(id: usize) -> Self`.

#### Step 1.4: Design Rendering in `src/ui.rs`
Write a function `pub fn render(frame: &mut Frame, app: &App)`:
1. Divide the terminal area into two vertical chunks using `ratatui::layout::Layout`:
   - Top area: `Constraint::Min(0)` (takes all remaining vertical space).
   - Bottom area: `Constraint::Length(1)` (exactly 1 line for the status bar).
2. Render a bordered `Block` in the top area with a title like `" Pane 1 "`.
3. Render a `Paragraph` in the bottom area styled with a distinct background (e.g., `Color::DarkGray`) containing `" RustMux "`.

#### Step 1.5: Handle Keystrokes in `src/input.rs`
Write a function `pub fn handle_events(app: &mut App) -> std::io::Result<()>`:
1. Use `crossterm::event::poll(Duration::from_millis(50))?` to check if an event is available without blocking forever.
2. If available, read with `crossterm::event::read()?`.
3. Pattern match on `Event::Key(key)`:
   - On Windows, Crossterm produces `KeyEventKind::Press`, `Release`, and `Repeat`. Ensure you only react when `key.kind == KeyEventKind::Press`.
   - If `key.code == KeyCode::Char('q')`, call `app.quit()`.

#### Step 1.6: Wire the Loop in `src/main.rs`
Write the main loop:
1. Initialize panic hook with `color_eyre::install().ok();`.
2. Initialize terminal with `let mut terminal = ratatui::init();`.
3. Instantiate `let mut app = App::new();`.
4. Run `while !app.should_quit`:
   - `terminal.draw(|frame| ui::render(frame, &app))?;`
   - `input::handle_events(&mut app)?;`
5. Restore terminal with `ratatui::restore();`.

### 5. Verification Checklist
- [ ] Run `cargo check` to verify clean compilation without warnings.
- [ ] Run `cargo run`. You should see an alternate screen with a bordered pane and a status bar.
- [ ] Pressing keys other than `q` does nothing.
- [ ] Pressing `q` immediately exits back to your shell prompt without leftover visual artifacts.

---

## Phase 2: App State, Ownership & Pane Management

### 1. The Mental Model
A multiplexer is a state container that manages multiple execution contexts. Before we plug in real processes, we must model the collection of panes, track which pane is currently focused ("active"), and enforce strict invariants:
- There is always at least one pane.
- The `active_pane` index must always point to a valid index in the pane list.
- Panes have unique identifiers so they can be referenced unambiguously.

### 2. Thinking in Rust: Borrowing & Mutability Invariants
In languages like Python or JavaScript, an object can easily hold references to other objects. In Rust:
- `app.panes` is a `Vec<Pane>`.
- `app.active_pane` is a `usize` (an index into `app.panes`).
- When removing an element from a `Vec` via `Vec::remove(index)`, every element after that index shifts to the left. If `active_pane` was pointing to the last element, it will now point out of bounds!
- **Exercise for your brain:** How do you guarantee `active_pane` remains valid when any pane is closed?

### 3. Step-by-Step Implementation Mission

#### Step 2.1: Enhance `Pane`
In `src/pane.rs`:
```rust
#[derive(Debug, Clone)]
pub struct Pane {
    pub id: usize,
    pub title: String,
}
```

#### Step 2.2: Expand `App` State
In `src/app.rs`:
1. Add fields:
   - `pub panes: Vec<Pane>`
   - `pub active_pane: usize`
   - `next_pane_id: usize`
2. Update `App::new()`:
   - Start with one pane (`id: 1`).
   - Set `active_pane = 0`.
   - Set `next_pane_id = 2`.
3. Implement `pub fn create_pane(&mut self)`:
   - Construct a new `Pane` using `self.next_pane_id`.
   - Increment `self.next_pane_id`.
   - Push it to `self.panes`.
   - Set `self.active_pane = self.panes.len() - 1` (focus the new pane).
4. Implement `pub fn close_pane(&mut self)`:
   - Prevent closing if `self.panes.len() <= 1` (a multiplexer cannot have zero panes).
   - Remove the pane at `self.active_pane`.
   - If `self.active_pane >= self.panes.len()`, adjust it to `self.panes.len() - 1`.
5. Implement `pub fn next_pane(&mut self)` and `pub fn prev_pane(&mut self)`:
   - Cycle through `active_pane` circularly: `(self.active_pane + 1) % self.panes.len()`.

#### Step 2.3: Update Rendering for Active vs Inactive Panes
In `src/ui.rs`:
- Update the status bar to show the total pane count and the currently active pane ID:
  `RustMux | Active: Pane {id} | Total: {count}`.
- Style the active pane's border with `Color::Yellow` or `Color::Cyan`, and inactive borders with `Color::DarkGray`.

#### Step 2.4: Bind Temporary Keys in `src/input.rs`
- Pressing `n`: calls `app.create_pane()`.
- Pressing `x`: calls `app.close_pane()`.
- Pressing `Tab`: calls `app.next_pane()`.

### 4. Verification Checklist
- [ ] Press `n` multiple times: the status bar updates to show increasing pane count.
- [ ] Press `Tab`: the active pane indicator advances.
- [ ] Press `x` to close panes: verify closing the last pane does not panic or crash out of bounds.
- [ ] Press `x` when only 1 pane is left: verify it is ignored and does not crash.

---

## Phase 3: The Prefix Key State Machine

### 1. The Mental Model
In a multiplexer, typing a letter like `c` or `x` should normally type into the active shell. Commands intended for the multiplexer itself must be prefixed by an escape combination (e.g. `Ctrl+B` in tmux, `Ctrl+A` in screen).

This requires a **Finite State Machine (FSM)**:
```text
               ┌─────────────┐
               │   Normal    │
               └──────┬──────┘
                      │ Press Ctrl+B
                      ▼
               ┌─────────────┐
       ┌───────┤PrefixPending├───────┐
       │       └─────────────┘       │
Pressed│                             │Unrecognized key
Command│                             │or Escape
       ▼                             ▼
  [Execute Action]              [Do Nothing]
       │                             │
       └──────────────┬──────────────┘
                      ▼
               ┌─────────────┐
               │   Normal    │
               └─────────────┘
```

### 2. Thinking in Rust: Enums as States
In Rust, an `enum` is the idiomatic way to express mutually exclusive states.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Prefix,
}
```

By storing `pub input_mode: InputMode` on `App`, your input handling code can cleanly match on `(self.input_mode, key.code, key.modifiers)`.

### 3. Step-by-Step Implementation Mission

#### Step 3.1: Add `InputMode` to `src/app.rs`
1. Define the enum above.
2. Add `pub input_mode: InputMode` to `App`.
3. In `App::new()`, default to `InputMode::Normal`.

#### Step 3.2: Refactor `src/input.rs`
Structure the event matching into two clear branches:

```rust
match app.input_mode {
    InputMode::Normal => {
        // Look for Ctrl+B
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('b') {
            app.input_mode = InputMode::Prefix;
        }
    }
    InputMode::Prefix => {
        // Any key pressed in prefix mode consumes the prefix!
        app.input_mode = InputMode::Normal;

        match key.code {
            KeyCode::Char('c') => app.create_pane(),
            KeyCode::Char('x') => app.close_pane(),
            KeyCode::Char('q') => app.quit(),
            KeyCode::Char('n') | KeyCode::Tab => app.next_pane(),
            KeyCode::Char('p') => app.prev_pane(),
            KeyCode::Esc => {}, // Cancel prefix mode
            _ => {}
        }
    }
}
```

#### Step 3.3: Visual Feedback
A good TUI must always inform the user what state it is in:
- In `src/ui.rs`, update the status bar.
- When `app.input_mode == InputMode::Prefix`, highlight the status bar in bright yellow or invert the colors with text: `[PREFIX]`.
- When in `InputMode::Normal`, display `[NORMAL]`.

### 4. Verification Checklist
- [ ] Typing `q`, `c`, `x` by themselves does nothing.
- [ ] Pressing `Ctrl+B`: The status bar changes to `[PREFIX]`.
- [ ] Pressing `c`: A new pane is created, and status bar returns to `[NORMAL]`.
- [ ] Pressing `Ctrl+B` followed by `Esc`: Status bar returns to `[NORMAL]` without taking any action.

---

## Phase 4: Recursive Layout Trees (Splits)

### 1. The Mental Model
So far, you only rendered one pane at a time. In a real multiplexer, panes share the screen via **splits**.

Consider this split screen:
```text
+-------------------+-------------------+
|                   |      Pane 2       |
|      Pane 1       +-------------------+
|                   |      Pane 3       |
+-------------------+-------------------+
```
This is **not** a flat list. It is a **Binary Tree**:
```text
           VerticalSplit (50% / 50%)
                 /       \
             Pane 1    HorizontalSplit (50% / 50%)
                             /       \
                         Pane 2     Pane 3
```

Every node in this tree is either:
1. A **Leaf** containing a single Pane ID.
2. An **Internal Node** containing a split direction (`Horizontal` or `Vertical`), a split ratio, and two child nodes (`Left`/`Right` or `Top`/`Bottom`).

### 2. Thinking in Rust: Recursive Enums and `Box<T>`
If you write:
```rust
enum LayoutNode {
    Pane(usize),
    Split {
        left: LayoutNode,  // ERROR: recursive type has infinite size!
        right: LayoutNode,
    }
}
```
The Rust compiler will reject this with `E0072`. Rust must know the size of every type at compile time. Because `LayoutNode` contains itself, its size would be infinite.

**The Solution:** Indirection via `Box<T>`.
`Box<T>` allocates memory on the heap. A `Box` pointer itself has a known, fixed size (8 bytes on a 64-bit OS).

```rust
pub enum SplitDirection {
    Horizontal, // Split top/bottom
    Vertical,   // Split left/right
}

pub enum LayoutNode {
    Pane(usize),
    Split {
        direction: SplitDirection,
        left: Box<LayoutNode>,
        right: Box<LayoutNode>,
    },
}
```

### 3. Step-by-Step Implementation Mission

#### Step 3.1: Create `src/layout.rs`
1. Define `SplitDirection` and `LayoutNode`.
2. Implement helper methods on `LayoutNode`:
   - `pub fn split_pane(self, target_pane_id: usize, new_pane_id: usize, direction: SplitDirection) -> Self`
   - This function recursively walks the tree. When it finds `LayoutNode::Pane(id)` where `id == target_pane_id`, it replaces that leaf with:
     ```rust
     LayoutNode::Split {
         direction,
         left: Box::new(LayoutNode::Pane(target_pane_id)),
         right: Box::new(LayoutNode::Pane(new_pane_id)),
     }
     ```
   - If it encounters a `Split`, it recurses into both `left` and `right`.
   - Implement `pub fn remove_pane(self, target_pane_id: usize) -> Option<Self>`:
     - If a split node loses one of its children because that child was removed, the remaining child collapses up into the parent's position!

#### Step 3.2: Recursive Rendering in `src/ui.rs`
Write a recursive render function:
```rust
fn render_node(
    frame: &mut Frame,
    node: &LayoutNode,
    area: Rect,
    app: &App,
)
```
- If `node` is `LayoutNode::Pane(id)`:
  - Find the `Pane` with that `id` in `app.panes`.
  - Check if `id == app.active_pane_id`.
  - Draw a `Block` occupying the provided `area` with the appropriate border styling.
- If `node` is `LayoutNode::Split { direction, left, right }`:
  - Map `direction` to Ratatui's `ratatui::layout::Direction::Horizontal` or `Vertical`.
  - Use `Layout::default().direction(...).constraints([Constraint::Percentage(50), Constraint::Percentage(50)]).split(area)`.
  - Recursively call `render_node(frame, left, chunks[0], app)`.
  - Recursively call `render_node(frame, right, chunks[1], app)`.

#### Step 3.3: Wire Split Commands in `src/input.rs`
Bind keys in `InputMode::Prefix`:
- `Ctrl+B`, `"`: Split Horizontally (Top/Bottom).
- `Ctrl+B`, `%`: Split Vertically (Left/Right).

### 4. Verification Checklist
- [ ] Start the app: 1 full-screen pane.
- [ ] Press `Ctrl+B`, `%`: The screen divides into two equal vertical columns (Pane 1 left, Pane 2 right).
- [ ] Focus Pane 2 and press `Ctrl+B`, `"`: The right half splits horizontally into two stacked panes.
- [ ] Verify borders do not overlap or glitch.

---

## Phase 5: OS Concurrency & Real PTY Terminals

### 1. The Mental Model
Now comes the biggest step in building a multiplexer: **spawning real shells** (PowerShell, `cmd.exe`, or `/bin/bash`).

Why can't we just run `std::process::Command::new("powershell.exe")`?
Because standard processes attach their standard I/O to the current terminal. If you run a command directly, it steals the entire terminal interface!

Instead, we must use a **Pseudo-Terminal (PTY)**:
```text
  [ RustMux App ]
   ├── Master/Controller PTY Handle
   │    │ (Writes user keypresses) ──► [ OS ConPTY / Unix PTY ]
   │    │                                    │
   │    │ ◄── (Reads raw ANSI output) ───────┤
   │                                         ▼
   └── UI Rendering Thread             [ powershell.exe ]
```
1. RustMux creates a PTY pair: a **master/controller** side and a **slave/client** side.
2. The shell process is spawned with its stdin, stdout, and stderr connected to the slave side.
3. When the shell writes output, it goes into the PTY buffer.
4. RustMux reads from the master handle and renders it on screen.
5. When the user types, RustMux writes those bytes to the master handle.

### 2. Thinking in Rust: Threads, MPSC Channels, and Non-Blocking IO
- Reading from a PTY is **blocking**. If the shell isn't printing anything, `reader.read()` will pause the entire thread until output arrives.
- If your UI loop calls `read()`, the interface will completely freeze!
- **Solution:** Spawn a dedicated background thread for each PTY reader.
- Use `std::sync::mpsc::channel()` to send data from the background reader thread to your main UI event loop.

### 3. Step-by-Step Implementation Mission

#### Step 5.1: Add `portable-pty`
In `Cargo.toml`:
```toml
portable-pty = "0.8.1"
```

#### Step 5.2: Create `src/terminal.rs`
Define a struct to manage the PTY pair and its communication:

```rust
use portable_pty::{native_pty_system, CommandBuilder, PtyPair, PtySize};
use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub struct TerminalSession {
    pub pty_pair: PtyPair,
    pub writer: Box<dyn Write + Send>,
    pub output_receiver: Receiver<Vec<u8>>,
}

impl TerminalSession {
    pub fn spawn(cols: u16, rows: u16) -> anyhow::Result<Self> {
        let pty_system = native_pty_system();
        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        // On Windows: powershell.exe; on Unix: $SHELL or /bin/sh
        let cmd = if cfg!(windows) {
            CommandBuilder::new("powershell.exe")
        } else {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
            CommandBuilder::new(shell)
        };

        pair.slave.spawn_command(cmd)?;

        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;

        let (tx, rx) = mpsc::channel();

        // Background reader thread
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 { break; } // EOF (shell exited)
                if tx.send(buf[..n].to_vec()).is_err() {
                    break; // Receiver disconnected
                }
            }
        });

        Ok(Self {
            pty_pair: pair,
            writer,
            output_receiver: rx,
        })
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.writer.write_all(bytes)?;
        self.writer.flush()
    }
}
```

#### Step 5.3: Attach `TerminalSession` to `Pane`
In `src/pane.rs`:
- Add a field `pub terminal: TerminalSession` to `Pane`.
- Add an output buffer `pub raw_output: Vec<u8>` or `String`.
- Implement `pub fn process_output(&mut self)`:
  - Drain the channel non-blockingly: `while let Ok(chunk) = self.terminal.output_receiver.try_recv() { ... }`.
  - Append the bytes to the buffer.

#### Step 5.4: Forward User Input
In `src/input.rs`:
- When in `InputMode::Normal`:
  - Do NOT capture keys for multiplexer commands!
  - Convert Crossterm's `KeyEvent` into raw byte sequences (e.g. Enter is `\r`, Backspace is `0x08`, letters are their UTF-8 bytes).
  - Forward these bytes directly to `active_pane.terminal.write_bytes(&bytes)`.

### 4. Verification Checklist
- [ ] Launch the app. A PowerShell or Bash prompt begins initializing inside the pane.
- [ ] Type `dir` or `ls` and press Enter: output appears inside the pane!
- [ ] Press `Ctrl+B`, `c` to create a second pane: an independent second shell session starts.

---

## Phase 6: Terminal Emulation & ANSI Virtual Screen

### 1. The Mental Model
In Phase 5, if you dump the raw bytes from `powershell.exe` into a `Paragraph`, you will quickly see bizarre sequences like `^[[32;1m` or `^[[2J`.

Real terminal programs do not output plain strings. They output **ANSI / VT100 / Xterm escape sequences** that instruct the terminal to:
- Move the cursor to column X, row Y.
- Change text color or font weight.
- Clear lines, clear the screen, or scroll the buffer.

**Do not attempt to write an escape sequence parser from scratch.** Real terminals implement decades of historical standards and edge cases. We use an established terminal emulator parser engine: **`vt100`**.

```text
[ Raw PTY Bytes ] ──► [ vt100 Parser / Screen Buffer ] ──► [ Ratatui Cells ]
```

### 2. Step-by-Step Implementation Mission

#### Step 6.1: Add `vt100`
In `Cargo.toml`:
```toml
vt100 = "0.15.2"
```

#### Step 6.2: Integrate `vt100::Parser` with `Pane`
In `src/pane.rs`:
- Replace the raw byte buffer with `pub parser: vt100::Parser`.
- When creating a pane with size `(rows, cols)`, instantiate `vt100::Parser::new(rows, cols, 1000)` (where 1000 is scrollback history).
- In `process_output(&mut self)`:
  ```rust
  while let Ok(bytes) = self.terminal.output_receiver.try_recv() {
      self.parser.process(&bytes);
  }
  ```

#### Step 6.3: Render the VT100 Screen in Ratatui
In `src/ui.rs`:
- For each character in the `vt100::Screen`, extract the character, its foreground color, background color, and formatting attributes (bold, underline).
- Render these lines using Ratatui `Text` / `Line` / `Span` widgets inside the pane's designated `Rect`.
- If the pane is active, position the terminal's hardware cursor at the coordinates reported by `parser.screen().cursor_position()`.

### 3. Verification Checklist
- [ ] Shell prompts display correct colors (e.g., green directory names, cyan Git branches).
- [ ] Running an interactive tool like `vim`, `nano`, or `htop` displays its interface correctly inside the pane.
- [ ] Cursor blinking and cursor position accurately mirror the real shell cursor.

---

## Phase 7: Dynamic Pane Resizing & PTY Synchronization

### 1. The Mental Model
When a pane is split or resized, two distinct systems must be informed:
1. **The UI Layout:** Ratatui needs updated constraints (e.g. 60% / 40% instead of 50% / 50%).
2. **The Underlying Shell Process:** The PTY driver and shell need a `SIGWINCH` (Window Change) notification, otherwise the shell will still think it has 80 columns and will wrap lines incorrectly!

### 2. Step-by-Step Implementation Mission

#### Step 7.1: Add Size Constraints to `LayoutNode`
In `src/layout.rs`:
- Add a `ratio: u16` field to `LayoutNode::Split` representing the percentage (e.g., `50` for 50%).
- Implement resize functions on the tree:
  - `adjust_ratio(&mut self, active_pane_id: usize, delta: i16)`

#### Step 7.2: Synchronize PTY Dimensions
When rendering or after a resize event:
- Check if the pane's actual `Rect` area (width/height) differs from `pane.parser.screen().size()`.
- If it has changed:
  1. Call `pane.parser.set_size(new_rows, new_cols)`.
  2. Call `pane.terminal.pty_pair.master.resize(PtySize { rows: new_rows, cols: new_cols, .. })`.

#### Step 7.3: Add Resize Keybindings
In `src/input.rs`, add prefix bindings:
- `Ctrl+B`, `Left Arrow`: shrink active pane left.
- `Ctrl+B`, `Right Arrow`: expand active pane right.
- `Ctrl+B`, `Up Arrow`: expand active pane up.
- `Ctrl+B`, `Down Arrow`: shrink active pane down.

### 3. Verification Checklist
- [ ] Resize a pane: text reflows correctly without tearing.
- [ ] Run `Get-ChildItem` or `ls -l` in a resized pane: output wraps at the new boundary.

---

## Phase 8: Tabs & Multi-Workspace Architecture

### 1. The Mental Model
Tmux allows having multiple **windows/tabs**, each with its own independent pane layout.

```text
App
 ├── Tab 0 ("default")
 │    └── LayoutNode (Split)
 ├── Tab 1 ("editor")
 │    └── LayoutNode (Single Pane)
 └── Tab 2 ("server")
      └── LayoutNode (Split)
```

### 2. Architecture Refactoring

#### Step 8.1: Create `src/tab.rs`
```rust
pub struct Tab {
    pub id: usize,
    pub title: String,
    pub root: LayoutNode,
}
```

#### Step 8.2: Update `App`
- Replace `app.root_node` with `pub tabs: Vec<Tab>` and `pub active_tab: usize`.
- Keep a global pool of panes or store panes within the tab.

#### Step 8.3: Tab Bar UI
In `src/ui.rs`:
- Add a top or bottom tab bar displaying `[1:default] [2:editor*] [3:server]`.
- Highlight the active tab.

#### Step 8.4: Tab Keybindings
- `Ctrl+B`, `c`: Create new tab.
- `Ctrl+B`, `1..9`: Switch directly to tab N.
- `Ctrl+B`, `&`: Close current tab.

---

## Final Project Architecture

When all phases are complete, your project will look like this:

```text
rustmux/
├── Cargo.toml
└── src/
    ├── main.rs       # Entrypoint, terminal init/restore, event loop
    ├── app.rs        # Global application state and mode tracking
    ├── input.rs      # Raw input decoder and prefix state machine
    ├── ui.rs         # Ratatui layout engine and VT100 renderer
    ├── pane.rs       # Pane state, VT100 parser, PTY communication
    ├── terminal.rs   # OS PTY spawning, reader threads, channels
    ├── layout.rs     # Binary tree layout nodes and split algorithms
    └── tab.rs        # Tab containers for independent workspaces
```

---

## Pro-Tips for Debugging Rust TUIs

1. **Never use `println!` or `dbg!` while in raw mode.**
   Printing to stdout while Ratatui owns the terminal will scramble the display.
2. **Log to a file:**
   Add the `log` and `simplelog` crates, and log debug messages to a local file:
   ```rust
   simplelog::WriteLogger::init(
       simplelog::LevelFilter::Debug,
       simplelog::Config::default(),
       std::fs::File::create("rustmux.log").unwrap(),
   ).unwrap();
   log::debug!("Active pane changed to: {}", app.active_pane);
   ```
   Inspect logs in real-time in another terminal window using `Get-Content -Wait rustmux.log` (Windows) or `tail -f rustmux.log` (Linux/macOS).
3. **If your terminal ever locks up:**
   Type `reset` and press Enter, or simply close that terminal window.
