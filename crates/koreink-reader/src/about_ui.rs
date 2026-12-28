// SPDX-License-Identifier: MIT OR Apache-2.0
//! More > Kore Ink Reader: the program's version and its license notice. The finished program
//! is under the GNU AGPL, version 3 (README), whose section 5 asks an interactive program to
//! show that it is under the license, that it has no warranty, and where to read the license.
//! There is no design picture for this page; it follows Sync my place's layout.

use std::rc::Rc;

use fluent_bundle::FluentArgs;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::Reader;
use crate::parts::{self, label, vbox};

pub const ABOUT: &str = "about";

/// Where the packages put the license texts (`scripts/install.sh`).
pub const LICENSE_FOLDER: &str = "/usr/share/doc/koreink-reader";
/// Where the program's source is published.
pub const SOURCE: &str = "https://github.com/fifthQuark/koreink-reader";

impl Reader {
    /// The version, as the About row shows it beside the name.
    pub(crate) fn version_words(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }

    /// The About page.
    pub(crate) fn show_about(self: &Rc<Self>) {
        let m = self.metrics.get();
        let t = &self.text;
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &t.tr("reader-about"),
            &t.tr("reader-back"),
            move || r.show_more(),
        ));
        let mut a = FluentArgs::new();
        a.set("version", self.version_words());
        let mut words = vec![
            t.get("reader-about-version", Some(&a)),
            t.tr("reader-about-license"),
            t.tr("reader-about-engine"),
        ];
        let mut a = FluentArgs::new();
        a.set("folder", LICENSE_FOLDER);
        words.push(t.get("reader-about-texts", Some(&a)));
        let mut a = FluentArgs::new();
        a.set("address", SOURCE);
        words.push(t.get("reader-about-source", Some(&a)));
        words.push(t.tr("reader-about-copyright"));
        for w in words {
            let l = label(&w, &[]);
            l.set_wrap(true);
            page.append(&l);
        }
        self.close_menu();
        self.show_page(ABOUT, &page);
    }
}
