// SPDX-License-Identifier: MIT OR Apache-2.0
//! `koreink-reader BOOK`: Kore Ink's built-in reader (Kore Ink's docs/17, "The reading page").
//!
//! The book fills the window with one status line: the chapter on the left, the page on the right.
//! Tap or swipe the sides, or press the page keys, to turn pages; each turn is one redraw. The place
//! is kept in KOReader's settings format in the reader's own notes folder (docs/07).
#![forbid(unsafe_code)]

mod book;
mod text;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use gtk4 as gtk;

use book::{Book, Look};
use text::Text;

const APP_ID: &str = "org.koreink.Reader";
/// The place is written this long after the last page turn, and when the window closes.
const SAVE_AFTER: Duration = Duration::from_secs(2);

struct Options {
    book: Option<PathBuf>,
    dark: bool,
}

fn options() -> Options {
    let mut o = Options {
        book: None,
        dark: kore_ink_dark(),
    };
    for a in std::env::args_os().skip(1) {
        match a.to_str() {
            Some("--dark") => o.dark = true,
            Some("--light") => o.dark = false,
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
    text: Text,
    options: Options,
    engine: RefCell<Option<&'static mut cre_sys::Engine>>,
    book: RefCell<Option<Book>>,
    failed: Cell<bool>,
    area: gtk::DrawingArea,
    chapter: gtk::Label,
    pages: gtk::Label,
    message: gtk::Label,
    save_round: Cell<u64>,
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
        let look = Look::for_size(width, height, self.options.dark);
        let root = book::notes_root();
        match Book::open(engine, &path, width, height, look, Some(&root)) {
            Ok(b) => {
                *self.book.borrow_mut() = Some(b);
                self.update_status();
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
    }

    fn turn(self: &Rc<Self>, n: i32) {
        let turned = self.book.borrow_mut().as_mut().is_some_and(|b| b.turn(n));
        if turned {
            self.update_status();
            self.area.queue_draw();
            self.save_later();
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
    }

    fn save_now(&self) {
        if let Some(b) = self.book.borrow_mut().as_mut() {
            b.save();
        }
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

    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    reader.area.set_vexpand(true);
    reader.area.set_hexpand(true);
    column.append(&reader.area);
    column.append(&reader.message);

    let status = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    status.add_css_class("ki-reader-status");
    reader.chapter.set_xalign(0.0);
    reader.chapter.set_hexpand(true);
    reader.chapter.set_ellipsize(gtk::pango::EllipsizeMode::End);
    reader.pages.set_xalign(1.0);
    status.append(&reader.chapter);
    status.append(&reader.pages);
    column.append(&status);
    window.set_child(Some(&column));

    // Colors and the status line's size and margins, from the window's size.
    let css = gtk::CssProvider::new();
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let dark = reader.options.dark;
    let style = move |w: i32, h: i32| {
        let (fg, bg) = if dark {
            ("#ffffff", "#000000")
        } else {
            ("#000000", "#ffffff")
        };
        let size = (h / 50).max(10);
        let side = w * 3 / 40;
        css.load_from_string(&format!(
            "window, .ki-reader-status {{ background-color: {bg}; color: {fg}; }}\n\
             .ki-reader-status {{ font-size: {size}px; padding: 0 {side}px {pad}px {side}px; }}\n\
             label {{ color: {fg}; }}",
            pad = h / 60
        ));
    };
    style(600, 800);
    {
        let r = Rc::clone(reader);
        reader
            .area
            .set_draw_func(move |_, cr, w, h| r.draw(cr, w, h));
    }
    {
        let r = Rc::clone(reader);
        reader.area.connect_resize(move |_, w, h| {
            style(w, h);
            r.update_status();
        });
    }

    // Tap the sides to turn; the middle is for the menu.
    let click = gtk::GestureClick::new();
    {
        let r = Rc::clone(reader);
        click.connect_released(move |g, n, x, _| {
            if n != 1 {
                return;
            }
            let w = f64::from(g.widget().map(|w| w.width()).unwrap_or(1));
            if x < w / 3.0 {
                r.turn(-1);
            } else if x > w * 2.0 / 3.0 {
                r.turn(1);
            }
        });
    }
    reader.area.add_controller(click);

    let swipe = gtk::GestureSwipe::new();
    {
        let r = Rc::clone(reader);
        swipe.connect_swipe(move |_, vx, vy| {
            if vx.abs() > vy.abs() && vx.abs() > 200.0 {
                r.turn(if vx < 0.0 { 1 } else { -1 });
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
            let n = match key {
                Key::Page_Down
                | Key::Right
                | Key::Down
                | Key::space
                | Key::KP_Page_Down
                | Key::KP_Right => 1,
                Key::Page_Up
                | Key::Left
                | Key::Up
                | Key::BackSpace
                | Key::KP_Page_Up
                | Key::KP_Left => -1,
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
}

fn main() -> glib::ExitCode {
    let options = options();
    if gtk::init().is_err() {
        // No display to show the book on; GTK has already said why.
        return glib::ExitCode::FAILURE;
    }
    let text = Text::from_env();
    let engine = cre_sys::Engine::new().ok().map(|mut e| {
        book::add_system_fonts(&mut e);
        let _ = e.set_fallback_fonts("Noto Serif;Noto Sans CJK JP;DejaVu Serif;DejaVu Sans");
        // One engine for the life of the program.
        &mut *Box::leak(Box::new(e))
    });
    let message = gtk::Label::new(None);
    let reader = Rc::new(Reader {
        text,
        options,
        engine: RefCell::new(engine),
        book: RefCell::new(None),
        failed: Cell::new(false),
        area: gtk::DrawingArea::new(),
        chapter: gtk::Label::new(None),
        pages: gtk::Label::new(None),
        message,
        save_round: Cell::new(0),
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
