// SPDX-License-Identifier: MIT OR Apache-2.0
//! Small building blocks for the menu and its pages, using Kore Ink's `ki-` classes (Kore Ink's
//! docs/10 names the components).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

use crate::style::Metrics;
use crate::text::Text;

/// A horizontal box.
pub fn hbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

/// A vertical box.
pub fn vbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

/// A label, left aligned, with classes.
pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

/// A bundled icon at `px` pixels.
/// Direction icons are mirrored in right-to-left languages (Kore Ink's docs/10). Clocks, media
/// and logos never are.
pub fn icon(name: &str, px: i32) -> gtk::Image {
    let name = if gtk::Widget::default_direction() == gtk::TextDirection::Rtl {
        match name {
            "caret-left" => "caret-right",
            "caret-right" => "caret-left",
            other => other,
        }
    } else {
        name
    };
    icon_as_is(name, px)
}

/// A bundled icon at `px` pixels, never mirrored, for things that keep their direction, such as
/// the keypad.
pub fn icon_as_is(name: &str, px: i32) -> gtk::Image {
    let i = gtk::Image::from_icon_name(&format!("ki-{name}-symbolic"));
    i.set_pixel_size(px);
    i.set_accessible_role(gtk::AccessibleRole::Presentation);
    i
}

/// A button that shows only an icon, named for screen readers and for tests.
pub fn icon_button(name: &str, px: i32, said: &str, flat: bool) -> gtk::Button {
    let b = gtk::Button::new();
    b.set_child(Some(&icon(name, px)));
    b.add_css_class("ki-icon-button");
    if flat {
        b.add_css_class("flat");
    }
    b.update_property(&[gtk::accessible::Property::Label(said)]);
    b.set_widget_name(said);
    b.set_valign(gtk::Align::Center);
    b
}

/// Hide what is typed in `e`, a password, with an eye at its end that shows and hides it.
pub fn password(e: &gtk::Entry, t: &Text) {
    let (show, hide) = (t.tr("reader-password-show"), t.tr("reader-password-hide"));
    e.set_visibility(false);
    e.set_input_purpose(gtk::InputPurpose::Password);
    let mark = move |e: &gtk::Entry| {
        let (icon, words) = if gtk::prelude::EntryExt::is_visible(e) {
            ("ki-eye-slash-symbolic", &hide) // text-check: not for people (an icon name)
        } else {
            ("ki-eye-symbolic", &show) // text-check: not for people (an icon name)
        };
        e.set_secondary_icon_name(Some(icon));
        e.set_secondary_icon_tooltip_text(Some(words));
    };
    mark(e);
    e.set_secondary_icon_activatable(true);
    e.connect_icon_press(move |e, at| {
        if at == gtk::EntryIconPosition::Secondary {
            e.set_visibility(!gtk::prelude::EntryExt::is_visible(e));
            mark(e);
        }
    });
}

/// A button with words, named after them.
pub fn button(text: &str, classes: &[&str]) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    for c in classes {
        b.add_css_class(c);
    }
    b.set_widget_name(text);
    b
}

/// A title row: the back arrow and a title.
pub fn title_row(m: &Metrics, title: &str, back_said: &str, back: impl Fn() + 'static) -> gtk::Box {
    let row = hbox(m.gap);
    row.add_css_class("ki-title-row");
    let b = icon_button("caret-left", m.touch / 2, back_said, true);
    b.connect_clicked(move |_| back());
    row.append(&b);
    let t = label(title, &[]);
    t.set_ellipsize(gtk::pango::EllipsizeMode::End);
    t.set_hexpand(true);
    row.append(&t);
    row
}

/// A row of choices, one selected. `on` gets the index chosen.
pub fn segments(names: &[String], selected: usize, on: impl Fn(usize) + 'static) -> gtk::Box {
    let row = hbox(0);
    row.add_css_class("ki-segments");
    row.set_homogeneous(true);
    // The chosen part's fill stays inside the rounded border.
    row.set_overflow(gtk::Overflow::Hidden);
    let on = Rc::new(on);
    for (i, n) in names.iter().enumerate() {
        let b = button(n, &["ki-segment"]);
        if i == selected {
            b.add_css_class("selected");
        }
        let on = Rc::clone(&on);
        b.connect_clicked(move |_| on(i));
        row.append(&b);
    }
    row
}

/// A settings row: a name on the left and `control` on the right.
pub fn setting_row(m: &Metrics, name: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = hbox(m.gap);
    row.add_css_class("ki-row");
    let n = label(name, &[]);
    n.set_hexpand(true);
    row.append(&n);
    control.set_valign(gtk::Align::Center);
    row.append(control);
    row
}

/// Minus, a value, plus. `minus` and `plus` are None at either end.
pub fn stepper(
    m: &Metrics,
    text: &Text,
    value: &str,
    minus: Option<Box<dyn Fn()>>,
    plus: Option<Box<dyn Fn()>>,
) -> gtk::Box {
    let row = hbox(m.gap);
    row.add_css_class("ki-stepper");
    let less = icon_button("minus", m.touch / 2, &text.tr("reader-less"), false);
    match minus {
        Some(f) => {
            less.connect_clicked(move |_| f());
        }
        None => less.set_sensitive(false),
    }
    let more = icon_button("plus", m.touch / 2, &text.tr("reader-more"), false);
    match plus {
        Some(f) => {
            more.connect_clicked(move |_| f());
        }
        None => more.set_sensitive(false),
    }
    let v = gtk::Label::new(Some(value));
    v.set_width_chars(7);
    row.append(&less);
    row.append(&v);
    row.append(&more);
    row
}

/// A list of rows shown a part at a time, with Previous, "1 of 2" and Next under it (Kore Ink's
/// docs/10, "Pages, not scrolling").
pub struct Pager {
    rows: Vec<gtk::Widget>,
    per_part: usize,
    part: Cell<usize>,
    group: gtk::Box,
    footer: gtk::Box,
    where_: gtk::Label,
    previous: gtk::Button,
    next: gtk::Button,
    text: Rc<Text>,
    shown: RefCell<Vec<gtk::Widget>>,
}

impl Pager {
    /// Rows `per_part` at a time, starting with the part that holds row `start`.
    pub fn new(
        text: &Rc<Text>,
        rows: Vec<gtk::Widget>,
        per_part: usize,
        start: usize,
    ) -> Rc<Pager> {
        let per_part = per_part.max(1);
        let group = vbox(0);
        group.add_css_class("ki-group");
        group.set_overflow(gtk::Overflow::Hidden);
        group.set_valign(gtk::Align::Start);
        let footer = hbox(0);
        footer.add_css_class("ki-footer");
        footer.set_homogeneous(true);
        let previous = button(&text.tr("reader-previous"), &["previous"]);
        previous.set_halign(gtk::Align::Start);
        let next = button(&text.tr("reader-next"), &["next"]);
        next.set_halign(gtk::Align::End);
        let where_ = gtk::Label::new(None);
        footer.append(&previous);
        footer.append(&where_);
        footer.append(&next);
        let p = Rc::new(Pager {
            part: Cell::new(start / per_part),
            rows,
            per_part,
            group,
            footer,
            where_,
            previous,
            next,
            text: Rc::clone(text),
            shown: RefCell::new(Vec::new()),
        });
        {
            let weak = Rc::downgrade(&p);
            p.previous.connect_clicked(move |_| {
                if let Some(p) = weak.upgrade() {
                    p.turn(-1);
                }
            });
        }
        {
            let weak = Rc::downgrade(&p);
            p.next.connect_clicked(move |_| {
                if let Some(p) = weak.upgrade() {
                    p.turn(1);
                }
            });
        }
        p.show();
        p
    }

    fn parts(&self) -> usize {
        self.rows.len().div_ceil(self.per_part).max(1)
    }

    /// Show the next part, or the previous one when `n` is negative. False at either end.
    pub fn turn(&self, n: i32) -> bool {
        let part = self.part.get();
        let to = if n < 0 {
            part.checked_sub(1)
        } else {
            Some(part + 1).filter(|p| *p < self.parts())
        };
        let Some(to) = to else { return false };
        self.part.set(to);
        self.show();
        true
    }

    fn show(&self) {
        for w in self.shown.borrow_mut().drain(..) {
            self.group.remove(&w);
        }
        let start = self.part.get() * self.per_part;
        let mut shown = self.shown.borrow_mut();
        for w in self.rows.iter().skip(start).take(self.per_part) {
            self.group.append(w);
            shown.push(w.clone());
        }
        self.group.set_visible(!shown.is_empty());
        let parts = self.parts();
        self.where_.set_text(&self.text.num(
            "reader-part-of",
            &[("part", self.part.get() + 1), ("parts", parts)],
        ));
        self.previous.set_sensitive(self.part.get() > 0);
        self.next.set_sensitive(self.part.get() + 1 < parts);
        self.footer.set_visible(parts > 1);
    }

    /// The first row shown, for [`Pager::new`]'s `start`.
    pub fn first(&self) -> usize {
        self.part.get() * self.per_part
    }

    /// The rows panel.
    pub fn group(&self) -> &gtk::Box {
        &self.group
    }

    /// Previous, where, Next.
    pub fn footer(&self) -> &gtk::Box {
        &self.footer
    }
}
