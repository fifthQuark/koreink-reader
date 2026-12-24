// SPDX-License-Identifier: MIT OR Apache-2.0
//! The book's status (Kore Ink's docs/17, More; docs/design `BookStatus`), and the question at
//! the end of the book.

use std::rc::Rc;

use fluent_bundle::FluentArgs;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::Reader;
use crate::book::Status;
use crate::parts::{self, hbox, label, vbox};

const STATUS: &str = "status";

/// The message and icon for a status.
pub fn words_and_icon(s: Status) -> (&'static str, &'static str) {
    match s {
        Status::NotStarted => ("reader-status-not-started", "book"),
        Status::Reading => ("reader-status-reading", "book-open"),
        Status::Paused => ("reader-status-paused", "pause-circle"),
        Status::Finished => ("reader-status-finished", "check-circle"),
        Status::DidNotFinish => ("reader-status-did-not-finish", "x-circle"),
    }
}

impl Reader {
    /// The status shown on More's row.
    pub(crate) fn status_words(&self) -> String {
        let s = self
            .book
            .borrow()
            .as_ref()
            .map_or(Status::NotStarted, |b| b.status());
        self.text.tr(words_and_icon(s).0)
    }

    /// Choose the book's status.
    pub(crate) fn show_status(self: &Rc<Self>) {
        let m = self.metrics.get();
        let t = &self.text;
        let now = self
            .book
            .borrow()
            .as_ref()
            .map_or(Status::NotStarted, |b| b.status());
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &t.tr("reader-status"),
            &t.tr("reader-back"),
            move || r.show_more(),
        ));
        let group = vbox(0);
        group.add_css_class("ki-group");
        for s in Status::ALL {
            let (id, icon) = words_and_icon(s);
            let b = gtk::Button::new();
            b.add_css_class("ki-row");
            if s == now {
                b.add_css_class("selected");
            }
            b.set_size_request(-1, m.row);
            let inside = hbox(m.gap * 2);
            inside.append(&parts::icon(icon, m.touch / 2));
            let words = label(&t.tr(id), if s == now { &["ki-heading"] } else { &[] });
            words.set_hexpand(true);
            words.set_xalign(0.0);
            inside.append(&words);
            b.set_child(Some(&inside));
            b.set_widget_name(&t.tr(id));
            let r = Rc::clone(self);
            b.connect_clicked(move |_| {
                if let Some(b) = r.book.borrow_mut().as_mut() {
                    b.set_status(s);
                }
                r.save_later();
                r.show_more();
            });
            group.append(&b);
        }
        page.append(&group);
        self.close_menu();
        self.show_page(STATUS, &page);
    }

    /// A page turn past the last page: ask once whether the book is finished.
    pub(crate) fn reached_end(self: &Rc<Self>) {
        let (title, done) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            (book.title(), book.status() == Status::Finished)
        };
        if done || self.menu.prompt.is_visible() {
            return;
        }
        let m = self.metrics.get();
        let t = &self.text;
        let p = &self.menu.prompt;
        while let Some(c) = p.first_child() {
            p.remove(&c);
        }
        let mut a = FluentArgs::new();
        a.set("title", title);
        let words = label(&t.get("reader-end-ask", Some(&a)), &[]);
        words.set_wrap(true);
        words.set_xalign(0.0);
        p.append(&words);
        let buttons = hbox(m.gap * 2);
        buttons.set_homogeneous(true);
        let later = parts::button(&t.tr("reader-end-not-yet"), &["ki-button"]);
        let finished = parts::button(&t.tr("reader-end-finished"), &["ki-button", "main"]);
        let r = Rc::clone(self);
        later.connect_clicked(move |_| r.menu.prompt.set_visible(false));
        let r = Rc::clone(self);
        finished.connect_clicked(move |_| {
            r.menu.prompt.set_visible(false);
            if let Some(b) = r.book.borrow_mut().as_mut() {
                b.set_status(Status::Finished);
            }
            r.save_later();
        });
        buttons.append(&later);
        buttons.append(&finished);
        p.append(&buttons);
        p.set_visible(true);
    }
}
