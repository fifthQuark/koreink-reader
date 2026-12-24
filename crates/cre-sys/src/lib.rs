// SPDX-License-Identifier: MIT OR Apache-2.0
//! The book engine of KOReader (CREngine), unmodified, with safe Rust types around it
//! (Kore Ink's docs/07, "Between them"). All `unsafe` in the reader stays in this crate.
//!
//! The engine keeps global state and is not safe to use from two threads, so [`Engine`] is
//! neither `Send` nor `Sync`, and only one may exist at a time. One worker thread owns it.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int};
use std::marker::PhantomData;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

mod ffi {
    use std::ffi::{c_char, c_int};

    #[repr(C)]
    pub struct View {
        _private: [u8; 0],
    }

    unsafe extern "C" {
        pub fn cre_free(s: *mut c_char);
        pub fn cre_latest_dom_version() -> c_int;
        pub fn cre_init() -> c_int;
        pub fn cre_add_font(path: *const c_char) -> c_int;
        pub fn cre_font_count() -> c_int;
        pub fn cre_set_fallback_fonts(faces: *const c_char) -> c_int;
        pub fn cre_hyphenation_dir(dir: *const c_char) -> c_int;
        pub fn cre_view_new(width: c_int, height: c_int) -> *mut View;
        pub fn cre_view_free(v: *mut View);
        pub fn cre_view_set_int(v: *mut View, name: *const c_char, value: c_int) -> c_int;
        pub fn cre_view_set_string(
            v: *mut View,
            name: *const c_char,
            value: *const c_char,
        ) -> c_int;
        pub fn cre_view_resize(v: *mut View, width: c_int, height: c_int) -> c_int;
        pub fn cre_view_open(v: *mut View, path: *const c_char) -> c_int;
        pub fn cre_view_page_count(v: *mut View) -> c_int;
        pub fn cre_view_page(v: *mut View) -> c_int;
        pub fn cre_view_go_to_page(v: *mut View, page: c_int) -> c_int;
        pub fn cre_view_move(v: *mut View, pages: c_int) -> c_int;
        pub fn cre_view_draw(
            v: *mut View,
            pixels: *mut u32,
            width: c_int,
            height: c_int,
            stride: c_int,
        ) -> c_int;
        pub fn cre_view_position(v: *mut View) -> *mut c_char;
        pub fn cre_view_go_to_position(v: *mut View, xpointer: *const c_char) -> c_int;
        pub fn cre_view_title(v: *mut View) -> *mut c_char;
        pub fn cre_view_authors(v: *mut View) -> *mut c_char;
        pub fn cre_view_page_text(v: *mut View) -> *mut c_char;
        pub fn cre_view_chapter(v: *mut View) -> *mut c_char;
        pub fn cre_view_toc(v: *mut View) -> *mut c_char;
        pub fn cre_view_page_of(v: *mut View, xpointer: *const c_char) -> c_int;
        pub fn cre_view_find(
            v: *mut View,
            pattern: *const c_char,
            most: c_int,
            ignore_accents: c_int,
        ) -> *mut c_char;
        pub fn cre_view_select(
            v: *mut View,
            x1: c_int,
            y1: c_int,
            x2: c_int,
            y2: c_int,
        ) -> *mut c_char;
        pub fn cre_view_text_between(
            v: *mut View,
            from: *const c_char,
            to: *const c_char,
        ) -> *mut c_char;
        pub fn cre_view_boxes(v: *mut View, from: *const c_char, to: *const c_char) -> *mut c_char;
        pub fn cre_view_grow(
            v: *mut View,
            from: *const c_char,
            to: *const c_char,
            words: c_int,
        ) -> *mut c_char;
        pub fn cre_view_compare(v: *mut View, a: *const c_char, b: *const c_char) -> c_int;
        pub fn cre_view_link_at(v: *mut View, x: c_int, y: c_int) -> *mut c_char;
        pub fn cre_view_set_css(v: *mut View, css: *const c_char) -> c_int;
        pub fn cre_view_language(v: *mut View) -> *mut c_char;
        pub fn cre_font_faces() -> *mut c_char;
        pub fn cre_set_gamma_index(index: c_int) -> c_int;
    }
}

/// Engine settings by name (the engine's `lvdocviewprops.h`).
pub mod prop {
    /// Font size in pixels.
    pub const FONT_SIZE: &str = "crengine.font.size";
    /// Default font face.
    pub const FONT_FACE: &str = "font.face.default";
    /// Line spacing in percent.
    pub const LINE_SPACING: &str = "crengine.interline.space";
    /// Text color, 0xRRGGBB.
    pub const TEXT_COLOR: &str = "font.color.default";
    /// Page color, 0xRRGGBB.
    pub const PAGE_COLOR: &str = "background.color.default";
    /// Page margins in pixels.
    pub const MARGIN_TOP: &str = "crengine.page.margin.top";
    /// Page margins in pixels.
    pub const MARGIN_BOTTOM: &str = "crengine.page.margin.bottom";
    /// Page margins in pixels.
    pub const MARGIN_LEFT: &str = "crengine.page.margin.left";
    /// Page margins in pixels.
    pub const MARGIN_RIGHT: &str = "crengine.page.margin.right";
    /// The DOM version positions are written in (docs/07: set it as KOReader does).
    pub const DOM_VERSION: &str = "crengine.render.requested_dom_version";
    /// Font weight: 400 is regular, 700 bold, in between synthesized.
    pub const FONT_WEIGHT: &str = "font.face.base.weight";
    /// Use the book's own styles, 1 or 0.
    pub const BOOK_STYLES: &str = "crengine.doc.embedded.styles.enabled";
    /// Use the book's own fonts, 1 or 0.
    pub const BOOK_FONTS: &str = "crengine.doc.embedded.fonts.enabled";
    /// Hyphenation, 1 or 0.
    pub const HYPHENATION: &str = "crengine.textlang.hyphenation.enabled";
    /// Width of spaces between words, in percent of the font's.
    pub const WORD_SPACING: &str = "crengine.style.space.width.scale.percent";
}

/// The engine's stylesheet for EPUB and HTML books, which KOReader uses for them (its
/// `frontend/document/credocument.lua`).
pub const EPUB_CSS: &str = include_str!("../../../engine/crengine/cr3gui/data/epub.css");
/// The engine's stylesheet for FB2 and plain text, as KOReader uses it.
pub const FB2_CSS: &str = include_str!("../../../engine/crengine/cr3gui/data/fb2.css");

/// One entry in a book's contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    /// 1 for top-level chapters, 2 for parts inside them, and so on.
    pub level: u32,
    /// The page it starts on, from 0.
    pub page: usize,
    /// Its place, an XPointer.
    pub place: String,
    /// Its title.
    pub title: String,
}

/// One place a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The page, from 0.
    pub page: usize,
    /// The place, an XPointer.
    pub place: String,
    /// A few words around it.
    pub words: String,
}

/// Selected text: where it starts and ends, as XPointers, and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// Where it starts.
    pub start: String,
    /// Where it ends.
    pub end: String,
    /// The words, with single spaces.
    pub text: String,
}

/// A box on the page shown, in pixels from its top left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextBox {
    /// From the left.
    pub x: i32,
    /// From the top.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// A link on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// A footnote call: the note's place and its words.
    Note {
        /// Where the note is.
        place: String,
        /// The note's words.
        text: String,
    },
    /// A place in the book.
    Place(String),
    /// An address outside the book, such as a web page.
    Web(String),
}

/// Why something did not work. The engine gives no reasons, only success or failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Another [`Engine`] is alive.
    InUse,
    /// The engine refused or failed.
    Failed,
    /// A string had a zero byte, or a size was out of range.
    BadInput,
}

static IN_USE: AtomicBool = AtomicBool::new(false);

/// The engine, set up with fonts. Only one at a time.
#[derive(Debug)]
pub struct Engine {
    // Not Send or Sync: the engine's state is global and single-threaded.
    _single_thread: PhantomData<*const ()>,
}

fn cstring(s: &str) -> Result<CString, Error> {
    CString::new(s).map_err(|_| Error::BadInput)
}

fn path_cstring(p: &Path) -> Result<CString, Error> {
    use std::os::unix::ffi::OsStrExt;
    CString::new(p.as_os_str().as_bytes()).map_err(|_| Error::BadInput)
}

fn int(v: usize) -> Result<c_int, Error> {
    c_int::try_from(v).map_err(|_| Error::BadInput)
}

/// Take a string the engine allocated.
fn owned(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: the engine returns a NUL-terminated string from malloc, or null (checked above).
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    // SAFETY: `p` came from the engine's malloc and is freed once, here.
    unsafe { ffi::cre_free(p) };
    Some(s)
}

impl Engine {
    /// Start the engine. Fails with [`Error::InUse`] while another is alive.
    pub fn new() -> Result<Engine, Error> {
        if IN_USE.swap(true, Ordering::SeqCst) {
            return Err(Error::InUse);
        }
        // SAFETY: no other engine is alive (checked above), and this thread owns the new one.
        if unsafe { ffi::cre_init() } == 0 {
            IN_USE.store(false, Ordering::SeqCst);
            return Err(Error::Failed);
        }
        Ok(Engine {
            _single_thread: PhantomData,
        })
    }

    /// The DOM version new books are opened with: the newest this engine knows.
    pub fn latest_dom_version(&self) -> i32 {
        // SAFETY: reads a constant.
        unsafe { ffi::cre_latest_dom_version() }
    }

    /// Add a font file.
    pub fn add_font(&mut self, path: &Path) -> Result<(), Error> {
        let p = path_cstring(path)?;
        // SAFETY: `p` is a valid C string for the call; the engine copies it.
        match unsafe { ffi::cre_add_font(p.as_ptr()) } {
            0 => Err(Error::Failed),
            _ => Ok(()),
        }
    }

    /// The font faces the engine knows, by name, sorted.
    pub fn font_faces(&self) -> Vec<String> {
        faces()
    }

    /// Text contrast as KOReader's gamma index: 15 is normal, lower is softer, higher darker.
    pub fn set_gamma_index(&mut self, index: i32) -> Result<(), Error> {
        // SAFETY: the font manager exists while the engine does.
        match unsafe { ffi::cre_set_gamma_index(index) } {
            0 => Err(Error::Failed),
            _ => Ok(()),
        }
    }

    /// How many font faces are known.
    pub fn font_count(&self) -> usize {
        // SAFETY: the font manager exists while the engine does.
        usize::try_from(unsafe { ffi::cre_font_count() }).unwrap_or(0)
    }

    /// Faces to use for characters the book's font lacks, separated by `;`.
    pub fn set_fallback_fonts(&mut self, faces: &str) -> Result<(), Error> {
        let f = cstring(faces)?;
        // SAFETY: `f` is a valid C string for the call.
        match unsafe { ffi::cre_set_fallback_fonts(f.as_ptr()) } {
            0 => Err(Error::Failed),
            _ => Ok(()),
        }
    }

    /// Load hyphenation patterns from `dir`.
    pub fn hyphenation_dir(&mut self, dir: &Path) -> Result<(), Error> {
        let d = path_cstring(dir)?;
        // SAFETY: `d` is a valid C string for the call.
        match unsafe { ffi::cre_hyphenation_dir(d.as_ptr()) } {
            0 => Err(Error::Failed),
            _ => Ok(()),
        }
    }

    /// A view of `width` by `height` pixels, with no book yet.
    pub fn view(&mut self, width: usize, height: usize) -> Result<View<'_>, Error> {
        let (w, h) = (int(width)?, int(height)?);
        if w <= 0 || h <= 0 {
            return Err(Error::BadInput);
        }
        // SAFETY: the engine is alive for the view's lifetime, which borrows it.
        let raw = unsafe { ffi::cre_view_new(w, h) };
        if raw.is_null() {
            return Err(Error::Failed);
        }
        Ok(View {
            raw,
            width,
            height,
            _engine: PhantomData,
        })
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // The engine's font manager is left in place: KOReader never shuts it down either, and a
        // later Engine reuses it.
        IN_USE.store(false, Ordering::SeqCst);
    }
}

fn faces() -> Vec<String> {
    // SAFETY: called only while an engine, and so the font manager, exists.
    let mut faces: Vec<String> = owned(unsafe { ffi::cre_font_faces() })
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    faces.sort();
    faces.dedup();
    faces
}

/// One book on pages of a fixed size.
#[derive(Debug)]
pub struct View<'e> {
    raw: *mut ffi::View,
    width: usize,
    height: usize,
    _engine: PhantomData<&'e mut Engine>,
}

impl View<'_> {
    fn ok(r: c_int) -> Result<(), Error> {
        if r == 0 { Err(Error::Failed) } else { Ok(()) }
    }

    /// Set a whole-number setting, such as [`prop::FONT_SIZE`].
    pub fn set_int(&mut self, name: &str, value: i32) -> Result<(), Error> {
        let n = cstring(name)?;
        // SAFETY: `self.raw` is a live view; `n` is valid for the call.
        Self::ok(unsafe { ffi::cre_view_set_int(self.raw, n.as_ptr(), value) })
    }

    /// Set a text setting, such as [`prop::FONT_FACE`].
    pub fn set_string(&mut self, name: &str, value: &str) -> Result<(), Error> {
        let (n, v) = (cstring(name)?, cstring(value)?);
        // SAFETY: `self.raw` is a live view; both strings are valid for the call.
        Self::ok(unsafe { ffi::cre_view_set_string(self.raw, n.as_ptr(), v.as_ptr()) })
    }

    /// Change the page size.
    pub fn resize(&mut self, width: usize, height: usize) -> Result<(), Error> {
        let (w, h) = (int(width)?, int(height)?);
        if w <= 0 || h <= 0 {
            return Err(Error::BadInput);
        }
        // SAFETY: `self.raw` is a live view.
        Self::ok(unsafe { ffi::cre_view_resize(self.raw, w, h) })?;
        self.width = width;
        self.height = height;
        Ok(())
    }

    /// The page size.
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// The stylesheet the book is laid out with, under the book's own: [`EPUB_CSS`] or
    /// [`FB2_CSS`]. Set it before [`View::open`].
    pub fn set_css(&mut self, css: &str) -> Result<(), Error> {
        let c = cstring(css)?;
        // SAFETY: `self.raw` is a live view; `c` is valid for the call.
        Self::ok(unsafe { ffi::cre_view_set_css(self.raw, c.as_ptr()) })
    }

    /// Open a book and lay it out.
    pub fn open(&mut self, path: &Path) -> Result<(), Error> {
        let p = path_cstring(path)?;
        // SAFETY: `self.raw` is a live view; `p` is valid for the call.
        Self::ok(unsafe { ffi::cre_view_open(self.raw, p.as_ptr()) })
    }

    /// Number of pages at the current settings.
    pub fn page_count(&mut self) -> usize {
        // SAFETY: `self.raw` is a live view.
        usize::try_from(unsafe { ffi::cre_view_page_count(self.raw) }).unwrap_or(0)
    }

    /// The page shown, from 0.
    pub fn page(&mut self) -> usize {
        // SAFETY: `self.raw` is a live view.
        usize::try_from(unsafe { ffi::cre_view_page(self.raw) }).unwrap_or(0)
    }

    /// Show page `page`, from 0.
    pub fn go_to_page(&mut self, page: usize) -> Result<(), Error> {
        let p = int(page)?;
        // SAFETY: `self.raw` is a live view.
        Self::ok(unsafe { ffi::cre_view_go_to_page(self.raw, p) })
    }

    /// Move forward (positive) or back (negative) by pages. Fails at either end.
    pub fn turn(&mut self, pages: i32) -> Result<(), Error> {
        // SAFETY: `self.raw` is a live view.
        Self::ok(unsafe { ffi::cre_view_move(self.raw, pages) })
    }

    /// Draw the page shown into `pixels`, one 0xAARRGGBB word per pixel, rows of the view's
    /// width, as Cairo's ARGB32 format expects.
    pub fn draw(&mut self, pixels: &mut [u32]) -> Result<(), Error> {
        let needed = self.width.checked_mul(self.height).ok_or(Error::BadInput)?;
        if pixels.len() < needed {
            return Err(Error::BadInput);
        }
        let stride = int(self.width.checked_mul(4).ok_or(Error::BadInput)?)?;
        let (w, h) = (int(self.width)?, int(self.height)?);
        // SAFETY: `pixels` holds at least width * height words (checked above), and the engine
        // writes only `h` rows of `stride` bytes.
        Self::ok(unsafe { ffi::cre_view_draw(self.raw, pixels.as_mut_ptr(), w, h, stride) })
    }

    /// Where the page shown starts, as an XPointer that stays valid at other sizes and fonts.
    pub fn position(&mut self) -> Option<String> {
        // SAFETY: `self.raw` is a live view.
        owned(unsafe { ffi::cre_view_position(self.raw) })
    }

    /// Show the page holding `xpointer`.
    pub fn go_to_position(&mut self, xpointer: &str) -> Result<(), Error> {
        let x = cstring(xpointer)?;
        // SAFETY: `self.raw` is a live view; `x` is valid for the call.
        Self::ok(unsafe { ffi::cre_view_go_to_position(self.raw, x.as_ptr()) })
    }

    /// The book's title.
    pub fn title(&mut self) -> String {
        // SAFETY: `self.raw` is a live view.
        owned(unsafe { ffi::cre_view_title(self.raw) }).unwrap_or_default()
    }

    /// The title of the chapter the page shown is in, the deepest one in the contents.
    pub fn chapter(&mut self) -> Option<String> {
        // SAFETY: `self.raw` is a live view.
        owned(unsafe { ffi::cre_view_chapter(self.raw) }).filter(|s| !s.is_empty())
    }

    /// The book's language, as its metadata gives it, such as `en` or `he-IL`. Empty when
    /// unknown.
    pub fn language(&mut self) -> String {
        // SAFETY: `self.raw` is a live view.
        owned(unsafe { ffi::cre_view_language(self.raw) })
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    /// The book's authors.
    pub fn authors(&mut self) -> String {
        // SAFETY: `self.raw` is a live view.
        owned(unsafe { ffi::cre_view_authors(self.raw) }).unwrap_or_default()
    }

    /// The contents, in order, with nested entries after their parent.
    pub fn toc(&mut self) -> Vec<TocEntry> {
        // SAFETY: `self.raw` is a live view.
        let text = owned(unsafe { ffi::cre_view_toc(self.raw) }).unwrap_or_default();
        text.lines()
            .filter_map(|l| {
                let mut parts = l.splitn(4, '\t');
                Some(TocEntry {
                    level: parts.next()?.parse().ok()?,
                    page: parts.next()?.parse().ok()?,
                    place: parts.next()?.to_owned(),
                    title: parts.next()?.trim().to_owned(),
                })
            })
            .collect()
    }

    /// The page, from 0, that holds `xpointer`.
    pub fn page_of(&mut self, xpointer: &str) -> Option<usize> {
        let x = cstring(xpointer).ok()?;
        // SAFETY: `self.raw` is a live view; `x` is valid for the call.
        usize::try_from(unsafe { ffi::cre_view_page_of(self.raw, x.as_ptr()) }).ok()
    }

    /// Search the whole book for `pattern`, ignoring case (and accents with `ignore_accents`),
    /// at most `most` places, in book order.
    pub fn find(&mut self, pattern: &str, most: usize, ignore_accents: bool) -> Vec<Found> {
        let (Ok(p), Ok(m)) = (cstring(pattern), int(most)) else {
            return Vec::new();
        };
        // SAFETY: `self.raw` is a live view; `p` is valid for the call.
        let text = owned(unsafe {
            ffi::cre_view_find(self.raw, p.as_ptr(), m, c_int::from(ignore_accents))
        })
        .unwrap_or_default();
        text.lines()
            .filter_map(|l| {
                let mut parts = l.splitn(3, '\t');
                Some(Found {
                    page: parts.next()?.parse().ok()?,
                    place: parts.next()?.to_owned(),
                    words: parts.next()?.trim().to_owned(),
                })
            })
            .collect()
    }

    /// The font faces the engine knows, as [`Engine::font_faces`], while the engine lends itself
    /// to this view.
    pub fn font_faces(&self) -> Vec<String> {
        faces()
    }

    /// Text contrast, as [`Engine::set_gamma_index`]. The page must be drawn again.
    pub fn set_gamma_index(&mut self, index: i32) -> Result<(), Error> {
        // SAFETY: the font manager exists while the engine does, and the view holds it.
        match unsafe { ffi::cre_set_gamma_index(index) } {
            0 => Err(Error::Failed),
            _ => Ok(()),
        }
    }

    /// The words from the one at (`x1`, `y1`) to the one at (`x2`, `y2`), points on the page in
    /// pixels, in either order. `None` when there is no word at the first point.
    pub fn select(&mut self, from: (i32, i32), to: (i32, i32)) -> Option<Selection> {
        // SAFETY: `self.raw` is a live view.
        let text = owned(unsafe { ffi::cre_view_select(self.raw, from.0, from.1, to.0, to.1) })?;
        let mut parts = text.splitn(3, '\t');
        let start = parts.next()?.to_owned();
        let end = parts.next()?.to_owned();
        let words = parts.next()?.trim().to_owned();
        (!start.is_empty()).then_some(Selection {
            start,
            end,
            text: words,
        })
    }

    /// Move the end of a selection `words` words on, or back when negative (never past its
    /// first word), or with 0 to the end of the sentence. `None` when it cannot move.
    pub fn grow(&mut self, selection: &Selection, words: i32) -> Option<Selection> {
        let (a, b) = (
            cstring(&selection.start).ok()?,
            cstring(&selection.end).ok()?,
        );
        // SAFETY: `self.raw` is a live view; both strings are valid for the call.
        let text = owned(unsafe { ffi::cre_view_grow(self.raw, a.as_ptr(), b.as_ptr(), words) })?;
        let (end, words) = text.split_once('\t')?;
        Some(Selection {
            start: selection.start.clone(),
            end: end.to_owned(),
            text: words.trim().to_owned(),
        })
    }

    /// Which of two places comes first in the book. Equal when either is not found.
    pub fn compare(&mut self, a: &str, b: &str) -> std::cmp::Ordering {
        let (Ok(x), Ok(y)) = (cstring(a), cstring(b)) else {
            return std::cmp::Ordering::Equal;
        };
        // SAFETY: `self.raw` is a live view; both strings are valid for the call.
        unsafe { ffi::cre_view_compare(self.raw, x.as_ptr(), y.as_ptr()) }.cmp(&0)
    }

    /// The link at a point of the page, in pixels.
    pub fn link_at(&mut self, x: i32, y: i32) -> Option<Link> {
        // SAFETY: `self.raw` is a live view.
        let text = owned(unsafe { ffi::cre_view_link_at(self.raw, x, y) })?;
        let mut parts = text.splitn(4, '\t');
        let kind = parts.next()?;
        let href = parts.next()?.to_owned();
        let target = parts.next().unwrap_or_default().to_owned();
        let words = parts.next().unwrap_or_default().trim().to_owned();
        match kind {
            "note" if !target.is_empty() => Some(Link::Note {
                place: target,
                text: words,
            }),
            "page" if !target.is_empty() => Some(Link::Place(target)),
            "web" => Some(Link::Web(href)),
            _ => None,
        }
    }

    /// The words between two places.
    pub fn text_between(&mut self, from: &str, to: &str) -> String {
        let (Ok(a), Ok(b)) = (cstring(from), cstring(to)) else {
            return String::new();
        };
        // SAFETY: `self.raw` is a live view; both strings are valid for the call.
        owned(unsafe { ffi::cre_view_text_between(self.raw, a.as_ptr(), b.as_ptr()) })
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    /// The boxes the text between two places covers on the page shown: one or more for each
    /// line. Empty when none of it is on this page.
    pub fn boxes(&mut self, from: &str, to: &str) -> Vec<TextBox> {
        let (Ok(a), Ok(b)) = (cstring(from), cstring(to)) else {
            return Vec::new();
        };
        // SAFETY: `self.raw` is a live view; both strings are valid for the call.
        let text = owned(unsafe { ffi::cre_view_boxes(self.raw, a.as_ptr(), b.as_ptr()) })
            .unwrap_or_default();
        text.lines()
            .filter_map(|l| {
                let mut n = l.split(' ').map(|v| v.parse::<i32>().ok());
                Some(TextBox {
                    x: n.next()??,
                    y: n.next()??,
                    width: n.next()??,
                    height: n.next()??,
                })
            })
            .filter(|b| b.width > 0 && b.height > 0)
            .collect()
    }

    /// The words on the page shown.
    pub fn page_text(&mut self) -> String {
        // SAFETY: `self.raw` is a live view.
        owned(unsafe { ffi::cre_view_page_text(self.raw) }).unwrap_or_default()
    }
}

impl Drop for View<'_> {
    fn drop(&mut self) {
        // SAFETY: `self.raw` came from cre_view_new and is freed once, here.
        unsafe { ffi::cre_view_free(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_with_zero_bytes_are_refused() {
        assert_eq!(cstring("a\0b"), Err(Error::BadInput));
        assert!(cstring("ok").is_ok());
    }
}
