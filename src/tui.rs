use std::io::{self, stderr};

use ratatui::{
    backend::CrosstermBackend,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Constraint, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame, Terminal,
};

use crate::config;
use crate::types::Bookmark;

struct App {
    bookmarks: Vec<Bookmark>,
    list_state: ListState,
    chosen: Option<String>,
    should_quit: bool,
    search_mode: bool,
    search_query: String,
    filtered_indices: Vec<usize>,
}

impl App {
    fn new(bookmarks: Vec<Bookmark>) -> Self {
        let filtered_indices: Vec<usize> = (0..bookmarks.len()).collect();
        let mut list_state = ListState::default();
        if !bookmarks.is_empty() {
            list_state.select(Some(0));
        }
        Self {
            bookmarks,
            list_state,
            chosen: None,
            should_quit: false,
            search_mode: false,
            search_query: String::new(),
            filtered_indices,
        }
    }

    fn selected(&self) -> usize {
        self.list_state.selected().unwrap_or(0)
    }

    fn update_filter(&mut self) {
        if self.search_query.is_empty() {
            self.filtered_indices = (0..self.bookmarks.len()).collect();
        } else {
            let query = self.search_query.to_lowercase();
            self.filtered_indices = self
                .bookmarks
                .iter()
                .enumerate()
                .filter(|(_, bm)| bm.name.to_lowercase().contains(&query))
                .map(|(i, _)| i)
                .collect();
        }
        if self.filtered_indices.is_empty() {
            self.list_state.select(None);
        } else {
            self.list_state.select(Some(0));
        }
    }

    fn move_up(&mut self) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let len = self.filtered_indices.len();
        let i = if self.selected() == 0 {
            len - 1
        } else {
            self.selected() - 1
        };
        self.list_state.select(Some(i));
    }

    fn move_down(&mut self) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let len = self.filtered_indices.len();
        let i = if self.selected() >= len - 1 {
            0
        } else {
            self.selected() + 1
        };
        self.list_state.select(Some(i));
    }

    fn confirm_selection(&mut self) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let real_idx = self.filtered_indices[self.selected()];
        let path = &self.bookmarks[real_idx].path;
        self.chosen = Some(config::expand_tilde(path));
        self.should_quit = true;
    }

    fn select_by_number(&mut self, n: usize) {
        let idx = n - 1; // 1-based to 0-based
        if idx < self.filtered_indices.len() {
            self.list_state.select(Some(idx));
            self.confirm_selection();
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        if self.bookmarks.is_empty() {
            let msg = Paragraph::new("No bookmarks. Run 'dirmark edit' to add some.")
                .block(Block::default().borders(Borders::ALL).title("dirmark"));
            frame.render_widget(msg, frame.area());
            return;
        }

        let constraints = if self.search_mode {
            vec![Constraint::Min(0), Constraint::Length(1)]
        } else {
            vec![Constraint::Min(0)]
        };
        let chunks = Layout::default()
            .constraints(constraints)
            .split(frame.area());

        if self.filtered_indices.is_empty() {
            let msg = Paragraph::new("No matching bookmarks")
                .block(Block::default().borders(Borders::ALL).title("dirmark"));
            frame.render_widget(msg, chunks[0]);
        } else {
            let items: Vec<ListItem> = self
                .filtered_indices
                .iter()
                .enumerate()
                .map(|(i, &real_idx)| {
                    let bm = &self.bookmarks[real_idx];
                    let number = if i < 9 {
                        format!("{}", i + 1)
                    } else {
                        " ".to_string()
                    };
                    let line = Line::from(vec![
                        Span::styled(
                            format!("[{number}] "),
                            Style::default().add_modifier(Modifier::DIM),
                        ),
                        Span::raw(&bm.name),
                        Span::styled(" — ", Style::default().add_modifier(Modifier::DIM)),
                        Span::styled(&bm.path, Style::default().add_modifier(Modifier::DIM)),
                    ]);
                    ListItem::new(line)
                })
                .collect();

            let list = List::new(items)
                .block(Block::default().borders(Borders::ALL).title("dirmark"))
                .highlight_style(Style::default().add_modifier(Modifier::REVERSED))
                .highlight_symbol("> ");

            frame.render_stateful_widget(list, chunks[0], &mut self.list_state);
        }

        if self.search_mode {
            let search_text = format!("/ {}▌", self.search_query);
            let search_bar = Paragraph::new(search_text);
            frame.render_widget(search_bar, chunks[1]);
        }
    }

    fn handle_events(&mut self) -> io::Result<()> {
        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                return Ok(());
            }

            if self.search_mode {
                match key.code {
                    KeyCode::Esc => {
                        self.search_mode = false;
                        self.search_query.clear();
                        self.update_filter();
                    }
                    KeyCode::Enter => {
                        self.search_mode = false;
                    }
                    KeyCode::Backspace => {
                        if self.search_query.is_empty() {
                            self.search_mode = false;
                        } else {
                            self.search_query.pop();
                            self.update_filter();
                        }
                    }
                    KeyCode::Char(c) => {
                        self.search_query.push(c);
                        self.update_filter();
                    }
                    _ => {}
                }
                return Ok(());
            }

            match key.code {
                KeyCode::Up | KeyCode::Char('k') => self.move_up(),
                KeyCode::Down | KeyCode::Char('j') => self.move_down(),
                KeyCode::Enter => self.confirm_selection(),
                KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
                KeyCode::Char('/') => {
                    self.search_mode = true;
                    self.search_query.clear();
                }
                KeyCode::Char(c) if ('1'..='9').contains(&c) => {
                    self.select_by_number(c as usize - '0' as usize);
                }
                _ => {}
            }
        }
        Ok(())
    }
}

pub fn run_tui(bookmarks: Vec<Bookmark>) -> Result<Option<String>, String> {
    if bookmarks.is_empty() {
        eprintln!("No bookmarks. Run 'dirmark edit' to add some.");
        return Ok(None);
    }

    let mut app = App::new(bookmarks);

    // Use stderr for the TUI so stdout stays clean for the selected path
    use ratatui::crossterm::execute;
    use ratatui::crossterm::terminal::{
        disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
    };

    enable_raw_mode().map_err(|e| format!("Failed to enable raw mode: {e}"))?;
    execute!(stderr(), EnterAlternateScreen)
        .map_err(|e| format!("Failed to enter alternate screen: {e}"))?;

    let backend = CrosstermBackend::new(stderr());
    let mut terminal =
        Terminal::new(backend).map_err(|e| format!("Failed to create terminal: {e}"))?;

    let result = run_app(&mut terminal, &mut app);

    // Always restore terminal
    let _ = disable_raw_mode();
    let _ = execute!(stderr(), LeaveAlternateScreen);

    result.map_err(|e| format!("TUI error: {e}"))?;

    Ok(app.chosen)
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stderr>>, app: &mut App) -> io::Result<()> {
    loop {
        terminal.draw(|frame| app.draw(frame))?;

        app.handle_events()?;

        if app.should_quit {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_bookmarks(names: &[&str]) -> Vec<Bookmark> {
        names
            .iter()
            .map(|n| Bookmark {
                name: n.to_string(),
                path: format!("~/{n}"),
                description: None,
            })
            .collect()
    }

    #[test]
    fn filter_matches_substring() {
        let mut app = App::new(make_bookmarks(&["Projects", "my-project", "Downloads"]));
        app.search_query = "proj".to_string();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![0, 1]);
    }

    #[test]
    fn filter_case_insensitive() {
        let mut app = App::new(make_bookmarks(&["Downloads", "Documents"]));
        app.search_query = "DOWN".to_string();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![0]);
    }

    #[test]
    fn filter_empty_query_shows_all() {
        let mut app = App::new(make_bookmarks(&["A", "B", "C"]));
        app.search_query = String::new();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![0, 1, 2]);
    }

    #[test]
    fn filter_no_match_returns_empty() {
        let mut app = App::new(make_bookmarks(&["Downloads", "Projects"]));
        app.search_query = "zzz".to_string();
        app.update_filter();
        assert!(app.filtered_indices.is_empty());
        assert_eq!(app.list_state.selected(), None);
    }

    #[test]
    fn filtered_navigation_wraps() {
        let mut app = App::new(make_bookmarks(&["A", "B", "C", "D"]));
        app.search_query = "A".to_string();
        app.update_filter();
        // Only "A" matches — filtered_indices = [0]
        assert_eq!(app.filtered_indices, vec![0]);
        assert_eq!(app.selected(), 0);
        app.move_down();
        assert_eq!(app.selected(), 0); // wraps back to 0
        app.move_up();
        assert_eq!(app.selected(), 0); // wraps back to 0
    }
}
