use std::io::Write;
use std::num::NonZeroU16;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Result;
use unicode_width::UnicodeWidthChar;
use vt100::{Callbacks, Parser, Screen};
use winit::event_loop::EventLoopProxy;

use crate::pty::{Pty, UserEvent};
use crate::shell::{self, Osc7Scanner, Profile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellPos {
    pub row: u16,
    pub col: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub start: CellPos,
    pub end: CellPos,
}

impl Selection {
    pub fn normalized(self) -> (CellPos, CellPos) {
        let a = self.start;
        let b = self.end;
        if (a.row, a.col) <= (b.row, b.col) {
            (a, b)
        } else {
            (b, a)
        }
    }
}

#[derive(Clone, Debug)]
pub struct SearchMatch {
    pub abs_line: usize,
    pub start_col: u16,
    pub end_col: u16,
}

#[derive(Default, Debug)]
pub struct SearchState {
    pub open: bool,
    pub query: String,
    pub matches: Vec<SearchMatch>,
    pub current: usize,
    pub stale: bool,
}

struct TermCallbacks {
    title: Arc<Mutex<String>>,
}

impl Callbacks for TermCallbacks {
    fn set_window_title(&mut self, _: &mut Screen, title: &[u8]) {
        let text = String::from_utf8_lossy(title).trim().to_string();
        if !text.is_empty() {
            if let Ok(mut slot) = self.title.lock() {
                *slot = text;
            }
        }
    }

    fn set_window_icon_name(&mut self, _: &mut Screen, _: &[u8]) {}
}

pub struct Session {
    pub id: u64,
    pub profile_id: String,
    pub profile_name: String,
    title: Arc<Mutex<String>>,
    parser: Parser<TermCallbacks>,
    pty: Pty,
    rx: Receiver<Vec<u8>>,
    writer: Mutex<Box<dyn Write + Send>>,
    osc: Osc7Scanner,
    pub cwd: Option<PathBuf>,
    pub branch: Option<String>,
    pub view_offset: usize,
    pub selection: Option<Selection>,
    pub search: SearchState,
    pub exited: bool,
    pub cols: u16,
    pub rows: u16,
    pub last_activity: Instant,
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        profile: &Profile,
        cols: u16,
        rows: u16,
        scrollback: usize,
        cwd: Option<PathBuf>,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self> {
        let title = Arc::new(Mutex::new(String::new()));
        let parser = Parser::new_with_callbacks(
            NonZeroU16::new(rows.max(2)).unwrap(),
            NonZeroU16::new(cols.max(2)).unwrap(),
            scrollback,
            TermCallbacks {
                title: title.clone(),
            },
        );
        let branch = cwd.as_deref().and_then(shell::git_branch);
        let (tx, rx) = std::sync::mpsc::channel();
        let (pty, writer) = Pty::spawn(id, profile, cols, rows, cwd.clone(), tx, proxy)?;

        Ok(Self {
            id,
            profile_id: profile.id.to_string(),
            profile_name: profile.name.to_string(),
            title,
            parser,
            pty,
            rx,
            writer: Mutex::new(writer),
            osc: Osc7Scanner::new(),
            cwd,
            branch,
            view_offset: 0,
            selection: None,
            search: SearchState::default(),
            exited: false,
            cols,
            rows,
            last_activity: Instant::now(),
        })
    }

    pub fn rx(&self) -> &Receiver<Vec<u8>> {
        &self.rx
    }

    pub fn screen(&self) -> &Screen {
        self.parser.screen()
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        let before = self.parser.screen().scrollback_len();
        if let Some(path) = self.osc.scan(bytes) {
            let path = PathBuf::from(path);
            if path.is_dir() {
                self.branch = shell::git_branch(&path);
                self.cwd = Some(path);
            }
        }
        self.parser.process(bytes);
        let after = self.parser.screen().scrollback_len();
        if self.view_offset > 0 {
            let delta = after.saturating_sub(before);
            self.view_offset = (self.view_offset + delta).min(after);
            self.parser.screen_mut().set_scrollback(self.view_offset);
        }
        self.selection = None;
        if !self.search.query.is_empty() {
            self.search.stale = true;
            self.search.matches.clear();
        }
        self.last_activity = Instant::now();
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let cols = cols.max(2);
        let rows = rows.max(2);
        if self.cols == cols && self.rows == rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        self.parser.set_size(
            NonZeroU16::new(rows).unwrap(),
            NonZeroU16::new(cols).unwrap(),
        );
        let _ = self.pty.resize(cols, rows);
        self.view_offset = self.view_offset.min(self.parser.screen().scrollback_len());
        self.parser.screen_mut().set_scrollback(self.view_offset);
        self.selection = None;
    }

    pub fn write_input(&self, bytes: &[u8]) {
        if let Ok(mut writer) = self.writer.lock() {
            let _ = writer.write_all(bytes);
            let _ = writer.flush();
        }
    }

    pub fn paste(&self, text: &str) {
        let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
        self.write_input(normalized.as_bytes());
    }

    pub fn title(&self) -> String {
        let custom = self
            .title
            .lock()
            .map(|title| title.clone())
            .unwrap_or_default();
        let title = if custom.trim().is_empty() {
            self.cwd
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|name| name.to_string_lossy().to_string())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| self.profile_name.clone())
        } else {
            custom
        };
        let mut chars: String = title.chars().take(40).collect();
        if title.chars().count() > 40 {
            chars.push('…');
        }
        chars
    }

    pub fn cwd_display(&self) -> String {
        self.cwd
            .as_ref()
            .map(|path| shell::display_cwd(path))
            .unwrap_or_else(|| "~".to_string())
    }

    pub fn mark_exited(&mut self) {
        self.exited = true;
    }

    pub fn cursor(&self) -> Option<(u16, u16)> {
        if self.view_offset != 0 || self.parser.screen().hide_cursor() {
            return None;
        }
        let (row, col) = self.parser.screen().cursor_position();
        Some((row, col))
    }

    pub fn scroll(&mut self, delta: i32) {
        let total = self.parser.screen().scrollback_len();
        let next = (self.view_offset as i64 + delta as i64).clamp(0, total as i64) as usize;
        if next == self.view_offset {
            return;
        }
        self.view_offset = next;
        self.parser.screen_mut().set_scrollback(next);
        self.selection = None;
    }

    pub fn scroll_to_bottom(&mut self) {
        if self.view_offset != 0 {
            self.view_offset = 0;
            self.parser.screen_mut().set_scrollback(0);
        }
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    pub fn start_selection(&mut self, row: u16, col: u16) {
        self.selection = Some(Selection {
            start: CellPos { row, col },
            end: CellPos { row, col },
        });
    }

    pub fn update_selection(&mut self, row: u16, col: u16) {
        if let Some(selection) = self.selection.as_mut() {
            selection.end = CellPos { row, col };
        }
    }

    pub fn select_word_at(&mut self, row: u16, col: u16) {
        let screen = self.parser.screen();
        let cols = self.cols;
        let Some(cell) = screen.cell(row, col) else {
            return;
        };
        if cell.is_wide_continuation() {
            return;
        }
        let is_word = |text: &str| {
            !text.trim().is_empty()
                && text.chars().all(|c| {
                    c.is_alphanumeric()
                        || matches!(c, '_' | '-' | '.' | '/' | '\\' | ':' | '@' | '~')
                })
        };
        let mut start = col;
        while start > 0 {
            if let Some(cell) = screen.cell(row, start - 1) {
                if is_word(cell.contents()) {
                    start -= 1;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        let mut end = col;
        while end + 1 < cols {
            if let Some(cell) = screen.cell(row, end + 1) {
                if is_word(cell.contents()) {
                    end += 1;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        self.selection = Some(Selection {
            start: CellPos { row, col: start },
            end: CellPos { row, col: end },
        });
    }

    pub fn selection_text(&self) -> Option<String> {
        let selection = self.selection?;
        let (start, end) = selection.normalized();
        let screen = self.parser.screen();
        let mut out = String::new();
        for row in start.row..=end.row {
            let first_col = if row == start.row { start.col } else { 0 };
            let last_col = if row == end.row {
                end.col
            } else {
                self.cols - 1
            };
            let mut line = String::new();
            for col in first_col..=last_col {
                if let Some(cell) = screen.cell(row, col) {
                    if !cell.is_wide_continuation() {
                        line.push_str(cell.contents());
                    }
                }
            }
            let trimmed = line.trim_end_matches(' ').len();
            line.truncate(trimmed);
            out.push_str(&line);
            if row != end.row && !screen.row_wrapped(row) {
                out.push('\n');
            }
        }
        Some(out)
    }

    pub fn normalized_selection(&self) -> Option<(CellPos, CellPos)> {
        self.selection.map(|selection| selection.normalized())
    }

    pub fn search(&mut self) {
        self.search.matches.clear();
        self.search.current = 0;
        self.search.stale = false;
        let query = self.search.query.to_lowercase();
        if query.is_empty() {
            return;
        }

        let saved = self.parser.screen().scrollback();
        let total = self.parser.screen().scrollback_len();
        let rows = self.rows;
        let cols = self.cols;
        let mut matches = Vec::new();

        let mut scan = |screen: &Screen, row: u16, abs_line: usize| {
            let (line, spans) = search_line(screen, row, cols);
            for (start_byte, _) in line.match_indices(&query) {
                let end_byte = start_byte + query.len();
                if let Some((start_col, end_col)) =
                    map_match(&spans, line.len(), start_byte, end_byte)
                {
                    matches.push(SearchMatch {
                        abs_line,
                        start_col,
                        end_col,
                    });
                }
            }
        };

        for offset in (1..=total).rev() {
            self.parser.screen_mut().set_scrollback(offset);
            let screen = self.parser.screen();
            scan(screen, 0, total - offset);
        }
        self.parser.screen_mut().set_scrollback(0);
        {
            let screen = self.parser.screen();
            for row in 0..rows {
                scan(screen, row, total + row as usize);
            }
        }
        self.parser.screen_mut().set_scrollback(saved);

        matches.sort_by_key(|item| (item.abs_line, item.start_col));
        self.search.matches = matches;
        if !self.search.matches.is_empty() {
            self.jump_to_match(0);
        }
    }

    pub fn jump_to_match(&mut self, index: usize) {
        if self.search.matches.is_empty() {
            return;
        }
        self.search.current = index % self.search.matches.len();
        let Some(item) = self.search.matches.get(self.search.current) else {
            return;
        };
        let total = self.parser.screen().scrollback_len();
        let target_row = (self.rows / 3) as i64;
        let offset =
            (total as i64 - item.abs_line as i64 + target_row).clamp(0, total as i64) as usize;
        self.view_offset = offset;
        self.parser.screen_mut().set_scrollback(offset);
        self.selection = None;
    }

    pub fn search_next(&mut self, forward: bool) {
        if self.search.matches.is_empty() {
            self.search();
            return;
        }
        let len = self.search.matches.len();
        let next = if forward {
            (self.search.current + 1) % len
        } else {
            (self.search.current + len - 1) % len
        };
        self.jump_to_match(next);
    }

    pub fn visible_search_ranges(&self) -> Vec<(u16, u16, u16, bool)> {
        if self.search.stale || self.search.matches.is_empty() {
            return Vec::new();
        }
        let total = self.parser.screen().scrollback_len();
        let base = total as i64 - self.view_offset as i64;
        let mut out = Vec::new();
        for (index, item) in self.search.matches.iter().enumerate() {
            let row = item.abs_line as i64 - base;
            if row >= 0 && row < self.rows as i64 {
                out.push((
                    row as u16,
                    item.start_col,
                    item.end_col,
                    index == self.search.current,
                ));
            }
        }
        out
    }

    pub fn close_search(&mut self) {
        self.search.open = false;
        self.search.stale = false;
        self.search.matches.clear();
        self.search.current = 0;
        self.scroll_to_bottom();
    }

    pub fn fill_scrollback(&mut self, lines: usize) {
        let mut data = String::with_capacity(lines.saturating_mul(72));
        for index in 0..lines {
            data.push_str(&format!(
                "line {index:06}  the quick brown fox jumps over the lazy dog\r\n"
            ));
        }
        self.feed(data.as_bytes());
        self.scroll_to_bottom();
    }
}

struct Span {
    start_byte: usize,
    end_byte: usize,
    col: u16,
    width: u16,
}

fn search_line(screen: &Screen, row: u16, cols: u16) -> (String, Vec<Span>) {
    let mut text = String::new();
    let mut spans = Vec::new();
    for col in 0..cols {
        let Some(cell) = screen.cell(row, col) else {
            continue;
        };
        if cell.is_wide_continuation() {
            continue;
        }
        let contents = cell.contents();
        let contents = if contents.is_empty() { " " } else { contents };
        let width = contents
            .chars()
            .map(|ch| UnicodeWidthChar::width(ch).unwrap_or(1))
            .sum::<usize>()
            .max(1) as u16;
        let start_byte = text.len();
        text.push_str(&contents.to_lowercase());
        spans.push(Span {
            start_byte,
            end_byte: text.len(),
            col,
            width,
        });
    }
    (text, spans)
}

fn map_match(spans: &[Span], text_len: usize, start: usize, end: usize) -> Option<(u16, u16)> {
    let mut first = None;
    let mut last_end = None;
    for span in spans {
        let span_end = if span.end_byte == span.start_byte {
            span.end_byte
        } else {
            span.end_byte.min(text_len)
        };
        if span.start_byte < end && span_end > start {
            if first.is_none() {
                first = Some(span.col);
            }
            last_end = Some(span.col + span.width);
        }
    }
    Some((first?, last_end?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_maps_ascii_columns() {
        let mut parser = Parser::new(
            NonZeroU16::new(24).unwrap(),
            NonZeroU16::new(80).unwrap(),
            100,
        );
        parser.process(b"hello world\r\n");
        let screen = parser.screen();
        let (line, spans) = search_line(screen, 0, 80);
        let start = line.find("world").expect("line contains world");
        let (start_col, end_col) = map_match(&spans, line.len(), start, start + 5).expect("mapped");
        assert_eq!(start_col, 6);
        assert_eq!(end_col, 11);
    }

    #[test]
    fn search_maps_wide_characters() {
        let mut parser = Parser::new(
            NonZeroU16::new(24).unwrap(),
            NonZeroU16::new(80).unwrap(),
            100,
        );
        parser.process("中文 abc\r\n".as_bytes());
        let screen = parser.screen();
        let (line, spans) = search_line(screen, 0, 80);
        let start = line.find("abc").expect("line contains abc");
        let (start_col, end_col) = map_match(&spans, line.len(), start, start + 3).expect("mapped");
        assert_eq!(start_col, 5);
        assert_eq!(end_col, 8);
    }
}
