use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::types::{Bookmark, Config};

/// Resolve the config file path.
///
/// Priority (highest to lowest):
/// 1. `DIRMARK_FILE` env var (explicit override)
/// 2. `~/dirmark.toml` (convenience shortcut, if it exists)
/// 3. `~/.config/dirmark/bookmarks.toml` (XDG standard, default for new installs)
pub fn config_path() -> Result<PathBuf, String> {
    // 1. Explicit env var override — always wins
    if let Ok(val) = env::var("DIRMARK_FILE") {
        if !val.is_empty() {
            return Ok(PathBuf::from(val));
        }
    }

    let home = dirs::home_dir().ok_or("Could not determine home directory")?;

    // 2. Legacy home-dir shortcut — use if it exists
    let home_config = home.join("dirmark.toml");
    if home_config.exists() {
        return Ok(home_config);
    }

    // 3. XDG standard (default for new installs)
    Ok(home.join(".config/dirmark/bookmarks.toml"))
}

/// Expand a leading `~` or `~/` to the home directory. `~user` forms are
/// left untouched: resolving another user's home isn't supported.
pub fn expand_tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix('~') {
        if rest.is_empty() || rest.starts_with('/') {
            if let Some(home) = dirs::home_dir() {
                return format!("{}{rest}", home.display());
            }
        }
    }
    path.to_string()
}

/// Follow symlinks by hand, since `create_new` refuses to create a file
/// through a dangling one. Any other path is returned unchanged.
fn resolve_symlinks(path: &Path) -> PathBuf {
    let mut target = path.to_path_buf();
    // Bounded in case of a loop; opening the result then reports the error
    for _ in 0..40 {
        let Ok(next) = fs::read_link(&target) else {
            break;
        };
        // `join` keeps an absolute `next` as is
        target = target.parent().unwrap_or(Path::new("")).join(next);
    }
    target
}

pub fn generate_default_config(path: &Path) -> Result<Config, String> {
    let tmp_path = env::var("TMPDIR")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/tmp".to_string());

    let config = Config {
        bookmarks: vec![
            Bookmark {
                name: "Downloads".to_string(),
                path: "~/Downloads".to_string(),
                description: None,
            },
            Bookmark {
                name: "Temp".to_string(),
                path: tmp_path,
                description: None,
            },
        ],
    };

    let header = "# dirmark bookmarks\n\
                  # Edit this file to add, remove, or reorder your bookmarks.\n\
                  # Order in this file = display order = number shortcut.\n\
                  # Optional per-bookmark field:\n\
                  #   description = \"What this directory is for\"\n\n";

    let toml_body =
        toml::to_string(&config).map_err(|e| format!("Failed to serialise config: {e}"))?;
    let content = format!("{header}{toml_body}");

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create directory: {e}"))?;
    }

    // Only the link's own parent is created above: a missing directory at the
    // far end may be a repo that isn't cloned yet
    let target = resolve_symlinks(path);

    // create_new: if another process (an editor mid-save, a concurrent `dm`)
    // created the file since we looked, use theirs rather than truncate it
    let mut file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return read_config(path)?
                .ok_or_else(|| format!("{} vanished while being created", path.display()));
        }
        Err(e) => {
            return Err(format!(
                "Failed to create config file {}: {e}",
                target.display()
            ))
        }
    };
    if let Err(e) = file.write_all(content.as_bytes()) {
        // An empty or partial file would stop the default from being created
        // on the next run
        let _ = fs::remove_file(&target);
        return Err(format!("Failed to write config file: {e}"));
    }

    eprintln!("Created default config at {}", path.display());

    Ok(config)
}

/// Read and parse the config without side effects: `Ok(None)` if the file
/// doesn't exist. A single read, so there's no exists-then-read race.
pub fn read_config(path: &Path) -> Result<Option<Config>, String> {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Failed to read {}: {e}", path.display())),
    };

    toml::from_str(&content)
        .map(Some)
        .map_err(|e| format!("Failed to parse {}: {e}", path.display()))
}

/// Read the config, creating a default file first if it doesn't exist.
pub fn load_config_from(path: &Path) -> Result<Config, String> {
    match read_config(path)? {
        Some(config) => Ok(config),
        None => generate_default_config(path),
    }
}

pub fn load_config() -> Result<Config, String> {
    let path = config_path()?;
    load_config_from(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn expand_tilde_with_home() {
        let result = expand_tilde("~/foo");
        let home = dirs::home_dir().unwrap();
        assert_eq!(result, format!("{}/foo", home.display()));
    }

    #[test]
    fn expand_tilde_bare() {
        let home = dirs::home_dir().unwrap();
        assert_eq!(expand_tilde("~"), home.display().to_string());
    }

    #[test]
    fn expand_tilde_leaves_other_users_alone() {
        assert_eq!(expand_tilde("~bob/x"), "~bob/x");
    }

    #[test]
    fn read_config_missing_file_is_none_and_creates_nothing() {
        let dir = std::env::temp_dir().join("dirmark-test-read-missing");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("dirmark.toml");

        assert!(read_config(&path).unwrap().is_none());
        assert!(!path.exists());
        assert!(!dir.exists());
    }

    #[test]
    fn expand_tilde_absolute_path() {
        assert_eq!(expand_tilde("/usr/local/bin"), "/usr/local/bin");
    }

    #[test]
    fn expand_tilde_relative_path() {
        assert_eq!(expand_tilde("some/relative/path"), "some/relative/path");
    }

    #[test]
    fn config_path_resolution() {
        // Test env var override (highest priority)
        env::set_var("DIRMARK_FILE", "/tmp/custom-dirmark.toml");
        let path = config_path().unwrap();
        assert_eq!(path, PathBuf::from("/tmp/custom-dirmark.toml"));

        // Test fallback when env var is unset
        env::remove_var("DIRMARK_FILE");
        let path = config_path().unwrap();
        let home = dirs::home_dir().unwrap();
        // Returns ~/dirmark.toml if it exists, otherwise XDG path
        assert!(
            path == home.join("dirmark.toml")
                || path == home.join(".config/dirmark/bookmarks.toml"),
            "Unexpected path: {path:?}"
        );
    }

    #[test]
    fn generate_default_config_creates_valid_file() {
        let dir = std::env::temp_dir().join("dirmark-test-generate");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dirmark.toml");

        let config = generate_default_config(&path).unwrap();
        assert_eq!(config.bookmarks.len(), 2);
        assert_eq!(config.bookmarks[0].name, "Downloads");
        assert_eq!(config.bookmarks[0].path, "~/Downloads");
        assert_eq!(config.bookmarks[1].name, "Temp");

        // Verify file was written and is parseable
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.starts_with("# dirmark bookmarks"));
        // Header documents the optional field; the body doesn't emit it
        assert!(content.contains("#   description = "));
        assert!(!content.lines().any(|l| l.starts_with("description")));
        let parsed: Config = toml::from_str(
            content
                .lines()
                .filter(|l| !l.starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n")
                .as_str(),
        )
        .unwrap();
        assert_eq!(parsed.bookmarks.len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generate_default_config_keeps_existing_file() {
        let dir = std::env::temp_dir().join("dirmark-test-generate-existing");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dirmark.toml");
        let content = "[[bookmarks]]\nname = \"mine\"\npath = \"/m\"\n";
        fs::write(&path, content).unwrap();

        // Simulates the file appearing between the read and the create
        let config = generate_default_config(&path).unwrap();
        assert_eq!(config.bookmarks[0].name, "mine");
        assert_eq!(fs::read_to_string(&path).unwrap(), content);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_config_malformed_toml() {
        let dir = std::env::temp_dir().join("dirmark-test-malformed");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dirmark.toml");

        fs::write(&path, "this is not valid [[[ toml").unwrap();

        let result = load_config_from(&path);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("Failed to parse"), "Error was: {err}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_config_valid_file() {
        let dir = std::env::temp_dir().join("dirmark-test-valid");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dirmark.toml");

        let content = r#"
[[bookmarks]]
name = "projects"
path = "~/Projects"
"#;
        fs::write(&path, content).unwrap();

        let config = load_config_from(&path).unwrap();
        assert_eq!(config.bookmarks.len(), 1);
        assert_eq!(config.bookmarks[0].name, "projects");
        assert_eq!(config.bookmarks[0].path, "~/Projects");

        let _ = fs::remove_dir_all(&dir);
    }
}
