// SPDX-License-Identifier: MIT OR Apache-2.0
//! One open book: the engine's view of it, the page as pixels, and its place kept in KOReader's
//! settings file (docs/07). No GTK here, so it can be tested alone.

use std::path::{Path, PathBuf};

use cre_sys::{Engine, Found, Link, Selection, TextBox, TocEntry, View, prop};

use crate::marks::{self, Mark, Marks, Style};
use crate::settings::Settings;
use sdr::{Table, Value};

/// The reader's own notes folder, used while notes are not shared with KOReader (docs/07).
pub fn notes_root() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    data.join("koreink-reader/notes")
}

/// Register the fonts in the usual folders. Returns how many files were tried.
pub fn add_system_fonts(engine: &mut Engine) -> usize {
    let mut dirs = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/fonts"));
    }
    let mut tried = 0;
    let mut stack = dirs;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc"))
            {
                tried += 1;
                let _ = engine.add_font(&p);
            }
        }
    }
    tried
}

/// The place kept for one book.
#[derive(Debug)]
struct Notes {
    file: PathBuf,
    table: Table,
    /// False when the file exists but cannot be read: it is then left alone (docs/07).
    writable: bool,
    changed: bool,
}

/// An open book.
#[derive(Debug)]
pub struct Book {
    view: View<'static>,
    notes: Notes,
    pixels: Vec<u32>,
    drawn: bool,
    dark: bool,
    /// How the page looks now.
    settings: Settings,
    /// The contents, worked out again when pages change.
    toc: Option<Vec<TocEntry>>,
    /// Where reading stopped last time, as the book opened.
    last_read: Option<String>,
    /// Where the page was before the last jump, for Back to where I was.
    before_jump: Option<String>,
    /// Bookmarks, highlights and notes.
    marks: Marks,
    /// Text being selected, drawn in the look it would get.
    selection: Option<(Selection, Style, String)>,
    /// Ranges plugins marked, for as long as the book is open. Never saved as notes.
    plugin_marks: Vec<(String, String, Style)>,
}

/// The words around a selection, for a plugin (Kore Ink's docs/13, `selection`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Around {
    /// The whole sentence, with the selection in it.
    pub sentence: String,
    /// The words just before.
    pub before: String,
    /// The words just after.
    pub after: String,
    /// The chapter the selection is in.
    pub chapter: String,
}

/// Words given after a selection, and characters before it.
const AFTER_WORDS: i32 = 40;
const BEFORE_CHARS: usize = 300;
/// Most ranges plugins may mark (docs/13).
const MAX_PLUGIN_MARKS: usize = 500;

/// Where the last sentence of `text` starts, in bytes: after the last mark that ends a sentence,
/// with its closing quotes, or after the last new line.
fn sentence_start(text: &str) -> usize {
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        // Marks that need no space after them, as in Chinese and Japanese.
        let wide = matches!(c, '。' | '！' | '？');
        if c == '\n' {
            start = i + 1;
        } else if wide || matches!(c, '.' | '!' | '?' | '…' | '؟' | '۔') {
            let mut end = i + c.len_utf8();
            while let Some((j, q)) = chars.next_if(|(_, q)| {
                matches!(q, '"' | '\'' | '”' | '’' | '»' | ')' | ']' | '」' | '』')
            }) {
                end = j + q.len_utf8();
            }
            if wide || chars.peek().is_none_or(|(_, n)| n.is_whitespace()) {
                start = end;
            }
        }
    }
    start
}

/// The last `most` characters of `text`, from the start of a word.
fn tail(text: &str, most: usize) -> &str {
    let count = text.chars().count();
    if count <= most {
        return text;
    }
    let at = text.char_indices().nth(count - most).map_or(0, |(i, _)| i);
    let cut = &text[at..];
    cut.split_once(char::is_whitespace)
        .map_or(cut, |(_, rest)| rest)
}

/// A place `chars` characters after `place`, in the same run of text: XPointers end in `.N`.
fn further(place: &str, chars: usize) -> Option<String> {
    let (run, offset) = place.rsplit_once('.')?;
    let offset: usize = offset.parse().ok()?;
    Some(format!("{run}.{}", offset + chars))
}

/// A book's status, as Kore Ink's Library shows it (docs/design `BookStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Not opened yet.
    NotStarted,
    /// Being read.
    Reading,
    /// Put aside for now.
    Paused,
    /// Read to the end.
    Finished,
    /// Given up.
    DidNotFinish,
}

impl Status {
    /// Every status, in the order shown.
    pub const ALL: [Status; 5] = [
        Status::NotStarted,
        Status::Reading,
        Status::Paused,
        Status::Finished,
        Status::DidNotFinish,
    ];
}

/// The font for books when none is chosen in the menu and Kore Ink offers none.
pub const DEFAULT_FONT: &str = "Literata";

/// Why a book did not open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CannotOpen;

impl Book {
    /// Open `path` on pages of `width` by `height` pixels, at its saved place.
    pub fn open(
        engine: &'static mut Engine,
        path: &Path,
        width: usize,
        height: usize,
        all_books: &Settings,
        dark: bool,
        notes_root: Option<&Path>,
    ) -> Result<Book, CannotOpen> {
        let latest = engine.latest_dom_version();
        let mut view = engine
            .view(width.max(1), height.max(1))
            .map_err(|_| CannotOpen)?;
        let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
        let file = sdr::file::sidecar_dir(&path, notes_root).join(sdr::file::file_name(&path));
        let (table, writable) = match sdr::file::load(&file) {
            Ok(Some(Value::Table(t))) => (t, true),
            Ok(Some(_)) | Err(_) => (Table::new(), false),
            Ok(None) => (Table::new(), true),
        };
        // Keep the DOM version the book was first opened with, so saved places stay valid.
        let dom = table
            .number("cre_dom_version")
            .map(|n| n as i32)
            .unwrap_or(latest);
        let _ = view.set_int(prop::DOM_VERSION, dom);
        let mut book = Book {
            view,
            notes: Notes {
                file,
                table,
                writable,
                changed: false,
            },
            pixels: Vec::new(),
            drawn: false,
            dark,
            settings: Settings::default(),
            toc: None,
            last_read: None,
            before_jump: None,
            marks: Marks::default(),
            selection: None,
            plugin_marks: Vec::new(),
        };
        book.marks = Marks::read(&book.notes.table);
        let settings = all_books.with_book(&book.notes.table);
        book.set_look(&settings);
        // KOReader's choice: the engine's FB2 stylesheet for FB2 and text, its EPUB one otherwise.
        let fb2 = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "fb2" | "txt"));
        let _ = book.view.set_css(if fb2 {
            cre_sys::FB2_CSS
        } else {
            cre_sys::EPUB_CSS
        });
        book.view.open(&path).map_err(|_| CannotOpen)?;
        if book.notes.table.number("cre_dom_version").is_none() {
            book.notes
                .table
                .set_field("cre_dom_version", Value::Number(f64::from(dom)));
        }
        if let Some(x) = book.notes.table.text("last_xpointer").map(str::to_owned) {
            let _ = book.view.go_to_position(&x);
            book.last_read = Some(x);
        }
        Ok(book)
    }

    /// Set how the page looks, keeping the same words on the page. Changes show at the next draw.
    fn set_look(&mut self, s: &Settings) {
        let (w, h) = self.view.size();
        let (top, bottom) = s.top_bottom_px(h);
        let side = s.side_px(w);
        let v = &mut self.view;
        // A font chosen in the menu, else the one Kore Ink offers (Settings > Fonts).
        let offered = crate::style::offered();
        let _ = v.set_string(prop::FONT_FACE, s.font.as_deref().unwrap_or(&offered.font));
        let _ = v.set_int(prop::FONT_SIZE, s.font_px(w, h));
        let _ = v.set_int(prop::FONT_WEIGHT, s.weight_value(offered.bold));
        let _ = v.set_int(
            prop::LINE_SPACING,
            i32::try_from(s.line_spacing).unwrap_or(100),
        );
        let _ = v.set_int(prop::WORD_SPACING, s.word_spacing_percent());
        let _ = v.set_int(prop::MARGIN_LEFT, side);
        let _ = v.set_int(prop::MARGIN_RIGHT, side);
        let _ = v.set_int(prop::MARGIN_TOP, top);
        let _ = v.set_int(prop::MARGIN_BOTTOM, bottom);
        let _ = v.set_int(prop::BOOK_STYLES, i32::from(s.book_styles));
        let _ = v.set_int(prop::BOOK_FONTS, i32::from(s.book_fonts));
        let _ = v.set_int(prop::HYPHENATION, i32::from(s.hyphenation));
        let _ = v.set_gamma_index(s.contrast.gamma_index());
        self.settings = s.clone();
        self.toc = None;
        self.drawn = false;
    }

    /// Change how the page looks. With `this_book`, the choice is kept in the book's notes;
    /// otherwise the book's own choices are dropped and it follows all books.
    pub fn change_look(&mut self, s: &Settings, this_book: bool) {
        let here = self.view.position();
        self.set_look(s);
        if this_book {
            s.write_book(&mut self.notes.table);
        } else {
            Settings::clear_book(&mut self.notes.table);
        }
        self.notes.changed = true;
        if let Some(x) = here {
            let _ = self.view.go_to_position(&x);
        }
        self.remember();
    }

    /// How the page looks now.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The fonts to choose from.
    pub fn fonts(&self) -> Vec<String> {
        self.view.font_faces()
    }

    /// The contents, with page numbers from 0 for the pages as they are now.
    pub fn toc(&mut self) -> &[TocEntry] {
        if self.toc.is_none() {
            self.toc = Some(self.view.toc());
        }
        self.toc.as_deref().unwrap_or(&[])
    }

    /// The entry of the contents the page is in: the last one starting on or before it.
    pub fn toc_index_at(&mut self, page: usize) -> Option<usize> {
        self.toc().iter().rposition(|e| e.page <= page)
    }

    /// The start pages of the chapter the page is in and of the next one (or the end).
    pub fn chapter_bounds(&mut self) -> (usize, usize) {
        let page = self.view.page();
        let pages = self.view.page_count();
        let toc = self.toc().to_vec();
        let start = toc
            .iter()
            .rev()
            .find(|e| e.page <= page)
            .map_or(0, |e| e.page);
        let next = toc.iter().find(|e| e.page > page).map_or(pages, |e| e.page);
        (start, next)
    }

    /// Search the whole book. At most `most` places.
    pub fn find(&mut self, words: &str, most: usize) -> Vec<Found> {
        let here = self.view.position();
        let found = self.view.find(words, most, true);
        // Searching does not move the page, but keep the place to be sure.
        if let Some(x) = here {
            let _ = self.view.go_to_position(&x);
        }
        found
    }

    /// Go to page `page`, from 0, as a jump that Back to where I was can undo.
    pub fn jump_to_page(&mut self, page: usize) -> bool {
        let page = page.min(self.view.page_count().saturating_sub(1));
        if page == self.view.page() {
            return false;
        }
        self.before_jump = self.view.position();
        if self.view.go_to_page(page).is_err() {
            return false;
        }
        self.drawn = false;
        self.remember();
        true
    }

    /// Go to a place in the book, as a jump.
    pub fn jump_to_place(&mut self, place: &str) -> bool {
        let before = self.view.position();
        if self.view.go_to_position(place).is_err() {
            return false;
        }
        self.before_jump = before;
        self.drawn = false;
        self.remember();
        true
    }

    /// The page, from 0, before the last jump.
    pub fn before_jump_page(&mut self) -> Option<usize> {
        let x = self.before_jump.clone()?;
        self.view.page_of(&x)
    }

    /// Go back to where the page was before the last jump; that place becomes the one to go
    /// back to.
    pub fn jump_back(&mut self) -> bool {
        let Some(x) = self.before_jump.clone() else {
            return false;
        };
        self.jump_to_place(&x)
    }

    /// The page, from 0, where reading stopped last time.
    pub fn last_read_page(&mut self) -> Option<usize> {
        let x = self.last_read.clone()?;
        self.view.page_of(&x)
    }

    /// The page shown, from 0.
    pub fn page(&mut self) -> usize {
        self.view.page()
    }

    /// The number of pages.
    pub fn pages(&mut self) -> usize {
        self.view.page_count()
    }

    /// Dark mode on or off. The menu will use it; the tests do now.
    #[cfg(test)]
    pub fn set_dark(&mut self, dark: bool) {
        if self.dark != dark {
            self.dark = dark;
            self.drawn = false;
        }
    }

    /// Change the page size, keeping the same words on the page.
    pub fn resize(&mut self, width: usize, height: usize) {
        if (width, height) == self.view.size() || width == 0 || height == 0 {
            return;
        }
        let here = self.view.position();
        let _ = self.view.resize(width, height);
        // Sizes in pixels follow the page.
        let s = self.settings.clone();
        self.set_look(&s);
        if let Some(x) = here {
            let _ = self.view.go_to_position(&x);
        }
        // The saved place stays where reading was; the page numbers follow the new size.
        if self.notes.table.text("last_xpointer").is_some() {
            self.count_pages();
        }
    }

    /// Turn `n` pages forward, or back when negative. False at either end.
    pub fn turn(&mut self, n: i32) -> bool {
        let before = self.view.page();
        let pages = self.view.page_count();
        let target = if n >= 0 {
            before
                .saturating_add(n.unsigned_abs() as usize)
                .min(pages.saturating_sub(1))
        } else {
            before.saturating_sub(n.unsigned_abs() as usize)
        };
        if target == before || self.view.go_to_page(target).is_err() {
            return false;
        }
        self.drawn = false;
        self.remember();
        true
    }

    fn remember(&mut self) {
        if let Some(x) = self.view.position() {
            self.notes.table.set_field("last_xpointer", Value::text(&x));
        }
        self.count_pages();
    }

    fn count_pages(&mut self) {
        let pages = self.view.page_count().max(1);
        let page = self.view.page();
        // As KOReader: the page number from 1 over the number of pages.
        let percent = (page + 1) as f64 / pages as f64;
        self.notes
            .table
            .set_field("percent_finished", Value::Number(percent));
        self.notes
            .table
            .set_field("doc_pages", Value::Number(pages as f64));
        self.notes.changed = true;
    }

    // ----- Bookmarks, highlights and notes -----

    /// Every entry with its page from 0 as the book is laid out now, in book order.
    pub fn marks(&mut self) -> Vec<(Mark, usize)> {
        let mut out: Vec<(Mark, usize)> = self
            .marks
            .all()
            .into_iter()
            .map(|m| {
                let page = self.view.page_of(&m.start).unwrap_or(0);
                (m, page)
            })
            .collect();
        // By page, a page's bookmark first, then in the order of the words.
        let view = &mut self.view;
        out.sort_by(|(a, pa), (b, pb)| {
            pa.cmp(pb)
                .then(b.is_bookmark().cmp(&a.is_bookmark()))
                .then_with(|| view.compare(&a.start, &b.start))
                .then(a.index.cmp(&b.index))
        });
        out
    }

    /// The bookmark on the page shown, if there is one.
    pub fn bookmark_here(&mut self) -> Option<usize> {
        let page = self.view.page();
        self.marks
            .all()
            .into_iter()
            .find(|m| m.is_bookmark() && self.view.page_of(&m.start) == Some(page))
            .map(|m| m.index)
    }

    /// Bookmark the page shown, or take its bookmark away. True when it is now bookmarked.
    pub fn toggle_bookmark(&mut self) -> bool {
        let on = if let Some(i) = self.bookmark_here() {
            self.marks.remove(i);
            false
        } else {
            let Some(place) = self.view.position() else {
                return false;
            };
            let chapter = self.view.chapter().unwrap_or_default();
            let page = self.view.page() + 1;
            self.marks
                .add_bookmark(&place, page, &chapter, &marks::now());
            true
        };
        self.marks_changed();
        on
    }

    /// Select the words from one point of the page to another, in pixels, drawn in `style` and
    /// `color` until it is highlighted or let go.
    pub fn select(
        &mut self,
        from: (i32, i32),
        to: (i32, i32),
        style: Style,
        color: &str,
    ) -> Option<Selection> {
        let s = self.view.select(from, to)?;
        self.selection = Some((s.clone(), style, color.to_owned()));
        self.drawn = false;
        Some(s)
    }

    /// Select from one place to another, as More words does.
    pub fn select_places(&mut self, start: &str, end: &str, style: Style, color: &str) {
        let text = self.view.text_between(start, end);
        self.selection = Some((
            Selection {
                start: start.to_owned(),
                end: end.to_owned(),
                text,
            },
            style,
            color.to_owned(),
        ));
        self.drawn = false;
    }

    /// The selection, if there is one.
    pub fn selection(&self) -> Option<&Selection> {
        self.selection.as_ref().map(|(s, _, _)| s)
    }

    /// Show the selection in another look.
    pub fn restyle_selection(&mut self, style: Style, color: &str) {
        if let Some(s) = self.selection.as_mut() {
            s.1 = style;
            color.clone_into(&mut s.2);
            self.drawn = false;
        }
    }

    /// Move the end of the selection `words` words, or to the end of the sentence with 0.
    pub fn grow_selection(&mut self, words: i32) -> bool {
        let Some((s, style, color)) = self.selection.clone() else {
            return false;
        };
        match self.view.grow(&s, words) {
            Some(n) => {
                self.selection = Some((n, style, color));
                self.drawn = false;
                true
            }
            None => false,
        }
    }

    /// Let the selection go.
    pub fn clear_selection(&mut self) {
        if self.selection.take().is_some() {
            self.drawn = false;
        }
    }

    /// The top and bottom of the selection on the page, in pixels.
    pub fn selection_span(&mut self) -> Option<(i32, i32)> {
        let s = self.selection.as_ref()?.0.clone();
        let boxes = self.view.boxes(&s.start, &s.end);
        let top = boxes.iter().map(|b| b.y).min()?;
        let bottom = boxes.iter().map(|b| b.y + b.height).max()?;
        Some((top, bottom))
    }

    /// The words around the selection.
    pub fn around(&mut self) -> Option<Around> {
        let s = self.selection()?.clone();
        let here = self.view.position();
        // From the start of the page before the selection's, so a sentence that began there is
        // whole.
        let page = self.view.page_of(&s.start).unwrap_or(self.view.page());
        let _ = self.view.go_to_page(page.saturating_sub(1));
        let from = self.view.position().unwrap_or_else(|| s.start.clone());
        let _ = self.view.go_to_position(&s.start);
        let chapter = self.view.chapter().unwrap_or_default();
        if let Some(x) = here {
            let _ = self.view.go_to_position(&x);
        }
        let before = self.view.text_between(&from, &s.start);
        let end = self
            .view
            .grow(&s, 0)
            .map_or_else(|| s.end.clone(), |g| g.end);
        // Read in one piece, so the spaces between its parts are the book's own.
        let whole = self.view.text_between(&from, &end);
        let sentence = whole
            .get(sentence_start(&before)..)
            .filter(|_| whole.starts_with(&before))
            .map_or_else(|| s.text.clone(), |t| t.trim().to_owned());
        let after = self
            .view
            .grow(&s, AFTER_WORDS)
            .map(|g| self.view.text_between(&s.end, &g.end))
            .unwrap_or_default();
        Some(Around {
            sentence,
            before: tail(&before, BEFORE_CHARS).to_owned(),
            after,
            chapter,
        })
    }

    /// Mark what a plugin asked for: ranges, and every place a word is in the book.
    pub fn add_plugin_marks(&mut self, marks: &[koreink_plugin::protocol::Mark]) {
        use koreink_plugin::protocol::{Mark as Asked, MarkStyle};
        let look = |s: MarkStyle| match s {
            MarkStyle::Underline => Style::Underline,
            MarkStyle::Shade => Style::Shaded,
        };
        for m in marks {
            let (ranges, style) = match m {
                Asked::Word { word, style } => (self.word_places(word), look(*style)),
                Asked::Range { start, end, style } => {
                    (vec![(start.clone(), end.clone())], look(*style))
                }
            };
            for (start, end) in ranges {
                let known = self
                    .plugin_marks
                    .iter()
                    .any(|(s, e, _)| *s == start && *e == end);
                if !known && self.plugin_marks.len() < MAX_PLUGIN_MARKS {
                    self.plugin_marks.push((start, end, style));
                }
            }
        }
        self.drawn = false;
    }

    /// Every place `word` is a whole word, whatever its capitals.
    fn word_places(&mut self, word: &str) -> Vec<(String, String)> {
        let word = word.trim();
        let long = word.chars().count();
        if long == 0 {
            return Vec::new();
        }
        let same = word.to_lowercase();
        let mut out = Vec::new();
        for f in self.find(word, MAX_PLUGIN_MARKS) {
            let Some(end) = further(&f.place, long) else {
                continue;
            };
            // One more letter makes it part of another word, such as "quays". Past the end of a
            // run of text the engine gives nothing.
            let part = further(&f.place, long + 1)
                .map(|e| self.view.text_between(&end, &e))
                .is_some_and(|next| next.chars().any(char::is_alphanumeric));
            if self.view.text_between(&f.place, &end).to_lowercase() != same {
                continue;
            }
            let inside = f.place.rsplit_once('.').is_some_and(|(run, offset)| {
                offset
                    .parse::<usize>()
                    .ok()
                    .and_then(|o| o.checked_sub(1))
                    .is_some_and(|o| {
                        self.view
                            .text_between(&format!("{run}.{o}"), &f.place)
                            .chars()
                            .any(char::is_alphanumeric)
                    })
            });
            if !part && !inside {
                out.push((f.place, end));
            }
        }
        out
    }

    /// The book's authors.
    pub fn authors(&mut self) -> String {
        self.view.authors()
    }

    /// Highlight the selection in its look; returns the new entry's index.
    pub fn highlight(&mut self) -> Option<usize> {
        let (s, style, color) = self.selection.take()?;
        let page = self.view.page_of(&s.start).unwrap_or(self.view.page()) + 1;
        let here = self.view.position();
        let chapter = {
            // The chapter of the words, not of the page's start.
            let _ = self.view.go_to_position(&s.start);
            let c = self.view.chapter().unwrap_or_default();
            if let Some(x) = here {
                let _ = self.view.go_to_position(&x);
            }
            c
        };
        let i = self.marks.add_highlight(
            &s.start,
            &s.end,
            &s.text,
            style,
            &color,
            page,
            &chapter,
            &marks::now(),
        );
        self.marks_changed();
        Some(i)
    }

    /// The highlight drawn under a point of the page, in pixels.
    pub fn mark_at(&mut self, x: i32, y: i32) -> Option<Mark> {
        self.marks.all().into_iter().find(|m| {
            m.end.as_ref().is_some_and(|end| {
                self.view
                    .boxes(&m.start, end)
                    .iter()
                    .any(|b| b.x <= x && x <= b.x + b.width && b.y <= y && y <= b.y + b.height)
            })
        })
    }

    /// The book's language, such as `en`.
    pub fn language(&mut self) -> String {
        self.view.language()
    }

    /// The dictionaries this book puts first, by name, as KOReader keeps them
    /// (`preferred_dictionaries`).
    pub fn dictionaries(&self) -> Vec<String> {
        self.notes
            .table
            .table("preferred_dictionaries")
            .map(|t| {
                t.array()
                    .into_iter()
                    .filter_map(|v| match v {
                        Value::Str(s) => String::from_utf8(s.clone()).ok(),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Set the dictionaries this book puts first; empty follows Kore Ink's order.
    pub fn set_dictionaries(&mut self, names: &[String]) {
        if names.is_empty() {
            self.notes
                .table
                .set_field("preferred_dictionaries", Value::Nil);
        } else {
            let mut list = Table::new();
            for (i, n) in names.iter().enumerate() {
                list.set(sdr::Key::Number((i + 1) as f64), Value::text(n));
            }
            self.notes
                .table
                .set_field("preferred_dictionaries", Value::Table(list));
        }
        self.notes.changed = true;
    }

    /// The book's status (Kore Ink's docs/07): KOReader's `summary.status`, with Did Not Finish
    /// kept in a field of its own because KOReader writes it as `abandoned`, the same as Paused.
    pub fn status(&self) -> Status {
        let summary = self.notes.table.table("summary");
        match summary.and_then(|s| s.text("status")) {
            Some("complete") => Status::Finished,
            Some("abandoned")
                if summary.and_then(|s| s.text("koreink_status")) == Some("did_not_finish") =>
            {
                Status::DidNotFinish
            }
            Some("abandoned") => Status::Paused,
            Some("reading") => Status::Reading,
            _ if self.notes.table.text("last_xpointer").is_some() => Status::Reading,
            _ => Status::NotStarted,
        }
    }

    /// Set the book's status, keeping the rest of KOReader's `summary`, such as a rating.
    pub fn set_status(&mut self, status: Status) {
        let mut summary = self
            .notes
            .table
            .table("summary")
            .cloned()
            .unwrap_or_default();
        let (koreader, ours) = match status {
            Status::NotStarted => (None, None),
            Status::Reading => (Some("reading"), None),
            Status::Paused => (Some("abandoned"), None),
            Status::Finished => (Some("complete"), None),
            Status::DidNotFinish => (Some("abandoned"), Some("did_not_finish")),
        };
        summary.set_field("status", koreader.map_or(Value::Nil, Value::text));
        summary.set_field("koreink_status", ours.map_or(Value::Nil, Value::text));
        let today = gtk4::glib::DateTime::now_local()
            .and_then(|d| d.format("%Y-%m-%d"))
            .map(|s| s.to_string())
            .unwrap_or_default();
        summary.set_field("modified", Value::text(&today));
        self.notes.table.set_field("summary", Value::Table(summary));
        self.notes.changed = true;
    }

    /// True when pages turn from right to left: books in Hebrew, Arabic, Persian, Urdu and
    /// Yiddish, by their language.
    pub fn right_to_left(&mut self) -> bool {
        let lang = self.view.language().to_ascii_lowercase();
        let short = lang.split(['-', '_']).next().unwrap_or("");
        matches!(short, "he" | "iw" | "ar" | "fa" | "ur" | "yi")
    }

    /// True on the last page.
    pub fn at_end(&mut self) -> bool {
        self.view.page() + 1 >= self.view.page_count()
    }

    /// The link at a point of the page, in pixels.
    pub fn link_at(&mut self, x: i32, y: i32) -> Option<Link> {
        self.view.link_at(x, y)
    }

    /// Write or clear a note.
    pub fn set_note(&mut self, index: usize, note: Option<&str>) {
        self.marks.set_note(index, note, &marks::now());
        self.marks_changed();
    }

    /// Change how a highlight looks.
    pub fn set_mark_look(&mut self, index: usize, style: Style, color: &str) {
        self.marks.set_look(index, style, color, &marks::now());
        self.marks_changed();
    }

    /// Remove a bookmark, highlight or note.
    pub fn remove_mark(&mut self, index: usize) {
        self.marks.remove(index);
        self.marks_changed();
    }

    fn marks_changed(&mut self) {
        self.marks.write(&mut self.notes.table);
        self.notes.changed = true;
        self.drawn = false;
    }

    /// Paint the highlights and the selection on the page shown, and a corner fold when it is
    /// bookmarked.
    fn paint_marks(&mut self) {
        let (w, h) = self.view.size();
        let mut shapes: Vec<(Vec<TextBox>, Style, u32)> = Vec::new();
        // Under the person's own marks.
        for (start, end, style) in &self.plugin_marks {
            let boxes = self.view.boxes(start, end);
            if !boxes.is_empty() {
                shapes.push((boxes, *style, marks::rgb("gray")));
            }
        }
        // A highlight being changed is drawn once, in its new look, as the selection.
        let chosen = self
            .selection
            .as_ref()
            .map(|(s, _, _)| (s.start.clone(), s.end.clone()));
        for m in self.marks.all() {
            if let (Some(end), Some(style)) = (m.end.as_ref(), m.style) {
                if chosen.as_ref() == Some(&(m.start.clone(), end.clone())) {
                    continue;
                }
                let boxes = self.view.boxes(&m.start, end);
                if !boxes.is_empty() {
                    shapes.push((boxes, style, marks::rgb(&m.color)));
                }
            }
        }
        if let Some((s, style, color)) = self.selection.clone() {
            shapes.push((self.view.boxes(&s.start, &s.end), style, marks::rgb(&color)));
        }
        for (boxes, style, color) in shapes {
            for b in boxes {
                paint(&mut self.pixels, w, h, b, style, color);
            }
        }
        if self.bookmark_here().is_some() {
            fold(&mut self.pixels, w, h);
        }
    }

    /// The page shown, as 0xAARRGGBB words, drawn again only after a change.
    pub fn pixels(&mut self) -> (&[u32], usize, usize) {
        let (w, h) = self.view.size();
        if !self.drawn {
            self.pixels.resize(w * h, 0);
            if self.view.draw(&mut self.pixels).is_err() {
                eprintln!("koreink-reader: the engine did not draw the page ({w}x{h})");
            }
            self.paint_marks();
            if self.dark {
                for p in &mut self.pixels {
                    *p ^= 0x00ff_ffff;
                }
            }
            self.drawn = true;
        }
        (&self.pixels, w, h)
    }

    /// The page from 1, and the number of pages.
    pub fn page_of(&mut self) -> (usize, usize) {
        (self.view.page() + 1, self.view.page_count())
    }

    /// The chapter the page is in.
    pub fn chapter(&mut self) -> Option<String> {
        self.view.chapter()
    }

    /// The book's title.
    pub fn title(&mut self) -> String {
        self.view.title()
    }

    /// Where the page starts.
    pub fn position(&mut self) -> Option<String> {
        self.view.position()
    }

    /// The page, from 0, that holds `place`.
    pub fn page_at(&mut self, place: &str) -> Option<usize> {
        self.view.page_of(place)
    }

    /// How far into the book the page is, 0 to 1, as KOReader counts it: the page, from 1, out
    /// of the pages.
    pub fn fraction(&mut self) -> f64 {
        let pages = self.pages().max(1);
        ((self.page() + 1) as f64 / pages as f64).clamp(0.0, 1.0)
    }

    /// Write the place if it changed and the file may be written. Returns false on failure.
    pub fn save(&mut self) -> bool {
        if !self.notes.changed || !self.notes.writable {
            return true;
        }
        let ok = sdr::file::save(&self.notes.file, &Value::Table(self.notes.table.clone())).is_ok();
        if ok {
            self.notes.changed = false;
        }
        ok
    }

    /// The settings file used for this book.
    #[cfg(test)]
    pub fn notes_file(&self) -> &Path {
        &self.notes.file
    }
}

/// Multiply two colors, channel by channel: a band of color behind dark text keeps the text dark.
fn multiply(p: u32, c: u32) -> u32 {
    let ch = |shift: u32| (((p >> shift) & 0xff) * ((c >> shift) & 0xff) / 255) << shift;
    0xff00_0000 | ch(16) | ch(8) | ch(0)
}

/// A color darker by a third, for lines.
fn darker(c: u32) -> u32 {
    let ch = |shift: u32| (((c >> shift) & 0xff) * 2 / 3) << shift;
    0xff00_0000 | ch(16) | ch(8) | ch(0)
}

fn paint(px: &mut [u32], w: usize, h: usize, b: TextBox, style: Style, color: u32) {
    let clamp = |v: i32, most: usize| usize::try_from(v.max(0)).unwrap_or(0).min(most);
    let (x0, x1) = (clamp(b.x, w), clamp(b.x + b.width, w));
    let (y0, y1) = (clamp(b.y, h), clamp(b.y + b.height, h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let line = ((y1 - y0) / 12).max(2);
    let rows = match style {
        Style::Shaded | Style::Inverted => y0..y1,
        Style::Underline => y1.saturating_sub(line)..y1,
        Style::CrossedOut => {
            let mid = (y0 + y1) / 2;
            mid.saturating_sub(line / 2)..(mid + line - line / 2).min(y1)
        }
    };
    for y in rows {
        for p in &mut px[y * w + x0..y * w + x1] {
            *p = match style {
                Style::Shaded => multiply(*p, color),
                Style::Inverted => *p ^ 0x00ff_ffff,
                Style::Underline | Style::CrossedOut => darker(color),
            };
        }
    }
}

/// A folded top corner, as KOReader marks a bookmarked page.
fn fold(px: &mut [u32], w: usize, h: usize) {
    let size = (h / 28).max(8).min(w);
    for y in 0..size.min(h) {
        // The triangle above the diagonal, in the top right corner.
        for x in (w - size + y)..w {
            px[y * w + x] = 0xff00_0000;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book_file() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/books/plain.epub")
    }

    /// One engine per process, so one test opens one book.
    #[test]
    fn opens_at_the_saved_place_turns_and_saves() {
        let root =
            std::env::temp_dir().join(format!("koreink-reader-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut engine = Engine::new().unwrap_or_else(|e| panic!("{e:?}"));
        assert!(add_system_fonts(&mut engine) > 0, "a font is installed");
        let engine: &'static mut Engine = Box::leak(Box::new(engine));

        // A place saved earlier, in KOReader's format, with a field the reader does not know.
        let path = book_file().canonicalize().unwrap_or_else(|_| book_file());
        let file = sdr::file::sidecar_dir(&path, Some(&root)).join("metadata.epub.lua");
        let saved = "/body/DocFragment[3]/body/p[5]/text().0";
        let mut t = Table::new();
        t.set_field("last_xpointer", Value::text(saved));
        t.set_field("koreader_only", Value::text("kept"));
        sdr::file::save(&file, &Value::Table(t)).unwrap_or_else(|e| panic!("{e}"));

        let all = Settings::default();
        let mut b = Book::open(engine, &book_file(), 600, 800, &all, false, Some(&root))
            .unwrap_or_else(|_| panic!("open"));
        assert_eq!(b.notes_file(), file);
        let (page, pages) = b.page_of();
        assert!(
            page > 1 && pages > page,
            "opened at the saved place: page {page} of {pages}"
        );
        assert_eq!(b.chapter().as_deref(), Some("Chapter 3"));

        // Twenty quick turns move exactly twenty pages, or to the end.
        let start = b.page_of().0;
        let mut turned = 0;
        for _ in 0..20 {
            if b.turn(1) {
                turned += 1;
            }
        }
        assert_eq!(b.page_of().0, start + turned);
        assert!(
            !b.turn(1) || b.page_of().0 < pages,
            "no turning past the end"
        );
        while b.turn(-1) {}
        assert_eq!(b.page_of().0, 1);
        assert!(!b.turn(-1));

        // The page draws, light, every pixel opaque.
        let (px, w, h) = b.pixels();
        assert_eq!(px.len(), w * h);
        assert!(px.iter().all(|p| p >> 24 == 0xff));
        let white = |px: &[u32]| px.iter().filter(|p| (**p & 0xff) > 0xc0).count();
        let light_white = white(px);
        b.set_dark(true);
        let (px, _, _) = b.pixels();
        assert!(white(px) * 4 < light_white, "dark mode is mostly dark");
        b.set_dark(false);

        // A new size keeps the first words on the page.
        b.turn(3);
        let words: Vec<String> = b
            .view
            .page_text()
            .split_whitespace()
            .take(3)
            .map(str::to_owned)
            .collect();
        b.resize(500, 700);
        let text = b.view.page_text();
        assert!(text.contains(&words.join(" ")), "{words:?} not in {text:?}");

        // Contents, jumps and Back to where I was.
        assert_eq!(b.toc().len(), 5);
        let at = b.page();
        let ch5 = b.toc()[4].page;
        assert!(b.jump_to_page(ch5));
        assert_eq!(b.chapter().as_deref(), Some("Chapter 5"));
        assert_eq!(b.before_jump_page(), Some(at));
        assert!(b.jump_back());
        assert_eq!(b.page(), at);
        assert_eq!(b.before_jump_page(), Some(ch5));
        assert!(b.last_read_page().is_some());
        assert_eq!(b.find("Marker5", 10).len(), 1);
        assert_eq!(b.page(), at, "searching does not move the page");
        let (start, next) = b.chapter_bounds();
        assert!(start <= at && at < next, "{start} {at} {next}");

        // A bigger text for this book only: more pages, kept under KOReader's name, same place.
        let pages_before = b.pages();
        let here = b.position();
        let bigger = Settings {
            size: 40,
            ..b.settings().clone()
        };
        b.change_look(&bigger, true);
        assert!(b.pages() > pages_before, "{} > {pages_before}", b.pages());
        assert_eq!(b.settings().size, 40);
        assert_eq!(b.notes.table.number("copt_font_size"), Some(40.0));
        let words = here.unwrap_or_default();
        assert!(b.position().is_some_and(|p| !p.is_empty()) && !words.is_empty());
        // Back to all books: the book's own choice is gone.
        b.change_look(&Settings::default(), false);
        assert_eq!(b.notes.table.number("copt_font_size"), None);
        assert_eq!(b.pages(), pages_before);
        assert!(b.jump_back());
        let here = b.position();

        // A bookmark, a highlight with a note, the page drawn with them, then one taken away.
        assert!(b.bookmark_here().is_none());
        assert!(b.toggle_bookmark());
        assert!(b.bookmark_here().is_some());
        let (px, w, _) = b.pixels();
        assert_eq!(px[w - 1], 0xff00_0000, "the corner is folded");
        let s = b
            .select((250, 300), (350, 360), Style::Shaded, "yellow")
            .unwrap_or_else(|| panic!("words selected"));
        assert!(!s.text.is_empty());
        let (top, bottom) = b.selection_span().unwrap_or_default();
        assert!(top < bottom);
        let i = b.highlight().unwrap_or_else(|| panic!("highlighted"));
        assert!(b.selection().is_none());
        b.set_note(i, Some("compare with chapter one"));
        let first = b.view.boxes(&s.start, &s.end)[0];
        let hit = b.mark_at(first.x + first.width / 2, first.y + first.height / 2);
        assert_eq!(hit.as_ref().map(|m| m.index), Some(i), "a tap finds it");
        let (px, w, _) = b.pixels();
        let yellowish = px
            .iter()
            .filter(|p| (**p >> 16 & 0xff) > 0xe0 && (**p & 0xff) < 0x80)
            .count();
        assert!(yellowish > w, "the highlight is drawn: {yellowish}");
        let listed = b.marks();
        assert_eq!(listed.len(), 2);
        assert!(listed[0].0.is_bookmark() || listed[0].1 <= listed[1].1);
        assert!(
            !b.toggle_bookmark(),
            "a second press takes the bookmark away"
        );
        assert_eq!(b.marks().len(), 1);

        // Status, as KOReader keeps it.
        assert_eq!(b.status(), Status::Reading, "a saved place means reading");
        b.set_status(Status::DidNotFinish);
        assert_eq!(b.status(), Status::DidNotFinish);
        b.set_status(Status::Paused);
        assert_eq!(b.status(), Status::Paused);
        b.set_status(Status::Finished);
        assert!(!b.right_to_left(), "an English book");

        assert!(b.save());
        let Ok(Some(Value::Table(back))) = sdr::file::load(&file) else {
            panic!("saved file")
        };
        let summary = back.table("summary").unwrap_or_else(|| panic!("summary"));
        assert_eq!(summary.text("status"), Some("complete"));
        assert_eq!(summary.text("koreink_status"), None);
        let kept = Marks::read(&back).all();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].note.as_deref(), Some("compare with chapter one"));
        assert_eq!(kept[0].text, s.text);
        assert_eq!(
            back.field("annotations_externally_modified"),
            Some(&Value::Bool(true))
        );
        assert_eq!(back.text("koreader_only"), Some("kept"));
        assert_eq!(back.text("last_xpointer"), here.as_deref());
        assert!(
            back.number("percent_finished")
                .is_some_and(|p| p > 0.0 && p < 1.0)
        );
        assert!(back.number("cre_dom_version").is_some());
        assert_eq!(back.number("doc_pages"), Some(b.page_of().1 as f64));
        let _ = std::fs::remove_dir_all(&root);

        // What a plugin is told about words, and what it may mark.
        let at = |n: usize| format!("/body/DocFragment[3]/body/p[5]/text().{n}");
        let line = b.view.text_between(&at(0), &at(200));
        assert!(line.starts_with("Chapter 3 line 5. "), "{line}");
        let word = line.split(' ').nth(6).unwrap_or_default().to_owned();
        let from = line.find(&format!(" {word} ")).unwrap_or_default() + 1;
        let here = b.position();
        b.select_places(&at(from), &at(from + word.len()), Style::Shaded, "gray");
        let a = b.around().unwrap_or_else(|| panic!("no words around"));
        assert_eq!(b.position(), here, "the page did not move");
        assert_eq!(a.chapter, "Chapter 3");
        assert!(
            a.sentence.contains(&word) && a.sentence.ends_with('.'),
            "{a:?}"
        );
        assert!(!a.sentence.contains("line 5"), "{a:?}");
        assert!(a.before.ends_with(line[..from].trim()), "{a:?}");
        assert!(
            line[from + word.len()..].trim().starts_with(&a.after[..20]),
            "{a:?}"
        );
        b.clear_selection();
        let clock = b.word_places("CLOCK");
        assert_eq!(clock.len(), 128, "as many as the book has");
        for (s, e) in &clock {
            assert_eq!(b.view.text_between(s, e).to_lowercase(), "clock");
        }
        // Also at the end of a run of text.
        assert_eq!(b.word_places("Marker3").len(), 1);
        assert_eq!(b.word_places("3").len(), 19);
        // Only whole words: "ate" is in "water" and "gate", never alone.
        assert_eq!(b.word_places("ate"), []);
        let mark = koreink_plugin::protocol::Mark::Word {
            word: "clock".into(),
            style: koreink_plugin::protocol::MarkStyle::Underline,
        };
        let entries = b.marks().len();
        b.add_plugin_marks(&[mark.clone(), mark]);
        assert_eq!(b.plugin_marks.len(), clock.len(), "marked once");
        assert_eq!(b.marks().len(), entries, "never kept as notes");
    }

    #[test]
    fn sentences_start_after_the_last_one_ends() {
        let last = |t: &str| t[sentence_start(t)..].trim().to_owned();
        assert_eq!(last("The tide fell. The whole "), "The whole");
        assert_eq!(
            last("\u{201c}Is it late?\u{201d} She looked at the"),
            "She looked at the"
        );
        assert_eq!(last("It cost 3.50 at the"), "It cost 3.50 at the");
        assert_eq!(last("潮が引いた。港は"), "港は");
        assert_eq!(last("A title\nThe first"), "The first");
        assert_eq!(last("Done. "), "");
        assert_eq!(tail("one two three", 8), "three");
        assert_eq!(tail("short", 8), "short");
        assert_eq!(
            further("/body/p[2]/text()[1].7", 3).as_deref(),
            Some("/body/p[2]/text()[1].10")
        );
        assert_eq!(further("/body/p[2]", 3), None);
    }

    #[test]
    fn unreadable_notes_are_left_alone() {
        // Without opening a book: the rule is in how the file is loaded.
        let root = std::env::temp_dir().join(format!("koreink-reader-bad-{}", std::process::id()));
        let f = root.join("x.sdr/metadata.epub.lua");
        let _ = std::fs::create_dir_all(root.join("x.sdr"));
        let _ = std::fs::write(&f, "return os.exit()");
        assert!(sdr::file::load(&f).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
