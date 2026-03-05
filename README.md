# dirmark

A lightweight CLI tool for managing a hand-curated list of directory bookmarks.

## Installation

```bash
just install
```

Or manually: `cargo install --path .`

## Shell Integration

The binary cannot change your shell's working directory directly — a small
wrapper function captures its output and performs the `cd`. If
[zoxide](https://github.com/ajeetdsouza/zoxide) is set up, the wrapper uses
`__zoxide_cd` so visited directories are tracked in zoxide's frecency database.

### Bash / Zsh

Add to your `.bashrc` or `.zshrc`:

```bash
dm() {
  case "$1" in
    edit|list) dirmark "$@"; return ;;
  esac
  local dir
  dir="$(dirmark "$@")" || return
  if command -v __zoxide_cd &>/dev/null; then
    __zoxide_cd "$dir"
  else
    cd -- "$dir"
  fi
}

dmf() {
  local dir
  dir="$(dirmark "$@")" || return
  if [ ! -d "$dir" ]; then
    echo "dmf: directory not found: $dir" >&2
    return 1
  fi
  open "$dir"
}
```

Then reload: `source ~/.zshrc` (or `source ~/.bashrc`).

### Fish

Install the fish shell functions (`dm` and `dmf`) with:

```bash
just install-fish
```

This copies `shell/dm.fish` and `shell/dmf.fish` to `~/.config/fish/functions/`
where fish autoloads them on first use.

- `dm` — select a bookmark and `cd` into it (zoxide-aware)
- `dm edit` / `dm list` — passed through directly to `dirmark`
- `dmf` — select a bookmark and open it in Finder

## Config File

### Location

dirmark checks for a config file in this order (first match wins):

1. **`DIRMARK_FILE`** env var — explicit override, always wins
2. **`~/dirmark.toml`** — convenience shortcut (used if it exists)
3. **`~/.config/dirmark/bookmarks.toml`** — XDG standard (default for new installs)

On first run with no config file, dirmark creates a default at
`~/.config/dirmark/bookmarks.toml`.

### Format

```toml
# dirmark bookmarks
# Edit this file to add, remove, or reorder your bookmarks.
# Order in this file = display order = number shortcut.

[[bookmarks]]
name = "dotfiles"
path = "~/dotfiles"

[[bookmarks]]
name = "work api"
path = "~/dev/work/api"

[[bookmarks]]
name = "pi homelab"
path = "/opt/homelab"
```

Each bookmark has two fields:

| Field  | Type   | Description                                       |
|--------|--------|----------------------------------------------------|
| `name` | String | Human-readable label shown in the TUI             |
| `path` | String | Directory path (`~` is expanded at runtime)       |

Display order and number shortcuts are determined by position in the file.

## Usage

### Interactive selection

```bash
dm
```

Launches a TUI. Select a bookmark to `cd` into that directory.

### List bookmarks

```bash
dirmark list
```

Prints all bookmarks without launching the TUI.

### Edit bookmarks

```bash
dirmark edit
```

Opens the config file in your editor (`$VISUAL`, `$EDITOR`, or `vi`).

## Keybindings

| Key            | Action                                       |
|----------------|----------------------------------------------|
| `↑` / `k`     | Move selection up                            |
| `↓` / `j`     | Move selection down                          |
| `Enter`        | Confirm selection                            |
| `1`–`9`        | Jump to and immediately select entry by number |
| `/`            | Search bookmarks by name (type to filter)    |
| `Backspace`    | Delete search char (exit search if empty)    |
| `Esc`          | Cancel search (or quit if not searching)     |
| `q`            | Quit                                         |

## Environment Variables

| Variable       | Description                                      |
|----------------|--------------------------------------------------|
| `DIRMARK_FILE` | Override config file path (highest priority)          |
| `VISUAL`       | Preferred editor for `dirmark edit`              |
| `EDITOR`       | Fallback editor if `VISUAL` is not set           |
