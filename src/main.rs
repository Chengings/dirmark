mod config;
mod tui;
mod types;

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
                Ok(Some(path)) => {
                    println!("{path}");
                }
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

            for (i, bm) in cfg.bookmarks.iter().enumerate() {
                println!(
                    "{}. {:width$}  {}",
                    i + 1,
                    bm.name,
                    bm.path,
                    width = max_name_len
                );
            }
        }
    }
}
