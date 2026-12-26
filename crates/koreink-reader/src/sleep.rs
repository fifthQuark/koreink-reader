// SPDX-License-Identifier: MIT OR Apache-2.0
//! Around sleep: while a book is open, the reader asks logind to wait a moment before the device
//! sleeps (a "delay" lock, which logind lets last a few seconds at most). Before sleep it saves
//! the book's notes, so Kore Ink's own sync before sleep finds the newest place, and sends the
//! place if Sync before sleep is on; then it lets the device sleep. When the device wakes it
//! fetches the place, to offer one from another device. Without logind, as on a desktop with
//! another init, nothing of this happens and the reader works as before.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::Reader;

const LOGIND: &str = "org.freedesktop.login1"; // text-check: not for people (a D-Bus name)
const LOGIND_PATH: &str = "/org/freedesktop/login1"; // text-check: not for people (a D-Bus path)
const MANAGER: &str = "org.freedesktop.login1.Manager"; // text-check: not for people (a D-Bus name)

/// How long after waking the place is fetched, for Wi-Fi to connect again.
const AFTER_WAKE: std::time::Duration = std::time::Duration::from_secs(10);

/// The lock and the signal it answers.
pub struct SleepWatch {
    bus: gio::DBusConnection,
    lock: RefCell<Option<gio::UnixFDList>>,
    _signal: gio::SignalSubscription,
}

impl std::fmt::Debug for SleepWatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SleepWatch") // text-check: not for people (debug output)
            .field("locked", &self.lock.borrow().is_some())
            .finish_non_exhaustive()
    }
}

impl SleepWatch {
    /// Start watching for sleep, for `reader`. None without logind.
    pub fn new(reader: &Rc<Reader>) -> Option<Rc<SleepWatch>> {
        let bus = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).ok()?;
        let weak: Weak<Reader> = Rc::downgrade(reader);
        let signal = bus.subscribe_to_signal(
            Some(LOGIND),
            Some(MANAGER),
            Some("PrepareForSleep"),
            Some(LOGIND_PATH),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                let going = signal.parameters.get::<(bool,)>().is_some_and(|(g,)| g);
                if let Some(r) = weak.upgrade() {
                    if going {
                        r.before_sleep();
                    } else {
                        r.after_sleep();
                    }
                }
            },
        );
        let watch = Rc::new(SleepWatch {
            bus,
            lock: RefCell::new(None),
            _signal: signal,
        });
        watch.take_lock();
        Some(watch)
    }

    /// Ask logind to wait for the reader before the next sleep.
    pub fn take_lock(&self) {
        if self.lock.borrow().is_some() {
            return;
        }
        let args = (
            "sleep",
            "Kore Ink Reader",
            "Kore Ink Reader saves and sends the reading place", // text-check: not for people (logind's log)
            "delay",
        );
        let got = self
            .bus
            .call_with_unix_fd_list_sync(
                Some(LOGIND),
                LOGIND_PATH,
                MANAGER,
                "Inhibit",
                Some(&args.to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                2000,
                gio::UnixFDList::NONE,
                gio::Cancellable::NONE,
            )
            .ok()
            .and_then(|(_, fds)| fds);
        *self.lock.borrow_mut() = got;
    }

    /// Let the device sleep: closing the lock's file tells logind.
    pub fn release(&self) {
        self.lock.borrow_mut().take();
    }
}

impl Reader {
    /// The device is about to sleep: save the notes, send the place if Sync before sleep is on,
    /// then let it sleep.
    fn before_sleep(self: &Rc<Self>) {
        if let Some(b) = self.book.borrow_mut().as_mut() {
            b.save();
        }
        let a = crate::sync::Account::load();
        let release = {
            let r = Rc::clone(self);
            move || {
                if let Some(w) = r.sleep_watch.borrow().as_ref() {
                    w.release();
                }
            }
        };
        if !(a.on_sleep && self.unsent.get()) {
            release();
            return;
        }
        *self.sync.borrow_mut() = a;
        let r = Rc::clone(self);
        glib::spawn_future_local(async move {
            r.send_place_async().await;
            release();
        });
    }

    /// The device woke: wait for the next sleep again, and fetch the place once Wi-Fi has had
    /// a moment to come back.
    fn after_sleep(self: &Rc<Self>) {
        if let Some(w) = self.sleep_watch.borrow().as_ref() {
            w.take_lock();
        }
        let r = Rc::downgrade(self);
        glib::timeout_add_local_once(AFTER_WAKE, move || {
            if let Some(r) = r.upgrade() {
                r.fetch_place();
                r.schedule_sync();
            }
        });
    }
}
