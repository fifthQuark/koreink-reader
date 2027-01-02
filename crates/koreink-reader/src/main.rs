// SPDX-License-Identifier: MIT OR Apache-2.0
//! `koreink-reader BOOK`: Kore Ink's built-in reader (Kore Ink's docs/17, "The reading page").
//!
//! The book fills the window with one status line: the chapter on the left, the page on the right.
//! Tap or swipe the sides, or press the page keys, to turn pages; each turn is one redraw. The place
//! is kept in KOReader's settings format in the reader's own notes folder (docs/07). A tap in the
//! middle opens the menu (`menu.rs`).
#![forbid(unsafe_code)]

mod about_ui;
mod book;
mod control;
mod dict;
mod dict_ui;
mod links_ui;
mod marks;
mod marks_ui;
mod menu;
mod parts;
mod plugins;
mod plugins_ui;
mod settings;
mod sleep;
mod status_ui;
mod style;
mod sync;
mod sync_ui;
mod text;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use gtk4 as gtk;

use book::Book;
use settings::Settings;
use style::Metrics;
use text::Text;

const APP_ID: &str = "org.koreink.Reader";
/// Fonts for letters the book's font lacks, such as Hebrew in Literata, in the order tried.
const FALLBACK_FONTS: &str = "Noto Serif|Noto Serif Hebrew|Noto Sans Hebrew|Noto Naskh Arabic|\
Noto Sans Arabic|Noto Serif CJK JP|Noto Sans CJK JP|DejaVu Serif|DejaVu Sans|FreeSerif|FreeSans";

/// The place is written this long after the last page turn, and when the window closes.
const SAVE_AFTER: Duration = Duration::from_secs(2);

struct Options {
    book: Option<PathBuf>,
    dark: bool,
    /// `--locked`: Kore Ink's Reading mode (its docs/18), where the reader opens nothing
    /// outside the book: no plugins and no saving notes to a file.
    locked: bool,
    /// `--press NAME` and `--type NAME=TEXT`, for screenshots and checks, three seconds apart.
    steps: Vec<(String, Option<String>)>,
}

fn options() -> Options {
    options_from(std::env::args_os().skip(1), kore_ink_dark())
}

/// The options in `args`, with `dark` unless they say otherwise.
fn options_from(mut args: impl Iterator<Item = std::ffi::OsString>, dark: bool) -> Options {
    let mut o = Options {
        book: None,
        dark,
        locked: false,
        steps: Vec::new(),
    };
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--locked") => o.locked = true,
            Some("--dark") => o.dark = true,
            Some("--light") => o.dark = false,
            Some("--press") => {
                if let Some(n) = args.next().and_then(|n| n.into_string().ok()) {
                    o.steps.push((n, None));
                }
            }
            Some("--type") => {
                if let Some(v) = args.next().and_then(|n| n.into_string().ok())
                    && let Some((n, t)) = v.split_once('=')
                {
                    o.steps.push((n.to_owned(), Some(t.to_owned())));
                }
            }
            // An option this reader does not know is never taken for a book (Kore Ink gave
            // `--locked` before the reader knew it, and the book was then not found).
            Some(s) if s.starts_with("--") => {}
            _ => o.book = Some(PathBuf::from(a)),
        }
    }
    o
}

/// Kore Ink's dark mode, from the shell's settings (`~/.config/koreink/shell.toml`, `dark = true`).
fn kore_ink_dark() -> bool {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let Some(file) = config.map(|c| c.join("koreink/shell.toml")) else {
        return false;
    };
    std::fs::read_to_string(file)
        .map(|s| {
            s.lines().any(|l| {
                let l: String = l.chars().filter(|c| !c.is_whitespace()).collect();
                l == "dark=true"
            })
        })
        .unwrap_or(false)
}

struct Reader {
    text: Rc<Text>,
    options: Options,
    engine: RefCell<Option<&'static mut cre_sys::Engine>>,
    book: RefCell<Option<Book>>,
    failed: Cell<bool>,
    area: gtk::DrawingArea,
    status: gtk::Box,
    chapter: gtk::Label,
    pages: gtk::Label,
    message: gtk::Label,
    save_round: Cell<u64>,
    /// The reading page, then the menu's pages over it.
    stack: gtk::Stack,
    window: RefCell<Option<gtk::ApplicationWindow>>,
    css: gtk::CssProvider,
    css_text: RefCell<String>,
    metrics: Cell<Metrics>,
    /// The settings for all books, from `reader.conf`.
    all_books: RefCell<Settings>,
    /// The menu's state and widgets.
    menu: menu::Menu,
    /// Sync my place: the account, and the book's name on the server.
    sync: RefCell<sync::Account>,
    document: RefCell<Option<String>>,
    /// Page turns since the place was last sent.
    unsent: Cell<bool>,
    /// The book just opened: fetch its place from the sync server.
    fetch_due: Cell<bool>,
    /// The next time the place is synced by itself (`sync_ui.rs`).
    sync_timer: RefCell<Option<glib::SourceId>>,
    /// Saving and sending the place before the device sleeps (`sleep.rs`).
    sleep_watch: RefCell<Option<Rc<sleep::SleepWatch>>>,
    /// Selecting text, highlights and bookmarks.
    marking: marks_ui::Marking,
    /// Back after following a link.
    linking: links_ui::Linking,
    /// The word looked up.
    looking: dict_ui::Looking,
    /// Plugins that work with the open book.
    plugging: plugins_ui::Plugging,
}

impl Reader {
    /// Open the book the first time the page has a size.
    fn ensure_open(&self, width: usize, height: usize) {
        if self.book.borrow().is_some() || self.failed.get() {
            return;
        }
        let Some(path) = self.options.book.clone() else {
            self.fail(self.text.get("reader-no-book", None));
            return;
        };
        let Some(engine) = self.engine.borrow_mut().take() else {
            return;
        };
        let root = book::notes_root();
        let all = self.all_books.borrow().clone();
        match Book::open(
            engine,
            &path,
            width,
            height,
            &all,
            self.options.dark,
            Some(&root),
        ) {
            Ok(b) => {
                *self.book.borrow_mut() = Some(b);
                *self.document.borrow_mut() = sync::document_id(&path);
                self.fetch_due.set(true);
                self.update_status();
                if let Ok(full) = path.canonicalize() {
                    control::reading(&full);
                }
            }
            Err(_) => self.fail(self.text.get("reader-cannot-open", None)),
        }
    }

    fn fail(&self, message: String) {
        self.failed.set(true);
        self.message.set_text(&message);
        self.message.set_visible(true);
        self.area.set_visible(false);
    }

    fn update_status(&self) {
        let mut b = self.book.borrow_mut();
        let Some(book) = b.as_mut() else { return };
        let (page, pages) = book.page_of();
        self.pages.set_text(&self.text.page_of(page, pages));
        self.chapter
            .set_text(&book.chapter().unwrap_or_else(|| book.title()));
        self.status.set_visible(book.settings().status_line);
    }

    /// After the page moved or changed: the status line, the page, the menu and saving.
    fn page_changed(self: &Rc<Self>) {
        control::page_turned();
        self.plugin_moved_on();
        self.update_status();
        self.area.queue_draw();
        self.save_later();
        self.menu_page_changed();
    }

    /// A tap on a side of the page at `x`: the right side turns forward, or the left side in a
    /// book read from right to left (docs/17).
    pub(crate) fn tap_side(self: &Rc<Self>, x: f64) {
        let w = f64::from(self.area.width().max(1));
        let forward = (x > w / 2.0) != self.right_to_left();
        self.turn(if forward { 1 } else { -1 });
    }

    /// True when this book's pages go from right to left.
    fn right_to_left(&self) -> bool {
        self.book
            .borrow_mut()
            .as_mut()
            .is_some_and(|b| b.right_to_left())
    }

    fn turn(self: &Rc<Self>, n: i32) {
        // A list in the menu takes the page turn buttons while it is shown (docs/17).
        if self.menu_turn(n) {
            return;
        }
        // While text is selected they grow or shrink it by a word.
        // A definition takes them to step through it.
        if self.selecting() {
            if !self.lookup_turn(n) {
                self.grow_selection(n);
            }
            return;
        }
        let turned = self.book.borrow_mut().as_mut().is_some_and(|b| b.turn(n));
        if turned {
            self.page_changed();
            self.link_page_turned();
        } else if n > 0 && self.book.borrow_mut().as_mut().is_some_and(|b| b.at_end()) {
            // Past the last page: ask whether the book is finished.
            self.reached_end();
        }
    }

    fn save_later(self: &Rc<Self>) {
        let round = self.save_round.get() + 1;
        self.save_round.set(round);
        let me = Rc::downgrade(self);
        glib::timeout_add_local_once(SAVE_AFTER, move || {
            if let Some(me) = me.upgrade()
                && me.save_round.get() == round
                && let Some(b) = me.book.borrow_mut().as_mut()
            {
                b.save();
            }
        });
        self.unsent.set(true);
        self.send_place_later();
    }

    fn save_now(&self) {
        if let Some(b) = self.book.borrow_mut().as_mut() {
            b.save();
        }
        self.send_place_now();
    }

    /// The stylesheet for a window `width` by `height`, loaded again only when it changes.
    fn restyle(&self, width: i32, height: i32) {
        let (css, m) = style::stylesheet(width, height, self.options.dark);
        let side = width * 3 / 40;
        let pad = height / 60;
        let css = format!("{css}\n.ki-reader-status {{ padding: 0 {side}px {pad}px {side}px; }}\n");
        if self.css_text.borrow().as_str() != css {
            self.css.load_from_string(&css);
            *self.css_text.borrow_mut() = css;
        }
        self.metrics.set(m);
    }

    fn draw(&self, cr: &cairo::Context, width: i32, height: i32) {
        let scale = self.area.scale_factor().max(1);
        let (w, h) = (
            usize::try_from(width * scale).unwrap_or(0),
            usize::try_from(height * scale).unwrap_or(0),
        );
        if w == 0 || h == 0 {
            return;
        }
        self.ensure_open(w, h);
        let mut b = self.book.borrow_mut();
        let Some(book) = b.as_mut() else { return };
        book.resize(w, h);
        let (pixels, pw, ph) = book.pixels();
        let (Ok(pw32), Ok(ph32)) = (i32::try_from(pw), i32::try_from(ph)) else {
            return;
        };
        let Ok(mut surface) = cairo::ImageSurface::create(cairo::Format::Rgb24, pw32, ph32) else {
            return;
        };
        let stride = usize::try_from(surface.stride()).unwrap_or(0);
        if let Ok(mut data) = surface.data() {
            for (y, row) in pixels.chunks_exact(pw).enumerate().take(ph) {
                let dst = &mut data[y * stride..y * stride + pw * 4];
                for (d, p) in dst.as_chunks_mut::<4>().0.iter_mut().zip(row) {
                    *d = p.to_ne_bytes();
                }
            }
        }
        cr.scale(1.0 / f64::from(scale), 1.0 / f64::from(scale));
        if cr.set_source_surface(&surface, 0.0, 0.0).is_ok() {
            let _ = cr.paint();
        }
    }
}

fn build(app: &gtk::Application, reader: &Rc<Reader>) {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .default_width(600)
        .default_height(800)
        .build();
    window.set_title(Some(&reader.text.get("reader-untitled", None)));
    // The book fills the screen (docs/17).
    window.set_decorated(false);
    window.fullscreen();

    window.add_css_class("koreink");
    window.add_css_class("koreink-reader");
    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    reader.area.set_vexpand(true);
    reader.area.set_hexpand(true);
    column.append(&reader.area);
    column.append(&reader.message);

    reader.status.add_css_class("ki-reader-status");
    reader.chapter.set_xalign(0.0);
    reader.chapter.set_hexpand(true);
    reader.chapter.set_ellipsize(gtk::pango::EllipsizeMode::End);
    reader.pages.set_xalign(1.0);
    reader.status.append(&reader.chapter);
    reader.status.append(&reader.pages);
    column.append(&reader.status);

    // The menu's two panels lie over the page, which stays visible between them (docs/17).
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&column));
    reader.menu.attach(&overlay);
    reader.marking.attach(&overlay);
    reader.linking.attach(&overlay);
    reader.stack.add_named(&overlay, Some(menu::READING));
    reader
        .stack
        .set_transition_type(gtk::StackTransitionType::None);
    window.set_child(Some(&reader.stack));
    *reader.window.borrow_mut() = Some(window.clone());

    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &reader.css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        if style::register_icons(&display).is_err() {
            eprintln!("koreink-reader: the icons could not be loaded");
        }
    }
    reader.restyle(600, 800);
    {
        let r = Rc::clone(reader);
        reader.area.set_draw_func(move |_, cr, w, h| {
            r.draw(cr, w, h);
            if r.fetch_due.take() {
                let r = Rc::clone(&r);
                glib::idle_add_local_once(move || {
                    r.fetch_place();
                    r.schedule_sync();
                    if r.sleep_watch.borrow().is_none() {
                        let w = sleep::SleepWatch::new(&r);
                        *r.sleep_watch.borrow_mut() = w;
                    }
                });
            }
        });
    }
    {
        let r = Rc::clone(reader);
        window.connect_default_height_notify(move |w| {
            r.restyle(w.default_width(), w.default_height())
        });
    }
    {
        let r = Rc::clone(reader);
        reader.area.connect_resize(move |_, _, _| {
            if let Some(w) = r.window.borrow().as_ref() {
                let (ww, wh) = (w.width(), w.height());
                if ww > 0 && wh > 0 {
                    r.restyle(ww, wh);
                }
            }
            r.update_status();
        });
    }

    // Tap the sides to turn; the middle is for the menu.
    let click = gtk::GestureClick::new();
    {
        let r = Rc::clone(reader);
        click.connect_released(move |g, n, x, y| {
            if n != 1 || r.marking.held() {
                return;
            }
            let w = f64::from(g.widget().map(|w| w.width()).unwrap_or(1));
            if r.selecting() {
                // A tap on the page lets the selection go.
                r.end_selection();
            } else if r.menu_open() {
                // A tap on the page closes the menu (docs/17).
                r.close_menu();
            } else if r.menu.prompt.is_visible() {
                // A tap on the page closes a footnote or a question (docs/17).
                r.plugin_moved_on();
                r.menu.prompt.set_visible(false);
            } else if r.tap_link(x, y) || r.tap_mark(x, y) {
                // A tap on a link follows it; on a highlight, opens it.
            } else if x < w / 3.0 || x > w * 2.0 / 3.0 {
                r.tap_side(x);
            } else {
                r.open_menu();
            }
        });
    }
    reader.area.add_controller(click);

    // Hold a word to select it, and drag to select more (docs/17).
    let hold = gtk::GestureLongPress::new();
    {
        let r = Rc::clone(reader);
        hold.connect_pressed(move |_, x, y| r.hold(x, y));
    }
    reader.area.add_controller(hold);
    let drag = gtk::GestureDrag::new();
    {
        let r = Rc::clone(reader);
        drag.connect_drag_update(move |g, dx, dy| {
            if let Some((x, y)) = g.start_point() {
                r.drag_to(x + dx, y + dy);
            }
        });
        let r = Rc::clone(reader);
        drag.connect_drag_end(move |_, _, _| {
            if r.marking.held() {
                r.lift();
            }
        });
    }
    reader.area.add_controller(drag);

    let swipe = gtk::GestureSwipe::new();
    {
        let r = Rc::clone(reader);
        swipe.connect_swipe(move |_, vx, vy| {
            if r.marking.held() || r.selecting() {
                return;
            }
            if vx.abs() > vy.abs() && vx.abs() > 200.0 {
                let forward = (vx < 0.0) != r.right_to_left();
                r.turn(if forward { 1 } else { -1 });
            }
        });
    }
    reader.area.add_controller(swipe);

    // Page turn buttons arrive as keys (Kore Ink's docs/04).
    let keys = gtk::EventControllerKey::new();
    {
        let r = Rc::clone(reader);
        keys.connect_key_pressed(move |_, key, _, _| {
            use gdk::Key;
            match key {
                Key::Escape if r.selecting() => {
                    r.end_selection();
                    return glib::Propagation::Stop;
                }
                Key::Escape => {
                    r.menu_back();
                    return glib::Propagation::Stop;
                }
                Key::Menu | Key::F1 => {
                    if r.menu_open() {
                        r.close_menu();
                    } else {
                        r.open_menu();
                    }
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
            // Typing in a field is not turning pages.
            if r.typing() {
                return glib::Propagation::Proceed;
            }
            // Left and right follow the book's direction; page turn buttons always go on.
            let back = if r.right_to_left() { 1 } else { -1 };
            let n = match key {
                Key::Page_Down | Key::Down | Key::space | Key::KP_Page_Down => 1,
                Key::Page_Up | Key::Up | Key::BackSpace | Key::KP_Page_Up => -1,
                Key::Right | Key::KP_Right => -back,
                Key::Left | Key::KP_Left => back,
                _ => return glib::Propagation::Proceed,
            };
            r.turn(n);
            glib::Propagation::Stop
        });
    }
    window.add_controller(keys);

    {
        let r = Rc::clone(reader);
        window.connect_close_request(move |_| {
            r.save_now();
            glib::Propagation::Proceed
        });
    }
    window.present();
    for (i, (name, typed)) in reader.options.steps.iter().cloned().enumerate() {
        let r = Rc::clone(reader);
        let after = Duration::from_secs(3 * (u64::try_from(i).unwrap_or(0) + 1));
        glib::timeout_add_local_once(after, move || {
            if !r.press(&name, typed.as_deref()) {
                eprintln!("koreink-reader: nothing shown is named {name:?}");
            }
        });
    }
}

/// `koreink-reader --forget-from-sync FILE`: Kore Ink's Delete Now asks this, with the book's
/// file, when the person ticks the box to remove it from CrossPoint Sync too. Exits with
/// failure when it could not.
fn forget_from_sync(file: &std::path::Path) -> glib::ExitCode {
    let a = sync::Account::load();
    let done = a.can_forget() && sync::document_id(file).is_some_and(|doc| a.forget(&doc).is_ok());
    if done {
        glib::ExitCode::SUCCESS
    } else {
        eprintln!("koreink-reader: the book could not be removed from the sync server");
        glib::ExitCode::FAILURE
    }
}

fn main() -> glib::ExitCode {
    let mut first = std::env::args_os().skip(1);
    if first.next().as_deref() == Some(std::ffi::OsStr::new("--forget-from-sync")) {
        return first.next().map_or(glib::ExitCode::FAILURE, |f| {
            forget_from_sync(std::path::Path::new(&f))
        });
    }
    let options = options();
    if gtk::init().is_err() {
        // No display to show the book on; GTK has already said why.
        return glib::ExitCode::FAILURE;
    }
    let text = Rc::new(Text::from_env());
    if text.rtl() {
        gtk::Widget::set_default_direction(gtk::TextDirection::Rtl);
    }
    let engine = cre_sys::Engine::new().ok().map(|mut e| {
        book::add_system_fonts(&mut e);
        // The engine takes the names separated by "|", the first installed one used first.
        let _ = e.set_fallback_fonts(FALLBACK_FONTS);
        // One engine for the life of the program.
        &mut *Box::leak(Box::new(e))
    });
    let message = gtk::Label::new(None);
    let all_books = settings::load_all_books(settings::conf_file().as_deref());
    let reader = Rc::new(Reader {
        menu: menu::Menu::new(),
        text,
        options,
        engine: RefCell::new(engine),
        book: RefCell::new(None),
        failed: Cell::new(false),
        area: gtk::DrawingArea::new(),
        status: gtk::Box::new(gtk::Orientation::Horizontal, 12),
        chapter: gtk::Label::new(None),
        pages: gtk::Label::new(None),
        message,
        save_round: Cell::new(0),
        stack: gtk::Stack::new(),
        window: RefCell::new(None),
        css: gtk::CssProvider::new(),
        css_text: RefCell::new(String::new()),
        metrics: Cell::new(Metrics::plain(600, 800)),
        all_books: RefCell::new(all_books),
        sync: RefCell::new(sync::Account::load()),
        document: RefCell::new(None),
        unsent: Cell::new(false),
        fetch_due: Cell::new(false),
        sync_timer: RefCell::new(None),
        sleep_watch: RefCell::new(None),
        marking: marks_ui::Marking::new(),
        linking: links_ui::Linking::new(),
        looking: dict_ui::Looking::new(),
        plugging: plugins_ui::Plugging::new(),
    });
    reader.message.set_visible(false);
    reader.message.set_vexpand(true);
    reader.message.set_wrap(true);
    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    {
        let r = Rc::clone(&reader);
        app.connect_activate(move |app| build(app, &r));
    }
    let status = app.run_with_args(&["koreink-reader"]);
    reader.save_now();
    status
}

#[cfg(test)]
mod tests {
    #[test]
    fn locked_is_an_option_and_never_a_book() {
        let o = super::options_from(
            ["--locked", "/books/a.epub"].into_iter().map(Into::into),
            false,
        );
        assert!(o.locked);
        assert_eq!(
            o.book.as_deref(),
            Some(std::path::Path::new("/books/a.epub"))
        );
        let o = super::options_from(["--locked", "--later"].into_iter().map(Into::into), true);
        assert!(o.locked && o.dark);
        assert_eq!(o.book, None);
    }
}
