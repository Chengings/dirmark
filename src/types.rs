use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct Bookmark {
    pub name: String,
    pub path: String,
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
                },
                Bookmark {
                    name: "Temp".to_string(),
                    path: "/tmp".to_string(),
                },
            ],
        };
        let toml_str = toml::to_string(&config).unwrap();
        let parsed: Config = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.bookmarks.len(), 2);
        assert_eq!(parsed.bookmarks[0].name, "Downloads");
        assert_eq!(parsed.bookmarks[0].path, "~/Downloads");
        assert_eq!(parsed.bookmarks[1].name, "Temp");
        assert_eq!(parsed.bookmarks[1].path, "/tmp");
    }
}
