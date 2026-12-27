//! End-to-end tests of the binary and the `dm`/`dmf` shell wrappers.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_dirmark");
const REPO: &str = env!("CARGO_MANIFEST_DIR");

/// A fresh, empty directory for one test, inside Cargo's target directory.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn dirmark(config: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .env("DIRMARK_FILE", config)
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn default_config_is_created_through_dangling_symlink() {
    let dir = scratch("dangling-symlink");
    fs::create_dir(dir.join("dotfiles")).unwrap();
    // Two hops, the second relative to the first link's own directory
    let link = dir.join("link.toml");
    symlink("dotfiles/hop.toml", &link).unwrap();
    symlink("real.toml", dir.join("dotfiles/hop.toml")).unwrap();

    let out = dirmark(&link, &["list"]);

    assert!(out.status.success(), "{out:?}");
    assert!(stdout(&out).contains("Downloads"), "{out:?}");
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    let real = fs::read_to_string(dir.join("dotfiles/real.toml")).unwrap();
    assert!(real.starts_with("# dirmark bookmarks"));
}

#[test]
fn dangling_symlink_into_missing_directory_names_the_target() {
    let dir = scratch("dangling-symlink-no-dir");
    let link = dir.join("link.toml");
    symlink("missing/real.toml", &link).unwrap();

    let out = dirmark(&link, &["list"]);

    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("missing/real.toml"), "{err}");
    // The link may point into a repo that isn't cloned yet: don't create it
    assert!(!dir.join("missing").exists());
}

#[test]
fn failed_default_config_write_leaves_no_file() {
    let dir = scratch("failed-write");
    let config = dir.join("dirmark.toml");

    // A zero file-size limit stands in for a full disk: the file can be
    // created, but not written
    let out = Command::new("sh")
        .args(["-c", "trap '' XFSZ; ulimit -f 0; exec \"$0\" list", BIN])
        .env("DIRMARK_FILE", &config)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("Failed to write config file"), "{err}");
    assert!(!config.exists());

    // Once there's room, the default is created as usual
    let out = dirmark(&config, &["list"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stdout(&out).contains("Downloads"), "{out:?}");
}

/// Each available shell with a script defining `dm` and `dmf`. The bash/zsh
/// definitions come from the README, so what users paste is what's tested.
fn shells() -> Vec<(&'static str, Vec<&'static str>, String)> {
    let readme = fs::read_to_string(format!("{REPO}/README.md")).unwrap();
    let start = readme.find("dm() {").expect("dm() in README");
    let len = readme[start..].find("\n```").expect("end of code block");
    let posix = format!("set -u\n{}\n", &readme[start..start + len]);
    let fish = format!("source '{REPO}/shell/dm.fish'\nsource '{REPO}/shell/dmf.fish'\n");

    [
        ("bash", vec!["--norc", "-c"], posix.clone()),
        ("zsh", vec!["-f", "-c"], posix),
        ("fish", vec!["--no-config", "-c"], fish),
    ]
    .into_iter()
    .filter(|(shell, ..)| {
        let found = Command::new(shell).arg("--version").output().is_ok();
        if !found {
            eprintln!("{shell} not found; skipped");
        }
        found
    })
    .collect()
}

#[test]
fn wrappers_capture_paths_only() {
    let dir = scratch("wrappers").canonicalize().unwrap();
    let target = dir.join("target dir");
    let bin = dir.join("bin");
    fs::create_dir(&target).unwrap();
    fs::create_dir(&bin).unwrap();
    symlink(BIN, bin.join("dirmark")).unwrap();
    // Stands in for macOS `open`, so `dmf` doesn't launch Finder
    let open = bin.join("open");
    fs::write(&open, "#!/bin/sh\necho \"opened $1\"\n").unwrap();
    fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();

    let config = dir.join("dirmark.toml");
    let entry = |name: &str| format!("[[bookmarks]]\nname = \"{name}\"\npath = {target:?}\n");
    fs::write(&config, entry("My Temp") + &entry("list") + &entry("-x")).unwrap();
    let empty = dir.join("empty.toml");
    fs::write(&empty, "bookmarks = []\n").unwrap();

    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let version = format!("dirmark {}\n", env!("CARGO_PKG_VERSION"));
    let here = format!("{}\n", dir.display());
    let there = format!("{}\n", target.display());
    let opened = format!("opened {there}");

    for (shell, flags, functions) in shells() {
        let run = |config: &Path, script: &str| {
            Command::new(shell)
                .args(&flags)
                .arg(format!("{functions}{script}"))
                .current_dir(&dir)
                .env("DIRMARK_FILE", config)
                .env("PATH", &path)
                .output()
                .unwrap()
        };

        // An option after the name is passed through, not captured
        for wrapper in ["dm", "dmf"] {
            for args in ["-V", "'My Temp' -V", "'My Temp' --version"] {
                let out = run(&config, &format!("{wrapper} {args}; pwd"));
                let want = format!("{version}{here}");
                assert_eq!(stdout(&out), want, "{shell}: {wrapper} {args}: {out:?}");
                assert!(out.stderr.is_empty(), "{shell}: {wrapper} {args}: {out:?}");
            }
            let out = run(&config, &format!("{wrapper} 'My Temp' --help"));
            assert!(stdout(&out).contains("Usage:"), "{shell}: {out:?}");
            assert!(out.stderr.is_empty(), "{shell}: {out:?}");

            let out = run(&config, &format!("{wrapper} list"));
            assert!(stdout(&out).starts_with("1. My Temp"), "{shell}: {out:?}");

            // No arguments: reaches dirmark, and its failure is passed on
            let out = run(&empty, wrapper);
            assert_eq!(out.status.code(), Some(1), "{shell}: {out:?}");
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(err.starts_with("No bookmarks"), "{shell}: {err}");
        }

        // Names are captured, including those only reachable after `--`
        for args in ["'My Temp'", "-- 'My Temp'", "-- list", "-- -x"] {
            let out = run(&config, &format!("dm {args}; pwd"));
            assert_eq!(stdout(&out), there, "{shell}: dm {args}: {out:?}");
            let out = run(&config, &format!("dmf {args}"));
            assert_eq!(stdout(&out), opened, "{shell}: dmf {args}: {out:?}");
        }
    }
}
