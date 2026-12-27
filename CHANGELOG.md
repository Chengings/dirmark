# Changelog

Notable changes to dirmark. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [0.2.0] - Unreleased

### Added

- Jump to a bookmark by name without opening the TUI: `dirmark <name>` prints
  its path, so `dm <name>` changes to it and `dmf <name>` opens it in Finder.
  The name must match exactly, or ignoring case when only one bookmark fits.
  An unknown or ambiguous name prints an error and exits 1.
- Tab completion of bookmark names for `dirmark`, `dm` and `dmf` in zsh
  (`shell/_dirmark`) and fish (`shell/completions/`), with each bookmark's
  description or path shown alongside. Install with `just install-zsh` or
  `just install-fish`.
- Optional `description` field for bookmarks. Existing files work unchanged.
  Descriptions appear in completion and help AI agents that read the file.
- `just bench` measures start-up time with hyperfine and compares runs
  against a recorded baseline (`bench/`).
- `just lint-shell` checks the zsh, fish and bash scripts.

### Changed

- A word that isn't a subcommand is now treated as a bookmark name. A
  mistyped subcommand such as `dirmark lst` reports the missing bookmark and
  suggests `list`.
- Building needs Rust 1.101 or later. Release binaries no longer contain
  absolute paths from the machine that built them (Cargo's `trim-paths`).
- `dm` and `dmf` pass `edit`, `list`, `help` and any option, such as `-h`,
  `-hV` or `--version`, through to `dirmark` instead of treating the output
  as a path, even when the option follows a name. `dmf` previously passed nothing through.
- Bookmarks named `edit`, `list`, `help` or `complete-names`, or starting
  with `-`, are reached with `--`, as in `dm -- list`.
- New default config files include a commented `description` example.

### Fixed

- Ctrl-C now quits the TUI. It used to do nothing, and in search Ctrl-C,
  Ctrl-D and other Ctrl chords were typed into the query as plain letters.
- Pressing `/` again after a search now shows the full list. The old filter
  used to stay in place behind an empty search box, so a number key could
  open the wrong directory.
- A failed write of the default config, such as on a full disk, no longer
  leaves an empty file that breaks every later run.
- The bash/zsh `dm` and `dmf` in the README no longer fail with
  "parameter not set" when run with no arguments under `set -u`.
- A path such as `~bob/x` was expanded into the current user's home
  directory (`/Users/you` followed by `bob/x`). Only `~` and `~/…` are expanded now.
- `dirmark list | head` and other early-closing pipes no longer crash with a
  "Broken pipe" panic.
- Creating the default config can no longer overwrite a file that an editor
  saved at the same moment.

## [0.1.0] - 2026-03-05

### Added

- TOML bookmark file, found through `DIRMARK_FILE`, `~/dirmark.toml` or
  `~/.config/dirmark/bookmarks.toml`, with a default created on first run.
- Interactive TUI with `j`/`k` and arrow navigation, `1`–`9` shortcuts and
  `/` search.
- `dirmark edit` and `dirmark list` subcommands.
- `dm` and `dmf` shell wrappers for fish, zsh and bash, with zoxide support.
- justfile recipes for building, testing and installing.

[0.2.0]: https://github.com/Chengings/dirmark/compare/da6a9e3...main
[0.1.0]: https://github.com/Chengings/dirmark/commits/da6a9e3
