// SPDX-License-Identifier: MIT OR Apache-2.0
//! Links on the page (Kore Ink's docs/17): a footnote opens in a panel, a link to another place
//! goes there with a Back button, and a link outside the book says where it goes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use cre_sys::Link;
use fluent_bundle::FluentArgs;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::Reader;
use crate::parts::{self, hbox, label};

/// The Back button after following a link.
pub struct Linking {
    pub(crate) back: gtk::Button,
    /// Page turns since the link was followed; Back goes away after a few.
    turns: Cell<u32>,
    /// What Back does now, replaced each time a link is followed.
    pressed: RefCell<Option<gtk::glib::SignalHandlerId>>,
}

/// Back stays this many page turns after following a link.
const BACK_STAYS: u32 = 3;

impl Linking {
    pub fn new() -> Linking {
        Linking {
            back: gtk::Button::new(),
            turns: Cell::new(0),
            pressed: RefCell::new(None),
        }
    }

    /// Put the Back button over the page.
    pub fn attach(&self, overlay: &gtk::Overlay) {
        self.back.add_css_class("ki-button");
        self.back.add_css_class("ki-reader-link-back");
        self.back.set_halign(gtk::Align::Start);
        self.back.set_valign(gtk::Align::End);
        self.back.set_visible(false);
        overlay.add_overlay(&self.back);
    }
}

impl Reader {
    /// A tap on a link follows it. False when there is no link there.
    pub(crate) fn tap_link(self: &Rc<Self>, x: f64, y: f64) -> bool {
        let s = f64::from(self.area.scale_factor().max(1));
        let found = self
            .book
            .borrow_mut()
            .as_mut()
            .and_then(|b| b.link_at((x * s) as i32, (y * s) as i32));
        let Some(link) = found else { return false };
        match link {
            Link::Note { place, text } => self.show_footnote(&place, &text),
            Link::Place(place) => self.follow(&place),
            Link::Web(address) => self.show_web_link(&address),
        }
        true
    }

    fn follow(self: &Rc<Self>, place: &str) {
        let (from, moved) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            let from = book.page() + 1;
            (from, book.jump_to_place(place))
        };
        if !moved {
            return;
        }
        self.page_changed();
        let m = self.metrics.get();
        let inside = hbox(m.gap);
        inside.append(&parts::icon("arrow-u-up-left", m.touch / 3));
        let words = self.text.num("reader-link-back", &[("page", from)]);
        inside.append(&gtk::Label::new(Some(&words)));
        let b = &self.linking.back;
        b.set_child(Some(&inside));
        b.set_widget_name(&words);
        if let Some(old) = self.linking.pressed.take() {
            b.disconnect(old);
        }
        let r = Rc::clone(self);
        let id = b.connect_clicked(move |b| {
            b.set_visible(false);
            let moved = r.book.borrow_mut().as_mut().is_some_and(|b| b.jump_back());
            if moved {
                r.page_changed();
            }
        });
        *self.linking.pressed.borrow_mut() = Some(id);
        self.linking.turns.set(0);
        b.set_visible(true);
    }

    /// The page turned: Back goes away after a few turns.
    pub(crate) fn link_page_turned(&self) {
        if !self.linking.back.is_visible() {
            return;
        }
        let n = self.linking.turns.get() + 1;
        self.linking.turns.set(n);
        if n > BACK_STAYS {
            self.linking.back.set_visible(false);
        }
    }

    /// A footnote in a panel at the bottom, with Go to Note and Close (docs/17).
    fn show_footnote(self: &Rc<Self>, place: &str, text: &str) {
        let m = self.metrics.get();
        let t = &self.text;
        let p = &self.menu.prompt;
        while let Some(c) = p.first_child() {
            p.remove(&c);
        }
        let words = label(text, &[]);
        words.set_wrap(true);
        words.set_xalign(0.0);
        words.set_selectable(false);
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_propagate_natural_height(true);
        let most = self.area.height() / 3;
        scroll.set_max_content_height(most.max(m.row * 2));
        scroll.set_child(Some(&words));
        p.append(&scroll);
        let buttons = hbox(m.gap * 2);
        buttons.set_homogeneous(true);
        let close = parts::button(&t.tr("reader-close"), &["ki-button"]);
        let go = parts::button(&t.tr("reader-note-go"), &["ki-button", "main"]);
        let r = Rc::clone(self);
        close.connect_clicked(move |_| r.menu.prompt.set_visible(false));
        let r = Rc::clone(self);
        let place = place.to_owned();
        go.connect_clicked(move |_| {
            r.menu.prompt.set_visible(false);
            r.follow(&place);
        });
        buttons.append(&close);
        buttons.append(&go);
        p.append(&buttons);
        p.set_visible(true);
    }

    /// A link outside the book: where it goes. The reader does not open web pages.
    fn show_web_link(self: &Rc<Self>, address: &str) {
        let m = self.metrics.get();
        let t = &self.text;
        let p = &self.menu.prompt;
        while let Some(c) = p.first_child() {
            p.remove(&c);
        }
        let mut a = FluentArgs::new();
        a.set("address", address.to_owned());
        let words = label(&t.get("reader-link-web", Some(&a)), &[]);
        words.set_wrap(true);
        words.set_xalign(0.0);
        words.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        p.append(&words);
        let buttons = hbox(m.gap * 2);
        buttons.set_homogeneous(true);
        let copy = parts::button(&t.tr("reader-link-copy"), &["ki-button"]);
        let close = parts::button(&t.tr("reader-close"), &["ki-button", "main"]);
        let r = Rc::clone(self);
        let address = address.to_owned();
        copy.connect_clicked(move |_| {
            if let Some(d) = gtk::gdk::Display::default() {
                d.clipboard().set_text(&address);
            }
            r.menu.prompt.set_visible(false);
        });
        let r = Rc::clone(self);
        close.connect_clicked(move |_| r.menu.prompt.set_visible(false));
        buttons.append(&copy);
        buttons.append(&close);
        p.append(&buttons);
        p.set_visible(true);
    }
}
