// SPDX-License-Identifier: MIT OR Apache-2.0
//! The reader's menu (Kore Ink's docs/17, `ReaderMenu.png`): a panel at the top for finding your
//! way (Contents, Search, Go to, the slider) and one at the bottom for how the page looks (Text,
//! Spacing, Page, Style), with the page visible between them. Contents, Search, Go to and the font
//! list are pages of their own (`ReaderContents.png`, `ReaderSearch.png`, `ReaderGoTo.png`).
//!
//! Notes, Pages and the bookmark button are in the designs but not built yet, so they are
//! not shown, and More shows only Sync my place (`sync_ui.rs`); neither are the Page tab's direction, columns and line ends, or the Style tab's
//! style changes.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::Reader;
use crate::parts::{self, Pager, hbox, label, vbox};
use crate::settings::{
    self as looks, Contrast, LINE_SPACINGS, SIDE_MARGINS, SIZES, Settings, TOP_MARGINS, WEIGHTS,
    WORD_SPACINGS,
};

/// Something a button does.
type Action = Rc<dyn Fn()>;

/// The name of the reading page in the window's stack.
pub const READING: &str = "reading";
const CONTENTS: &str = "contents";
const SEARCH: &str = "search";
const GO_TO: &str = "go-to";
const FONTS: &str = "fonts";

/// The most places a search lists.
const MOST_FOUND: usize = 500;
/// The slider moves the page this long after it stops.
const SLIDER_SETTLES: Duration = Duration::from_millis(350);

/// The bottom panel's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Text,
    Spacing,
    Page,
    Style,
}

/// Go to: a page number or a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GoBy {
    Page,
    Percent,
}

/// The menu's state.
pub struct Menu {
    top: gtk::Box,
    bottom: gtk::Box,
    open: Cell<bool>,
    tab: Cell<Tab>,
    this_book: Cell<bool>,
    slider: RefCell<Option<gtk::Scale>>,
    slider_set: Cell<bool>,
    slider_round: Cell<u64>,
    where_left: RefCell<Option<gtk::Label>>,
    where_right: RefCell<Option<gtk::Label>>,
    /// The list shown on a menu page, which page turn buttons move through.
    pub(crate) pager: RefCell<Option<Rc<Pager>>>,
    /// The search field, while the search page is shown.
    field: RefCell<Option<gtk::Entry>>,
    go_by: Cell<GoBy>,
    typed: RefCell<String>,
    /// A question at the bottom of the page, such as a place from another device.
    pub(crate) prompt: gtk::Box,
}

impl Menu {
    /// A closed menu.
    pub fn new() -> Menu {
        Menu {
            top: vbox(0),
            bottom: vbox(0),
            open: Cell::new(false),
            tab: Cell::new(Tab::Text),
            this_book: Cell::new(true),
            slider: RefCell::new(None),
            slider_set: Cell::new(false),
            slider_round: Cell::new(0),
            where_left: RefCell::new(None),
            where_right: RefCell::new(None),
            pager: RefCell::new(None),
            field: RefCell::new(None),
            go_by: Cell::new(GoBy::Page),
            typed: RefCell::new(String::new()),
            prompt: vbox(12),
        }
    }

    /// Put the panels over the page.
    pub fn attach(&self, overlay: &gtk::Overlay) {
        self.top.add_css_class("ki-reader-top");
        self.top.set_valign(gtk::Align::Start);
        self.top.set_visible(false);
        self.bottom.add_css_class("ki-reader-bottom");
        self.bottom.set_valign(gtk::Align::End);
        self.bottom.set_visible(false);
        self.prompt.add_css_class("ki-reader-bottom");
        self.prompt.add_css_class("ki-reader-prompt");
        self.prompt.set_valign(gtk::Align::End);
        self.prompt.set_visible(false);
        overlay.add_overlay(&self.top);
        overlay.add_overlay(&self.bottom);
        overlay.add_overlay(&self.prompt);
    }
}

fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

impl Reader {
    pub(crate) fn menu_open(&self) -> bool {
        self.menu.open.get()
    }

    /// True while a text field has the keyboard.
    pub(crate) fn typing(&self) -> bool {
        self.menu
            .field
            .borrow()
            .as_ref()
            .is_some_and(|f| f.has_focus())
            && self.stack.visible_child_name().as_deref() == Some(SEARCH)
            || self.plugin_typing()
    }

    /// Open the menu over the page.
    pub(crate) fn open_menu(self: &Rc<Self>) {
        if self.book.borrow().is_none() {
            return;
        }
        self.menu.open.set(true);
        self.fill_top();
        self.fill_bottom();
        self.menu.top.set_visible(true);
        self.menu.bottom.set_visible(true);
    }

    /// Close the menu; the page is drawn once (docs/17).
    pub(crate) fn close_menu(&self) {
        self.menu.open.set(false);
        self.menu.top.set_visible(false);
        self.menu.bottom.set_visible(false);
        clear(&self.menu.top);
        clear(&self.menu.bottom);
        *self.menu.slider.borrow_mut() = None;
    }

    /// Escape or Back: from a menu page to the menu, from the menu to the page.
    pub(crate) fn menu_back(self: &Rc<Self>) {
        if self.stack.visible_child_name().as_deref() != Some(READING) {
            self.show_reading(true);
        } else if self.menu_open() {
            self.close_menu();
        }
    }

    /// For screenshots and checks: `menu` opens the menu, `turn:N` turns pages, and anything else
    /// presses the shown control with that name, or fills the field with that name with `typed`.
    pub(crate) fn press(self: &Rc<Self>, name: &str, typed: Option<&str>) -> bool {
        if name == "menu" {
            self.open_menu();
            return true;
        }
        // `side:left` and `side:right` tap that side of the page.
        if let Some(side) = name.strip_prefix("side:") {
            let w = f64::from(self.area.width().max(3));
            self.tap_side(if side == "left" { 0.0 } else { w });
            return true;
        }
        if name == "close" {
            self.show_reading(false);
            return true;
        }
        // `hold:X,Y` holds a word at that point of the page and lifts; `drag:X,Y` then selects
        // up to another point; `tap:X,Y` taps.
        let point = |rest: &str| {
            let (x, y) = rest.split_once(',')?;
            Some((x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?))
        };
        if let Some((x, y)) = name.strip_prefix("hold:").and_then(point) {
            self.hold(x, y);
            self.lift();
            return true;
        }
        if let Some((x, y)) = name.strip_prefix("drag:").and_then(point) {
            self.drag_again(x, y);
            return true;
        }
        if let Some((x, y)) = name.strip_prefix("tap:").and_then(point) {
            if self.selecting() {
                self.end_selection();
            } else if !self.tap_link(x, y) {
                self.tap_mark(x, y);
            }
            return true;
        }
        if let Some(n) = name
            .strip_prefix("turn:")
            .and_then(|n| n.parse::<i32>().ok())
        {
            self.turn(n);
            return true;
        }
        let Some(window) = self.window.borrow().clone() else {
            return false;
        };
        let mut stack: Vec<gtk::Widget> = vec![window.upcast()];
        let mut found = None;
        while let Some(w) = stack.pop() {
            if w.widget_name() == name && w.is_mapped() {
                found = Some(w);
                break;
            }
            let mut c = w.last_child();
            while let Some(child) = c {
                c = child.prev_sibling();
                stack.push(child);
            }
        }
        let Some(w) = found else { return false };
        if let Some(text) = typed {
            if let Some(v) = w.downcast_ref::<gtk::TextView>() {
                v.buffer().set_text(text);
                return true;
            }
            let Ok(e) = w.downcast::<gtk::Entry>() else {
                return false;
            };
            e.set_text(text);
            e.emit_activate();
            return true;
        }
        if let Some(b) = w.downcast_ref::<gtk::Button>() {
            b.emit_clicked();
            return true;
        }
        false
    }

    /// Page turn buttons on a menu page move through its list.
    pub(crate) fn menu_turn(&self, n: i32) -> bool {
        if self.stack.visible_child_name().as_deref() == Some(READING) {
            return false;
        }
        if self.plugin_text_turn(n) {
            return true;
        }
        if let Some(p) = self.menu.pager.borrow().as_ref() {
            p.turn(n);
        }
        true
    }

    /// Back to the reading page, with the menu open or not.
    pub(crate) fn show_reading(self: &Rc<Self>, menu: bool) {
        self.plugin_left();
        self.stack.set_visible_child_name(READING);
        *self.menu.pager.borrow_mut() = None;
        *self.menu.field.borrow_mut() = None;
        if menu {
            self.open_menu();
        } else {
            self.close_menu();
        }
        self.area.grab_focus();
    }

    /// Show a menu page, replacing an older one of the same name.
    pub(crate) fn show_page(&self, name: &str, page: &gtk::Box) {
        if let Some(old) = self.stack.child_by_name(name) {
            self.stack.remove(&old);
        }
        page.add_css_class("ki-reader-page");
        self.stack.add_named(page, Some(name));
        self.stack.set_visible_child_name(name);
    }

    /// Rows that fit a menu page of the window's height, `row` pixels each.
    pub(crate) fn rows_that_fit(&self, row: i32) -> usize {
        let m = self.metrics.get();
        let h = self
            .window
            .borrow()
            .as_ref()
            .map_or(800, |w| w.height().max(w.default_height()));
        // The title row, its margins and the footer.
        let room = h - m.touch * 3 - m.margin * 2 - m.gap * 4;
        usize::try_from(room / row.max(1)).unwrap_or(3).max(3)
    }

    /// The page moved while the menu was open: the slider and the words under it follow.
    pub(crate) fn menu_page_changed(&self) {
        if !self.menu_open() {
            return;
        }
        let Some((left, right, page)) = self.where_words() else {
            return;
        };
        if let Some(l) = self.menu.where_left.borrow().as_ref() {
            l.set_text(&left);
        }
        if let Some(l) = self.menu.where_right.borrow().as_ref() {
            l.set_text(&right);
        }
        if let Some(s) = self.menu.slider.borrow().as_ref() {
            self.menu.slider_set.set(true);
            s.set_value(page as f64);
            self.menu.slider_set.set(false);
        }
    }

    /// "The Night Watch, 31 pages left", "Page 87 of 240", and the page from 1.
    fn where_words(&self) -> Option<(String, String, usize)> {
        let mut b = self.book.borrow_mut();
        let book = b.as_mut()?;
        let page = book.page();
        let pages = book.pages();
        let (_, next) = book.chapter_bounds();
        let chapter = book.chapter().unwrap_or_else(|| book.title());
        let left = next.saturating_sub(page + 1);
        Some((
            self.text.chapter_left(&chapter, left),
            self.text.num(
                "reader-page-x-of-y",
                &[("page", page + 1), ("pages", pages)],
            ),
            page + 1,
        ))
    }

    // ----- The top panel -----

    fn fill_top(self: &Rc<Self>) {
        let m = self.metrics.get();
        let top = &self.menu.top;
        clear(top);
        top.set_spacing(m.gap);

        // Back to Books, the title.
        let first = hbox(m.gap);
        let back = parts::icon_button(
            "caret-left",
            m.touch / 2,
            &self.text.tr("reader-back"),
            true,
        );
        {
            let r = Rc::clone(self);
            back.connect_clicked(move |_| {
                r.save_now();
                if let Some(w) = r.window.borrow().as_ref() {
                    w.close();
                }
            });
        }
        first.append(&back);
        let title = self
            .book
            .borrow_mut()
            .as_mut()
            .map(|b| b.title())
            .unwrap_or_default();
        let t = label(&title, &["ki-reader-title"]);
        t.set_ellipsize(gtk::pango::EllipsizeMode::End);
        t.set_hexpand(true);
        first.append(&t);
        // Bookmark this page: filled while it is bookmarked (docs/design `ReaderMenu`).
        let marked = self.bookmarked();
        let bookmark = parts::icon_button(
            if marked {
                "bookmark-simple-fill"
            } else {
                "bookmark-simple"
            },
            m.touch / 2,
            &self.text.tr(if marked {
                "reader-bookmark-remove"
            } else {
                "reader-bookmark"
            }),
            true,
        );
        {
            let r = Rc::clone(self);
            bookmark.connect_clicked(move |_| {
                r.toggle_bookmark();
                r.fill_top();
            });
        }
        first.append(&bookmark);
        let more = parts::icon_button(
            "dots-three",
            m.touch / 2,
            &self.text.tr("reader-more"),
            true,
        );
        {
            let r = Rc::clone(self);
            more.connect_clicked(move |_| r.show_more());
        }
        first.append(&more);
        top.append(&first);

        // Contents, Notes, Search, Go to.
        let tabs = hbox(0);
        tabs.add_css_class("ki-segments");
        tabs.add_css_class("ki-reader-tabs");
        tabs.set_homogeneous(true);
        tabs.set_overflow(gtk::Overflow::Hidden);
        let entries: [(&str, &str, Action); 4] = [
            ("list", "reader-contents", {
                let r = Rc::clone(self);
                Rc::new(move || r.show_contents())
            }),
            ("highlighter", "reader-notes", {
                let r = Rc::clone(self);
                Rc::new(move || r.show_notes())
            }),
            ("magnifying-glass", "reader-search", {
                let r = Rc::clone(self);
                Rc::new(move || r.show_search())
            }),
            ("hash", "reader-go-to", {
                let r = Rc::clone(self);
                Rc::new(move || r.show_go_to())
            }),
        ];
        for (icon, id, action) in entries {
            let words = self.text.tr(id);
            let b = gtk::Button::new();
            b.add_css_class("ki-segment");
            b.set_widget_name(&words);
            let inside = vbox(m.gap / 3);
            inside.append(&parts::icon(icon, m.touch / 2));
            inside.append(&gtk::Label::new(Some(&words)));
            b.set_child(Some(&inside));
            b.connect_clicked(move |_| action());
            tabs.append(&b);
        }
        top.append(&tabs);

        // The slider, between the previous and next chapter.
        let (pages, page) = {
            let mut b = self.book.borrow_mut();
            b.as_mut()
                .map_or((1, 1), |b| (b.pages().max(1), b.page() + 1))
        };
        let slide = hbox(m.gap);
        let prev = parts::icon_button(
            "caret-left",
            m.touch / 2,
            &self.text.tr("reader-previous-chapter"),
            true,
        );
        {
            let r = Rc::clone(self);
            prev.connect_clicked(move |_| r.chapter_step(-1));
        }
        let next = parts::icon_button(
            "caret-right",
            m.touch / 2,
            &self.text.tr("reader-next-chapter"),
            true,
        );
        {
            let r = Rc::clone(self);
            next.connect_clicked(move |_| r.chapter_step(1));
        }
        let scale =
            gtk::Scale::with_range(gtk::Orientation::Horizontal, 1.0, pages.max(2) as f64, 1.0);
        scale.add_css_class("ki-slider");
        scale.set_draw_value(false);
        scale.set_hexpand(true);
        scale.set_value(page as f64);
        scale.set_widget_name("slider");
        {
            let r = Rc::clone(self);
            scale.connect_value_changed(move |s| {
                if r.menu.slider_set.get() {
                    return;
                }
                // Move the page once the slider stops, not at every step: each page is a redraw.
                let round = r.menu.slider_round.get() + 1;
                r.menu.slider_round.set(round);
                let to = s.value().round().max(1.0) as usize - 1;
                let weak = Rc::downgrade(&r);
                glib::timeout_add_local_once(SLIDER_SETTLES, move || {
                    if let Some(r) = weak.upgrade()
                        && r.menu.slider_round.get() == round
                    {
                        let moved = r
                            .book
                            .borrow_mut()
                            .as_mut()
                            .is_some_and(|b| b.jump_to_page(to));
                        if moved {
                            r.page_changed();
                        }
                    }
                });
            });
        }
        slide.append(&prev);
        slide.append(&scale);
        slide.append(&next);
        top.append(&slide);
        *self.menu.slider.borrow_mut() = Some(scale);

        let under = hbox(m.gap);
        let left = label("", &["ki-caption"]);
        left.set_hexpand(true);
        left.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let right = label("", &["ki-caption"]);
        right.set_xalign(1.0);
        under.append(&left);
        under.append(&right);
        top.append(&under);
        *self.menu.where_left.borrow_mut() = Some(left);
        *self.menu.where_right.borrow_mut() = Some(right);
        self.menu_page_changed();
    }

    /// To the start of the previous or next chapter.
    fn chapter_step(self: &Rc<Self>, n: i32) {
        let moved = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            let page = book.page();
            let (start, next) = book.chapter_bounds();
            let target = if n > 0 {
                Some(next).filter(|p| *p < book.pages())
            } else if page > start {
                Some(start)
            } else {
                // Already at a chapter's start: the one before.
                let toc: Vec<usize> = book.toc().iter().map(|e| e.page).collect();
                toc.into_iter().rev().find(|p| *p < start).or(Some(0))
            };
            target.is_some_and(|t| book.jump_to_page(t))
        };
        if moved {
            self.page_changed();
        }
    }

    // ----- The bottom panel -----

    fn fill_bottom(self: &Rc<Self>) {
        let m = self.metrics.get();
        let bottom = &self.menu.bottom;
        clear(bottom);
        bottom.set_spacing(m.gap * 3 / 2);
        let Some(s) = self.book.borrow().as_ref().map(|b| b.settings().clone()) else {
            return;
        };

        // Text, Spacing, Page, Style.
        let tabs = hbox(0);
        tabs.add_css_class("ki-segments");
        tabs.set_homogeneous(true);
        tabs.set_overflow(gtk::Overflow::Hidden);
        for (tab, icon, id) in [
            (Tab::Text, "text-aa", "reader-tab-text"),
            (Tab::Spacing, "text-align-justify", "reader-tab-spacing"),
            (Tab::Page, "file-text", "reader-tab-page"),
            (Tab::Style, "paint-brush", "reader-tab-style"),
        ] {
            let words = self.text.tr(id);
            let b = gtk::Button::new();
            b.add_css_class("ki-tab");
            b.set_widget_name(&words);
            if tab == self.menu.tab.get() {
                b.add_css_class("selected");
            }
            let inside = hbox(m.gap / 2);
            inside.set_halign(gtk::Align::Center);
            inside.append(&parts::icon(icon, m.touch * 2 / 5));
            inside.append(&gtk::Label::new(Some(&words)));
            b.set_child(Some(&inside));
            let r = Rc::clone(self);
            b.connect_clicked(move |_| {
                r.menu.tab.set(tab);
                r.fill_bottom();
            });
            tabs.append(&b);
        }
        bottom.append(&tabs);

        let group = vbox(0);
        group.add_css_class("ki-group");
        for row in self.tab_rows(&s) {
            row.set_size_request(-1, m.row);
            group.append(&row);
        }
        bottom.append(&group);

        // This book or All books, and Reset.
        let footer = hbox(m.gap * 2);
        let which = parts::segments(
            &[
                self.text.tr("reader-this-book"),
                self.text.tr("reader-all-books"),
            ],
            if self.menu.this_book.get() { 0 } else { 1 },
            {
                let r = Rc::clone(self);
                move |i| {
                    r.menu.this_book.set(i == 0);
                    r.fill_bottom();
                }
            },
        );
        which.set_hexpand(true);
        footer.append(&which);
        let reset = parts::button(&self.text.tr("reader-reset"), &["ki-button"]);
        reset.set_size_request(m.touch * 4, -1);
        {
            let r = Rc::clone(self);
            reset.connect_clicked(move |_| r.reset_look());
        }
        footer.append(&reset);
        bottom.append(&footer);
    }

    fn tab_rows(self: &Rc<Self>, s: &Settings) -> Vec<gtk::Box> {
        let m = self.metrics.get();
        let t = &self.text;
        // A change to one setting.
        let change = |f: fn(&mut Settings, i32), by: i32| -> Box<dyn Fn()> {
            let r = Rc::clone(self);
            Box::new(move || r.change_look(|s| f(s, by)))
        };
        // A number with less and more, moving through `steps` (the owner, 2026-12-25: numbers
        // with - and +, not Small, Medium and Large).
        let numbered = |which: fn(&mut Settings) -> &mut u32, now: u32, steps: &'static [u32]| {
            let at = steps.iter().position(|v| *v == now).unwrap_or(0);
            let by = |d: i32| -> Box<dyn Fn()> {
                let r = Rc::clone(self);
                Box::new(move || {
                    r.change_look(move |s| {
                        let v = which(s);
                        *v = looks::step(steps, *v, d);
                    });
                })
            };
            parts::stepper(
                &m,
                t,
                &t.num("reader-percent", &[("percent", now as usize)]),
                (at > 0).then(|| by(-1)),
                (at + 1 < steps.len()).then(|| by(1)),
            )
        };
        let switch = |which: fn(&mut Settings) -> &mut bool, now: bool| {
            let r = Rc::clone(self);
            let names = [t.tr("reader-on"), t.tr("reader-off")];
            parts::segments(&names, if now { 0 } else { 1 }, move |i| {
                r.change_look(move |s| *which(s) = i == 0);
            })
        };
        match self.menu.tab.get() {
            Tab::Text => {
                // Font: opens the list.
                let font_button = gtk::Button::new();
                font_button.add_css_class("ki-reader-plain");
                font_button.set_widget_name(&t.tr("reader-font"));
                let inside = hbox(m.gap);
                let name = label(&t.tr("reader-font"), &[]);
                name.set_hexpand(true);
                inside.append(&name);
                inside.append(&label(
                    s.font.as_deref().unwrap_or(&crate::style::offered().font),
                    &[],
                ));
                inside.append(&parts::icon("caret-right", m.touch / 2));
                font_button.set_child(Some(&inside));
                {
                    let r = Rc::clone(self);
                    font_button.connect_clicked(move |_| r.show_fonts());
                }
                // The rows are boxes; this one is a button in a box.
                let font = hbox(0);
                font.add_css_class("ki-row");
                font_button.set_hexpand(true);
                font.append(&font_button);

                let size = parts::stepper(
                    &m,
                    t,
                    &t.num("reader-size-value", &[("size", s.size as usize)]),
                    (s.size > *SIZES.start())
                        .then(|| change(|s, d| s.size = s.size.saturating_add_signed(d), -1)),
                    (s.size < *SIZES.end())
                        .then(|| change(|s, d| s.size = s.size.saturating_add_signed(d), 1)),
                );
                let wi = WEIGHTS.iter().position(|w| *w == s.weight).unwrap_or(2);
                let weight_words = [
                    "reader-thickness-thin",
                    "reader-thickness-light",
                    "reader-thickness-normal",
                    "reader-thickness-medium",
                    "reader-thickness-bold",
                    "reader-thickness-heavy",
                ];
                let step_weight = |s: &mut Settings, d: i32| {
                    let i = WEIGHTS.iter().position(|w| *w == s.weight).unwrap_or(2);
                    let j = i.saturating_add_signed(d as isize).min(WEIGHTS.len() - 1);
                    s.weight = WEIGHTS.get(j).copied().unwrap_or(0.0);
                };
                let thickness = parts::stepper(
                    &m,
                    t,
                    &t.tr(weight_words
                        .get(wi)
                        .copied()
                        .unwrap_or("reader-thickness-normal")),
                    (wi > 0).then(|| change(step_weight, -1)),
                    (wi + 1 < WEIGHTS.len()).then(|| change(step_weight, 1)),
                );
                let contrasts = [Contrast::Softer, Contrast::Normal, Contrast::Darker];
                let contrast = {
                    let r = Rc::clone(self);
                    parts::segments(
                        &[
                            t.tr("reader-contrast-softer"),
                            t.tr("reader-contrast-normal"),
                            t.tr("reader-contrast-darker"),
                        ],
                        contrasts.iter().position(|c| *c == s.contrast).unwrap_or(1),
                        move |i| {
                            let c = contrasts.get(i).copied().unwrap_or_default();
                            r.change_look(move |s| s.contrast = c);
                        },
                    )
                };
                contrast.set_size_request(m.touch * 8, -1);
                vec![
                    font,
                    parts::setting_row(&m, &t.tr("reader-size"), &size),
                    parts::setting_row(&m, &t.tr("reader-thickness"), &thickness),
                    parts::setting_row(&m, &t.tr("reader-contrast"), &contrast),
                ]
            }
            Tab::Spacing => {
                let li = LINE_SPACINGS
                    .iter()
                    .position(|l| *l == s.line_spacing)
                    .unwrap_or(4);
                let step_lines = |s: &mut Settings, d: i32| {
                    let i = LINE_SPACINGS
                        .iter()
                        .position(|l| *l == s.line_spacing)
                        .unwrap_or(4);
                    let j = i
                        .saturating_add_signed(d as isize)
                        .min(LINE_SPACINGS.len() - 1);
                    s.line_spacing = LINE_SPACINGS.get(j).copied().unwrap_or(100);
                };
                let lines = parts::stepper(
                    &m,
                    t,
                    &t.num("reader-percent", &[("percent", s.line_spacing as usize)]),
                    (li > 0).then(|| change(step_lines, -1)),
                    (li + 1 < LINE_SPACINGS.len()).then(|| change(step_lines, 1)),
                );
                vec![
                    parts::setting_row(&m, &t.tr("reader-between-lines"), &lines),
                    parts::setting_row(
                        &m,
                        &t.tr("reader-between-words"),
                        &numbered(|s| &mut s.word_spacing, s.word_spacing, &WORD_SPACINGS),
                    ),
                    parts::setting_row(
                        &m,
                        &t.tr("reader-side-margins"),
                        &numbered(|s| &mut s.margins, s.margins, &SIDE_MARGINS),
                    ),
                    parts::setting_row(
                        &m,
                        &t.tr("reader-top-bottom"),
                        &numbered(|s| &mut s.top_bottom, s.top_bottom, &TOP_MARGINS),
                    ),
                ]
            }
            Tab::Page => vec![parts::setting_row(
                &m,
                &t.tr("reader-status-line"),
                &switch(|s| &mut s.status_line, s.status_line),
            )],
            Tab::Style => vec![
                parts::setting_row(
                    &m,
                    &t.tr("reader-book-style"),
                    &switch(|s| &mut s.book_styles, s.book_styles),
                ),
                parts::setting_row(
                    &m,
                    &t.tr("reader-book-fonts"),
                    &switch(|s| &mut s.book_fonts, s.book_fonts),
                ),
                parts::setting_row(
                    &m,
                    &t.tr("reader-split-words"),
                    &switch(|s| &mut s.hyphenation, s.hyphenation),
                ),
            ],
        }
    }

    /// Change how the page looks, for this book or all books; the page shows it at once.
    fn change_look(self: &Rc<Self>, f: impl FnOnce(&mut Settings)) {
        let this_book = self.menu.this_book.get();
        {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            let mut s = book.settings().clone();
            f(&mut s);
            if !this_book {
                *self.all_books.borrow_mut() = s.clone();
                if let Some(file) = crate::settings::conf_file()
                    && crate::settings::save_all_books(&file, &s).is_err()
                {
                    eprintln!("koreink-reader: the settings for all books could not be saved");
                }
            }
            book.change_look(&s, this_book);
        }
        self.after_look();
    }

    /// Back to the settings for all books.
    fn reset_look(self: &Rc<Self>) {
        let all = self.all_books.borrow().clone();
        if let Some(b) = self.book.borrow_mut().as_mut() {
            b.change_look(&all, false);
        }
        self.after_look();
    }

    fn after_look(self: &Rc<Self>) {
        self.page_changed();
        if self.menu_open() {
            self.fill_bottom();
        }
    }

    // ----- Fonts -----

    fn show_fonts(self: &Rc<Self>) {
        let m = self.metrics.get();
        let (fonts, now) = {
            let b = self.book.borrow();
            let Some(book) = b.as_ref() else { return };
            (book.fonts(), book.settings().font.clone())
        };
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &self.text.tr("reader-fonts-title"),
            &self.text.tr("reader-back"),
            move || r.show_reading(true),
        ));
        let mut rows: Vec<gtk::Widget> = Vec::new();
        let mut current = 0;
        let usual = crate::style::offered().font;
        let mut names: Vec<Option<String>> = vec![None];
        names.extend(fonts.into_iter().map(Some));
        for (i, f) in names.into_iter().enumerate() {
            let shown = match &f {
                None => self.text.font_default(&usual),
                Some(n) => n.clone(),
            };
            let b = parts::button(&shown, &["ki-row"]);
            b.set_size_request(-1, m.row);
            if let Some(l) = b.child().and_downcast::<gtk::Label>() {
                l.set_xalign(0.0);
                // Each name in its own font.
                let face = f.as_deref().unwrap_or(&usual);
                let attrs = gtk::pango::AttrList::new();
                attrs.insert(gtk::pango::AttrString::new_family(face));
                l.set_attributes(Some(&attrs));
            }
            if f == now {
                b.add_css_class("selected");
                current = i;
            }
            let r = Rc::clone(self);
            b.connect_clicked(move |_| {
                let f = f.clone();
                r.change_look(move |s| s.font = f);
                r.show_reading(true);
            });
            rows.push(b.upcast());
        }
        let pager = Pager::new(&self.text, rows, self.rows_that_fit(m.row), current);
        pager.group().set_vexpand(true);
        page.append(pager.group());
        page.append(pager.footer());
        *self.menu.pager.borrow_mut() = Some(pager);
        self.close_menu();
        self.show_page(FONTS, &page);
    }

    // ----- Contents -----

    fn show_contents(self: &Rc<Self>) {
        let m = self.metrics.get();
        let (toc, here) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            let page = book.page();
            (book.toc().to_vec(), book.toc_index_at(page))
        };
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &self.text.tr("reader-contents"),
            &self.text.tr("reader-back"),
            move || r.show_reading(true),
        ));
        if toc.is_empty() {
            let l = label(&self.text.tr("reader-no-contents"), &[]);
            l.set_wrap(true);
            page.append(&l);
        }
        let low = toc.iter().map(|e| e.level).min().unwrap_or(1);
        let rows: Vec<gtk::Widget> = toc
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let b = gtk::Button::new();
                b.add_css_class("ki-row");
                b.set_size_request(-1, m.row);
                let inside = hbox(m.gap);
                let name = label(&e.title, &[]);
                name.set_hexpand(true);
                name.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let depth = e.level.saturating_sub(low).min(3);
                if depth > 0 {
                    name.add_css_class(&format!("ki-reader-indent-{depth}"));
                }
                inside.append(&name);
                let n = gtk::Label::new(Some(&(e.page + 1).to_string()));
                inside.append(&n);
                b.set_child(Some(&inside));
                b.set_widget_name(&e.title);
                if Some(i) == here {
                    b.add_css_class("selected");
                }
                let r = Rc::clone(self);
                let place = e.place.clone();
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
                b.upcast()
            })
            .collect();
        let pager = Pager::new(
            &self.text,
            rows,
            self.rows_that_fit(m.row),
            here.unwrap_or(0),
        );
        pager.group().set_vexpand(true);
        page.append(pager.group());
        page.append(pager.footer());
        *self.menu.pager.borrow_mut() = Some(pager);
        self.close_menu();
        self.show_page(CONTENTS, &page);
    }

    // ----- Search -----

    fn show_search(self: &Rc<Self>) {
        let m = self.metrics.get();
        let page = vbox(m.gap * 2);
        let top = hbox(m.gap);
        let back = parts::icon_button(
            "caret-left",
            m.touch / 2,
            &self.text.tr("reader-back"),
            true,
        );
        {
            let r = Rc::clone(self);
            back.connect_clicked(move |_| r.show_reading(true));
        }
        top.append(&back);
        let field = gtk::Entry::new();
        field.add_css_class("ki-field");
        field.set_hexpand(true);
        field.set_placeholder_text(Some(&self.text.tr("reader-search-hint")));
        field.set_icon_from_icon_name(
            gtk::EntryIconPosition::Primary,
            Some("ki-magnifying-glass-symbolic"),
        );
        field.set_widget_name(&self.text.tr("reader-search-hint"));
        top.append(&field);
        page.append(&top);
        let count = label("", &["ki-caption"]);
        count.set_wrap(true);
        page.append(&count);
        let results = vbox(m.gap * 2);
        results.set_vexpand(true);
        page.append(&results);
        {
            let r = Rc::clone(self);
            let count = count.clone();
            let results = results.clone();
            field.connect_activate(move |f| r.search(&f.text(), &count, &results));
        }
        *self.menu.field.borrow_mut() = Some(field.clone());
        *self.menu.pager.borrow_mut() = None;
        self.close_menu();
        self.show_page(SEARCH, &page);
        field.grab_focus();
    }

    /// Search the book for words, as Search on selected text does.
    pub(crate) fn search_for(self: &Rc<Self>, words: &str) {
        self.show_search();
        let field = self.menu.field.borrow().clone();
        if let Some(f) = field {
            f.set_text(words);
            f.emit_activate();
        }
    }

    fn search(self: &Rc<Self>, words: &str, count: &gtk::Label, results: &gtk::Box) {
        let words = words.trim().to_owned();
        clear(results);
        *self.menu.pager.borrow_mut() = None;
        if words.is_empty() {
            count.set_text("");
            return;
        }
        count.set_text(&self.text.tr("reader-searching"));
        // Let "Searching…" show before the book is searched.
        let r = Rc::clone(self);
        let count = count.clone();
        let results = results.clone();
        glib::timeout_add_local_once(Duration::from_millis(50), move || {
            r.show_found(&words, &count, &results);
        });
    }

    fn show_found(self: &Rc<Self>, words: &str, count: &gtk::Label, results: &gtk::Box) {
        let m = self.metrics.get();
        let (found, chapters) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            let found = book.find(words, MOST_FOUND);
            let chapters: Vec<(Option<usize>, String)> = found
                .iter()
                .map(|f| {
                    let i = book.toc_index_at(f.page);
                    let title = i
                        .and_then(|i| book.toc().get(i).map(|e| e.title.clone()))
                        .unwrap_or_default();
                    (i, title)
                })
                .collect();
            (found, chapters)
        };
        let mut distinct: Vec<Option<usize>> = chapters.iter().map(|c| c.0).collect();
        distinct.dedup();
        let mut said = self.text.num(
            "reader-found",
            &[("places", found.len()), ("chapters", distinct.len().max(1))],
        );
        if found.len() >= MOST_FOUND {
            said = format!(
                "{said} {}",
                self.text.num("reader-found-most", &[("most", MOST_FOUND)])
            );
        }
        count.set_text(&said);
        let row_h = m.row * 5 / 4;
        let rows: Vec<gtk::Widget> = found
            .iter()
            .zip(chapters)
            .map(|(f, (_, chapter))| {
                let b = gtk::Button::new();
                b.add_css_class("ki-row");
                b.set_size_request(-1, row_h);
                let inside = hbox(m.gap);
                let col = vbox(0);
                col.set_hexpand(true);
                col.set_valign(gtk::Align::Center);
                let line = label("", &[]);
                line.set_markup(&bold_match(&f.words, words));
                line.set_ellipsize(gtk::pango::EllipsizeMode::End);
                col.append(&line);
                if !chapter.is_empty() {
                    let c = label(&chapter, &["ki-caption"]);
                    c.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    col.append(&c);
                }
                inside.append(&col);
                inside.append(&gtk::Label::new(Some(&(f.page + 1).to_string())));
                b.set_child(Some(&inside));
                b.set_widget_name(&f.words);
                let r = Rc::clone(self);
                let place = f.place.clone();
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
                b.upcast()
            })
            .collect();
        clear(results);
        // One line of count under the field.
        let fit = self.rows_that_fit(row_h).saturating_sub(1).max(3);
        let pager = Pager::new(&self.text, rows, fit, 0);
        pager.group().set_vexpand(true);
        results.append(pager.group());
        results.append(pager.footer());
        *self.menu.pager.borrow_mut() = Some(pager);
        // The page turn buttons now go through the results.
        self.area.grab_focus();
    }

    // ----- Go to -----

    fn show_go_to(self: &Rc<Self>) {
        self.menu.typed.borrow_mut().clear();
        self.fill_go_to();
        self.close_menu();
    }

    fn fill_go_to(self: &Rc<Self>) {
        let m = self.metrics.get();
        let t = &self.text;
        let (page_now, pages, before, last) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            (
                book.page(),
                book.pages().max(1),
                book.before_jump_page(),
                book.last_read_page(),
            )
        };
        let by = self.menu.go_by.get();
        let page = vbox(m.gap * 2);
        let r = Rc::clone(self);
        page.append(&parts::title_row(
            &m,
            &t.tr("reader-go-to"),
            &t.tr("reader-back"),
            move || r.show_reading(true),
        ));
        page.append(&parts::segments(
            &[t.tr("reader-go-page"), t.tr("reader-go-percent")],
            usize::from(by == GoBy::Percent),
            {
                let r = Rc::clone(self);
                move |i| {
                    r.menu
                        .go_by
                        .set(if i == 0 { GoBy::Page } else { GoBy::Percent });
                    r.menu.typed.borrow_mut().clear();
                    r.fill_go_to();
                }
            },
        ));

        // What is typed, as in "96 of 240".
        let typed = self.menu.typed.borrow().clone();
        let display = hbox(m.gap);
        display.add_css_class("ki-field");
        display.add_css_class("ki-reader-display");
        let inner = hbox(m.gap);
        inner.set_halign(gtk::Align::Center);
        inner.set_hexpand(true);
        let shown = if typed.is_empty() {
            match by {
                GoBy::Page => (page_now + 1).to_string(),
                GoBy::Percent => ((page_now + 1) * 100 / pages).to_string(),
            }
        } else {
            typed.clone()
        };
        let big = gtk::Label::new(Some(&shown));
        big.add_css_class("ki-reader-big");
        big.set_widget_name("typed");
        inner.append(&big);
        let after = match by {
            GoBy::Page => t.num("reader-go-of", &[("pages", pages)]),
            GoBy::Percent => t.tr("reader-go-percent-sign"),
        };
        inner.append(&gtk::Label::new(Some(&after)));
        display.append(&inner);
        page.append(&display);

        // The keypad. Digits keep their places in right-to-left languages, as on a phone.
        let grid = gtk::Grid::new();
        grid.set_direction(gtk::TextDirection::Ltr);
        grid.set_row_spacing(u32::try_from(m.gap).unwrap_or(8));
        grid.set_column_spacing(u32::try_from(m.gap).unwrap_or(8));
        grid.set_column_homogeneous(true);
        let most = match by {
            GoBy::Page => pages.to_string().len(),
            GoBy::Percent => 3,
        };
        for d in 0..10_u8 {
            let (col, row) = if d == 0 {
                (1, 3)
            } else {
                (i32::from((d - 1) % 3), i32::from((d - 1) / 3))
            };
            let key = parts::button(&d.to_string(), &["ki-button", "ki-reader-key"]);
            let r = Rc::clone(self);
            key.connect_clicked(move |_| {
                {
                    let mut typed = r.menu.typed.borrow_mut();
                    if typed.len() < most && !(typed.is_empty() && d == 0) {
                        typed.push(char::from(b'0' + d));
                    }
                }
                r.fill_go_to();
            });
            grid.attach(&key, col, row, 1, 1);
        }
        let delete =
            parts::icon_button("caret-left", m.touch / 2, &t.tr("reader-go-delete"), false);
        delete.set_child(Some(&parts::icon_as_is("caret-left", m.touch / 2)));
        delete.add_css_class("ki-reader-key");
        {
            let r = Rc::clone(self);
            delete.connect_clicked(move |_| {
                r.menu.typed.borrow_mut().pop();
                r.fill_go_to();
            });
        }
        grid.attach(&delete, 0, 3, 1, 1);
        let go = parts::button(&t.tr("reader-go"), &["ki-button", "main", "ki-reader-key"]);
        {
            let r = Rc::clone(self);
            go.connect_clicked(move |_| r.go_typed(pages));
        }
        grid.attach(&go, 2, 3, 1, 1);
        page.append(&grid);

        // Back to where I was, start, last page read.
        let group = vbox(0);
        group.add_css_class("ki-group");
        let row = |words: String, value: usize, icon: Option<&str>, to: Jump| {
            let b = gtk::Button::new();
            b.add_css_class("ki-row");
            b.set_size_request(-1, m.row);
            b.set_widget_name(&words);
            let inside = hbox(m.gap);
            if let Some(i) = icon {
                inside.append(&parts::icon(i, m.touch / 2));
            }
            let n = label(&words, &[]);
            n.set_hexpand(true);
            inside.append(&n);
            let v = if matches!(to, Jump::Back) {
                t.num("reader-page-n", &[("page", value)])
            } else {
                value.to_string()
            };
            inside.append(&gtk::Label::new(Some(&v)));
            b.set_child(Some(&inside));
            let r = Rc::clone(self);
            b.connect_clicked(move |_| r.jump(to, value));
            group.append(&b);
        };
        if let Some(p) = before {
            row(
                t.tr("reader-go-back"),
                p + 1,
                Some("arrow-u-up-left"),
                Jump::Back,
            );
        }
        row(t.tr("reader-go-start"), 1, None, Jump::Page);
        if let Some(p) = last {
            row(t.tr("reader-go-last-read"), p + 1, None, Jump::Page);
        }
        page.append(&group);
        *self.menu.pager.borrow_mut() = None;
        self.show_page(GO_TO, &page);
    }

    fn go_typed(self: &Rc<Self>, pages: usize) {
        let typed: usize = self.menu.typed.borrow().parse().unwrap_or(0);
        if typed == 0 {
            self.show_reading(false);
            return;
        }
        let page = match self.menu.go_by.get() {
            GoBy::Page => typed.min(pages),
            // Percent of the way through, as KOReader: 0 % is the first page, 100 % the last.
            GoBy::Percent => 1 + (typed.min(100) * (pages - 1) + 50) / 100,
        };
        self.jump(Jump::Page, page);
    }

    fn jump(self: &Rc<Self>, how: Jump, page: usize) {
        let moved = self.book.borrow_mut().as_mut().is_some_and(|b| match how {
            Jump::Back => b.jump_back(),
            Jump::Page => b.jump_to_page(page.saturating_sub(1)),
        });
        self.show_reading(false);
        if moved {
            self.page_changed();
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Jump {
    Back,
    Page,
}

/// The words around a search result, with the words searched for in bold, as Pango markup.
fn bold_match(words: &str, find: &str) -> String {
    let lower = words.to_lowercase();
    let needle = find.to_lowercase();
    // Lowercasing can change lengths; only mark when it did not.
    if lower.len() == words.len()
        && !needle.is_empty()
        && let Some(at) = lower.find(&needle)
        && words.is_char_boundary(at)
        && words.is_char_boundary(at + needle.len())
    {
        let (a, rest) = words.split_at(at);
        let (b, c) = rest.split_at(needle.len());
        return format!(
            "{}<b>{}</b>{}",
            glib::markup_escape_text(a),
            glib::markup_escape_text(b),
            glib::markup_escape_text(c)
        );
    }
    glib::markup_escape_text(words).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_words_in_bold() {
        assert_eq!(
            bold_match("The Clock over <the> office", "clock"),
            "The <b>Clock</b> over &lt;the&gt; office"
        );
        assert_eq!(bold_match("nothing here", "clock"), "nothing here");
        assert_eq!(bold_match("İstanbul clock", "clock"), "İstanbul clock");
    }
}
