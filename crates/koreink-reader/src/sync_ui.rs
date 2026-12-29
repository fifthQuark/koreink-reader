// SPDX-License-Identifier: MIT OR Apache-2.0
//! More (`ReaderMore.png`) with Sync my place, the Sync my place page, and when the place is
//! sent and fetched: fetched when the book opens, sent a while after page turns stop and when
//! the book closes. While a book is open, both are also done every so often, as set here or in
//! Kore Ink's Settings > Accounts, and around sleep: the place is sent before the device sleeps
//! and fetched when it wakes (`sleep.rs`). A place from another device is offered at the
//! bottom of the page, never jumped to unasked.

use std::rc::Rc;
use std::time::Duration;

use fluent_bundle::FluentArgs;
use gtk::glib;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::Reader;
use crate::parts::{self, Pager, hbox, label, vbox};
use crate::plugins_ui::fitting;
use crate::sync::{Account, EVERY_CHOICES, Remote, SyncError};

/// The place is sent this long after the last page turn.
const SEND_AFTER: Duration = Duration::from_secs(30);

pub const MORE: &str = "more";
pub const SYNC: &str = "sync";

impl Reader {
    fn sync_words(&self) -> String {
        let a = self.sync.borrow();
        if a.signed_in() && a.on {
            a.user.clone()
        } else {
            self.text.tr("reader-off")
        }
    }

    /// More: the rows that work so far.
    pub(crate) fn show_more(self: &Rc<Self>) {
        let m = self.metrics.get();
        let page = vbox(m.gap * 2);
        let title = self
            .book
            .borrow_mut()
            .as_mut()
            .map(|b| b.title())
            .unwrap_or_default();
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &title,
            &self.text.tr("reader-back"),
            move || r.show_reading(true),
        ));
        // This book: its status and its dictionaries.
        let status = row_button(&m, &self.text.tr("reader-status"), &self.status_words());
        let r = Rc::clone(self);
        status.connect_clicked(move |_| r.show_status());
        let dictionaries = row_button(&m, &self.text.tr("reader-dictionaries"), "");
        let r = Rc::clone(self);
        dictionaries.connect_clicked(move |_| r.show_book_dictionaries(true));
        let sync = row_button(&m, &self.text.tr("reader-sync"), &self.sync_words());
        let r = Rc::clone(self);
        sync.connect_clicked(move |_| r.show_sync(None));
        // The program itself: its version and license notice (about_ui.rs).
        let about = row_button(&m, &self.text.tr("reader-about"), &self.version_words());
        let r = Rc::clone(self);
        about.connect_clicked(move |_| r.show_about());
        let sections = [
            (Some("reader-this-book-heading"), vec![status, dictionaries]),
            (Some("reader-while-reading"), vec![sync]),
            (Some("reader-plugins"), self.plugin_rows()),
            (None, vec![about]),
        ];
        *self.menu.pager.borrow_mut() = None;
        self.append_sections(&page, sections);
        self.close_menu();
        self.show_page(MORE, &page);
    }

    /// Groups of rows under their headings: all of them, or on a low screen as many at a time as
    /// fit, with Previous and Next.
    fn append_sections<const N: usize>(
        self: &Rc<Self>,
        page: &gtk::Box,
        sections: [(Option<&str>, Vec<gtk::Button>); N],
    ) {
        let m = self.metrics.get();
        let mut heights = Vec::new();
        let mut built = Vec::new();
        for (heading, rows) in sections {
            if rows.is_empty() {
                continue;
            }
            let count = i32::try_from(rows.len()).unwrap_or(1);
            let words = if heading.is_some() { m.touch } else { 0 };
            heights.push(count * m.row + words + m.gap * 4);
            let one = vbox(m.gap * 2);
            if let Some(h) = heading {
                one.append(&label(&self.text.tr(h), &["ki-heading"]));
            }
            let group = vbox(0);
            group.add_css_class("ki-group");
            for r in rows {
                group.append(&r);
            }
            one.append(&group);
            built.push(one);
        }
        let room = self.room(0);
        let footer = m.touch + m.gap * 2;
        let mut sizes = fitting(&heights, room + footer);
        if sizes.len() > 1 {
            sizes = fitting(&heights, room);
        }
        let mut built = built.into_iter();
        let parts = sizes
            .into_iter()
            .map(|n| {
                let part = vbox(m.gap * 2);
                for one in built.by_ref().take(n) {
                    part.append(&one);
                }
                part.upcast()
            })
            .collect();
        let pager = Pager::new(&self.text, parts, 1, 0);
        // Each group has a border of its own.
        pager.group().remove_css_class("ki-group");
        page.append(pager.group());
        page.append(pager.footer());
        *self.menu.pager.borrow_mut() = Some(pager);
    }

    /// Sync my place: signed in, or the form to sign in. `note` says what just happened.
    pub(crate) fn show_sync(self: &Rc<Self>, note: Option<String>) {
        let m = self.metrics.get();
        let t = &self.text;
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &t.tr("reader-sync"),
            &t.tr("reader-back"),
            move || r.show_more(),
        ));
        let about = label(&t.tr("reader-sync-about"), &[]);
        about.set_wrap(true);
        page.append(&about);
        let account = self.sync.borrow().clone();
        if account.signed_in() {
            let group = vbox(0);
            group.add_css_class("ki-group");
            let on = parts::segments(
                &[t.tr("reader-on"), t.tr("reader-off")],
                usize::from(!account.on),
                {
                    let r = Rc::clone(self);
                    move |i| {
                        r.sync.borrow_mut().on = i == 0;
                        let _ = r.sync.borrow().save();
                        if i == 0 {
                            r.fetch_place();
                        }
                        r.show_sync(None);
                    }
                },
            );
            group.append(&parts::setting_row(&m, &t.tr("reader-sync"), &on));
            let who = label(&account.user, &[]);
            group.append(&parts::setting_row(&m, &server_name(&account.server), &who));
            page.append(&group);
            // When: by itself every so often, and before the device sleeps.
            let when = vbox(0);
            when.add_css_class("ki-group");
            let names: Vec<String> = EVERY_CHOICES
                .iter()
                .map(|&m| match m {
                    0 => t.tr("reader-sync-every-never"),
                    60 => t.tr("reader-sync-every-hour"),
                    m => {
                        let mut a = FluentArgs::new();
                        a.set("minutes", m);
                        t.get("reader-sync-every-minutes", Some(&a))
                    }
                })
                .collect();
            let at = EVERY_CHOICES
                .iter()
                .position(|&m| m == account.every)
                .unwrap_or(0);
            let every = parts::segments(&names, at, {
                let r = Rc::clone(self);
                move |i| {
                    r.sync.borrow_mut().every = EVERY_CHOICES.get(i).copied().unwrap_or(0);
                    let _ = r.sync.borrow().save();
                    r.schedule_sync();
                    r.show_sync(None);
                }
            });
            let every_col = vbox(m.gap / 2);
            every_col.append(&label(&t.tr("reader-sync-every"), &[]));
            every_col.append(&every);
            page.append(&every_col);
            let on_sleep = parts::segments(
                &[t.tr("reader-on"), t.tr("reader-off")],
                usize::from(!account.on_sleep),
                {
                    let r = Rc::clone(self);
                    move |i| {
                        r.sync.borrow_mut().on_sleep = i == 0;
                        let _ = r.sync.borrow().save();
                        r.show_sync(None);
                    }
                },
            );
            when.append(&parts::setting_row(
                &m,
                &t.tr("reader-sync-on-sleep"),
                &on_sleep,
            ));
            page.append(&when);
            let buttons = hbox(m.gap * 2);
            buttons.set_homogeneous(true);
            let now = parts::button(&t.tr("reader-sync-now"), &["ki-button"]);
            let r = Rc::clone(self);
            now.connect_clicked(move |_| {
                r.send_place_now();
                r.fetch_place();
            });
            let out = parts::button(&t.tr("reader-sign-out"), &["ki-button"]);
            let r = Rc::clone(self);
            out.connect_clicked(move |_| {
                {
                    let mut a = r.sync.borrow_mut();
                    a.key.clear();
                    a.on = false;
                    let _ = a.save();
                }
                r.show_sync(None);
            });
            buttons.append(&now);
            buttons.append(&out);
            page.append(&buttons);
        } else {
            self.sign_in_form(&page, &account);
        }
        if let Some(n) = note {
            let l = label(&n, &[]);
            l.set_wrap(true);
            page.append(&l);
        }
        self.close_menu();
        self.show_page(SYNC, &page);
    }

    fn sign_in_form(self: &Rc<Self>, page: &gtk::Box, account: &Account) {
        let m = self.metrics.get();
        let t = &self.text;
        // There is no built-in server: the owner types their own (Kore Ink's D84).
        let own = gtk::Entry::new();
        own.add_css_class("ki-field");
        own.set_input_purpose(gtk::InputPurpose::Url);
        own.set_widget_name(&t.tr("reader-sync-address"));
        own.set_text(&account.server);
        let own_row = vbox(m.gap / 2);
        own_row.append(&label(&t.tr("reader-sync-address"), &[]));
        own_row.append(&own);
        page.append(&own_row);
        let field = |name: &str, secret: bool| {
            let col = vbox(m.gap / 2);
            col.append(&label(name, &[]));
            let e = gtk::Entry::new();
            e.add_css_class("ki-field");
            e.set_widget_name(name);
            if secret {
                parts::password(&e, t);
            }
            col.append(&e);
            (col, e)
        };
        let (user_col, user) = field(&t.tr("reader-sync-user"), false);
        user.set_text(&account.user);
        let (pw_col, pw) = field(&t.tr("reader-sync-password"), true);
        page.append(&user_col);
        page.append(&pw_col);
        let buttons = hbox(m.gap * 2);
        buttons.set_homogeneous(true);
        let create = parts::button(&t.tr("reader-sync-create"), &["ki-button"]);
        let sign_in = parts::button(&t.tr("reader-sign-in"), &["ki-button", "main"]);
        for (b, making) in [(&create, true), (&sign_in, false)] {
            let r = Rc::clone(self);
            let (own, user, pw) = (own.clone(), user.clone(), pw.clone());
            b.connect_clicked(move |_| {
                let url = own.text().trim().trim_end_matches('/').to_owned();
                let mut a = r.sync.borrow().clone();
                a.server = url;
                a.user = user.text().trim().to_owned();
                a.key = Account::key_for(&pw.text());
                r.sign_in(a, making);
            });
        }
        buttons.append(&create);
        buttons.append(&sign_in);
        page.append(&buttons);
    }

    /// Check the account, or make it, then keep it and turn sync on.
    fn sign_in(self: &Rc<Self>, a: Account, making: bool) {
        let t = &self.text;
        if a.server.is_empty() || a.user.is_empty() {
            self.show_sync(Some(t.tr("reader-sync-fill-in")));
            return;
        }
        if !(a.server.starts_with("https://") || a.server.starts_with("http://"))
            || a.server.contains(char::is_whitespace)
        {
            self.show_sync(Some(t.tr("reader-sync-bad-server")));
            return;
        }
        self.show_sync(Some(t.tr("reader-sync-checking")));
        let r = Rc::clone(self);
        glib::spawn_future_local(async move {
            let check = a.clone();
            let result = gtk::gio::spawn_blocking(move || {
                let checked = if making {
                    check.create().and_then(|()| check.check())
                } else {
                    check.check()
                };
                checked.map(|()| check.speaks_extended())
            })
            .await
            .unwrap_or(Err(SyncError::Offline(String::new())));
            match result {
                Ok(extended) => {
                    let mut kept = a;
                    kept.on = true;
                    kept.extended = extended;
                    let _ = kept.save();
                    *r.sync.borrow_mut() = kept;
                    r.fetch_place();
                    r.schedule_sync();
                    r.show_sync(Some(r.text.tr("reader-sync-signed-in")));
                }
                Err(e) => {
                    // Keep what was typed, but not the key.
                    let mut kept = a;
                    kept.key.clear();
                    *r.sync.borrow_mut() = kept;
                    let why = r.sync_error(&e);
                    r.show_sync(Some(why));
                }
            }
        });
    }

    fn sync_error(&self, e: &SyncError) -> String {
        let t = &self.text;
        match e {
            SyncError::Offline(_) => t.tr("reader-sync-offline"),
            SyncError::Unauthorized => t.tr("reader-sync-wrong"),
            SyncError::Taken => t.tr("reader-sync-taken"),
            SyncError::Server(code) => {
                let mut a = FluentArgs::new();
                a.set("code", *code);
                t.get("reader-sync-server-error", Some(&a))
            }
        }
    }

    /// Send the place a while after page turns stop.
    pub(crate) fn send_place_later(self: &Rc<Self>) {
        let round = self.save_round.get();
        let me = Rc::downgrade(self);
        glib::timeout_add_local_once(SEND_AFTER, move || {
            if let Some(me) = me.upgrade()
                && me.save_round.get() == round
            {
                me.send_place(false);
            }
        });
    }

    /// Send the place now, such as when the book closes. Waits for the answer, briefly.
    pub(crate) fn send_place_now(&self) {
        if self.unsent.get() {
            self.send_place_blocking();
        }
    }

    fn place(&self) -> Option<(Account, String, String, f64)> {
        let a = self.sync.borrow().clone();
        if !(a.on && a.signed_in()) {
            return None;
        }
        let doc = self.document.borrow().clone()?;
        let mut b = self.book.borrow_mut();
        let book = b.as_mut()?;
        Some((a, doc, book.position()?, book.fraction()))
    }

    fn send_place_blocking(&self) {
        if let Some((a, doc, place, fraction)) = self.place()
            && a.push(&doc, &place, fraction).is_ok()
        {
            self.unsent.set(false);
        }
    }

    fn send_place(self: &Rc<Self>, _now: bool) {
        let r = Rc::clone(self);
        glib::spawn_future_local(async move { r.send_place_async().await });
    }

    /// Send the place off the main thread, and wait for the answer.
    pub(crate) async fn send_place_async(self: &Rc<Self>) {
        let Some((a, doc, place, fraction)) = self.place() else {
            return;
        };
        let ok = gtk::gio::spawn_blocking(move || a.push(&doc, &place, fraction).is_ok())
            .await
            .unwrap_or(false);
        if ok {
            self.unsent.set(false);
        }
    }

    /// Sync the place by itself every so often while the book is open, as Sync my place or
    /// Kore Ink's Settings > Accounts says: send it if it moved, then fetch it, to offer a
    /// place from another device. Set again when the setting changes and after each round.
    pub(crate) fn schedule_sync(self: &Rc<Self>) {
        if let Some(id) = self.sync_timer.borrow_mut().take() {
            id.remove();
        }
        // The file may have changed in Kore Ink's Settings since the book opened.
        let fresh = Account::load();
        if fresh.signed_in() {
            *self.sync.borrow_mut() = fresh;
        }
        let a = self.sync.borrow().clone();
        if !(a.on && a.signed_in()) || a.every == 0 {
            return;
        }
        let me = Rc::downgrade(self);
        let id =
            glib::timeout_add_local_once(Duration::from_secs(u64::from(a.every) * 60), move || {
                let Some(r) = me.upgrade() else { return };
                r.sync_timer.borrow_mut().take();
                if r.unsent.get() {
                    r.send_place(false);
                }
                r.fetch_place();
                r.schedule_sync();
            });
        *self.sync_timer.borrow_mut() = Some(id);
    }

    /// Fetch the last place saved for this book, and offer it when another device saved it
    /// somewhere else.
    pub(crate) fn fetch_place(self: &Rc<Self>) {
        let a = self.sync.borrow().clone();
        if !(a.on && a.signed_in()) {
            return;
        }
        let Some(doc) = self.document.borrow().clone() else {
            return;
        };
        let r = Rc::clone(self);
        glib::spawn_future_local(async move {
            let mine = a.device_id.clone();
            let got = gtk::gio::spawn_blocking(move || a.pull(&doc))
                .await
                .unwrap_or(Ok(None));
            if let Ok(Some(remote)) = got
                && remote.device_id != mine
            {
                r.offer(remote);
            }
        });
    }

    fn offer(self: &Rc<Self>, remote: Remote) {
        let (there, here) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            (book.page_at(&remote.progress), book.page())
        };
        let Some(there) = there.filter(|p| *p != here) else {
            return;
        };
        let m = self.metrics.get();
        let t = &self.text;
        let p = &self.menu.prompt;
        while let Some(c) = p.first_child() {
            p.remove(&c);
        }
        let mut a = FluentArgs::new();
        a.set("device", remote.device.clone());
        a.set("page", there + 1);
        let words = label(&t.get("reader-sync-offer", Some(&a)), &[]);
        words.set_wrap(true);
        p.append(&words);
        let buttons = hbox(m.gap * 2);
        buttons.set_homogeneous(true);
        let stay = parts::button(&t.tr("reader-sync-stay"), &["ki-button"]);
        let go = parts::button(&t.tr("reader-sync-go"), &["ki-button", "main"]);
        let r = Rc::clone(self);
        stay.connect_clicked(move |_| r.menu.prompt.set_visible(false));
        let r = Rc::clone(self);
        go.connect_clicked(move |_| {
            r.menu.prompt.set_visible(false);
            let moved = r
                .book
                .borrow_mut()
                .as_mut()
                .is_some_and(|b| b.jump_to_place(&remote.progress));
            if moved {
                r.page_changed();
            }
        });
        buttons.append(&stay);
        buttons.append(&go);
        p.append(&buttons);
        p.set_visible(true);
    }
}

/// The server's address without `https://`.
fn server_name(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .to_owned()
}

/// A row with a name, a value and an arrow, that opens a page.
pub(crate) fn row_button(m: &crate::style::Metrics, name: &str, value: &str) -> gtk::Button {
    let b = gtk::Button::new();
    b.add_css_class("ki-row");
    b.set_size_request(-1, m.row);
    let inside = hbox(m.gap);
    let n = label(name, &[]);
    n.set_hexpand(true);
    inside.append(&n);
    inside.append(&label(value, &[]));
    inside.append(&parts::icon("caret-right", m.touch / 2));
    b.set_child(Some(&inside));
    b.set_widget_name(name);
    b
}
