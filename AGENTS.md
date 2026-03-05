# AGENTS.md

Context file for AI assistants and contributors working with this repository.

## Project Purpose

dirmark is a lightweight CLI tool for managing directory bookmarks. It reads a
TOML bookmark file, presents a TUI for selection, and prints the selected
directory path to stdout. A shell wrapper function captures this output and
performs the actual `cd`.

## Project Structure

```
dirmark/
├── Cargo.toml       # Package manifest
├── Cargo.lock       # Dependency lock (committed for binary crate)
├── justfile         # Task runner recipes
├── src/
│   ├── main.rs      # Entry point, clap setup, subcommand dispatch
│   ├── types.rs     # Bookmark struct, Config struct
│   ├── config.rs    # TOML reading, writing defaults, tilde expansion
│   └── tui.rs       # Ratatui TUI logic
├── shell/
│   ├── dm.fish      # Fish wrapper: select bookmark and cd
│   └── dmf.fish     # Fish wrapper: select bookmark and open in Finder
├── docs/            # Internal planning and architecture notes
├── .gitignore
├── AGENTS.md        # This file
└── README.md        # User documentation
```

## Module Dependency Graph

```
main.rs
  ├── types.rs    (Bookmark, Config)
  ├── config.rs   (uses types.rs)
  └── tui.rs      (uses types.rs, config.rs for expand_tilde)
```

## Config File Resolution

Priority (highest to lowest):
1. `DIRMARK_FILE` env var — explicit override
2. `~/dirmark.toml` — legacy convenience (used if it exists)
3. `~/.config/dirmark/bookmarks.toml` — XDG standard (default for new installs)

## Shell Wrappers

- `dm` — selects bookmark via TUI and `cd`s into it (zoxide-aware)
- `dm edit` / `dm list` — passed through directly to `dirmark` (no stdout capture)
- `dmf` — selects bookmark via TUI and opens in macOS Finder

## Key Design Constraints

### stdout/stderr Discipline

The shell wrapper `dm()` captures stdout to get the directory path. Therefore:

- **stdout**: ONLY the selected directory path (one line)
- **stderr**: All messages, errors, and diagnostics
- **alternate screen**: TUI renders here, never touches stdout

### Exit Codes

| Scenario                | Exit Code |
|-------------------------|-----------|
| Success (path selected) | 0         |
| User cancelled (q/Esc)  | 1         |
| Empty bookmark list     | 1         |
| Config parse error      | 1         |
| Other errors            | 1         |

## Dependencies

| Crate   | Purpose                          |
|---------|----------------------------------|
| serde   | Serialisation (derive feature)   |
| toml    | TOML parsing                     |
| ratatui | TUI framework (re-exports crossterm) |
| dirs    | Home directory resolution        |
| clap    | CLI argument parsing (derive)    |

## Key Commands

| Command | Purpose |
|---------|---------|
| `just test` | Run tests |
| `just test-verbose` | Run tests with stdout visible |
| `just check` | Fast syntax/type check |
| `just run` | Run the program |
| `just install` | Install binary locally |
| `just fmt` | Format code |
| `just clippy` | Lint |
