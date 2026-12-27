# dirmark — Architecture

## 1. Overview

dirmark is a lightweight CLI tool for managing a hand-curated list of directory
bookmarks. It reads a TOML config file, presents an interactive TUI for
selection (or looks a bookmark up by name), and prints the chosen directory path
to stdout. A thin shell wrapper function captures this output and performs the
actual `cd`. Shell completion scripts call a hidden subcommand for bookmark
names.

```mermaid
graph TD
    subgraph "Shell Layer"
        DM["dm() shell wrapper"]
        DMF["dmf() Finder wrapper"]
        COMP["completion scripts (zsh/fish)"]
    end

    subgraph "dirmark binary"
        CLI["CLI Parser - main.rs"]
        CFG["Config Resolution - config.rs"]
        TUI["TUI Application - tui.rs"]
        TYP["Data Types + lookup - types.rs"]
        CMP["Completion lines - complete.rs"]
    end

    TOML["Config File - bookmarks.toml"]

    DM -->|"captures stdout"| CLI
    DMF -->|"captures stdout"| CLI
    COMP -->|"dirmark complete-names"| CLI
    CLI --> CFG
    CLI --> TUI
    CLI --> CMP
    CMP --> TYP
    CFG --> TYP
    TUI --> TYP
    TUI -->|"expand_tilde()"| CFG
    CFG -->|"read/write"| TOML
```

| File | Responsibility |
|------|----------------|
| `src/main.rs` | Entry point, clap CLI parsing, command dispatch |
| `src/types.rs` | `Bookmark` and `Config` structs with serde derives; `Config::find` name lookup |
| `src/complete.rs` | `completion_lines()` — `name<TAB>hint` output for shell completion |
| `src/config.rs` | Config path resolution, TOML I/O, tilde expansion |
| `src/tui.rs` | TUI app state, rendering, event loop, search filtering |

### Module Dependencies

```mermaid
graph LR
    main["main.rs"]
    types["types.rs"]
    config["config.rs"]
    tui["tui.rs"]
    complete["complete.rs"]

    main -->|"mod types"| types
    main -->|"mod complete"| complete
    complete -->|"use crate::types"| types
    main -->|"mod config"| config
    main -->|"mod tui"| tui
    config -->|"use crate::types"| types
    tui -->|"use crate::types"| types
    tui -->|"use crate::config"| config
```

All dependencies are uni-directional. `types.rs` sits at the bottom with no
internal dependencies. `config.rs` depends only on `types.rs`. `tui.rs` depends
on both `types.rs` (for `Bookmark`) and `config.rs` (for `expand_tilde()`).
`complete.rs` depends only on `types.rs`. `main.rs` orchestrates the modules but
contains no domain logic itself.

---

## 2. Data Flow

End-to-end path from invocation to directory change:

```mermaid
sequenceDiagram
    participant Shell as Shell (zsh/fish)
    participant DM as dm() wrapper
    participant CLI as main.rs
    participant CFG as config.rs
    participant TOML as bookmarks.toml
    participant TUI as tui.rs
    participant User

    Shell->>DM: dm
    DM->>CLI: dirmark (captures stdout)
    CLI->>CFG: load_config()
    CFG->>CFG: config_path()
    CFG->>TOML: fs::read_to_string()
    TOML-->>CFG: TOML content
    CFG->>CFG: toml::from_str()
    CFG-->>CLI: Config { bookmarks }

    CLI->>TUI: run_tui(bookmarks)
    TUI->>TUI: setup terminal on stderr
    loop Event Loop
        TUI->>User: render list (stderr)
        User->>TUI: key event
    end
    TUI->>TUI: expand_tilde(selected.path)
    TUI-->>CLI: Ok(Some("/home/user/Projects"))

    CLI->>CLI: println!(path) → stdout
    CLI-->>DM: exit(0)
    DM->>Shell: cd /home/user/Projects
```

With a name argument (`dm Projects` → `dirmark Projects`), `main.rs` calls
`Config::find(name)` after `load_config()` instead of `run_tui()`, then prints
`expand_tilde(bookmark.path)` the same way. A miss or an ambiguous name prints
an error to stderr and exits 1 with empty stdout, so the wrapper doesn't `cd`.

---

## 3. stdout/stderr Discipline

The shell wrapper `dm()` uses command substitution `dir="$(dirmark)"` to capture
stdout. This creates a hard constraint: stdout must contain **only** the selected
directory path (or nothing on cancel).

| Channel | Content | Examples |
|---------|---------|----------|
| **stdout** | Selected path only (one line) | `/home/user/Projects` |
| **stderr** | Everything else | TUI rendering, error messages, "Created default config..." |
| **Alternate screen** | TUI display | Rendered via `CrosstermBackend::new(stderr())` |

The TUI achieves this by constructing its ratatui `Terminal` with a
`CrosstermBackend` wrapping `stderr()` instead of the default `stdout()`.
The alternate screen enter/leave commands are also sent to stderr.

> **Design Decision — Why stderr for the TUI?** A CLI tool that participates in
> shell pipelines must keep stdout pristine. By rendering the entire TUI on
> stderr and using an alternate screen (also on stderr), the binary can be
> wrapped with simple command substitution. This is the single architectural
> choice that makes `dm()` a one-liner.

Source: `run_tui()` in `tui.rs` (backend on stderr),
`main()` in `main.rs` (println to stdout)

---

## 4. Data Structures

Two structs in `types.rs` define the core data model. Both derive `serde::Serialize`
and `serde::Deserialize` for direct TOML mapping.

```mermaid
classDiagram
    class Config {
        +Vec~Bookmark~ bookmarks
    }
    class Bookmark {
        +String name
        +String path
        +Option~String~ description
    }
    Config --> "0..*" Bookmark
```

| Struct | Field | Type | Description |
|--------|-------|------|-------------|
| `Bookmark` | `name` | `String` | Human-readable label shown in the TUI |
| `Bookmark` | `path` | `String` | Directory path; `~` stored literally, expanded at selection time |
| `Bookmark` | `description` | `Option<String>` | Optional note on what the directory is for; shown in shell completion and read by AI agents, not by the TUI. `#[serde(default, skip_serializing_if = "Option::is_none")]` keeps older files valid and omits the key when absent |
| `Config` | `bookmarks` | `Vec<Bookmark>` | Ordered list; position determines display order and number shortcut |

The TOML `[[bookmarks]]` array-of-tables syntax maps directly to `Vec<Bookmark>`:

```toml
[[bookmarks]]
name = "dotfiles"
path = "~/dotfiles"

[[bookmarks]]
name = "work api"
path = "~/dev/work/api"
description = "Work API service repository"
```

Source: `Bookmark` and `Config` structs in `types.rs`

---

## 5. Config Resolution

### 5.1 Path Resolution

`config_path()` implements a three-tier lookup with the first match winning.

```mermaid
flowchart TD
    START([config_path called]) --> ENV{DIRMARK_FILE env var set?}
    ENV -->|yes| ENVPATH[Return env var path]
    ENV -->|no| HOME{~/dirmark.toml exists?}
    HOME -->|yes| HOMEPATH[Return ~/dirmark.toml]
    HOME -->|no| XDG[Return ~/.config/dirmark/bookmarks.toml]
```

| Priority | Source | Condition |
|----------|--------|-----------|
| 1 (highest) | `DIRMARK_FILE` env var | Set and non-empty |
| 2 | `~/dirmark.toml` | File exists on disk |
| 3 (lowest) | `~/.config/dirmark/bookmarks.toml` | Default for new installs |

Source: `config_path()` in `config.rs`

### 5.2 Config Loading Composition

`load_config()` composes the resolution and I/O functions:

1. `load_config()` calls `config_path()` to resolve the file location
2. `load_config()` passes the path to `load_config_from()`
3. `load_config_from()` checks if the file exists
   - If missing: calls `generate_default_config()` to create a starter file
   - If present: reads and parses the TOML content

### 5.3 Tilde Expansion

Paths in the config file store `~` literally (e.g. `~/Projects`). Expansion to an
absolute path happens only at selection time (`confirm_selection()` or direct
lookup), not at config load time. Only a bare `~` or a leading `~/` is
expanded; `~user/…` is left as written. This preserves the user's intent in the config file and avoids
hardcoding home directory paths into persistent storage.

> **Design Decision — Why defer tilde expansion?** Storing `~` literally means
> the config file is portable across machines and user accounts. Expanding at
> selection time also means `dirmark list` can display the original `~` paths,
> which are more readable than absolute paths.

Source: `expand_tilde()` in `config.rs`, `confirm_selection()` in `tui.rs`

### 5.4 Default Config Generation

When no config file exists, `generate_default_config()` creates one with two
bookmarks: `Downloads` (`~/Downloads`) and `Temp` (resolved from `$TMPDIR` at
generation time, falling back to `/tmp`). Parent directories are created
automatically. If the config path is a dangling symlink, the file is created at
its target, whose directory must already exist. If the write fails, the file is
removed so the next run can try again. A confirmation message is printed to
stderr.

Source: `generate_default_config()` in `config.rs`

---

## 6. CLI & Command Dispatch

### 6.1 Clap Structures

```rust
#[command(args_conflicts_with_subcommands = true)]
struct Cli {
    name: Option<String>,      // Some = direct lookup, skip the TUI
    command: Option<Command>,  // None (and no name) = TUI mode (default)
}

enum Command {
    Edit,           // Open config in editor
    List,           // Print bookmarks to stdout
    #[command(hide = true)]
    CompleteNames,  // name<TAB>hint lines for shell completion
}
```

`args_conflicts_with_subcommands` makes `dirmark list` parse as the subcommand
rather than a bookmark named "list". Bookmarks named `edit`, `list`, `help`
(clap's built-in) or `complete-names`, or starting with `-`, are reached with
`dirmark -- <name>`; completion omits them. Because any unknown word is now a
bookmark name, a `NotFound` lookup suggests a visible subcommand with the same
first letter within two edits (`dirmark lst` → `list`). Lookup reads the config
with `read_config()`, so a miss never creates a default file.

Source: `Cli` and `Command` in `main.rs`

### 6.2 Execution Paths

```mermaid
flowchart TD
    PARSE([Parse CLI args]) --> MATCH{Subcommand?}

    MATCH -->|None| LOAD_TUI[load_config]
    LOAD_TUI --> HASNAME{name given?}
    HASNAME -->|yes| FIND["Config::find(name)"]
    FIND -->|Ok| PRINT_FOUND["println!(expand_tilde(path))"]
    FIND -->|Err| EXIT1_FIND["stderr message, exit(1)"]
    HASNAME -->|no| RUN_TUI[run_tui]
    RUN_TUI -->|Some path| PRINT["println!(path) to stdout"]
    RUN_TUI -->|None| EXIT1["exit(1)"]

    MATCH -->|Edit| RESOLVE[config_path]
    RESOLVE --> EXISTS{Config exists?}
    EXISTS -->|no| GEN[generate_default_config]
    GEN --> EDITOR
    EXISTS -->|yes| EDITOR["Launch $VISUAL / $EDITOR / vi"]
    EDITOR --> EXITCODE["exit(editor status)"]

    MATCH -->|List| LOAD_LIST[load_config]
    LOAD_LIST --> FORMAT["Print numbered list to stdout"]

    MATCH -->|CompleteNames| CPATH[config_path]
    CPATH --> CEXISTS{exists and parses?}
    CEXISTS -->|yes| CLINES["completion_lines() to stdout"]
    CEXISTS -->|no| CQUIET["print nothing, exit(0)"]
```

**Name matching** (`Config::find`): exact match first; otherwise a
case-insensitive match when exactly one distinct name fits; duplicates resolve
to the first in file order. No prefix or fuzzy matching — completion covers
partial names, and a wrong guess would `cd` somewhere unintended.

**`complete-names` never fails visibly**: it runs on every Tab, so it uses
`read_config()` (one read, `Ok(None)` when missing) rather than `load_config()`
(which creates a default file), prints no errors, and always exits 0. It omits
bookmarks `dirmark <name>` can't reach: names clap routes to a subcommand
(`reserved_names()`, taken from the clap definition) and names starting with
`-`. Control characters in a description become spaces, falling back to the
path if nothing is left; a name containing one is skipped, since the line format
can't carry it.

**Editor resolution chain**: `$VISUAL` → `$EDITOR` → `vi`. The editor process
inherits stdin, stdout, and stderr for full interactive control.

Source: `main()` in `main.rs`

---

## 7. TUI Architecture

### 7.1 App State

The `App` struct holds all TUI state. It is private to `tui.rs`; the only public
entry point is `run_tui()`.

| Field | Type | Description |
|-------|------|-------------|
| `bookmarks` | `Vec<Bookmark>` | Original full list (never modified) |
| `list_state` | `ListState` | Ratatui selection tracking |
| `chosen` | `Option<String>` | Selected path after tilde expansion |
| `should_quit` | `bool` | Exit flag |
| `search_mode` | `bool` | Whether `/` search input is active |
| `search_query` | `String` | Current search text |
| `filtered_indices` | `Vec<usize>` | Indices into `bookmarks` that match query |

Source: `App` struct in `tui.rs`

### 7.2 Terminal Setup

The TUI renders on **stderr** (see [stdout/stderr Discipline](#3-stdoutstderr-discipline)).
The alternate screen, raw mode, and all rendering happen on stderr, leaving stdout
exclusively for the selected path output.

```
enable_raw_mode()
    → execute!(stderr(), EnterAlternateScreen)
    → CrosstermBackend::new(stderr())
    → Terminal::new(backend)
    → run_app() event loop
    → disable_raw_mode()
    → LeaveAlternateScreen
```

Cleanup always runs, even if the event loop returns an error.

Source: `run_tui()` in `tui.rs`

### 7.3 Mode State Machine

```mermaid
stateDiagram-v2
    [*] --> Normal: App::new()

    Normal --> Search: / key
    Normal --> Selected: Enter / 1-9
    Normal --> [*]: q / Esc

    Search --> Normal: Enter (keep filter)
    Search --> Normal: Esc (clear filter)
    Search --> Normal: Backspace on empty
    Search --> Search: typing / Backspace

    Selected --> [*]: prints path to stdout
```

### 7.4 Event Handling

Event dispatch is a two-branch system based on `search_mode`:

**Normal mode** (`handle_events()` in `tui.rs`):
- `↑`/`k` — move selection up (wrapping)
- `↓`/`j` — move selection down (wrapping)
- `Enter` — confirm selection
- `1`–`9` — jump to filtered position and immediately confirm
- `/` — enter search mode with an empty query and the full list
- `q`/`Esc` — quit without selection

**Search mode** (`handle_events()` in `tui.rs`):
- Printable chars — append to query, live-filter the list
- `Backspace` — delete last char (or exit search if query is empty)
- `Enter` — exit search mode, keep filter applied
- `Esc` — exit search mode, clear query, restore full list

### 7.5 Search Filtering

Search operates through an indirection layer: `filtered_indices` maps display
positions to original bookmark indices.

> **Design Decision — Why the `filtered_indices` indirection?** The original
> `bookmarks` vector is never mutated. Instead, `filtered_indices` holds the
> subset of indices that match the current query. This avoids cloning or
> rebuilding the bookmark list on every keystroke, and preserves the original
> ordering so that clearing the search restores the full list instantly.

```mermaid
graph LR
    subgraph "Original bookmarks"
        B0["[0] Downloads"]
        B1["[1] Projects"]
        B2["[2] my-project"]
        B3["[3] Documents"]
    end

    subgraph "filtered_indices (query: 'proj')"
        F0["[0] -> 1"]
        F1["[1] -> 2"]
    end

    subgraph "Display"
        D0["[1] Projects"]
        D1["[2] my-project"]
    end

    F0 --> B1
    F1 --> B2
    F0 --> D0
    F1 --> D1
```

All navigation (`move_up`, `move_down`) operates on `filtered_indices.len()`.
Selection confirmation maps through `filtered_indices[selected]` to get the real
bookmark index. Number shortcuts 1–9 refer to filtered positions, not original
positions.

`update_filter()` performs case-insensitive substring matching on `bookmark.name`
and resets selection to the first match.

Source: `update_filter()` in `tui.rs`, `confirm_selection()` in `tui.rs`

### 7.6 Rendering

The `draw()` method renders a ratatui `List` widget with a bordered block titled
"dirmark". Each entry shows `[N] name — path` where N is 1–9 for the first nine
filtered items and blank for the rest. The selected entry uses `REVERSED` style
with a `> ` prefix.

When search mode is active, the layout splits into two areas: the list (flexible
height) and a 1-row search bar at the bottom showing `/ query▌`.

Source: `draw()` in `tui.rs`

---

## 8. Shell Integration

```mermaid
flowchart LR
    subgraph "dirmark binary"
        BIN["dirmark"]
    end

    subgraph "Shell wrappers"
        DM["dm()"]
        DMF["dmf()"]
    end

    subgraph "Optional"
        ZOX["zoxide (__zoxide_cd)"]
    end

    DM -->|"stdout capture"| BIN
    DM -->|"invokes for cd"| ZOX
    DMF -->|"stdout capture"| BIN
    DMF -->|"open (Finder)"| FINDER["macOS Finder"]
```

### dm — Directory Navigation

The `dm` wrapper captures `dirmark`'s stdout and `cd`s into the selected
directory. If zoxide shell integration is loaded, it invokes `__zoxide_cd` instead
of the builtin `cd` so the visit is tracked in zoxide's frecency database.

The `edit`, `list` and `help` subcommands, and any option (an argument starting
with `-` before any bare `--`, even after a name), are passed through directly to
`dirmark` without stdout capture, since they don't produce a path to navigate to.

### dmf — Finder Integration

The `dmf` wrapper captures `dirmark`'s stdout, verifies the directory exists with
`test -d`, and opens it in macOS Finder via `open`.

Shell wrapper source files: `shell/dm.fish`, `shell/dmf.fish`

### Completion

| Shell | File | Completes |
|-------|------|-----------|
| zsh | `shell/_dirmark` (`#compdef dirmark dm dmf`) | `dirmark`, `dm`: `edit`, `list`, names; `dmf`: names only |
| fish | `shell/completions/dirmark.fish` | `edit`, `list`, names, `-h`, `-V` |
| fish | `shell/completions/dm.fish` | `edit`, `list`, names (not `complete -w dirmark`, which would offer flags `dm` would `cd` into) |
| fish | `shell/completions/dmf.fish` | Names only |

All call `command dirmark complete-names`, which prints `name<TAB>hint`
(description, else path). fish reads this format natively; zsh splits on the
tab and escapes `:` for `_describe`. zsh passes
`-M 'm:{a-zA-Z}={A-Za-z}'` so names match case-insensitively without user
`zstyle` (ASCII letters only — zsh's matcher didn't fold non-ASCII case in
testing); fish matches case-insensitively already. Backslashes are escaped in
both the name and the hint, since `_describe` strips them from both. Only the first argument is
completed. Hand-written rather than clap_complete's dynamic engine, which is
still behind the `unstable-dynamic` feature
([clap#3166](https://github.com/clap-rs/clap/issues/3166)).

---

## 9. Exit Codes

| Scenario | Exit Code | stdout |
|----------|-----------|--------|
| Path selected (Enter / 1-9) | 0 | Selected path |
| User cancelled (q / Esc) | 1 | Empty |
| No bookmarks | 1 | Empty |
| Config parse error | 1 | Empty |
| `dirmark edit` | Editor's exit code | N/A |
| `dirmark list` | 0 | Bookmark listing |
| `dirmark <name>` found | 0 | Expanded path |
| `dirmark <name>` not found / ambiguous | 1 | Empty |
| `dirmark complete-names` | 0 (always) | `name<TAB>hint` lines, or empty |

---

## 10. Testing

### 10.1 Test Coverage

| Module | Tests | What's Covered |
|--------|-------|----------------|
| `types.rs` | 13 | TOML deserialize (valid, empty, with/without description), round-trip, `Config::find` (exact, case-insensitive, exact-over-insensitive, ambiguous, not found, spaces, duplicates), error messages |
| `config.rs` | 11 | Tilde expansion (5 cases, including bare `~` and untouched `~user`), config path resolution, default generation, malformed TOML, valid file loading, `read_config` on a missing file creates nothing, default generation never overwrites an existing file |
| `complete.rs` | 7 | Description hint, path fallback (including blank after sanitizing), control-character sanitizing, reserved and `-` names skipped, duplicate names listed once, uncompletable names skipped |
| `main.rs` | 9 | clap definition `debug_assert`, subcommand vs name parsing, hidden subcommand, name + subcommand rejected, subcommand names (all vs visible), edit distance, typo hints |
| `tui.rs` | 10 | Search filter (substring, case-insensitive, empty query, no match), filtered navigation wrapping, Ctrl-C and other Ctrl chords, `/` resetting the previous filter |
| `tests/cli.rs` | 4 | Default config through a dangling symlink (created at the target; missing directory reported), no file left after a failed write, `dm`/`dmf` in bash, zsh and fish (options passed through, names captured) |
| `tests/bench.rs` | 2 | `bench.sh --compare` with stubbed tools: baseline never overwritten, missing command is a breach |
| **Total** | **56** | |

`tests/cli.rs` runs the bash/zsh functions straight from `README.md`. Shells
that aren't installed are skipped, as is `tests/bench.rs` without `jq`.

Shell completion is verified manually in interactive zsh and fish (see
`docs/dirmark-plan-2026-11-18.md`, Phase 15). Start-up latency is tracked with
`just bench` against `bench/results/*-baseline.json`.

### 10.2 Test Isolation

The `config_path_resolution` test combines env var and fallback assertions in a
single `#[test]` function to avoid a race condition: Rust runs tests in parallel,
and two tests modifying `DIRMARK_FILE` env var simultaneously would interfere with
each other.

Source: `config_path_resolution` test in `config.rs`

---

## 11. Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| `serde` | 1.x | Struct serialisation (derive feature) |
| `toml` | 1.x | TOML config file parsing |
| `ratatui` | 0.30 | TUI framework (re-exports crossterm) |
| `dirs` | 6.x | Home directory resolution |
| `clap` | 4.x | CLI argument parsing (derive feature) |

Source: `Cargo.toml`
