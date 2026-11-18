//! Machine-readable bookmark list for the shell completion scripts in
//! `shell/`. Output format is `<name>\t<hint>` per line, where the hint is
//! the description, or the path when there is none. fish reads this format
//! natively; the zsh script splits on the tab.

use std::collections::HashSet;

use crate::types::Config;

/// One completion line per bookmark that `dirmark <name>` can reach.
///
/// Skipped:
/// - names in `reserved` (subcommands win over bookmark names in parsing)
/// - names starting with `-` (clap would parse them as flags)
/// - repeats of a name already listed (lookup resolves to the first)
/// - names containing a control character (tab, newline, …): the line
///   format can't carry them, and a sanitized name wouldn't match on lookup
///
/// Control characters in the hint become spaces; a hint left blank falls
/// back to the path.
pub fn completion_lines(config: &Config, reserved: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    config
        .bookmarks
        .iter()
        // Duplicate names: lookup always picks the first, so only offer it
        .filter(|bm| seen.insert(bm.name.as_str()))
        .filter(|bm| {
            !bm.name.is_empty()
                && !bm.name.starts_with('-')
                && !bm.name.chars().any(char::is_control)
                && !reserved.contains(&bm.name)
        })
        .map(|bm| {
            let hint = bm
                .description
                .as_deref()
                .map(sanitize)
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| sanitize(&bm.path));
            format!("{}\t{hint}", bm.name)
        })
        .collect()
}

fn sanitize(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cleaned.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Bookmark;

    fn bm(name: &str, path: &str, description: Option<&str>) -> Bookmark {
        Bookmark {
            name: name.to_string(),
            path: path.to_string(),
            description: description.map(str::to_string),
        }
    }

    fn lines(bookmarks: Vec<Bookmark>) -> Vec<String> {
        completion_lines(&Config { bookmarks }, &[])
    }

    #[test]
    fn completion_line_uses_description() {
        assert_eq!(
            lines(vec![bm(
                "Obsidian main vault",
                "~/notes",
                Some("Main vault")
            )]),
            vec!["Obsidian main vault\tMain vault"]
        );
    }

    #[test]
    fn completion_line_falls_back_to_path() {
        assert_eq!(
            lines(vec![
                bm("Temp", "/tmp", None),
                bm("Blank", "~/blank", Some("   ")),
            ]),
            vec!["Temp\t/tmp", "Blank\t~/blank"]
        );
    }

    #[test]
    fn completion_line_strips_tabs_and_newlines() {
        assert_eq!(
            lines(vec![bm(
                "Ref & Manual",
                "~/ref",
                Some("PDFs\tand\nmanuals\r")
            )]),
            vec!["Ref & Manual\tPDFs and manuals"]
        );
    }

    #[test]
    fn completion_line_blank_after_sanitizing_falls_back_to_path() {
        assert_eq!(
            lines(vec![bm("bel", "/tmp/bel", Some("\u{7}"))]),
            vec!["bel\t/tmp/bel"]
        );
    }

    #[test]
    fn completion_skips_reserved_and_dash_names() {
        let config = Config {
            bookmarks: vec![
                bm("list", "/a", None),
                bm("-scratch", "/b", None),
                bm("ok", "/c", None),
            ],
        };
        assert_eq!(
            completion_lines(&config, &["list".to_string()]),
            vec!["ok\t/c"]
        );
    }

    #[test]
    fn completion_lists_duplicate_name_once() {
        assert_eq!(
            lines(vec![
                bm("Temp", "/tmp", None),
                bm("Temp", "~/scratch", None)
            ]),
            vec!["Temp\t/tmp"]
        );
    }

    #[test]
    fn completion_skips_uncompletable_names() {
        assert_eq!(
            lines(vec![
                bm("bad\tname", "/a", None),
                bm("", "/b", None),
                bm("ok", "/c", None),
            ]),
            vec!["ok\t/c"]
        );
    }
}
