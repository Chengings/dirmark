# dirmark — Implementation Plan (2026-11-18)

Previous phases: [0–10](dirmark-plan-2026-03-03.md), [11](dirmark-plan-2026-03-05.md)

---

## Summary

| Phase | What | Why |
|-------|------|-----|
| 12 | Performance baseline (hyperfine) | Completion runs the binary on every Tab — need numbers before and after |
| 13 | Optional `description` field on bookmarks | Lets agents (and later completions) know what each bookmark is for |
| 14 | `dirmark <name>` positional argument | Prerequisite for completion — without it there is nothing to complete except `edit`/`list` |
| 15 | zsh and fish completion for `dirmark`, `dm`, `dmf` | Tab-complete bookmark names, with descriptions shown alongside |

Phase 14 is scope the request didn't ask for directly. Completing only the
two subcommands would be close to useless; the value is `dm Obs<Tab>` →
`dm Obsidian\ main\ vault` → `cd`. That needs the binary to accept a name
and skip the TUI. If only subcommand completion is wanted, drop Phase 14
and the name-related steps of Phase 15.

---

## Phase 12: Performance Baseline

Capture timings at the current HEAD (`da6a9e3`) before any code changes,
then re-run after each later phase. Completion runs `dirmark` on every Tab,
so startup latency is now user-visible.

**Scope**: new `bench/` directory and a justfile recipe. No `src/` changes.

### What gets measured

| Command | Why | Available at baseline |
|---------|-----|-----------------------|
| `dirmark --version` | Startup floor — process spawn, no config read | Yes |
| `dirmark list` | Config read + TOML parse + print — the same work as the new commands | Yes |
| `dirmark <name>` | Phase 14 direct lookup | No — compare against `list` |
| `dirmark complete-names` | Phase 15 Tab helper | No — compare against `list` |
| `fish -c "complete -C 'dm '"` minus `fish -c true` | End-to-end fish Tab cost, excluding fish's own startup | After Phase 15 |
| Release binary size | `lto = "fat"` + `strip` already set; watch for growth | Yes |

Not measured: TUI start-up (interactive; can't be driven by hyperfine
without a pty harness — not worth it for this change), zsh end-to-end Tab
(no non-interactive equivalent of fish's `complete -C`; the helper's own
latency is the proxy).

### Method

- `hyperfine` 1.20.0 (already installed via cargo) with `-N` (no
  intermediate shell), `--warmup 10`, `--runs 200`; export Markdown and
  JSON
- Fixed inputs via `DIRMARK_FILE`, so results don't depend on
  `~/dirmark.toml`:
  - `bench/fixtures/small.toml` — 15 entries, shaped like the real file
    (spaces, `&`, mixed case), with `description` keys from the start.
    The current binary ignores unknown keys (no `deny_unknown_fields`),
    so the same fixture is valid before and after Phase 13
  - `bench/fixtures/large.toml` — 500 entries, generated once and
    committed, to expose anything that scales with list size
- Release build only (`cargo build --release`)
- Results header records commit hash, `uname -a`, hyperfine version, and
  date. Compare medians, and only between runs on the same machine
- Run with the machine otherwise idle. This Mac Mini routinely sits at
  ~80% memory with swap in use; note memory pressure in the header and
  re-run if the spread (p95 − median) is wide

### Budgets

Thresholds are figures chosen for this plan, not derived from any
external standard:

- `dirmark <name>` and `complete-names`: median within 1 ms of the
  baseline `list` median on the same fixture — they do the same or less
  work
- Any command present at baseline: median regression over 20% →
  investigate before merging the phase
- Fish end-to-end Tab delta: under 20 ms
- Binary size: growth over 10% → investigate (no new dependencies are
  planned)

### Steps

12.1. Write `bench/fixtures/small.toml` (15 entries) and
      `bench/gen-large.sh` → `bench/fixtures/large.toml` (500 entries,
      committed). Paths point at `/tmp`-style dirs that needn't exist —
      neither `list` nor lookup checks existence

12.2. Write `bench/bench.sh` (`#!/usr/bin/env bash`, `set -euo pipefail`):
      - Builds release, records binary size
      - For each fixture, runs each command once first; a command that
        exits non-zero (e.g. `complete-names` at baseline) is reported
        as `n/a`, not benchmarked
      - Writes `bench/results/<YYYY-MM-DD>-<short-hash>.md` (+ `.json`)
      - Optional `--compare <results.json>` prints median deltas against
        a previous run and flags budget breaches

12.3. Add `bench` recipe to the justfile

12.4. Capture the baseline at `da6a9e3`; commit the result file as the
      reference point

12.5. Add "run `just bench`, compare against baseline" as the
      second-to-last step of Phases 13–15

### Verification

- [x] `just bench` runs from a clean checkout with no manual setup
- [x] Baseline file committed, containing `--version` and `list` timings for both fixtures, plus binary size
- [x] Unsupported commands show `n/a` rather than failing the script
- [x] `--compare` against itself reports ~0% deltas

### Phase 12 — To-Do Checklist

- [x] `T-141` Write `bench/fixtures/small.toml`
- [x] `T-142` Write `bench/gen-large.sh` and commit `bench/fixtures/large.toml`
- [x] `T-143` Write `bench/bench.sh` (run, skip unsupported, export, `--compare`)
- [x] `T-144` Add `just bench` recipe
- [x] `T-145` Capture and commit baseline at `da6a9e3`

---

## Phase 13: `description` Field

Add an optional free-text `description` to each bookmark. Nothing in the
binary reads it yet, apart from completions in Phase 15. The main consumer
is AI agents reading the bookmark file directly.

**Scope**: `src/types.rs`, `src/config.rs`, struct-literal sites in tests,
docs. The global `~/AGENTS.md` step lives outside this repo — confirm
before editing.

### Steps

13.1. Add the field to `Bookmark` in `src/types.rs`:
      ```rust
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub description: Option<String>,
      ```
      - `default` → existing files without the key still parse
      - `skip_serializing_if` → `generate_default_config` doesn't emit
        `description = ""` noise

13.2. Update every `Bookmark { .. }` literal to include `description: None`:
      `src/config.rs:51,55`, `src/types.rs:48,52`, `src/tui.rs:278`

13.3. Add a commented example to the default-config header in
      `generate_default_config`:
      ```toml
      # Optional per-bookmark field:
      #   description = "What this directory is for"
      ```

13.4. Tests in `src/types.rs`:
      - `deserialise_with_description` — field present → `Some(..)`
      - `deserialise_without_description` — field absent → `None`
      - Extend `serialise_deserialise_roundtrip` with one bookmark that has
        a description and one that doesn't; assert the `None` one emits no
        `description` key

13.5. Docs: README config-field table, `docs/architecture.md` struct table
      (line ~150) and config table (line ~283)

13.6. **Outside repo — ask first.** Add an entry to `~/AGENTS.md`
      (`~/CLAUDE.md` symlinks to it). Proposed text, under a new
      `## Favourite Directories` heading:

      > My frequently used directories are bookmarked in `~/dirmark.toml`
      > (dirmark; `DIRMARK_FILE` overrides the path). Each `[[bookmarks]]`
      > entry has `name`, `path` and an optional `description`. When I
      > refer to a place vaguely — "my vault", "the LaunchAgents folder",
      > "ref tools" — resolve it against this file before searching the
      > filesystem. Paths may start with `~`.

      Points at the file, not at `dirmark list`, because `list` doesn't
      print descriptions and an agent can read TOML directly. If the file
      ever moves to `~/.config/dirmark/bookmarks.toml`, this entry must be
      updated by hand.

13.7. Fill in descriptions in `~/dirmark.toml` (user task — names like
      "Tabs" and "Shortcut" are the ones an agent can't guess)

### Verification

- [x] Existing `~/dirmark.toml` (no descriptions) still loads in TUI and `list`
- [x] A bookmark with `description` loads without error
- [x] `dirmark edit` on a missing file writes the new header comment and no `description` keys
- [x] `cargo test`, `cargo clippy`, `cargo fmt --check` clean
- [x] `just bench --compare` within Phase 12 budgets

### Phase 13 — To-Do Checklist

- [x] `T-146` Add `description: Option<String>` with serde `default` + `skip_serializing_if`
- [x] `T-147` Add `description: None` to all `Bookmark` literals
- [x] `T-148` Add commented `description` example to default-config header
- [x] `T-149` Write test: `deserialise_with_description`
- [x] `T-150` Write test: `deserialise_without_description`
- [x] `T-151` Extend roundtrip test for mixed `Some`/`None`
- [x] `T-152` Update README and `docs/architecture.md` field tables
- [x] `T-153` Add favourite-directories entry to `~/AGENTS.md` (confirm first)
- [x] `T-154` Run `just bench --compare` against baseline; check budgets
- [x] `T-155` Run `cargo test`, `cargo clippy`, `cargo fmt`

---

## Phase 14: Direct Lookup — `dirmark <name>`

`dirmark <name>` prints the bookmark's expanded path and exits, bypassing
the TUI. Same stdout/stderr contract as the TUI path, so `dm` and `dmf`
work unchanged in both shells.

**Scope**: `src/main.rs`, `src/types.rs` (lookup method), docs.

### Design Decisions

- **Matching**: exact match first; otherwise a case-insensitive exact
  match if exactly one exists. No prefix or fuzzy matching — completion
  covers that, and silent fuzzy jumps to the wrong directory are worse
  than an error.
- **Ambiguous** (several case-insensitive matches, no exact): error to
  stderr listing the candidates, exit 1.
- **Duplicate exact names**: first in file order wins, as the TUI order does.
- **Not found**: `dirmark: no bookmark named '<name>'` to stderr, exit 1.
- **Name vs subcommand clash**: a bookmark named `edit` or `list` is
  shadowed by the subcommand. Document it; don't add escaping.
- **clap wiring**: `name: Option<String>` positional on `Cli` with
  `#[command(args_conflicts_with_subcommands = true)]`, so `dirmark list`
  still parses as the subcommand. Names with spaces arrive as one argv
  element when quoted or escaped by the shell (completion does this).

### Steps

14.1. Add `Config::find(&self, name: &str) -> Result<&Bookmark, LookupError>`
      in `src/types.rs`, with `LookupError::{NotFound, Ambiguous(Vec<String>)}`
      implementing `Display` (codebase uses `String` errors elsewhere; an
      enum here keeps the ambiguous case testable — convert to `String` at
      the `main.rs` boundary)

14.2. Add the positional `name` to `Cli` and dispatch in `main()`:
      `Some(name)` + no subcommand → `load_config` → `find` →
      `println!("{}", expand_tilde(&bm.path))`

14.3. Tests in `src/types.rs`:
      - `find_exact_match`
      - `find_case_insensitive_unique` — "launchagents" → "LaunchAgents"
      - `find_prefers_exact_over_case_insensitive` — "tabs" and "Tabs" both
        exist, query "tabs" → "tabs"
      - `find_ambiguous` — "TABS" with "tabs" and "Tabs" present
      - `find_not_found`
      - `find_name_with_spaces` — "Obsidian main vault"

14.4. clap parse tests in `src/main.rs` using `Cli::try_parse_from`:
      `["dirmark", "list"]` → subcommand; `["dirmark", "Temp"]` → name;
      `["dirmark"]` → neither

14.5. Bump `Cargo.toml` version `0.1.0` → `0.2.0` (new argument form);
      `cargo build` to refresh `Cargo.lock`

14.6. Docs: README usage section, project `AGENTS.md` shell-wrapper
      section, `docs/architecture.md` sequence diagram (add the
      direct-lookup branch)

### Verification

- [x] `dirmark Temp` prints the expanded path, exit 0
- [x] `dirmark "Obsidian main vault"` works; `dirmark obsidian\ main\ vault` works (case-insensitive)
- [x] `dirmark nope` → stderr message, exit 1, nothing on stdout
- [x] `dirmark list`, `dirmark edit`, bare `dirmark` behave as before
- [x] `dm Temp` (fish and zsh) `cd`s without opening the TUI; `dmf Temp` opens Finder
- [x] `cargo test`, `cargo clippy` clean
- [x] `just bench --compare` within Phase 12 budgets

### Phase 14 — To-Do Checklist

- [x] `T-156` Implement `Config::find` and `LookupError`
- [x] `T-157` Add positional `name` with `args_conflicts_with_subcommands`
- [x] `T-158` Dispatch name lookup in `main()` (stdout path / stderr error)
- [x] `T-159` Write `find_*` tests (6)
- [x] `T-160` Write clap parse tests (3)
- [x] `T-161` Bump version to `0.2.0`
- [x] `T-162` Update README, `AGENTS.md`, `docs/architecture.md`
- [x] `T-163` Run `just bench --compare` against baseline; check budgets
- [x] `T-164` Run `cargo test`, `cargo clippy`, `cargo fmt`

---

## Phase 15: Shell Completion (zsh, fish)

### Approach: hand-written scripts + hidden helper subcommand

Two options were considered:

| | clap_complete dynamic (`CompleteEnv`) | Hand-written scripts |
|---|---|---|
| Bookmark-name values | Yes, via `ArgValueCandidates` | Yes, via helper subcommand |
| Stability | Behind `unstable-dynamic` since 2022; tracking issue [clap#3166](https://github.com/clap-rs/clap/issues/3166) still open; docs warn the script↔binary interface may change and recommend regenerating on every shell start | Fixed interface we own |
| Completing `dm` / `dmf` wrappers | zsh needs `compdef` against clap's internal function name | Native: `#compdef dirmark dm dmf`; fish per-command files |
| New dependency | `clap_complete`, pinned exactly | None |
| Size | ~10 lines Rust + a line per shell rc | ~30 lines zsh, ~10 lines fish |

**Recommendation: hand-written.** The CLI has two subcommands and one
positional; the parser-in-shell problem clap's dynamic engine solves
doesn't exist at this size. Revisit if the CLI grows flags with values.

### Helper subcommand

`dirmark complete-names` (hidden via `#[command(hide = true)]`) prints one
line per bookmark: `<name>\t<description or path>`.

- Tab-separated because fish consumes `value\tdescription` natively
- Falls back to the path when there's no description, so the hint is
  never blank
- Silent on error (bad config → no output, exit 0) — a completion
  helper must never print errors into the user's prompt
- Not `dirmark list --plain`: keeps a user-facing command free of a
  machine format we may need to change

### Steps

15.1. Add hidden `CompleteNames` subcommand; implement
      `completion_lines(&Config) -> Vec<String>` as a plain function so
      it's unit-testable

15.2. Tests:
      - `completion_line_uses_description`
      - `completion_line_falls_back_to_path`
      - `completion_line_strips_tabs_and_newlines` — a description
        containing `\t` or `\n` must not break the line format (replace
        with a space)

15.3. **zsh** — `shell/_dirmark`, `#compdef dirmark dm dmf`:
      - Read helper output with `${(f)"$(dirmark complete-names 2>/dev/null)"}`
      - Split each line on tab; escape `:` in names as `\:` for `_describe`
        (no current names contain `:`, but `&` and spaces do — `_describe`
        handles those)
      - `dirmark` and `dm`: offer subcommands `edit`, `list` plus names
      - `dmf`: names only (`dmf edit` would capture the editor's stdout)
      - Only complete the first argument
      - Pass `-M 'm:{a-zA-Z}={A-Za-z}'` to the names `_describe` call so
        `dm obs<Tab>` finds "Obsidian main vault" without user zstyle.
        Scoped to bookmark names only; harmless alongside a global
        `matcher-list` (the user's `~/.zshrc` already sets one)

15.4. **fish** — three files:
      - `shell/completions/dirmark.fish`: `complete -c dirmark -f`;
        `edit`/`list` with descriptions; names via
        `-a "(command dirmark complete-names 2>/dev/null)"`, all gated on
        `__fish_is_first_arg`
      - `shell/completions/dm.fish`: `complete -c dm -w dirmark`, so `dm`
        inherits `dirmark`'s completions. Preferred over `--wraps` on the
        function, which fish only sees once the function file has loaded
      - `shell/completions/dmf.fish`: names only

      Completions must go in `completions/`, not inside the function files:
      fish loads a function file only when the function first runs, not at
      Tab time.

15.5. justfile:
      - Extend `install-fish` to also copy `shell/completions/*.fish` to
        `~/.config/fish/completions/`
      - New `install-zsh`: copy `shell/_dirmark` to
        `~/.local/share/zsh/site-functions/` (already on this machine's
        `$fpath`; README must say to add it to `fpath` before `compinit`
        elsewhere)
      - New `lint-shell`: `zsh -n shell/_dirmark`, then `fish --no-execute`
        on each fish file in a loop (fish treats extra arguments as the
        script's argv, so one call checks only the first file)

15.6. README: completion section for both shells. For zsh, note that a
      stale `~/.zcompdump` can hide a newly installed function — restart
      the shell, and delete the dump if completion still doesn't appear

15.7. Update project `AGENTS.md` structure tree and `docs/architecture.md`

### Verification

- [x] zsh: `dm <Tab>` lists `edit`, `list` and all bookmark names with descriptions
- [x] zsh: `dm Obs<Tab>` → `dm Obsidian\ main\ vault`; Enter `cd`s
- [x] zsh: `dm Ref<Tab>` offers "Ref & Manual" and "Ref Tools"; selecting one inserts correctly escaped text
- [x] zsh: `dmf <Tab>` lists names only
- [x] zsh: `dm obs<Tab>` completes "Obsidian main vault" in `zsh -f` (no user zstyle)
- [x] fish: same four checks
- [x] Second argument (`dm Temp <Tab>`) offers nothing
- [x] Broken TOML → Tab offers subcommands only, no error text in prompt
- [x] Editing `~/dirmark.toml` is reflected on the next Tab without reloading the shell
- [x] `just lint-shell`, `cargo test`, `cargo clippy` clean
- [x] `just bench --compare` within Phase 12 budgets

### Phase 15 — To-Do Checklist

- [x] `T-165` Add hidden `complete-names` subcommand + `completion_lines()`
- [x] `T-166` Write completion-line tests (3)
- [x] `T-167` Write `shell/_dirmark` (zsh; `dirmark`, `dm`, `dmf`)
- [x] `T-168` Write `shell/completions/dirmark.fish`
- [x] `T-169` Write `shell/completions/dm.fish` (explicit; see post-review changes)
- [x] `T-170` Write `shell/completions/dmf.fish`
- [x] `T-171` justfile: extend `install-fish`, add `install-zsh`, `lint-shell`
- [x] `T-172` README completion section (both shells)
- [x] `T-173` Update `AGENTS.md` tree and `docs/architecture.md`
- [x] `T-174` Manual verification in real zsh and fish sessions
- [x] `T-175` Run `just bench --compare` against baseline; check budgets
- [x] `T-176` Run `cargo test`, `cargo clippy`, `cargo fmt`, `just lint-shell`

---

---

## Post-Review Changes (xhigh `/code-review`, 2026-11-18)

Fixed:

- `shell/completions/dm.fish` no longer uses `complete -w dirmark`, which
  offered `-h`/`-V` that `dm` would capture and `cd` into. `dm` (fish and the
  README zsh version) now passes `help` and `-*` through like `edit`/`list`
- `complete-names` omits names `dirmark <name>` can't reach: subcommand names
  (`reserved_names()`, from the clap definition, including `help` and
  `complete-names`) and names starting with `-`
- zsh `_dirmark` escapes backslashes before colons for `_describe`
- `expand_tilde` expands only `~` and `~/…`; `~user/…` was being joined onto
  `$HOME` (older bug, now exposed through direct lookup)
- `complete-names` uses new `config::read_config()` (single read, `Ok(None)`
  when missing) — removes the exists-then-load race that could create a
  default config mid-save; `load_config_from` now builds on it
- Path output uses `writeln!` and ignores a closed stdout instead of panicking
  (`dirmark Temp | true`)
- A description that is blank after control-character replacement falls back
  to the path
- `just bench` passes arguments with `[positional-arguments]` so quoted values
  survive
- `Config::find` simplified to one pass; README and architecture list every
  unreachable name

Not changed:

- Subcommand names are still listed in `_dirmark`, `dirmark.fish`, `dm.fish`
  and `main.rs`. Generating them from the binary would complicate the scripts
  for a two-subcommand CLI; revisit if subcommands grow
- New test names (`deserialise_with_description`, …) keep the existing
  `-ise` identifiers for consistency; new prose uses Oxford `-ize`

### Second review round (xhigh, on the fixed code)

Fixed:

- `dm` passed every `-*` argument through, which swallowed `dm -- <name>`, the
  escape for names like `list` or `-x`. Now it passes only `edit`, `list`,
  `help`, `-h`, `--help`, `-V`, `--version`; `dmf` (fish and README zsh) does
  the same
- `list` panicked on a closed pipe (SIGABRT with `panic = "abort"`). All stdout
  goes through `emit()`: quiet on `BrokenPipe`, exit 1 on other write errors.
  Writes to an already-closed stdout (`>&-`) still exit 0 — Rust's `Stdout`
  swallows EBADF
- `generate_default_config` uses `create_new`, so a file that appears between
  the read and the create is read, not truncated
- Lookup reads with `read_config()`, so a miss on a fresh install creates no
  file; a `NotFound` near a subcommand suggests it (`dirmark lst` → `list`)
- Duplicate bookmark names are offered once (lookup always picks the first)
- zsh: backslashes in hints escaped too (verified: `_describe` strips them)
- `complete-names` builds its output and writes it once
- `bench.sh --compare` tolerates a missing `fish-true` row
- Docs: `--` escape documented; zsh case-insensitive matching is ASCII only
  (verified: neither `m:{a-zA-Z}={A-Za-z}` nor `[:lower:]`/`[:upper:]` classes
  fold `ä`/`Ä` in zsh's matcher)

Not changed:

- `subcommand_names()` builds a second clap `Command` per Tab — within the
  1 ms budget, not worth restructuring parsing
- Writing the path to a wrapper-named fd/file so wrappers needn't know
  subcommand names: a bigger design change; revisit if subcommands grow

