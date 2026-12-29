// SPDX-License-Identifier: MIT OR Apache-2.0
//! Holding a word looks it up (Kore Ink's docs/17, "Look up"; docs/design `ReaderDictionary`):
//! the definition in a panel, with arrows between dictionaries, and the dictionaries this book
//! puts first.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use fluent_bundle::FluentArgs;
use gtk::prelude::*;
use gtk4 as gtk;
use koreink_plugin::manifest::Place;

use crate::Reader;
use crate::dict::{self, Config, Found};
use crate::parts::{self, hbox, label, vbox};

const BOOK_DICTIONARIES: &str = "book-dictionaries";

/// Something a button does.
type Action = Rc<dyn Fn()>;

/// The look-up panel's state.
pub struct Looking {
    /// True while the panel shows a definition rather than the selection's tools.
    pub(crate) on: Cell<bool>,
    word: RefCell<String>,
    found: RefCell<Vec<Found>>,
    at: Cell<usize>,
    scroll: RefCell<Option<gtk::ScrolledWindow>>,
}

impl Looking {
    pub fn new() -> Looking {
        Looking {
            on: Cell::new(false),
            word: RefCell::new(String::new()),
            found: RefCell::new(Vec::new()),
            at: Cell::new(0),
            scroll: RefCell::new(None),
        }
    }
}

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

impl Reader {
    /// Look up the selected word (a hold that did not drag).
    pub(crate) fn look_up_selection(self: &Rc<Self>) {
        let (word, lang, mine) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            let Some(word) = book.selection().map(|s| s.text.clone()) else {
                return;
            };
            // The word looked up is marked in gray, as in the design; a highlight keeps the
            // look chosen for highlights.
            book.restyle_selection(crate::marks::Style::Shaded, "gray");
            (word, book.language(), book.dictionaries())
        };
        let c = Config::load(dict::config_file().as_deref());
        let found = dict::look_up(&word, &lang, &mine, &c);
        if !found.is_empty() {
            dict::remember(&word, &c);
        }
        *self.looking.word.borrow_mut() = word;
        *self.looking.found.borrow_mut() = found;
        self.looking.at.set(0);
        self.looking.on.set(true);
        self.show_lookup();
    }

    /// The definition shown, for a plugin.
    pub(crate) fn definition_shown(&self) -> Option<String> {
        let found = self.looking.found.borrow();
        let at = self.looking.at.get().min(found.len().saturating_sub(1));
        found.get(at).map(|f| f.text.clone())
    }

    /// Page turn buttons step through a long definition (docs/17). False when nothing is
    /// looked up.
    pub(crate) fn lookup_turn(&self, n: i32) -> bool {
        if !self.looking.on.get() {
            return false;
        }
        if let Some(s) = self.looking.scroll.borrow().as_ref() {
            let a = s.vadjustment();
            let step = a.page_size() * 0.9;
            let to = (a.value() + f64::from(n) * step).clamp(a.lower(), a.upper() - a.page_size());
            a.set_value(to);
        }
        true
    }

    fn show_lookup(self: &Rc<Self>) {
        let m = self.metrics.get();
        let t = &self.text;
        let panel = &self.marking.panel;
        clear(panel);
        panel.set_spacing(m.gap * 2);
        self.place_marking_panel();
        let word = self.looking.word.borrow().clone();
        let found = self.looking.found.borrow().clone();
        let at = self.looking.at.get().min(found.len().saturating_sub(1));

        // The word and Close.
        let top = hbox(m.gap);
        let title = label(&word, &["ki-reader-title"]);
        title.set_hexpand(true);
        title.set_xalign(0.0);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        top.append(&title);
        let close = parts::icon_button("x", m.touch / 2, &t.tr("reader-close"), true);
        let r = Rc::clone(self);
        close.connect_clicked(move |_| r.end_selection());
        top.append(&close);
        panel.append(&top);

        // The definition, with arrows between dictionaries.
        let group = vbox(0);
        group.add_css_class("ki-group");
        if let Some(f) = found.get(at) {
            let head = hbox(m.gap);
            head.add_css_class("ki-row");
            let prev = parts::icon_button(
                "caret-left",
                m.touch / 2,
                &t.tr("reader-dict-previous"),
                true,
            );
            let next =
                parts::icon_button("caret-right", m.touch / 2, &t.tr("reader-dict-next"), true);
            prev.set_sensitive(at > 0);
            next.set_sensitive(at + 1 < found.len());
            let name = label(&f.dict, &["ki-reader-dict-name"]);
            name.set_hexpand(true);
            name.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let r = Rc::clone(self);
            prev.connect_clicked(move |_| {
                r.looking.at.set(r.looking.at.get().saturating_sub(1));
                r.show_lookup();
            });
            let r = Rc::clone(self);
            next.connect_clicked(move |_| {
                r.looking.at.set(r.looking.at.get() + 1);
                r.show_lookup();
            });
            head.append(&prev);
            head.append(&name);
            head.append(&next);
            group.append(&head);
            let body = vbox(m.gap);
            body.add_css_class("ki-reader-definition");
            if f.word.to_lowercase() != word.to_lowercase() {
                let mut a = FluentArgs::new();
                a.set("word", f.word.clone());
                let l = label(&t.get("reader-dict-shown-for", Some(&a)), &["ki-caption"]);
                l.set_xalign(0.0);
                l.set_wrap(true);
                body.append(&l);
            }
            let words = label(&f.text, &[]);
            words.set_wrap(true);
            words.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            words.set_xalign(0.0);
            words.set_yalign(0.0);
            body.append(&words);
            let scroll = gtk::ScrolledWindow::new();
            scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
            let h = self.area.height();
            scroll.set_size_request(-1, (h / 4).max(m.row * 2));
            scroll.set_child(Some(&body));
            group.append(&scroll);
            *self.looking.scroll.borrow_mut() = Some(scroll);
        } else {
            let none = if dict::installed(&dict::data_dir()).is_empty() {
                t.tr("reader-dict-none-installed")
            } else {
                let mut a = FluentArgs::new();
                a.set("word", word.clone());
                t.get("reader-dict-not-found", Some(&a))
            };
            let l = label(&none, &[]);
            l.add_css_class("ki-reader-definition");
            l.set_wrap(true);
            l.set_xalign(0.0);
            group.append(&l);
            *self.looking.scroll.borrow_mut() = None;
        }
        panel.append(&group);

        // Highlight, Search, Dictionaries.
        let tools = hbox(0);
        tools.add_css_class("ki-segments");
        tools.add_css_class("ki-reader-tabs");
        tools.set_homogeneous(true);
        tools.set_overflow(gtk::Overflow::Hidden);
        let entries: [(&str, &str, Action); 3] = [
            ("highlighter", "reader-highlight", {
                let r = Rc::clone(self);
                Rc::new(move || {
                    if let Some(b) = r.book.borrow_mut().as_mut() {
                        let (style, color) = r.highlight_look();
                        b.restyle_selection(style, &color);
                        b.highlight();
                    }
                    r.end_selection();
                    r.save_later();
                })
            }),
            ("magnifying-glass", "reader-search", {
                let r = Rc::clone(self);
                Rc::new(move || {
                    let w = r.looking.word.borrow().clone();
                    r.end_selection();
                    r.search_for(&w);
                })
            }),
            ("book", "reader-dictionaries", {
                let r = Rc::clone(self);
                Rc::new(move || {
                    r.end_selection();
                    r.show_book_dictionaries(false);
                })
            }),
        ];
        for (icon, id, action) in entries {
            let words = t.tr(id);
            let b = gtk::Button::new();
            b.add_css_class("ki-segment");
            b.set_widget_name(&words);
            let inside = vbox(m.gap / 3);
            inside.append(&parts::icon(icon, m.touch / 2));
            inside.append(&gtk::Label::new(Some(&words)));
            b.set_child(Some(&inside));
            b.connect_clicked(move |_| action());
            tools.append(&b);
        }
        panel.append(&tools);
        self.plugin_tools(panel, &tools, Place::Lookup);
        panel.set_visible(true);
    }

    /// The dictionaries this book puts first: installed ones, in this book's order, each with an
    /// arrow to move it up. `from_more` sets where Back goes.
    pub(crate) fn show_book_dictionaries(self: &Rc<Self>, from_more: bool) {
        let m = self.metrics.get();
        let t = &self.text;
        let c = Config::load(dict::config_file().as_deref());
        let installed = dict::installed(&dict::data_dir());
        let (mine, lang) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            (book.dictionaries(), book.language())
        };
        // This book's order, then the first for its language, then Kore Ink's, then the rest.
        let mut order: Vec<String> = mine.clone();
        let mut add = |n: &str| {
            if installed.iter().any(|d| d.name == n) && !order.iter().any(|o| o == n) {
                order.push(n.to_owned());
            }
        };
        if let Some(f) = c.first_for(&lang) {
            add(f);
        }
        for n in &c.order {
            add(n);
        }
        for d in &installed {
            add(&d.name);
        }
        order.retain(|n| installed.iter().any(|d| &d.name == n));

        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &t.tr("reader-book-dictionaries"),
            &t.tr("reader-back"),
            move || {
                if from_more {
                    r.show_more();
                } else {
                    r.show_reading(false);
                }
            },
        ));
        let about = label(&t.tr("reader-book-dictionaries-about"), &[]);
        about.set_wrap(true);
        about.set_xalign(0.0);
        page.append(&about);
        if order.is_empty() {
            let l = label(&t.tr("reader-dict-none-installed"), &[]);
            l.set_wrap(true);
            l.set_xalign(0.0);
            page.append(&l);
        }
        let group = vbox(0);
        group.add_css_class("ki-group");
        for (i, name) in order.iter().enumerate() {
            let row = hbox(m.gap);
            row.add_css_class("ki-row");
            row.set_size_request(-1, m.row);
            let words = vbox(m.gap / 4);
            words.set_hexpand(true);
            words.set_valign(gtk::Align::Center);
            let n = label(name, &[]);
            n.set_xalign(0.0);
            n.set_ellipsize(gtk::pango::EllipsizeMode::End);
            words.append(&n);
            let count = installed
                .iter()
                .find(|d| &d.name == name)
                .map_or(0, |d| d.words);
            let mut a = FluentArgs::new();
            a.set("words", count);
            let k = label(&t.get("reader-dict-words", Some(&a)), &["ki-caption"]);
            k.set_xalign(0.0);
            words.append(&k);
            if c.off.contains(name) {
                let off = label(&t.tr("reader-dict-off"), &["ki-caption"]);
                off.set_xalign(0.0);
                words.append(&off);
            }
            row.append(&words);
            let up = parts::icon_button("caret-up", m.touch / 2, &t.tr("reader-dict-up"), false);
            up.set_widget_name(&format!("up:{name}"));
            up.set_sensitive(i > 0);
            let r = Rc::clone(self);
            let order = order.clone();
            up.connect_clicked(move |_| {
                if i == 0 {
                    return;
                }
                let mut moved = order.clone();
                moved.swap(i, i - 1);
                if let Some(b) = r.book.borrow_mut().as_mut() {
                    b.set_dictionaries(&moved);
                }
                r.save_later();
                r.show_book_dictionaries(from_more);
            });
            row.append(&up);
            group.append(&row);
        }
        page.append(&group);
        if !mine.is_empty() {
            let reset = parts::button(&t.tr("reader-dict-use-kore-ink"), &["ki-button"]);
            let r = Rc::clone(self);
            reset.connect_clicked(move |_| {
                if let Some(b) = r.book.borrow_mut().as_mut() {
                    b.set_dictionaries(&[]);
                }
                r.save_later();
                r.show_book_dictionaries(from_more);
            });
            page.append(&reset);
        }
        self.close_menu();
        self.show_page(BOOK_DICTIONARIES, &page);
    }
}
