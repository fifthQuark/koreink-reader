// SPDX-License-Identifier: MIT OR Apache-2.0
//! Running plugins that work with the open book (Kore Ink's docs/13, "Working with the open
//! book"): finding them, starting one when its button is pressed, and telling it only what its
//! `sees` allows. The buttons and panels are in `plugins_ui.rs`.
//!
//! Each plugin used has one thread that starts it and makes every call, so the page never waits.
//! One lasting thread matters: bubblewrap ends a plugin when the thread that started it ends.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtk4::{gio, glib};
use koreink_plugin::manifest::{Ability, Button, MAX_FILE, Manifest, Place, Sees};
use koreink_plugin::protocol::{self, Folders, Hello, PluginError, ReaderReply};
use koreink_plugin::runner::{self, Canceller, Dirs, IDLE, Plugin, RunError, Sandbox};
use serde_json::{Map, Value};

/// Folders that may hold plugins, most important first, as Kore Ink's shell looks for them.
pub fn plugin_dirs() -> Vec<PathBuf> {
    let mut d = Vec::new();
    if let Some(dir) = std::env::var_os("KOREINK_PLUGIN_DIR") {
        d.push(PathBuf::from(dir));
    }
    d.push(glib::user_data_dir().join("koreink/plugins"));
    for dir in glib::system_data_dirs() {
        d.push(dir.join("koreink/plugins"));
    }
    d
}

/// Every plugin in `dirs` that works with the open book. The first with an id is used, also when
/// a later one with that id could do more.
pub fn installed(dirs: &[PathBuf]) -> Vec<(Manifest, PathBuf)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut folders: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        folders.sort();
        for folder in folders {
            let file = folder.join("plugin.toml");
            let small = std::fs::metadata(&file).is_ok_and(|m| {
                m.is_file() && usize::try_from(m.len()).is_ok_and(|n| n <= MAX_FILE)
            });
            if !small {
                continue;
            }
            let Some(m) = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| Manifest::parse(&t).ok())
            else {
                continue;
            };
            if seen.insert(m.id.clone()) && m.has(Ability::Reader) && m.reader.is_some() {
                out.push((m, folder));
            }
        }
    }
    out
}

/// What the book says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AboutBook {
    pub title: String,
    pub author: String,
    pub language: String,
    pub fingerprint: Option<String>,
}

/// The words a button was pressed on, and where they are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Words {
    pub text: String,
    pub sentence: String,
    pub before: String,
    pub after: String,
    pub chapter: String,
    pub start: String,
    pub end: String,
    /// How far into the book, 0 to 100.
    pub percent: f64,
    /// The definition shown, for a word looked up.
    pub definition: Option<String>,
}

/// The name of a place on the wire.
fn place_name(p: Place) -> &'static str {
    match p {
        Place::Selection => "selection",
        Place::Lookup => "lookup",
        Place::Menu => "menu",
        Place::Gesture => "gesture",
    }
}

/// The request for a button pressed at `place`, with only what `sees` allows.
pub fn pressed(
    button: &str,
    place: Place,
    words: Option<&Words>,
    book: &AboutBook,
    sees: &[Sees],
) -> Value {
    let mut m = Map::new();
    let mut put = |k: &str, v: &str| {
        m.insert(k.to_owned(), Value::String(v.to_owned()));
    };
    let may = match place {
        Place::Selection => sees.contains(&Sees::Selection),
        Place::Lookup => sees.contains(&Sees::Lookup),
        Place::Menu | Place::Gesture => false,
    };
    if let Some(w) = words.filter(|_| may) {
        put("text", &w.text);
        put("sentence", &w.sentence);
        put("before", &w.before);
        put("after", &w.after);
        put("chapter", &w.chapter);
        put("start", &w.start);
        put("end", &w.end);
        if place == Place::Lookup {
            put("word", &w.text);
            put("definition", w.definition.as_deref().unwrap_or_default());
        }
        m.insert("percent".into(), Value::from(w.percent));
    }
    if sees.contains(&Sees::Book) {
        let mut b = Map::new();
        b.insert("title".into(), Value::from(book.title.as_str()));
        b.insert("author".into(), Value::from(book.author.as_str()));
        b.insert("language".into(), Value::from(book.language.as_str()));
        if let Some(f) = &book.fingerprint {
            b.insert("fingerprint".into(), Value::from(f.as_str()));
        }
        m.insert("book".into(), Value::Object(b));
    }
    protocol::button(button, place_name(place), m)
}

/// Why there is no answer.
#[derive(Debug)]
pub enum CallError {
    /// The plugin answered with an error, in the person's language.
    Plugin(PluginError),
    /// It crashed, hung or could not start.
    Stopped,
    /// The person did not want the answer any more.
    Cancelled,
}

enum Job {
    Call(Value, Sender<Result<Value, CallError>>),
    StopIfIdle,
}

/// The request being made, for cancelling it.
type Current = Arc<Mutex<Option<(Canceller, u64)>>>;

/// One plugin that works with the open book, started when needed.
pub struct Host {
    manifest: Manifest,
    folder: PathBuf,
    jobs: RefCell<Option<Sender<Job>>>,
    current: Current,
    /// True while a panel of this plugin is shown, so it is not stopped as idle.
    showing: Cell<bool>,
}

impl Host {
    pub fn new(manifest: Manifest, folder: PathBuf) -> Host {
        Host {
            manifest,
            folder,
            jobs: RefCell::new(None),
            current: Arc::default(),
            showing: Cell::new(false),
        }
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// What it may be told.
    pub fn sees(&self) -> &[Sees] {
        self.manifest.reader.as_ref().map_or(&[], |r| &r.sees)
    }

    /// Its buttons for `place`.
    pub fn buttons(&self, place: Place) -> impl Iterator<Item = &Button> {
        self.manifest
            .reader
            .iter()
            .flat_map(|r| r.buttons.iter())
            .filter(move |b| b.places.contains(&place))
    }

    /// An answer, with only what its `changes` allows.
    pub fn reply(&self, answer: &Value) -> ReaderReply {
        let changes = self
            .manifest
            .reader
            .as_ref()
            .map_or(&[][..], |r| &r.changes);
        protocol::reader_reply(answer).allowed(changes)
    }

    /// Whether one of its panels is shown. It is stopped some time after the last one closes.
    pub fn set_showing(&self, on: bool) {
        if self.showing.replace(on) && !on {
            self.stop_when_idle();
        }
    }

    /// Give up the request being made, if there is one.
    pub fn cancel(&self) {
        if let Ok(c) = self.current.lock()
            && let Some((canceller, id)) = c.as_ref()
        {
            canceller.cancel(*id);
        }
    }

    /// Send `request` and wait for its answer, without holding up the page.
    pub async fn call(&self, request: Value, hello: Hello) -> Result<Value, CallError> {
        let jobs = self.jobs.borrow().clone();
        let jobs = match jobs {
            Some(j) => j,
            None => {
                let j = self.start_thread(hello).ok_or(CallError::Stopped)?;
                *self.jobs.borrow_mut() = Some(j.clone());
                j
            }
        };
        let (reply, answer) = channel();
        if jobs.send(Job::Call(request, reply)).is_err() {
            *self.jobs.borrow_mut() = None;
            return Err(CallError::Stopped);
        }
        let result = gio::spawn_blocking(move || answer.recv().unwrap_or(Err(CallError::Stopped)))
            .await
            .unwrap_or(Err(CallError::Stopped));
        if !self.showing.get() {
            self.stop_when_idle();
        }
        result
    }

    fn stop_when_idle(&self) {
        let Some(jobs) = self.jobs.borrow().clone() else {
            return;
        };
        glib::timeout_add_local_once(IDLE + Duration::from_secs(1), move || {
            let _ = jobs.send(Job::StopIfIdle);
        });
    }

    fn start_thread(&self, mut hello: Hello) -> Option<Sender<Job>> {
        let id = &self.manifest.id;
        let dirs = Dirs {
            data: glib::user_data_dir().join("koreink/plugin-data").join(id),
            cache: glib::user_cache_dir().join("koreink/plugins").join(id),
            download: glib::user_cache_dir().join("koreink/downloads").join(id),
        };
        for d in [&dirs.data, &dirs.cache, &dirs.download] {
            std::fs::create_dir_all(d).ok()?;
        }
        // Secrets live in the data folder: the user's only (Kore Ink's docs/12).
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dirs.data, std::fs::Permissions::from_mode(0o700)).ok()?;
        let shown = |p: &Path| p.display().to_string();
        hello.folders = Folders {
            data: shown(&dirs.data),
            cache: shown(&dirs.cache),
            download: shown(&dirs.download),
        };
        let mut worker = Worker {
            manifest: self.manifest.clone(),
            folder: self.folder.clone(),
            dirs,
            hello,
            current: Arc::clone(&self.current),
            running: None,
        };
        let (jobs, todo) = channel::<Job>();
        std::thread::Builder::new()
            .name("reader-plugin".into())
            .stack_size(512 * 1024)
            .spawn(move || {
                // Ends when the host is dropped, or the program ends.
                while let Ok(job) = todo.recv() {
                    match job {
                        Job::Call(request, reply) => {
                            let _ = reply.send(worker.call(request));
                        }
                        Job::StopIfIdle => {
                            if worker
                                .running
                                .as_ref()
                                .is_some_and(|p| p.idle_for() >= IDLE)
                            {
                                worker.stop();
                            }
                        }
                    }
                }
                worker.stop();
            })
            .ok()?;
        Some(jobs)
    }
}

/// The part of a host that lives on the plugin's own thread.
struct Worker {
    manifest: Manifest,
    folder: PathBuf,
    dirs: Dirs,
    hello: Hello,
    current: Current,
    running: Option<Plugin>,
}

impl Worker {
    fn call(&mut self, request: Value) -> Result<Value, CallError> {
        let id = self.manifest.id.clone();
        if self.running.is_none() {
            let cmd = runner::command(&self.manifest, &self.folder, &self.dirs, &Sandbox::detect());
            let log = id.clone();
            match Plugin::start(cmd, &self.hello, move |line| eprintln!("{log}: {line}")) {
                Ok(p) => self.running = Some(p),
                Err(e) => {
                    eprintln!("{id}: {e:?}");
                    return Err(CallError::Stopped);
                }
            }
        }
        let Some(plugin) = self.running.as_mut() else {
            return Err(CallError::Stopped);
        };
        let canceller = plugin.canceller();
        let current = Arc::clone(&self.current);
        let result = plugin.call(
            request,
            |_, _| {},
            move |n| {
                if let Ok(mut c) = current.lock() {
                    *c = Some((canceller, n));
                }
            },
        );
        if let Ok(mut c) = self.current.lock() {
            *c = None;
        }
        match result {
            Ok(v) => Ok(v),
            Err(RunError::Plugin(e)) => Err(CallError::Plugin(e)),
            Err(RunError::Cancelled) => Err(CallError::Cancelled),
            Err(e) => {
                eprintln!("{id}: {e:?}");
                // Crashed or hung: start afresh next time.
                self.stop();
                Err(CallError::Stopped)
            }
        }
    }

    fn stop(&mut self) {
        if let Some(p) = self.running.take() {
            p.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    fn manifest(id: &str, more: &str) -> String {
        format!("id = \"{id}\"\nname = \"T\"\nprotocol = 1\nexec = \"./t\"\n{more}")
    }

    const READER: &str = "abilities = [\"reader\"]\n[reader]\nsees = [\"selection\"]\n\
        [[reader.button]]\nid = \"add\"\nlabel = \"Add\"\nplaces = [\"selection\", \"menu\"]\n";

    #[test]
    fn only_reader_plugins_are_found_and_the_first_folder_wins() {
        let root = std::env::temp_dir().join(format!("reader-plugins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |dir: &str, text: &str| {
            let d = root.join(dir);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("plugin.toml"), text).unwrap();
        };
        put("own/a", &manifest("org.example.a", READER));
        put(
            "own/b",
            &manifest("org.example.b", "abilities = [\"list\"]\n"),
        );
        put("own/broken", "id = ");
        put("system/a", &manifest("org.example.a", READER));
        put("system/b", &manifest("org.example.b", READER));
        put("system/c", &manifest("org.example.c", READER));
        let found = installed(&[root.join("own"), root.join("none"), root.join("system")]);
        let at: Vec<_> = found
            .iter()
            .map(|(m, f)| (m.id.as_str(), f.strip_prefix(&root).unwrap().to_owned()))
            .collect();
        assert_eq!(
            at,
            [
                ("org.example.a", PathBuf::from("own/a")),
                ("org.example.c", PathBuf::from("system/c")),
            ]
        );
        let h = Host::new(found[0].0.clone(), found[0].1.clone());
        assert_eq!(h.buttons(Place::Menu).count(), 1);
        assert_eq!(h.buttons(Place::Lookup).count(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_plugin_is_told_only_what_it_may_see() {
        let words = Words {
            text: "quay".into(),
            sentence: "The quay went quiet.".into(),
            definition: Some("A hard edge beside the water".into()),
            ..Words::default()
        };
        let book = AboutBook {
            title: "The Harbor Clock".into(),
            ..AboutBook::default()
        };
        let ask = |place, sees: &[Sees]| pressed("add", place, Some(&words), &book, sees);
        let v = ask(Place::Lookup, &[Sees::Lookup]);
        assert_eq!(v["method"], "button");
        assert_eq!(v["button"], "add");
        assert_eq!(v["place"], "lookup");
        assert_eq!(v["word"], "quay");
        assert_eq!(v["sentence"], "The quay went quiet.");
        assert_eq!(v["definition"], "A hard edge beside the water");
        assert!(v.get("book").is_none());
        let v = ask(Place::Selection, &[Sees::Selection, Sees::Book]);
        assert_eq!(v["text"], "quay");
        assert!(v.get("definition").is_none());
        assert_eq!(v["book"]["title"], "The Harbor Clock");
        // Nothing about the words without leave, nor from the menu.
        for v in [
            ask(Place::Selection, &[Sees::Lookup]),
            ask(Place::Lookup, &[Sees::Selection]),
            ask(Place::Menu, &[Sees::Selection, Sees::Lookup]),
        ] {
            assert!(v.get("text").is_none() && v.get("sentence").is_none());
        }
    }
}
