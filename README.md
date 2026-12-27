# dirmark

A lightweight CLI tool for managing a hand-curated list of directory bookmarks.

## Installation

Building needs Rust 1.101 or later (`rustup update stable`).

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
  local arg dir
  case "${1-}" in
    edit|list|help) dirmark "$@"; return ;;
  esac
  for arg in "$@"; do
    case "$arg" in
      --) break ;;
      -?*) dirmark "$@"; return ;;
    esac
  done
  dir="$(dirmark "$@")" || return
  if command -v __zoxide_cd &>/dev/null; then
    __zoxide_cd "$dir"
  else
    cd -- "$dir"
  fi
}

dmf() {
  local arg dir
  case "${1-}" in
    edit|list|help) dirmark "$@"; return ;;
  esac
  for arg in "$@"; do
    case "$arg" in
      --) break ;;
      -?*) dirmark "$@"; return ;;
    esac
  done
  dir="$(dirmark "$@")" || return
  if [ ! -d "$dir" ]; then
    echo "dmf: directory not found: $dir" >&2
    return 1
  fi
  open "$dir"
}
```

`edit`, `list`, `help` and any option (`-h`, `-hV`, `--version`), even after a
name, go straight to `dirmark`. Anything after a bare `--` is a name, so
`dm -- list` still reaches a bookmark named `list`.

Then reload: `source ~/.zshrc` (or `source ~/.bashrc`).

### Fish

Install the fish shell functions (`dm` and `dmf`) with:

```bash
just install-fish
```

This copies `shell/dm.fish` and `shell/dmf.fish` to `~/.config/fish/functions/`
where fish autoloads them on first use.

- `dm` — select a bookmark and `cd` into it (zoxide-aware)
- `dm <name>` — `cd` straight to a bookmark by name
- `dm edit` / `dm list` / `dm --help` and any other option — passed through directly to `dirmark`
  (`dmf` passes the same through)
- `dmf` / `dmf <name>` — open a bookmark in Finder

### Shell Completion

Tab completes bookmark names for `dirmark`, `dm` and `dmf`, with each
bookmark's `description` (or its path, if it has none) shown alongside.
`dirmark` and `dm` also complete the `edit` and `list` subcommands. Only the
first argument is completed, and names are read from the config file on
every Tab, so edits show up straight away.

**Fish** — `just install-fish` installs the completions along with the
functions, into `~/.config/fish/completions/`.

**Zsh** — install `shell/_dirmark` into a directory on your `$fpath`:

```bash
just install-zsh                  # ~/.local/share/zsh/site-functions
just install-zsh ~/.zfunc         # or a directory of your choice
```

The directory must be on `$fpath` before `compinit` runs in your `.zshrc`:

```zsh
fpath=(~/.local/share/zsh/site-functions $fpath)
autoload -Uz compinit && compinit
```

Restart zsh afterwards. If completion still doesn't appear, delete
`~/.zcompdump` (zsh's completion cache) and restart again. Bookmark names
match case-insensitively (`dm obs<Tab>` finds "Obsidian main vault") in both
shells; in zsh this covers ASCII letters only, so `dm äb<Tab>` won't find
"ÄBC" (`dirmark äbc` still resolves it).

## Config File

### Location

dirmark checks for a config file in this order (first match wins):

1. **`DIRMARK_FILE`** env var — explicit override, always wins
2. **`~/dirmark.toml`** — convenience shortcut (used if it exists)
3. **`~/.config/dirmark/bookmarks.toml`** — XDG standard (default for new installs)

On first run with no config file, dirmark creates a default at
`~/.config/dirmark/bookmarks.toml`. If the path is a symlink to a file that
doesn't exist yet, the default is created at the link's target.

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
description = "Work API service repository"

[[bookmarks]]
name = "pi homelab"
path = "/opt/homelab"
```

Each bookmark has these fields:

| Field         | Type   | Required | Description                                  |
|---------------|--------|----------|----------------------------------------------|
| `name`        | String | Yes      | Human-readable label shown in the TUI        |
| `path`        | String | Yes      | Directory path (`~` is expanded at runtime)  |
| `description` | String | No       | What the directory is for. Shown next to the name in shell completion; useful for AI agents that read this file |

Display order and number shortcuts are determined by position in the file.

## Usage

### Interactive selection

```bash
dm
```

Launches a TUI. Select a bookmark to `cd` into that directory.

### Jump by name

```bash
dm Temp
dm "Obsidian main vault"
dmf Projects          # open in Finder
dirmark Temp          # print the path only
```

Skips the TUI. The name must match exactly, or match ignoring case when only
one bookmark fits. There is no prefix or fuzzy matching — use
[shell completion](#shell-completion) for that. An unknown or ambiguous name
prints an error to stderr and exits 1.

Bookmarks named `edit`, `list`, `help` or `complete-names` clash with
subcommands, and names starting with `-` look like options. Reach them with
`--` — `dm -- list`, `dm -- -scratch` — or pick them in the TUI. Completion
leaves them out. A mistyped subcommand such as `dirmark lst` reports the
missing bookmark and suggests `list`.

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
