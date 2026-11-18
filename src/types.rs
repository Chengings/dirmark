use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct Bookmark {
    pub name: String,
    pub path: String,
    /// Free-text note on what the directory is for. Read by agents and shown
    /// in shell completion; not used by the TUI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    pub bookmarks: Vec<Bookmark>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialise_valid_toml() {
        let toml_str = r#"
[[bookmarks]]
name = "dotfiles"
path = "~/dotfiles"

[[bookmarks]]
name = "work api"
path = "~/dev/work/api"
"#;
        let config: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(config.bookmarks.len(), 2);
        assert_eq!(config.bookmarks[0].name, "dotfiles");
        assert_eq!(config.bookmarks[0].path, "~/dotfiles");
        assert_eq!(config.bookmarks[1].name, "work api");
        assert_eq!(config.bookmarks[1].path, "~/dev/work/api");
    }

    #[test]
    fn deserialise_empty_bookmarks() {
        let toml_str = "bookmarks = []\n";
        let config: Config = toml::from_str(toml_str).unwrap();
        assert!(config.bookmarks.is_empty());
    }

    #[test]
    fn serialise_deserialise_roundtrip() {
        let config = Config {
            bookmarks: vec![
                Bookmark {
                    name: "Downloads".to_string(),
                    path: "~/Downloads".to_string(),
                    description: Some("Browser downloads".to_string()),
                },
                Bookmark {
                    name: "Temp".to_string(),
                    path: "/tmp".to_string(),
                    description: None,
                },
            ],
        };
        let toml_str = toml::to_string(&config).unwrap();
        // Only the bookmark that has a description emits the key
        assert_eq!(toml_str.matches("description").count(), 1);
        let parsed: Config = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.bookmarks.len(), 2);
        assert_eq!(parsed.bookmarks[0].name, "Downloads");
        assert_eq!(parsed.bookmarks[0].path, "~/Downloads");
        assert_eq!(
            parsed.bookmarks[0].description.as_deref(),
            Some("Browser downloads")
        );
        assert_eq!(parsed.bookmarks[1].name, "Temp");
        assert_eq!(parsed.bookmarks[1].path, "/tmp");
        assert_eq!(parsed.bookmarks[1].description, None);
    }

    #[test]
    fn deserialise_with_description() {
        let toml_str = r#"
[[bookmarks]]
name = "vault"
path = "~/notes"
description = "Main notes vault"
"#;
        let config: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(
            config.bookmarks[0].description.as_deref(),
            Some("Main notes vault")
        );
    }

    #[test]
    fn deserialise_without_description() {
        let toml_str = r#"
[[bookmarks]]
name = "vault"
path = "~/notes"
"#;
        let config: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(config.bookmarks[0].description, None);
    }
}
