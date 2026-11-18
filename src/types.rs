use std::fmt;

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

#[derive(Debug, PartialEq, Eq)]
pub enum LookupError {
    NotFound(String),
    Ambiguous {
        query: String,
        candidates: Vec<String>,
    },
}

impl fmt::Display for LookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(query) => write!(f, "no bookmark named '{query}'"),
            Self::Ambiguous { query, candidates } => write!(
                f,
                "'{query}' matches several bookmarks (case-insensitive): {}",
                candidates
                    .iter()
                    .map(|c| format!("'{c}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

impl std::error::Error for LookupError {}

impl Config {
    /// Find a bookmark by name.
    ///
    /// An exact match wins; otherwise a case-insensitive match is accepted
    /// when only one distinct name fits. Duplicate names resolve to the first
    /// in file order, as in the TUI. No prefix or fuzzy matching: a wrong
    /// guess would `cd` somewhere unintended.
    pub fn find(&self, name: &str) -> Result<&Bookmark, LookupError> {
        if let Some(bm) = self.bookmarks.iter().find(|b| b.name == name) {
            return Ok(bm);
        }

        let query = name.to_lowercase();
        let mut matches = self
            .bookmarks
            .iter()
            .filter(|b| b.name.to_lowercase() == query);

        let Some(first) = matches.next() else {
            return Err(LookupError::NotFound(name.to_string()));
        };

        // Only build the candidate list when a different name also matches
        let mut candidates: Vec<String> = Vec::new();
        for bm in matches.filter(|b| b.name != first.name) {
            if candidates.is_empty() {
                candidates.push(first.name.clone());
            }
            if !candidates.contains(&bm.name) {
                candidates.push(bm.name.clone());
            }
        }

        if candidates.is_empty() {
            Ok(first)
        } else {
            Err(LookupError::Ambiguous {
                query: name.to_string(),
                candidates,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_of(names: &[&str]) -> Config {
        Config {
            bookmarks: names
                .iter()
                .enumerate()
                .map(|(i, n)| Bookmark {
                    name: n.to_string(),
                    path: format!("/dir/{i}"),
                    description: None,
                })
                .collect(),
        }
    }

    #[test]
    fn find_exact_match() {
        let cfg = config_of(&["Temp", "Projects"]);
        assert_eq!(cfg.find("Projects").unwrap().path, "/dir/1");
    }

    #[test]
    fn find_case_insensitive_unique() {
        let cfg = config_of(&["Temp", "LaunchAgents"]);
        assert_eq!(cfg.find("launchagents").unwrap().name, "LaunchAgents");
    }

    #[test]
    fn find_prefers_exact_over_case_insensitive() {
        let cfg = config_of(&["Tabs", "tabs"]);
        assert_eq!(cfg.find("tabs").unwrap().path, "/dir/1");
        assert_eq!(cfg.find("Tabs").unwrap().path, "/dir/0");
    }

    #[test]
    fn find_ambiguous() {
        let cfg = config_of(&["Tabs", "tabs", "Other"]);
        assert_eq!(
            cfg.find("TABS").unwrap_err(),
            LookupError::Ambiguous {
                query: "TABS".to_string(),
                candidates: vec!["Tabs".to_string(), "tabs".to_string()],
            }
        );
    }

    #[test]
    fn find_not_found() {
        let cfg = config_of(&["Temp"]);
        assert_eq!(
            cfg.find("nope").unwrap_err(),
            LookupError::NotFound("nope".to_string())
        );
        assert!(config_of(&[]).find("Temp").is_err());
    }

    #[test]
    fn find_name_with_spaces() {
        let cfg = config_of(&["Ref & Manual", "Obsidian main vault"]);
        assert_eq!(cfg.find("Obsidian main vault").unwrap().path, "/dir/1");
        assert_eq!(cfg.find("obsidian MAIN vault").unwrap().path, "/dir/1");
    }

    #[test]
    fn find_duplicate_names_first_wins() {
        let cfg = config_of(&["Temp", "Temp"]);
        assert_eq!(cfg.find("Temp").unwrap().path, "/dir/0");
        // Same name twice is one candidate, not an ambiguity
        assert_eq!(cfg.find("temp").unwrap().path, "/dir/0");
    }

    #[test]
    fn lookup_error_messages() {
        assert_eq!(
            LookupError::NotFound("x".into()).to_string(),
            "no bookmark named 'x'"
        );
        let amb = LookupError::Ambiguous {
            query: "TABS".into(),
            candidates: vec!["Tabs".into(), "tabs".into()],
        };
        assert_eq!(
            amb.to_string(),
            "'TABS' matches several bookmarks (case-insensitive): 'Tabs', 'tabs'"
        );
    }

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
