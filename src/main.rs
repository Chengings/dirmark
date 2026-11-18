mod complete;
mod config;
mod tui;
mod types;

use std::io::Write;

use clap::{CommandFactory, Parser, Subcommand};

use types::LookupError;

/// A lightweight CLI tool for managing directory bookmarks.
#[derive(Parser)]
#[command(name = "dirmark", version, args_conflicts_with_subcommands = true)]
struct Cli {
    /// Bookmark name: print its path without opening the TUI
    /// (exact match, or case-insensitive if unambiguous)
    name: Option<String>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Open the config file in your editor
    Edit,
    /// List all bookmarks without launching the TUI
    List,
    /// Print `name<TAB>hint` lines for the shell completion scripts
    #[command(hide = true)]
    CompleteNames,
}

/// Subcommand names (and aliases) as clap sees them, including its built-in
/// `help`. With `include_hidden`, these are exactly the words a bookmark name
/// can't be: clap routes them to the subcommand.
fn subcommand_names(include_hidden: bool) -> Vec<String> {
    let mut cmd = Cli::command();
    cmd.build();
    cmd.get_subcommands()
        .filter(|s| include_hidden || !s.is_hide_set())
        .flat_map(|s| std::iter::once(s.get_name()).chain(s.get_all_aliases()))
        .map(str::to_string)
        .collect()
}

/// A visible subcommand with the same first letter and within two edits of
/// `name`, to keep a typo like `dirmark lst` pointing at `list` now that
/// unknown words are bookmark names. The first-letter rule stops a missed
/// bookmark such as `temp` from suggesting `help`.
fn similar_subcommand(name: &str) -> Option<String> {
    let name = name.to_lowercase();
    subcommand_names(false)
        .into_iter()
        .find(|sub| sub.chars().next() == name.chars().next() && edit_distance(&name, sub) <= 2)
}

/// Levenshtein distance over chars.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitute = prev[j] + usize::from(ca != *cb);
            cur.push(substitute.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("dirmark: {msg}");
    std::process::exit(1);
}

/// Write to stdout. A closed pipe (`dirmark list | head -1`) means the reader
/// has gone, so stop quietly; any other write error exits 1, so a wrapper
/// never mistakes a failed write for a selected path.
fn emit(text: &str) {
    let mut out = std::io::stdout().lock();
    if let Err(e) = out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        if e.kind() != std::io::ErrorKind::BrokenPipe {
            fail(format_args!("failed to write output: {e}"));
        }
    }
}

/// `dirmark <name>`: same stdout contract as the TUI, so the shell wrappers
/// work unchanged. Never creates a config file just to report a miss.
fn lookup(name: &str) {
    let path = config::config_path().unwrap_or_else(|e| fail(e));
    let cfg = match config::read_config(&path) {
        Ok(Some(c)) => c,
        Ok(None) => fail(format_args!(
            "no bookmark named '{name}' (no config file at {}; run 'dirmark edit' to create one)",
            path.display()
        )),
        Err(e) => fail(e),
    };

    match cfg.find(name) {
        Ok(bm) => emit(&format!("{}\n", config::expand_tilde(&bm.path))),
        Err(e @ LookupError::NotFound(_)) => match similar_subcommand(name) {
            Some(sub) => fail(format_args!("{e} (did you mean the '{sub}' subcommand?)")),
            None => fail(e),
        },
        Err(e) => fail(e),
    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        None => {
            if let Some(name) = cli.name {
                lookup(&name);
                return;
            }

            let config = match config::load_config() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("dirmark: {e}");
                    std::process::exit(1);
                }
            };

            match tui::run_tui(config.bookmarks) {
                Ok(Some(path)) => emit(&format!("{path}\n")),
                Ok(None) => {
                    std::process::exit(1);
                }
                Err(e) => {
                    eprintln!("dirmark: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some(Command::Edit) => {
            let path = match config::config_path() {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("dirmark: {e}");
                    std::process::exit(1);
                }
            };

            // Generate default config if missing
            if !path.exists() {
                if let Err(e) = config::generate_default_config(&path) {
                    eprintln!("dirmark: {e}");
                    std::process::exit(1);
                }
            }

            let editor = std::env::var("VISUAL")
                .or_else(|_| std::env::var("EDITOR"))
                .unwrap_or_else(|_| "vi".to_string());

            let status = std::process::Command::new(&editor)
                .arg(&path)
                .stdin(std::process::Stdio::inherit())
                .stdout(std::process::Stdio::inherit())
                .stderr(std::process::Stdio::inherit())
                .status();

            match status {
                Ok(s) => std::process::exit(s.code().unwrap_or(1)),
                Err(e) => {
                    eprintln!("dirmark: failed to launch editor '{editor}': {e}");
                    std::process::exit(1);
                }
            }
        }
        Some(Command::List) => {
            let cfg = match config::load_config() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("dirmark: {e}");
                    std::process::exit(1);
                }
            };

            if cfg.bookmarks.is_empty() {
                return;
            }

            // Find longest name for column alignment
            let max_name_len = cfg
                .bookmarks
                .iter()
                .map(|b| b.name.len())
                .max()
                .unwrap_or(0);

            let listing: String = cfg
                .bookmarks
                .iter()
                .enumerate()
                .map(|(i, bm)| {
                    format!(
                        "{}. {:width$}  {}\n",
                        i + 1,
                        bm.name,
                        bm.path,
                        width = max_name_len
                    )
                })
                .collect();
            emit(&listing);
        }
        Some(Command::CompleteNames) => {
            // Runs on every Tab: never create a config file, never print
            // errors into the user's prompt, always exit 0
            let Ok(path) = config::config_path() else {
                return;
            };
            let Ok(Some(cfg)) = config::read_config(&path) else {
                return;
            };
            // One write: stdout is line-buffered, and this runs per keypress
            let text: String = complete::completion_lines(&cfg, &subcommand_names(true))
                .into_iter()
                .map(|line| line + "\n")
                .collect();
            let _ = std::io::stdout().lock().write_all(text.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parse_subcommand_not_name() {
        let cli = Cli::try_parse_from(["dirmark", "list"]).unwrap();
        assert!(matches!(cli.command, Some(Command::List)));
        assert_eq!(cli.name, None);
    }

    #[test]
    fn parse_name() {
        let cli = Cli::try_parse_from(["dirmark", "Obsidian main vault"]).unwrap();
        assert!(cli.command.is_none());
        assert_eq!(cli.name.as_deref(), Some("Obsidian main vault"));
    }

    #[test]
    fn parse_bare() {
        let cli = Cli::try_parse_from(["dirmark"]).unwrap();
        assert!(cli.command.is_none());
        assert_eq!(cli.name, None);
    }

    #[test]
    fn parse_hidden_complete_names() {
        let cli = Cli::try_parse_from(["dirmark", "complete-names"]).unwrap();
        assert!(matches!(cli.command, Some(Command::CompleteNames)));
    }

    #[test]
    fn subcommand_names_cover_all_subcommands() {
        let names = subcommand_names(true);
        for n in ["edit", "list", "help", "complete-names"] {
            assert!(names.iter().any(|r| r == n), "missing {n} in {names:?}");
        }
        assert!(!subcommand_names(false)
            .iter()
            .any(|n| n == "complete-names"));
    }

    #[test]
    fn edit_distance_basics() {
        assert_eq!(edit_distance("list", "list"), 0);
        assert_eq!(edit_distance("lst", "list"), 1);
        assert_eq!(edit_distance("edti", "edit"), 2);
        assert_eq!(edit_distance("", "edit"), 4);
    }

    #[test]
    fn similar_subcommand_hints_typos_only() {
        assert_eq!(similar_subcommand("lst").as_deref(), Some("list"));
        assert_eq!(similar_subcommand("EDTI").as_deref(), Some("edit"));
        assert_eq!(similar_subcommand("Obsidian main vault"), None);
        assert_eq!(similar_subcommand("temp"), None);
        assert_eq!(similar_subcommand("complete-name"), None);
    }

    #[test]
    fn parse_rejects_name_and_subcommand() {
        assert!(Cli::try_parse_from(["dirmark", "Temp", "list"]).is_err());
    }
}
