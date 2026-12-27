//! End-to-end tests of the binary.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_dirmark");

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
