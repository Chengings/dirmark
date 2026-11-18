mod config;
mod tui;
mod types;

use std::io::Write;

use clap::{Parser, Subcommand};

/// A lightweight CLI tool for managing directory bookmarks.
#[derive(Parser)]
#[command(name = "dirmark", version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Open the config file in your editor
    Edit,
    /// List all bookmarks without launching the TUI
    List,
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

fn main() {
    let cli = Cli::parse();

    match cli.command {
        None => {
            // TUI flow — Phase 4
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
    }
}
