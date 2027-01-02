// SPDX-License-Identifier: MIT OR Apache-2.0
//! Buttons from plugins on selected words, on a word looked up and in More, and the panels a
//! plugin answers with: a message, a choice, a form, a list or some text (Kore Ink's docs/13,
//! "Working with the open book"). The reader draws everything; a plugin only says what.
//!
//! The page never waits. An answer that comes after the person moved on is dropped.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use fluent_bundle::FluentArgs;
use gtk::glib;
use gtk::prelude::*;
use gtk4 as gtk;
use koreink_plugin::manifest::{Button, Place};
use koreink_plugin::protocol::{self, ErrorKind, Field, FieldKind, Folders, Hello, Panel};
use serde_json::{Map, Value};

use crate::Reader;
use crate::menu::READING;
use crate::parts::{self, Pager, hbox, label, vbox};
use crate::plugins::{self, AboutBook, CallError, Host, Words};
use crate::sync_ui::row_button;
use crate::text;

/// The page for forms, choices, lists and text.
const PLUGIN: &str = "plugin";
/// Plugin buttons shown in a panel, and rows in More, before the rest go behind one more.
const SHOWN: usize = 2;
const ROWS: usize = 3;
/// An answer later than this says that it is being waited for.
const PATIENCE: Duration = Duration::from_millis(700);
/// A text that starts longer than this gets room for several lines.
const ONE_LINE: usize = 60;
const FALLBACK_ICON: &str = "puzzle-piece";
/// Icons a plugin can name that are built in; another name gets [`FALLBACK_ICON`].
const ICONS: [&str; 8] = [
    "cards",
    "translate",
    "globe",
    "book",
    "note-pencil",
    "magnifying-glass",
    "export",
    "copy",
];

/// Something a button does.
type Action = Rc<dyn Fn()>;

/// What is shown for plugins.
pub struct Plugging {
    /// Found the first time they are needed.
    hosts: RefCell<Option<Vec<Rc<Host>>>>,
    /// Counts requests and leaving; an answer from an earlier round is dropped.
    round: Cell<u64>,
    /// The plugin being waited for.
    waiting: RefCell<Option<Rc<Host>>>,
    /// The plugin whose panel is shown.
    showing: RefCell<Option<Rc<Host>>>,
    /// On the page shown: the line for what went wrong, and what is off during a request.
    note: RefCell<Option<gtk::Label>>,
    busy: RefCell<Option<gtk::Widget>>,
    /// A plugin's text, which page turn buttons step through.
    scroll: RefCell<Option<gtk::ScrolledWindow>>,
}

impl Plugging {
    pub fn new() -> Plugging {
        Plugging {
            hosts: RefCell::new(None),
            round: Cell::new(0),
            waiting: RefCell::new(None),
            showing: RefCell::new(None),
            note: RefCell::new(None),
            busy: RefCell::new(None),
            scroll: RefCell::new(None),
        }
    }
}

/// A form being filled in.
struct Form {
    host: Rc<Host>,
    title: Option<String>,
    fields: Vec<Field>,
    button: Option<String>,
    values: RefCell<Map<String, Value>>,
}

impl Form {
    fn text(&self, id: &str) -> String {
        match self.values.borrow().get(id) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null | Value::Bool(_)) | None => String::new(),
            Some(v) => v.to_string(),
        }
    }

    fn set(&self, id: &str, value: Value) {
        self.values.borrow_mut().insert(id.to_owned(), value);
    }
}

/// The value a field starts with, in the shape its answer has.
fn first_value(f: &Field) -> Value {
    match &f.kind {
        FieldKind::Switch => Value::Bool(f.value.as_ref().and_then(Value::as_bool) == Some(true)),
        FieldKind::Choice(options) => match &f.value {
            Some(Value::String(s)) if !s.is_empty() => Value::String(s.clone()),
            _ => options
                .first()
                .map_or(Value::Null, |(id, _)| Value::String(id.clone())),
        },
        FieldKind::Text | FieldKind::Password | FieldKind::Number => match &f.value {
            Some(Value::String(s)) => Value::String(s.clone()),
            Some(v @ Value::Number(_)) => Value::String(v.to_string()),
            _ => Value::String(String::new()),
        },
    }
}

/// The answers to send. A number field left empty is left out. `Err` is the id of a number field
/// that does not hold a number.
fn answers(fields: &[Field], values: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for f in fields {
        let v = values.get(&f.id).cloned().unwrap_or(Value::Null);
        if f.kind == FieldKind::Number {
            let s = v.as_str().unwrap_or_default().trim();
            if s.is_empty() {
                continue;
            }
            let n = s.parse::<i64>().map(Value::from).ok().or_else(|| {
                s.parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .map(Value::from)
            });
            out.insert(f.id.clone(), n.ok_or_else(|| f.id.clone())?);
        } else {
            out.insert(f.id.clone(), v);
        }
    }
    Ok(out)
}

fn icon_for(b: &Button) -> &str {
    b.icon
        .as_deref()
        .filter(|i| ICONS.contains(i))
        .unwrap_or(FALLBACK_ICON)
}

fn words(t: &koreink_plugin::manifest::Text) -> String {
    let langs = text::languages();
    let l: Vec<&str> = langs.iter().map(String::as_str).collect();
    t.get(&l).to_owned()
}

fn wrapped(text: &str, classes: &[&str]) -> gtk::Label {
    let l = label(text, classes);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l
}

impl Reader {
    fn hosts(&self) -> Vec<Rc<Host>> {
        // Locked (Kore Ink's Reading mode): plugins can reach other apps and save files, so
        // none run.
        if self.options.locked {
            return Vec::new();
        }
        self.plugging
            .hosts
            .borrow_mut()
            .get_or_insert_with(|| {
                plugins::installed(&plugins::plugin_dirs())
                    .into_iter()
                    .map(|(m, f)| Rc::new(Host::new(m, f)))
                    .collect()
            })
            .clone()
    }

    fn plugin_buttons(&self, place: Place) -> Vec<(Rc<Host>, Button)> {
        self.hosts()
            .iter()
            .flat_map(|h| h.buttons(place).map(|b| (Rc::clone(h), b.clone())))
            .collect()
    }

    // ----- Where the buttons are -----

    /// Add the plugin buttons to a panel over the page: up to two, and More for the rest. They
    /// get a row of their own under `tools`, or a place in it when the page is wide and low, so
    /// the panel still fits.
    pub(crate) fn plugin_tools(self: &Rc<Self>, panel: &gtk::Box, tools: &gtk::Box, place: Place) {
        let all = self.plugin_buttons(place);
        if all.is_empty() {
            return;
        }
        let m = self.metrics.get();
        let mut entries: Vec<(String, String, Action)> = Vec::new();
        for (host, b) in all.iter().take(SHOWN) {
            let (r, h, id) = (Rc::clone(self), Rc::clone(host), b.id.clone());
            entries.push((
                icon_for(b).to_owned(),
                words(&b.label),
                Rc::new(move || r.press_plugin(&h, &id, place)),
            ));
        }
        if all.len() > SHOWN {
            let r = Rc::clone(self);
            entries.push((
                "dots-three".to_owned(),
                self.text.tr("reader-plugins-more"),
                Rc::new(move || r.show_plugin_buttons(place)),
            ));
        }
        let tools = if self.area.width() > self.area.height() {
            tools.clone()
        } else {
            let own = hbox(0);
            own.add_css_class("ki-segments");
            own.add_css_class("ki-reader-tabs");
            own.set_homogeneous(true);
            own.set_overflow(gtk::Overflow::Hidden);
            panel.append(&own);
            own
        };
        for (icon, said, action) in entries {
            let b = gtk::Button::new();
            b.add_css_class("ki-segment");
            b.set_widget_name(&said);
            let inside = vbox(m.gap / 3);
            inside.append(&parts::icon(&icon, m.touch / 2));
            let l = gtk::Label::new(Some(&said));
            l.set_wrap(true);
            l.set_justify(gtk::Justification::Center);
            inside.append(&l);
            b.set_child(Some(&inside));
            b.connect_clicked(move |_| action());
            tools.append(&b);
        }
    }

    /// The plugins' rows on the More page.
    pub(crate) fn plugin_rows(self: &Rc<Self>) -> Vec<gtk::Button> {
        let all = self.plugin_buttons(Place::Menu);
        if all.len() > ROWS {
            let row = row_button(&self.metrics.get(), &self.text.tr("reader-plugins"), "");
            let r = Rc::clone(self);
            row.connect_clicked(move |_| r.show_plugin_buttons(Place::Menu));
            return vec![row];
        }
        all.into_iter()
            .map(|(host, b)| self.plugin_row(host, &b, Place::Menu))
            .collect()
    }

    fn plugin_row(self: &Rc<Self>, host: Rc<Host>, b: &Button, place: Place) -> gtk::Button {
        let row = row_button(&self.metrics.get(), &words(&b.label), "");
        let (r, id) = (Rc::clone(self), b.id.clone());
        row.connect_clicked(move |_| r.press_plugin(&host, &id, place));
        row
    }

    /// Every plugin button for a place, behind More.
    fn show_plugin_buttons(self: &Rc<Self>, place: Place) {
        let t = &self.text;
        let r = Rc::clone(self);
        let page = self.plugin_page(&t.tr("reader-plugins"), move || match place {
            Place::Menu => r.show_more(),
            _ => r.show_reading(false),
        });
        let rows = self
            .plugin_buttons(place)
            .into_iter()
            .map(|(h, b)| self.plugin_row(h, &b, place).upcast())
            .collect();
        self.append_pager(&page, rows, self.metrics.get().row, 0);
        self.show_page(PLUGIN, &page);
    }

    // ----- Asking -----

    /// A plugin's button was pressed.
    fn press_plugin(self: &Rc<Self>, host: &Rc<Host>, button: &str, place: Place) {
        let definition = (place == Place::Lookup)
            .then(|| self.definition_shown())
            .flatten();
        let fingerprint = self.document.borrow().clone();
        let (about, found) = {
            let mut b = self.book.borrow_mut();
            let Some(book) = b.as_mut() else { return };
            let about = AboutBook {
                title: book.title(),
                author: book.authors(),
                language: book.language(),
                fingerprint,
            };
            let found = match (place, book.selection().cloned()) {
                (Place::Selection | Place::Lookup, Some(s)) => book.around().map(|a| Words {
                    text: s.text,
                    sentence: a.sentence,
                    before: a.before,
                    after: a.after,
                    chapter: a.chapter,
                    start: s.start,
                    end: s.end,
                    percent: book.fraction() * 100.0,
                    definition,
                }),
                _ => None,
            };
            (about, found)
        };
        let request = plugins::pressed(button, place, found.as_ref(), &about, host.sees());
        if place != Place::Menu {
            self.end_selection();
            self.show_reading(false);
        }
        self.ask(host, request);
    }

    fn hello(&self) -> Hello {
        let (w, h) = (self.area.width(), self.area.height());
        let s = self.area.scale_factor().max(1);
        Hello {
            langs: text::languages(),
            folders: Folders {
                data: String::new(),
                cache: String::new(),
                download: String::new(),
            },
            screen: (
                u32::try_from(w * s).unwrap_or(0),
                u32::try_from(h * s).unwrap_or(0),
            ),
            color: false,
            dark: self.options.dark,
        }
    }

    fn next_round(&self) -> u64 {
        let round = self.plugging.round.get() + 1;
        self.plugging.round.set(round);
        round
    }

    /// Send a request, and show the answer if the person is still waiting for it.
    fn ask(self: &Rc<Self>, host: &Rc<Host>, request: Value) {
        let round = self.next_round();
        if let Some(w) = self.plugging.busy.borrow().as_ref() {
            w.set_sensitive(false);
        }
        if let Some(n) = self.plugging.note.borrow().as_ref() {
            n.set_visible(false);
        }
        *self.plugging.waiting.borrow_mut() = Some(Rc::clone(host));
        let r = Rc::clone(self);
        let h = Rc::clone(host);
        glib::timeout_add_local_once(PATIENCE, move || {
            if r.plugging.round.get() == round && r.plugging.waiting.borrow().is_some() {
                r.say_waiting(&h);
            }
        });
        let r = Rc::clone(self);
        let h = Rc::clone(host);
        let hello = self.hello();
        glib::MainContext::default().spawn_local(async move {
            let got = h.call(request, hello).await;
            if r.plugging.round.get() != round {
                return;
            }
            *r.plugging.waiting.borrow_mut() = None;
            r.menu.prompt.set_visible(false);
            if let Some(w) = r.plugging.busy.borrow().as_ref() {
                w.set_sensitive(true);
            }
            match got {
                Ok(v) => {
                    let reply = h.reply(&v);
                    if !reply.marks.is_empty() {
                        if let Some(b) = r.book.borrow_mut().as_mut() {
                            b.add_plugin_marks(&reply.marks);
                        }
                        r.area.queue_draw();
                    }
                    r.show_panel(&h, reply.panel);
                }
                Err(CallError::Cancelled) => {}
                Err(CallError::Plugin(e)) => {
                    let said = if e.message.is_empty() {
                        r.plugin_words(
                            match e.kind {
                                ErrorKind::Offline => "reader-plugin-offline",
                                _ => "reader-plugin-failed",
                            },
                            &h,
                        )
                    } else {
                        e.message
                    };
                    r.plugin_problem(&said);
                }
                Err(CallError::Stopped) => {
                    r.plugin_problem(&r.plugin_words("reader-plugin-stopped", &h));
                }
            }
        });
    }

    /// A message with the plugin's name in it.
    fn plugin_words(&self, id: &str, host: &Host) -> String {
        let mut a = FluentArgs::new();
        a.set("plugin", words(&host.manifest().name));
        self.text.get(id, Some(&a))
    }

    fn on_plugin_page(&self) -> bool {
        self.stack.visible_child_name().as_deref() == Some(PLUGIN)
    }

    /// The answer takes a while: say so, on the panel shown or over the page.
    fn say_waiting(self: &Rc<Self>, host: &Host) {
        let said = self.plugin_words("reader-plugin-waiting", host);
        if self.on_plugin_page() {
            self.plugin_note(&said);
        } else if self.stack.visible_child_name().as_deref() == Some(READING) {
            self.plugin_prompt(&said, "reader-plugin-stop");
        }
    }

    /// Something went wrong: said where the person is, so what they typed is kept.
    fn plugin_problem(self: &Rc<Self>, said: &str) {
        if self.on_plugin_page() {
            self.plugin_note(said);
        } else {
            self.show_reading(false);
            self.plugin_prompt(said, "reader-close");
        }
    }

    fn plugin_note(&self, said: &str) {
        if let Some(n) = self.plugging.note.borrow().as_ref() {
            n.set_text(said);
            n.set_visible(true);
        }
    }

    /// A message at the bottom of the page, with one button that closes it.
    fn plugin_prompt(self: &Rc<Self>, said: &str, button: &str) {
        let p = &self.menu.prompt;
        while let Some(c) = p.first_child() {
            p.remove(&c);
        }
        p.append(&wrapped(said, &[]));
        let close = parts::button(&self.text.tr(button), &["ki-button"]);
        let r = Rc::clone(self);
        close.connect_clicked(move |_| {
            r.plugin_moved_on();
            r.menu.prompt.set_visible(false);
        });
        p.append(&close);
        p.set_visible(true);
    }

    // ----- Leaving -----

    /// The person turned a page or closed what was shown: an answer still to come is dropped.
    pub(crate) fn plugin_moved_on(&self) {
        if let Some(h) = self.plugging.waiting.borrow_mut().take() {
            self.next_round();
            h.cancel();
            self.menu.prompt.set_visible(false);
        }
    }

    /// The reading page is shown again.
    pub(crate) fn plugin_left(&self) {
        self.plugin_moved_on();
        *self.plugging.note.borrow_mut() = None;
        *self.plugging.busy.borrow_mut() = None;
        *self.plugging.scroll.borrow_mut() = None;
        if let Some(h) = self.plugging.showing.borrow_mut().take() {
            h.set_showing(false);
        }
    }

    /// True while a field of a plugin's form has the keyboard.
    pub(crate) fn plugin_typing(&self) -> bool {
        self.on_plugin_page()
            && self
                .window
                .borrow()
                .as_ref()
                .and_then(gtk::prelude::GtkWindowExt::focus)
                .is_some_and(|w| w.is::<gtk::Text>() || w.is::<gtk::TextView>())
    }

    /// Page turn buttons step through a plugin's text. False when none is shown.
    pub(crate) fn plugin_text_turn(&self, n: i32) -> bool {
        let s = self.plugging.scroll.borrow();
        let Some(s) = s.as_ref().filter(|_| self.on_plugin_page()) else {
            return false;
        };
        let a = s.vadjustment();
        let to = a.value() + f64::from(n) * a.page_size() * 0.9;
        a.set_value(to.clamp(a.lower(), (a.upper() - a.page_size()).max(a.lower())));
        true
    }

    // ----- Panels -----

    fn show_panel(self: &Rc<Self>, host: &Rc<Host>, panel: Option<Panel>) {
        let name = words(&host.manifest().name);
        match panel {
            None => self.show_reading(false),
            Some(Panel::Message { text }) => {
                self.show_reading(false);
                self.plugin_prompt(&text, "reader-close");
            }
            Some(Panel::Choice { title, options }) => {
                let rows = options.into_iter().map(|(id, l)| (id, l, None)).collect();
                self.show_plugin_list(host, &title.unwrap_or(name), rows);
            }
            Some(Panel::List { title, items }) => {
                self.show_plugin_list(host, &title.unwrap_or(name), items);
            }
            Some(Panel::Text { title, text }) => {
                self.show_plugin_text(host, &title.unwrap_or(name), &text);
            }
            Some(Panel::Form {
                title,
                fields,
                button,
            }) => {
                let values = fields
                    .iter()
                    .map(|f| (f.id.clone(), first_value(f)))
                    .collect();
                let form = Rc::new(Form {
                    host: Rc::clone(host),
                    title,
                    fields,
                    button,
                    values: RefCell::new(values),
                });
                self.show_form(&form, 0);
            }
        }
    }

    /// An empty page with a title, and a line for what goes wrong.
    fn plugin_page(self: &Rc<Self>, title: &str, back: impl Fn() + 'static) -> gtk::Box {
        let m = self.metrics.get();
        let page = vbox(m.gap * 2);
        page.append(&parts::title_row(
            &m,
            title,
            &self.text.tr("reader-back"),
            back,
        ));
        let note = wrapped("", &[]);
        note.set_visible(false);
        page.append(&note);
        self.close_menu();
        *self.menu.pager.borrow_mut() = None;
        *self.plugging.scroll.borrow_mut() = None;
        *self.plugging.busy.borrow_mut() = None;
        *self.plugging.note.borrow_mut() = Some(note);
        page
    }

    /// A page for a panel of `host`, whose back arrow goes to the book.
    fn panel_page(self: &Rc<Self>, host: &Rc<Host>, title: &str) -> gtk::Box {
        let before = self.plugging.showing.replace(Some(Rc::clone(host)));
        if let Some(h) = before.filter(|h| !Rc::ptr_eq(h, host)) {
            h.set_showing(false);
        }
        host.set_showing(true);
        let r = Rc::clone(self);
        self.plugin_page(title, move || r.show_reading(false))
    }

    /// Pixels for rows on a panel's page, between its title and Previous and Next, with `below`
    /// pixels kept for something under those.
    pub(crate) fn room(&self, below: i32) -> i32 {
        let m = self.metrics.get();
        let h = self
            .window
            .borrow()
            .as_ref()
            .map_or(800, |w| w.height().max(m.touch * 4));
        h - (m.touch + m.gap) * 2 - m.gap * 6 - m.margin - below
    }

    /// Rows of `row` pixels each, as many at a time as fit.
    fn append_pager(
        self: &Rc<Self>,
        page: &gtk::Box,
        rows: Vec<gtk::Widget>,
        row: i32,
        start: usize,
    ) -> Rc<Pager> {
        let fit = usize::try_from(self.room(0) / row.max(1))
            .unwrap_or(1)
            .max(1);
        let pager = Pager::new(&self.text, rows, fit, start);
        page.append(pager.group());
        page.append(pager.footer());
        *self.menu.pager.borrow_mut() = Some(Rc::clone(&pager));
        pager
    }

    /// Something to pick from: the answer goes back with `choose`.
    fn show_plugin_list(
        self: &Rc<Self>,
        host: &Rc<Host>,
        title: &str,
        items: Vec<(String, String, Option<String>)>,
    ) {
        let m = self.metrics.get();
        let page = self.panel_page(host, title);
        if items.is_empty() {
            page.append(&wrapped(&self.text.tr("reader-plugin-empty"), &[]));
        }
        let noted = items.iter().any(|(_, _, n)| n.is_some());
        let height = if noted { m.row * 3 / 2 } else { m.row };
        let rows = items
            .into_iter()
            .map(|(id, name, note)| {
                let b = gtk::Button::new();
                b.add_css_class("ki-row");
                b.set_size_request(-1, height);
                b.set_widget_name(&name);
                let inside = vbox(m.gap / 3);
                inside.set_valign(gtk::Align::Center);
                let l = label(&name, &[]);
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                inside.append(&l);
                if let Some(n) = note {
                    let l = label(&n, &["ki-caption"]);
                    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    inside.append(&l);
                }
                b.set_child(Some(&inside));
                let (r, h) = (Rc::clone(self), Rc::clone(host));
                b.connect_clicked(move |_| r.ask(&h, protocol::choose(&id)));
                b.upcast()
            })
            .collect();
        let pager = self.append_pager(&page, rows, height, 0);
        *self.plugging.busy.borrow_mut() = Some(pager.group().clone().upcast());
        self.show_page(PLUGIN, &page);
    }

    /// Some text to read, a screen at a time.
    fn show_plugin_text(self: &Rc<Self>, host: &Rc<Host>, title: &str, text: &str) {
        let t = &self.text;
        let page = self.panel_page(host, title);
        let words = wrapped(text, &[]);
        words.set_yalign(0.0);
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_kinetic_scrolling(false);
        scroll.set_vexpand(true);
        scroll.set_child(Some(&words));
        page.append(&scroll);
        let footer = hbox(0);
        footer.add_css_class("ki-footer");
        footer.set_homogeneous(true);
        for (id, class, n, side) in [
            ("reader-previous", "previous", -1, gtk::Align::Start),
            ("reader-next", "next", 1, gtk::Align::End),
        ] {
            let b = parts::button(&t.tr(id), &[class]);
            b.set_halign(side);
            let r = Rc::clone(self);
            b.connect_clicked(move |_| {
                r.plugin_text_turn(n);
            });
            // Off at the end it leads to.
            let near = b.clone();
            let mark = move |a: &gtk::Adjustment| {
                near.set_sensitive(if n < 0 {
                    a.value() > a.lower()
                } else {
                    a.value() + a.page_size() < a.upper() - 1.0
                });
            };
            let a = scroll.vadjustment();
            mark(&a);
            a.connect_value_changed(mark.clone());
            a.connect_changed(mark);
            footer.append(&b);
        }
        page.append(&footer);
        *self.plugging.scroll.borrow_mut() = Some(scroll);
        self.show_page(PLUGIN, &page);
    }

    // ----- Forms -----

    /// A field's label: the manifest's translation of it, else what the plugin sent.
    fn field_label(form: &Form, f: &Field) -> String {
        form.host
            .manifest()
            .labels
            .get(&f.id)
            .map_or_else(|| f.label.clone(), words)
    }

    /// About how high a field's row is.
    fn field_height(&self, form: &Form, f: &Field) -> i32 {
        let m = self.metrics.get();
        match f.kind {
            FieldKind::Switch | FieldKind::Choice(_) => m.row + 2,
            _ => {
                let input = if f.kind == FieldKind::Text && is_long(&form.text(&f.id)) {
                    m.row * 3 / 2
                } else {
                    m.touch
                };
                m.body * 3 / 2 + input + m.gap * 5 / 2 + 2
            }
        }
    }

    /// A form: as many fields at a time as fit, and the button that sends it. `part` is the
    /// part to show first.
    fn show_form(self: &Rc<Self>, form: &Rc<Form>, part: usize) {
        let m = self.metrics.get();
        let title = form
            .title
            .clone()
            .unwrap_or_else(|| words(&form.host.manifest().name));
        let page = self.panel_page(&form.host, &title);
        let shown: Rc<RefCell<Option<Rc<Pager>>>> = Rc::default();
        // Fields differ in height, so each part of the pager is a box of those that fit.
        let heights: Vec<i32> = form
            .fields
            .iter()
            .map(|f| self.field_height(form, f))
            .collect();
        let mut fields = form.fields.iter();
        let parts: Vec<gtk::Widget> = fitting(&heights, self.room(m.touch + m.gap * 2))
            .into_iter()
            .map(|n| {
                let one = vbox(0);
                one.add_css_class("ki-reader-form-part");
                for f in fields.by_ref().take(n) {
                    one.append(&self.form_row(form, f, &shown));
                }
                one.upcast()
            })
            .collect();
        let body = vbox(m.gap * 2);
        let pager = Pager::new(&self.text, parts, 1, part);
        body.append(pager.group());
        body.append(pager.footer());
        *self.menu.pager.borrow_mut() = Some(Rc::clone(&pager));
        *shown.borrow_mut() = Some(pager);
        let send = parts::button(
            &form
                .button
                .clone()
                .unwrap_or_else(|| self.text.tr("reader-plugin-send")),
            &["ki-button", "main"],
        );
        let (r, f) = (Rc::clone(self), Rc::clone(form));
        send.connect_clicked(move |_| r.send_form(&f));
        body.append(&send);
        page.append(&body);
        *self.plugging.busy.borrow_mut() = Some(body.upcast());
        self.show_page(PLUGIN, &page);
    }

    fn send_form(self: &Rc<Self>, form: &Rc<Form>) {
        let got = answers(&form.fields, &form.values.borrow());
        match got {
            Ok(v) => self.ask(&form.host, protocol::form(v)),
            Err(id) => {
                let field = form.fields.iter().find(|f| f.id == id);
                let mut a = FluentArgs::new();
                a.set("field", field.map_or(id, |f| Self::field_label(form, f)));
                self.plugin_note(&self.text.get("reader-plugin-number", Some(&a)));
            }
        }
    }

    /// One field: its label, and what is typed or chosen.
    fn form_row(
        self: &Rc<Self>,
        form: &Rc<Form>,
        f: &Field,
        shown: &Rc<RefCell<Option<Rc<Pager>>>>,
    ) -> gtk::Widget {
        let m = self.metrics.get();
        let t = &self.text;
        let name = Self::field_label(form, f);
        let said = |w: &gtk::Widget| {
            w.set_widget_name(&name);
            w.update_property(&[gtk::accessible::Property::Label(&name)]);
        };
        match &f.kind {
            FieldKind::Switch => {
                let row = parts::setting_row(&m, &name, &self.on_off(form, &f.id, &name));
                row.upcast()
            }
            FieldKind::Choice(options) => {
                let now = form.text(&f.id);
                let value = options
                    .iter()
                    .find(|(id, _)| *id == now)
                    .map_or(now, |(_, l)| l.clone());
                let row = row_button(&m, &name, &value);
                let (r, form, f) = (Rc::clone(self), Rc::clone(form), f.clone());
                let shown = Rc::clone(shown);
                row.connect_clicked(move |_| {
                    let start = shown.borrow().as_ref().map_or(0, |p| p.first());
                    r.show_options(&form, &f, start);
                });
                row.upcast()
            }
            FieldKind::Text | FieldKind::Password | FieldKind::Number => {
                let row = vbox(m.gap / 2);
                row.add_css_class("ki-row");
                let above = wrapped(&name, &[]);
                above.set_margin_top(m.gap);
                row.append(&above);
                let now = form.text(&f.id);
                let (kept, id) = (Rc::clone(form), f.id.clone());
                if f.kind == FieldKind::Text && is_long(&now) {
                    let v = gtk::TextView::new();
                    v.add_css_class("ki-reader-note");
                    v.set_wrap_mode(gtk::WrapMode::WordChar);
                    v.buffer().set_text(&now);
                    said(v.upcast_ref());
                    v.buffer().connect_changed(move |b| {
                        let text = b.text(&b.start_iter(), &b.end_iter(), false);
                        kept.set(&id, Value::String(text.into()));
                    });
                    let scroll = gtk::ScrolledWindow::new();
                    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
                    scroll.set_size_request(-1, m.row * 3 / 2);
                    scroll.set_child(Some(&v));
                    scroll.set_margin_bottom(m.gap);
                    row.append(&scroll);
                } else {
                    let e = gtk::Entry::new();
                    e.add_css_class("ki-field");
                    e.set_text(&now);
                    if f.kind == FieldKind::Password {
                        parts::password(&e, t);
                    } else if f.kind == FieldKind::Number {
                        e.set_input_purpose(gtk::InputPurpose::Number);
                    }
                    said(e.upcast_ref());
                    e.connect_changed(move |e| {
                        kept.set(&id, Value::String(e.text().into()));
                    });
                    e.set_margin_bottom(m.gap);
                    row.append(&e);
                }
                row.upcast()
            }
        }
    }

    /// On and Off for a switch.
    fn on_off(&self, form: &Rc<Form>, id: &str, name: &str) -> gtk::Box {
        let t = &self.text;
        let both = hbox(0);
        both.add_css_class("ki-segments");
        both.set_homogeneous(true);
        both.set_overflow(gtk::Overflow::Hidden);
        let on = form.values.borrow().get(id) == Some(&Value::Bool(true));
        let buttons = [
            (true, parts::button(&t.tr("reader-on"), &["ki-segment"])),
            (false, parts::button(&t.tr("reader-off"), &["ki-segment"])),
        ];
        for (is, b) in &buttons {
            if *is == on {
                b.add_css_class("selected");
            }
            let words = format!("{name}: {}", b.label().unwrap_or_default());
            b.set_widget_name(&words);
            b.update_property(&[gtk::accessible::Property::Label(&words)]);
            both.append(b);
        }
        let [(_, yes), (_, no)] = buttons;
        for (value, this, other) in [
            (true, yes.clone(), no.downgrade()),
            (false, no, yes.downgrade()),
        ] {
            let (form, id) = (Rc::clone(form), id.to_owned());
            this.connect_clicked(move |b| {
                form.set(&id, Value::Bool(value));
                b.add_css_class("selected");
                if let Some(o) = other.upgrade() {
                    o.remove_css_class("selected");
                }
            });
        }
        both
    }

    /// The options of a choice, on a page of their own; choosing one goes back to the form.
    fn show_options(self: &Rc<Self>, form: &Rc<Form>, f: &Field, start: usize) {
        let FieldKind::Choice(options) = &f.kind else {
            return;
        };
        let m = self.metrics.get();
        let (r, back) = (Rc::clone(self), Rc::clone(form));
        let page = self.plugin_page(&Self::field_label(form, f), move || {
            r.show_form(&back, start);
        });
        let now = form.text(&f.id);
        let at = options.iter().position(|(id, _)| *id == now);
        let rows = options
            .iter()
            .enumerate()
            .map(|(i, (id, name))| {
                let b = parts::button(name, &["ki-row"]);
                b.set_size_request(-1, m.row);
                let chosen = Some(i) == at;
                let l = label(name, if chosen { &["ki-heading"] } else { &[] });
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                b.set_child(Some(&l));
                if chosen {
                    b.add_css_class("selected");
                }
                let (r, form) = (Rc::clone(self), Rc::clone(form));
                let (field, id) = (f.id.clone(), id.clone());
                b.connect_clicked(move |_| {
                    form.set(&field, Value::String(id.clone()));
                    r.show_form(&form, start);
                });
                b.upcast()
            })
            .collect();
        self.append_pager(&page, rows, m.row, at.unwrap_or(0));
        self.show_page(PLUGIN, &page);
    }
}

/// How many rows go on each part, so that none is higher than `room`. A row higher than that gets
/// a part of its own.
pub(crate) fn fitting(heights: &[i32], room: i32) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut used = 0;
    for h in heights {
        match out.last_mut() {
            Some(n) if used + h <= room => {
                *n += 1;
                used += h;
            }
            _ => {
                out.push(1);
                used = *h;
            }
        }
    }
    out
}

/// True for a text that gets room for several lines.
fn is_long(text: &str) -> bool {
    text.contains('\n') || text.chars().count() > ONE_LINE
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use serde_json::json;

    fn form() -> Vec<Field> {
        let reply = protocol::reader_reply(&json!({"panel": {"kind": "form", "fields": [
            {"id": "front", "type": "text", "value": "quay"},
            {"id": "count", "type": "number", "value": 3},
            {"id": "sync", "type": "switch"},
            {"id": "deck", "type": "choice", "value": "Reading", "options": ["English", "Reading"]},
            {"id": "kind", "type": "choice", "options": [{"id": "b", "label": "Basic"}]},
            {"id": "old", "type": "choice", "value": "Gone", "options": ["Here"]},
        ]}}));
        let Some(Panel::Form { fields, .. }) = reply.panel else {
            return Vec::new();
        };
        fields
    }

    #[test]
    fn rows_are_shared_out_by_height() {
        assert_eq!(fitting(&[2, 2, 5, 1, 1, 9, 1], 6), [2, 2, 1, 1, 1]);
        assert_eq!(fitting(&[], 6), Vec::<usize>::new());
    }

    #[test]
    fn a_form_sends_what_it_shows() {
        let fields = form();
        let mut v: Map<String, Value> = fields
            .iter()
            .map(|f| (f.id.clone(), first_value(f)))
            .collect();
        assert_eq!(
            Value::Object(answers(&fields, &v).unwrap()),
            json!({"front": "quay", "count": 3, "sync": false, "deck": "Reading", "kind": "b",
                   "old": "Gone"})
        );
        v.insert("count".into(), json!(" 2.5 "));
        assert_eq!(answers(&fields, &v).unwrap()["count"], json!(2.5));
        v.insert("count".into(), json!(""));
        assert!(!answers(&fields, &v).unwrap().contains_key("count"));
        v.insert("count".into(), json!("many"));
        assert_eq!(answers(&fields, &v), Err("count".to_owned()));
    }
}
