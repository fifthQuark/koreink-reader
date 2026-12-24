// SPDX-License-Identifier: MIT OR Apache-2.0
//! One open book: the engine's view of it, the page as pixels, and its place kept in KOReader's
//! settings file (docs/07). No GTK here, so it can be tested alone.

use std::path::{Path, PathBuf};

use cre_sys::{Engine, View, prop};
use sdr::{Table, Value};

/// How the page looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// Text size in pixels.
    pub font_px: i32,
    /// Side margins in pixels.
    pub side: i32,
    /// Top margin in pixels.
    pub top: i32,
    /// Bottom margin in pixels, above the status line.
    pub bottom: i32,
    /// White text on black.
    pub dark: bool,
}

impl Look {
    /// The default look for a page of this size: about 34 lines, margins as in the design.
    pub fn for_size(width: usize, height: usize, dark: bool) -> Look {
        let h = i32::try_from(height).unwrap_or(800);
        let w = i32::try_from(width).unwrap_or(600);
        Look {
            font_px: (h / 34).max(12),
            side: w * 3 / 40,
            top: h / 20,
            bottom: h / 80,
            dark,
        }
    }
}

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
}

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
        look: Look,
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
            dark: look.dark,
        };
        book.apply(look);
        book.view.open(&path).map_err(|_| CannotOpen)?;
        if book.notes.table.number("cre_dom_version").is_none() {
            book.notes
                .table
                .set_field("cre_dom_version", Value::Number(f64::from(dom)));
        }
        if let Some(x) = book.notes.table.text("last_xpointer").map(str::to_owned) {
            let _ = book.view.go_to_position(&x);
        }
        Ok(book)
    }

    fn apply(&mut self, look: Look) {
        let v = &mut self.view;
        let _ = v.set_string(prop::FONT_FACE, "Literata");
        let _ = v.set_int(prop::FONT_SIZE, look.font_px);
        let _ = v.set_int(prop::MARGIN_LEFT, look.side);
        let _ = v.set_int(prop::MARGIN_RIGHT, look.side);
        let _ = v.set_int(prop::MARGIN_TOP, look.top);
        let _ = v.set_int(prop::MARGIN_BOTTOM, look.bottom);
        // Dark mode turns the drawn page over, as KOReader's night mode does, so book styles with
        // their own colors still read.
        self.dark = look.dark;
        self.drawn = false;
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
        if let Some(x) = here {
            let _ = self.view.go_to_position(&x);
        }
        self.drawn = false;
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

    /// The page shown, as 0xAARRGGBB words, drawn again only after a change.
    pub fn pixels(&mut self) -> (&[u32], usize, usize) {
        let (w, h) = self.view.size();
        if !self.drawn {
            self.pixels.resize(w * h, 0);
            if self.view.draw(&mut self.pixels).is_err() {
                eprintln!("koreink-reader: the engine did not draw the page ({w}x{h})");
            }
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
    #[cfg(test)]
    pub fn position(&mut self) -> Option<String> {
        self.view.position()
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

        let look = Look::for_size(600, 800, false);
        let mut b = Book::open(engine, &book_file(), 600, 800, look, Some(&root))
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
        let here = b.position();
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

        assert!(b.save());
        let Ok(Some(Value::Table(back))) = sdr::file::load(&file) else {
            panic!("saved file")
        };
        assert_eq!(back.text("koreader_only"), Some("kept"));
        assert_eq!(back.text("last_xpointer"), here.as_deref());
        assert!(
            back.number("percent_finished")
                .is_some_and(|p| p > 0.0 && p < 1.0)
        );
        assert!(back.number("cre_dom_version").is_some());
        assert_eq!(back.number("doc_pages"), Some(b.page_of().1 as f64));
        let _ = std::fs::remove_dir_all(&root);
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
