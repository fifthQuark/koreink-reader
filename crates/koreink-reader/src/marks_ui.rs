// SPDX-License-Identifier: MIT OR Apache-2.0
//! Selecting text, highlights, notes and bookmarks on the page, and the Notes page in the menu
//! (Kore Ink's docs/17, "Selected text" and "Top: finding your way"; docs/design `ReaderSelect`
//! and `ReaderNotes`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use fluent_bundle::FluentArgs;
use gtk::prelude::*;
use gtk4 as gtk;
use koreink_plugin::manifest::Place;

use crate::Reader;
use crate::marks::{self, COLORS, Mark, MarkdownWords, Style};
use crate::parts::{self, Pager, hbox, label, vbox};

/// Something a button does.
type Action = Rc<dyn Fn()>;

const NOTE: &str = "note";
const NOTES: &str = "notes";

/// Which entries the Notes page lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Show {
    All,
    Highlights,
    Bookmarks,
}

/// Selecting and changing marks on the page.
pub struct Marking {
    /// The panel under (or over) the selection.
    pub(crate) panel: gtk::Box,
    /// Where the hold started, in the page's pixels, while dragging to select.
    anchor: Cell<Option<(i32, i32)>>,
    /// True from a hold until the finger lifts, so the lift is not also a tap.
    held: Cell<bool>,
    /// True when the finger moved after the hold: select, rather than look up.
    dragged: Cell<bool>,
    /// The highlight being changed, when the panel is for one already made.
    editing: Cell<Option<usize>>,
    style: Cell<Style>,
    color: RefCell<String>,
    show: Cell<Show>,
    /// A line on the Notes page, such as where the file was saved.
    said: RefCell<Option<String>>,
}

impl Marking {
    pub fn new() -> Marking {
        Marking {
            panel: vbox(0),
            anchor: Cell::new(None),
            held: Cell::new(false),
            dragged: Cell::new(false),
            editing: Cell::new(None),
            style: Cell::new(Style::Shaded),
            color: RefCell::new(COLORS[0].to_owned()),
            show: Cell::new(Show::All),
            said: RefCell::new(None),
        }
    }

    /// Put the panel over the page.
    pub fn attach(&self, overlay: &gtk::Overlay) {
        self.panel.set_visible(false);
        overlay.add_overlay(&self.panel);
    }

    /// True from a hold until the finger lifts.
    pub fn held(&self) -> bool {
        self.held.get()
    }
}

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

impl Reader {
    /// Page pixels from a point on the page widget.
    fn page_point(&self, x: f64, y: f64) -> (i32, i32) {
        let s = f64::from(self.area.scale_factor().max(1));
        ((x * s) as i32, (y * s) as i32)
    }

    /// The style and color new highlights get.
    pub(crate) fn highlight_look(&self) -> (Style, String) {
        (
            self.marking.style.get(),
            self.marking.color.borrow().clone(),
        )
    }

    /// True while text is selected or a highlight's panel is shown.
    pub(crate) fn selecting(&self) -> bool {
        self.marking.panel.is_visible() || self.marking.anchor.get().is_some()
    }

    /// Hold a word: select it, and drag to select more.
    pub(crate) fn hold(self: &Rc<Self>, x: f64, y: f64) {
        if self.menu_open() {
            return;
        }
        let p = self.page_point(x, y);
        let (style, color) = (
            self.marking.style.get(),
            self.marking.color.borrow().clone(),
        );
        let found = self
            .book
            .borrow_mut()
            .as_mut()
            .and_then(|b| b.select(p, p, style, &color));
        if found.is_some() {
            self.marking.held.set(true);
            self.marking.dragged.set(false);
            self.marking.anchor.set(Some(p));
            self.marking.editing.set(None);
            self.marking.panel.set_visible(false);
            self.area.queue_draw();
        }
    }

    /// The finger moved while selecting.
    pub(crate) fn drag_to(self: &Rc<Self>, x: f64, y: f64) {
        let Some(from) = self.marking.anchor.get() else {
            return;
        };
        let p = self.page_point(x, y);
        // A finger that wobbles a little is still a hold.
        let near = self.metrics.get().gap.max(8);
        if !self.marking.dragged.get() && (p.0 - from.0).abs() < near && (p.1 - from.1).abs() < near
        {
            return;
        }
        self.marking.dragged.set(true);
        let (style, color) = (
            self.marking.style.get(),
            self.marking.color.borrow().clone(),
        );
        if let Some(b) = self.book.borrow_mut().as_mut() {
            b.select(from, p, style, &color);
        }
        self.area.queue_draw();
    }

    /// For checks: select from the start of the selection shown to another point.
    pub(crate) fn drag_again(self: &Rc<Self>, x: f64, y: f64) {
        let start = self
            .book
            .borrow()
            .as_ref()
            .and_then(|b| b.selection().map(|s| s.start.clone()));
        let Some(start) = start else { return };
        let p = self.page_point(x, y);
        let (style, color) = (
            self.marking.style.get(),
            self.marking.color.borrow().clone(),
        );
        if let Some(b) = self.book.borrow_mut().as_mut()
            && let Some(end) = b.select(p, p, style, &color).map(|s| s.end)
        {
            b.select_places(&start, &end, style, &color);
        }
        self.show_select_panel();
        self.area.queue_draw();
    }

    /// The finger lifted after a hold: show what can be done with the words.
    pub(crate) fn lift(self: &Rc<Self>) {
        // Hold a word: look it up. Hold and drag: select text (docs/17).
        if self.marking.anchor.take().is_some() {
            if self.marking.dragged.get() {
                self.show_select_panel();
            } else {
                self.look_up_selection();
            }
        }
        // The click that ends a hold comes after this; let it pass first.
        let r = Rc::clone(self);
        gtk::glib::idle_add_local_once(move || r.marking.held.set(false));
    }

    /// A tap on a highlight opens its panel. False when there is none there.
    pub(crate) fn tap_mark(self: &Rc<Self>, x: f64, y: f64) -> bool {
        let (px, py) = self.page_point(x, y);
        let found = self
            .book
            .borrow_mut()
            .as_mut()
            .and_then(|b| b.mark_at(px, py));
        let Some(m) = found else { return false };
        self.edit_mark(&m);
        true
    }

    fn edit_mark(self: &Rc<Self>, m: &Mark) {
        if let Some(style) = m.style {
            self.marking.style.set(style);
        }
        m.color.clone_into(&mut self.marking.color.borrow_mut());
        if let (Some(b), Some(end)) = (self.book.borrow_mut().as_mut(), m.end.as_ref()) {
            // Shown selected so its words are marked while the panel is open.
            b.select_places(
                &m.start,
                end,
                self.marking.style.get(),
                &self.marking.color.borrow(),
            );
        }
        self.marking.editing.set(Some(m.index));
        self.show_select_panel();
        self.area.queue_draw();
    }

    /// Let the selection go and close its panel.
    pub(crate) fn end_selection(&self) {
        self.looking.on.set(false);
        self.marking.anchor.set(None);
        self.marking.editing.set(None);
        self.marking.panel.set_visible(false);
        clear(&self.marking.panel);
        if let Some(b) = self.book.borrow_mut().as_mut() {
            b.clear_selection();
        }
        self.area.queue_draw();
    }

    /// Page turn buttons grow or shrink the selection by a word (docs/17).
    pub(crate) fn grow_selection(self: &Rc<Self>, words: i32) {
        if self.marking.editing.get().is_some() {
            return;
        }
        let grown = self
            .book
            .borrow_mut()
            .as_mut()
            .is_some_and(|b| b.grow_selection(words));
        if grown {
            self.area.queue_draw();
        }
    }

    /// The panel for selected words, or for a highlight already made.
    /// Put the panel over the words when they are in the lower half, so they stay visible.
    pub(crate) fn place_marking_panel(&self) {
        let panel = &self.marking.panel;
        let lower = {
            let mut b = self.book.borrow_mut();
            let span = b.as_mut().and_then(|b| b.selection_span());
            let height = self.area.height() * self.area.scale_factor().max(1);
            span.is_some_and(|(top, bottom)| top + bottom > height)
        };
        for c in ["ki-reader-top", "ki-reader-bottom"] {
            panel.remove_css_class(c);
        }
        panel.add_css_class(if lower {
            "ki-reader-top"
        } else {
            "ki-reader-bottom"
        });
        panel.set_valign(if lower {
            gtk::Align::Start
        } else {
            gtk::Align::End
        });
    }

    fn show_select_panel(self: &Rc<Self>) {
        let m = self.metrics.get();
        let t = &self.text;
        let panel = &self.marking.panel;
        clear(panel);
        panel.set_spacing(m.gap * 2);
        let editing = self.marking.editing.get();

        self.looking.on.set(false);
        self.place_marking_panel();

        // Note, Search, Copy, More words.
        let tools = hbox(0);
        tools.add_css_class("ki-segments");
        tools.add_css_class("ki-reader-tabs");
        tools.set_homogeneous(true);
        tools.set_overflow(gtk::Overflow::Hidden);
        let mut entries: Vec<(&str, &str, Action)> = vec![
            ("note-pencil", "reader-note", {
                let r = Rc::clone(self);
                Rc::new(move || r.note_selection())
            }),
            ("magnifying-glass", "reader-search", {
                let r = Rc::clone(self);
                Rc::new(move || r.search_selection())
            }),
            ("copy", "reader-copy", {
                let r = Rc::clone(self);
                Rc::new(move || r.copy_selection())
            }),
        ];
        if editing.is_none() {
            entries.push(("text-indent", "reader-more-words", {
                let r = Rc::clone(self);
                Rc::new(move || {
                    r.grow_selection(0);
                })
            }));
        }
        for (icon, id, action) in entries {
            let words = t.tr(id);
            let b = gtk::Button::new();
            b.add_css_class("ki-segment");
            b.set_widget_name(&words);
            let inside = vbox(m.gap / 3);
            inside.append(&parts::icon(icon, m.touch / 2));
            let l = gtk::Label::new(Some(&words));
            l.set_wrap(true);
            l.set_justify(gtk::Justification::Center);
            inside.append(&l);
            b.set_child(Some(&inside));
            b.connect_clicked(move |_| action());
            tools.append(&b);
        }
        panel.append(&tools);
        if editing.is_none() {
            self.plugin_tools(panel, &tools, Place::Selection);
        }

        // Shaded, Underline, Crossed out.
        let names: Vec<String> = Style::OFFERED
            .iter()
            .map(|s| {
                t.tr(match s {
                    Style::Shaded => "reader-style-shaded",
                    Style::Underline => "reader-style-underline",
                    _ => "reader-style-crossed",
                })
            })
            .collect();
        let chosen = Style::OFFERED
            .iter()
            .position(|s| *s == self.marking.style.get());
        let r = Rc::clone(self);
        let styles = parts::segments(&names, chosen.unwrap_or(usize::MAX), move |i| {
            r.marking.style.set(Style::OFFERED[i]);
            r.restyle_marking();
        });
        panel.append(&styles);

        // The colors.
        let swatches = hbox(m.gap * 2);
        swatches.set_homogeneous(true);
        for c in COLORS {
            let b = gtk::Button::new();
            b.add_css_class("ki-reader-swatch");
            b.add_css_class(&format!("ki-swatch-{c}"));
            if *self.marking.color.borrow() == c {
                b.add_css_class("selected");
            }
            b.set_size_request(-1, m.touch * 3 / 4);
            b.set_widget_name(&t.tr(&format!("reader-color-{c}")));
            b.update_property(&[gtk::accessible::Property::Label(
                &t.tr(&format!("reader-color-{c}")),
            )]);
            let r = Rc::clone(self);
            b.connect_clicked(move |_| {
                c.clone_into(&mut r.marking.color.borrow_mut());
                r.restyle_marking();
            });
            swatches.append(&b);
        }
        panel.append(&swatches);

        // Highlight, or Remove for one already made.
        let main = match editing {
            None => parts::button(&t.tr("reader-highlight"), &["ki-button", "main"]),
            Some(_) => parts::button(&t.tr("reader-remove-highlight"), &["ki-button"]),
        };
        let r = Rc::clone(self);
        main.connect_clicked(move |_| {
            match r.marking.editing.get() {
                None => {
                    if let Some(b) = r.book.borrow_mut().as_mut() {
                        b.highlight();
                    }
                }
                Some(i) => {
                    if let Some(b) = r.book.borrow_mut().as_mut() {
                        b.remove_mark(i);
                    }
                }
            }
            r.end_selection();
            r.save_later();
        });
        panel.append(&main);
        panel.set_visible(true);
    }

    /// A new style or color: shown on the words at once, and kept on a highlight already made.
    fn restyle_marking(self: &Rc<Self>) {
        let (style, color) = (
            self.marking.style.get(),
            self.marking.color.borrow().clone(),
        );
        if let Some(b) = self.book.borrow_mut().as_mut() {
            match self.marking.editing.get() {
                Some(i) => b.set_mark_look(i, style, &color),
                None => b.restyle_selection(style, &color),
            }
            b.restyle_selection(style, &color);
        }
        if self.marking.editing.get().is_some() {
            self.save_later();
        }
        self.show_select_panel();
        self.area.queue_draw();
    }

    fn copy_selection(self: &Rc<Self>) {
        let words = self
            .book
            .borrow()
            .as_ref()
            .and_then(|b| b.selection().map(|s| s.text.clone()));
        if let (Some(w), Some(d)) = (words, gtk::gdk::Display::default()) {
            d.clipboard().set_text(&w);
        }
        self.end_selection();
    }

    fn search_selection(self: &Rc<Self>) {
        let words = self
            .book
            .borrow()
            .as_ref()
            .and_then(|b| b.selection().map(|s| s.text.clone()));
        self.end_selection();
        if let Some(w) = words {
            self.search_for(&w);
        }
    }

    /// Note: a highlight is made first if the words have none, then its note opens.
    fn note_selection(self: &Rc<Self>) {
        let index = match self.marking.editing.get() {
            Some(i) => Some(i),
            None => self.book.borrow_mut().as_mut().and_then(|b| b.highlight()),
        };
        self.end_selection();
        if let Some(i) = index {
            self.save_later();
            self.show_note(i);
        }
    }

    /// The page for writing a note on a highlight.
    fn show_note(self: &Rc<Self>, index: usize) {
        let m = self.metrics.get();
        let t = &self.text;
        let Some(mark) = self
            .book
            .borrow_mut()
            .as_mut()
            .and_then(|b| b.marks().into_iter().find(|(k, _)| k.index == index))
            .map(|(k, _)| k)
        else {
            return;
        };
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &t.tr("reader-note-title"),
            &t.tr("reader-back"),
            move || r.show_reading(false),
        ));
        let words = label(&mark.text, &["ki-reader-quote"]);
        words.set_wrap(true);
        words.set_xalign(0.0);
        page.append(&words);
        let view = gtk::TextView::new();
        view.add_css_class("ki-reader-note");
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_size_request(-1, m.row * 3);
        view.set_widget_name(&t.tr("reader-note-title"));
        view.buffer().set_text(mark.note.as_deref().unwrap_or(""));
        page.append(&view);
        let buttons = hbox(m.gap * 2);
        buttons.set_homogeneous(true);
        let delete = parts::button(&t.tr("reader-note-delete"), &["ki-button"]);
        let save = parts::button(&t.tr("reader-note-save"), &["ki-button", "main"]);
        let r = Rc::clone(self);
        delete.connect_clicked(move |_| {
            if let Some(b) = r.book.borrow_mut().as_mut() {
                b.set_note(index, None);
            }
            r.save_later();
            r.show_reading(false);
        });
        let r = Rc::clone(self);
        let v = view.clone();
        save.connect_clicked(move |_| {
            let buf = v.buffer();
            let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
            if let Some(b) = r.book.borrow_mut().as_mut() {
                b.set_note(index, Some(text.as_str()));
            }
            r.save_later();
            r.show_reading(false);
        });
        delete.set_sensitive(mark.note.is_some());
        buttons.append(&delete);
        buttons.append(&save);
        page.append(&buttons);
        self.close_menu();
        self.show_page(NOTE, &page);
        view.grab_focus();
    }

    /// Bookmark the page, or take its bookmark away (the first row of the menu).
    pub(crate) fn toggle_bookmark(self: &Rc<Self>) {
        if let Some(b) = self.book.borrow_mut().as_mut() {
            b.toggle_bookmark();
        }
        self.area.queue_draw();
        self.save_later();
    }

    /// True when the page shown has a bookmark.
    pub(crate) fn bookmarked(&self) -> bool {
        self.book
            .borrow_mut()
            .as_mut()
            .is_some_and(|b| b.bookmark_here().is_some())
    }

    /// Notes and Bookmarks: every highlight, note and bookmark, by page (docs/design
    /// `ReaderNotes`).
    pub(crate) fn show_notes(self: &Rc<Self>) {
        let m = self.metrics.get();
        let t = &self.text;
        let (all, here) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            (book.marks(), book.page())
        };
        let show = self.marking.show.get();
        let listed: Vec<(Mark, usize)> = all
            .iter()
            .filter(|(k, _)| match show {
                Show::All => true,
                Show::Highlights => !k.is_bookmark(),
                Show::Bookmarks => k.is_bookmark(),
            })
            .cloned()
            .collect();
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &t.tr("reader-notes-title"),
            &t.tr("reader-back"),
            move || r.show_reading(true),
        ));
        let names = [
            t.tr("reader-notes-all"),
            t.tr("reader-notes-highlights"),
            t.tr("reader-notes-bookmarks"),
        ];
        let chosen = match show {
            Show::All => 0,
            Show::Highlights => 1,
            Show::Bookmarks => 2,
        };
        let r = Rc::clone(self);
        page.append(&parts::segments(&names, chosen, move |i| {
            r.marking
                .show
                .set([Show::All, Show::Highlights, Show::Bookmarks][i]);
            r.show_notes();
        }));
        if let Some(s) = self.marking.said.borrow_mut().take() {
            let l = label(&s, &[]);
            l.set_wrap(true);
            l.set_xalign(0.0);
            page.append(&l);
        }
        if listed.is_empty() {
            let l = label(&t.tr("reader-notes-none"), &[]);
            l.set_wrap(true);
            l.set_xalign(0.0);
            page.append(&l);
        }
        let first_here = listed.iter().position(|(_, p)| *p >= here).unwrap_or(0);
        let rows: Vec<gtk::Widget> = listed
            .iter()
            .map(|(k, p)| self.note_row(k, *p).upcast())
            .collect();
        // The rows that fit above the Save button.
        let fit = self.rows_that_fit(m.row * 3 / 2).saturating_sub(1).max(3);
        let pager = Pager::new(t, rows, fit, first_here);
        page.append(pager.group());
        page.append(pager.footer());
        *self.menu.pager.borrow_mut() = Some(pager);

        // Locked (Kore Ink's Reading mode), notes are not saved to a file elsewhere.
        if !all.is_empty() && !self.options.locked {
            let save = gtk::Button::new();
            save.add_css_class("ki-button");
            let inside = hbox(m.gap);
            inside.set_halign(gtk::Align::Center);
            inside.append(&parts::icon("export", m.touch / 2));
            inside.append(&gtk::Label::new(Some(&t.tr("reader-save-notes"))));
            save.set_child(Some(&inside));
            save.set_widget_name(&t.tr("reader-save-notes"));
            let r = Rc::clone(self);
            save.connect_clicked(move |_| r.save_notes_file());
            page.append(&save);
        }
        self.close_menu();
        self.show_page(NOTES, &page);
    }

    fn note_row(self: &Rc<Self>, k: &Mark, page: usize) -> gtk::Button {
        let m = self.metrics.get();
        let t = &self.text;
        let b = gtk::Button::new();
        b.add_css_class("ki-row");
        b.set_size_request(-1, m.row * 3 / 2);
        let inside = hbox(m.gap);
        let words = vbox(m.gap / 3);
        words.set_hexpand(true);
        words.set_valign(gtk::Align::Center);
        let first = if k.is_bookmark() {
            label(&t.num("reader-page-n", &[("page", page + 1)]), &[])
        } else {
            let l = label(&k.text, &["ki-reader-marked"]);
            match k.style {
                Some(Style::Underline) => l.add_css_class("ki-reader-underlined"),
                Some(Style::CrossedOut) => l.add_css_class("ki-reader-crossed"),
                _ => l.add_css_class("ki-reader-shaded"),
            }
            l
        };
        first.set_ellipsize(gtk::pango::EllipsizeMode::End);
        first.set_xalign(0.0);
        first.set_halign(gtk::Align::Start);
        words.append(&first);
        let mut a = FluentArgs::new();
        a.set("chapter", k.chapter.clone());
        let second = match &k.note {
            Some(n) => {
                let mut a = FluentArgs::new();
                a.set("note", n.lines().next().unwrap_or_default().to_owned());
                t.get("reader-mark-note", Some(&a))
            }
            None if k.chapter.is_empty() => t.tr(if k.is_bookmark() {
                "reader-mark-bookmark-plain"
            } else {
                "reader-mark-highlight-plain"
            }),
            None => t.get(
                if k.is_bookmark() {
                    "reader-mark-bookmark"
                } else {
                    "reader-mark-highlight"
                },
                Some(&a),
            ),
        };
        let second = label(&second, &["ki-caption"]);
        second.set_ellipsize(gtk::pango::EllipsizeMode::End);
        second.set_xalign(0.0);
        words.append(&second);
        inside.append(&words);
        inside.append(&gtk::Label::new(Some(&(page + 1).to_string())));
        b.set_child(Some(&inside));
        let name = if k.is_bookmark() {
            format!("bookmark:{}", page + 1)
        } else {
            k.text.clone()
        };
        b.set_widget_name(&name);
        let r = Rc::clone(self);
        let place = k.start.clone();
        b.connect_clicked(move |_| {
            let moved = r
                .book
                .borrow_mut()
                .as_mut()
                .is_some_and(|b| b.jump_to_place(&place));
            r.show_reading(false);
            if moved {
                r.page_changed();
            }
        });
        b
    }

    /// Save notes as a file: Markdown in the Documents folder, named after the book.
    fn save_notes_file(self: &Rc<Self>) {
        let t = &self.text;
        let (title, all) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            (book.title(), book.marks())
        };
        let all: Vec<(Mark, usize)> = all.into_iter().map(|(k, p)| (k, p + 1)).collect();
        let page = |p: usize| t.num("reader-page-n", &[("page", p)]);
        let words = MarkdownWords {
            page: &page,
            bookmark: t.tr("reader-notes-bookmark-word"),
        };
        let text = marks::as_markdown(&title, &all, &words);
        let dir = gtk::glib::user_special_dir(gtk::glib::UserDirectory::Documents)
            .unwrap_or_else(|| gtk::glib::home_dir().join("Documents"));
        let mut a = FluentArgs::new();
        a.set("title", file_safe(&title));
        let name = format!("{}.md", t.get("reader-notes-file", Some(&a)));
        let path = dir.join(&name);
        let saved = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, text));
        let line = match saved {
            Ok(()) => {
                let mut a = FluentArgs::new();
                a.set("file", name);
                a.set(
                    "folder",
                    dir.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
                t.get("reader-notes-saved", Some(&a))
            }
            Err(_) => t.tr("reader-notes-not-saved"),
        };
        *self.marking.said.borrow_mut() = Some(line);
        self.show_notes();
    }
}

/// A book title as a file name: no slashes or control characters, not empty.
fn file_safe(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| if c == '/' || c.is_control() { ' ' } else { c })
        .collect();
    let s = s.trim().trim_start_matches('.').trim().to_owned();
    if s.is_empty() { "Book".to_owned() } else { s }
}

#[cfg(test)]
mod tests {
    use super::file_safe;

    #[test]
    fn titles_make_safe_file_names() {
        assert_eq!(file_safe("The Harbor Clock"), "The Harbor Clock");
        assert_eq!(file_safe("A/B\nC"), "A B C");
        assert!(!file_safe("../..").contains('/'));
        assert_eq!(file_safe("  "), "Book");
    }
}
