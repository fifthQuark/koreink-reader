// SPDX-License-Identifier: MIT OR Apache-2.0
//! Text for people, from `locales/<language>/koreink-reader.ftl` (Kore Ink's docs/15). English is
//! built in, so a missing message shows English and never an id.

use std::path::{Path, PathBuf};

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

const ENGLISH: &str = include_str!("../../../locales/en/koreink-reader.ftl");
const FILE: &str = "koreink-reader.ftl";

/// Messages in the interface language, then English.
pub struct Text {
    bundles: Vec<FluentBundle<FluentResource>>,
    rtl: bool,
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Text")
            .field("bundles", &self.bundles.len())
            .field("rtl", &self.rtl)
            .finish()
    }
}

/// Languages written right to left (Kore Ink's docs/15).
const RIGHT_TO_LEFT: [&str; 9] = ["ar", "ckb", "dv", "fa", "he", "ps", "sd", "ur", "yi"];

fn bundle(lang: LanguageIdentifier, source: String) -> Option<FluentBundle<FluentResource>> {
    let rtl = RIGHT_TO_LEFT.contains(&lang.language.as_str());
    let res = FluentResource::try_new(source).ok()?;
    let mut b = FluentBundle::new(vec![lang]);
    // Left-to-right languages need no invisible direction marks. Right-to-left ones keep them
    // around every inserted value, so an English chapter title sits right in a Hebrew line
    // (Kore Ink's docs/15).
    b.set_use_isolating(rtl);
    b.add_resource(res).ok()?;
    Some(b)
}

/// The language from `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` or `LANG`, such as `ja` from `ja_JP.UTF-8`.
fn requested() -> Option<LanguageIdentifier> {
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let first = v.split(':').next().unwrap_or("");
            let tag = first
                .split(['.', '@'])
                .next()
                .unwrap_or("")
                .replace('_', "-");
            if tag.is_empty() || tag == "C" || tag == "POSIX" {
                continue;
            }
            if let Ok(l) = tag.parse::<LanguageIdentifier>() {
                return Some(l);
            }
        }
    }
    None
}

/// Languages in order of preference, such as `he`, ending with English, for plugins.
pub fn languages() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        for one in std::env::var(var).unwrap_or_default().split(':') {
            let tag = one.split(['.', '@']).next().unwrap_or("").replace('_', "-");
            if tag != "C"
                && tag != "POSIX"
                && let Ok(l) = tag.parse::<LanguageIdentifier>()
                && !tag.is_empty()
                && !out.contains(&l.to_string())
            {
                out.push(l.to_string());
            }
        }
    }
    if !out.iter().any(|l| l == "en") {
        out.push("en".into());
    }
    out
}

fn dirs() -> Vec<PathBuf> {
    let mut d = Vec::new();
    if let Some(dir) = std::env::var_os("KOREINK_READER_LOCALE_DIR") {
        d.push(PathBuf::from(dir));
    }
    let data =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for dir in data.split(':').filter(|s| !s.is_empty()) {
        d.push(Path::new(dir).join("koreink-reader/locales"));
    }
    d
}

impl Text {
    /// Text in the environment's language.
    pub fn from_env() -> Text {
        let mut bundles = Vec::new();
        let mut rtl = false;
        if let Some(lang) = requested() {
            let names = [lang.to_string(), lang.language.to_string()];
            'found: for dir in dirs() {
                for name in &names {
                    if name == "en" {
                        break 'found;
                    }
                    if let Ok(src) = std::fs::read_to_string(dir.join(name).join(FILE))
                        && let Some(b) = bundle(lang.clone(), src)
                    {
                        rtl = RIGHT_TO_LEFT.contains(&lang.language.as_str());
                        bundles.push(b);
                        break 'found;
                    }
                }
            }
        }
        let en: LanguageIdentifier = unic_langid::langid!("en");
        if let Some(b) = bundle(en, ENGLISH.to_owned()) {
            bundles.push(b);
        }
        Text { bundles, rtl }
    }

    /// True when the menus are in a right-to-left language, so they are mirrored.
    pub fn rtl(&self) -> bool {
        self.rtl
    }

    /// Message `id` with `args`.
    pub fn get(&self, id: &str, args: Option<&FluentArgs<'_>>) -> String {
        for b in &self.bundles {
            if let Some(pattern) = b.get_message(id).and_then(|m| m.value()) {
                let mut errors = Vec::new();
                return b.format_pattern(pattern, args, &mut errors).into_owned();
            }
        }
        id.to_owned()
    }

    /// Message `id` with no arguments.
    pub fn tr(&self, id: &str) -> String {
        self.get(id, None)
    }

    /// Message `id` with number arguments.
    pub fn num(&self, id: &str, args: &[(&str, usize)]) -> String {
        let mut a = FluentArgs::new();
        for (name, value) in args {
            a.set(*name, *value);
        }
        self.get(id, Some(&a))
    }

    /// "The Night Watch, 31 pages left".
    pub fn chapter_left(&self, chapter: &str, left: usize) -> String {
        let mut a = FluentArgs::new();
        a.set("chapter", chapter);
        a.set("left", left);
        self.get("reader-chapter-left", Some(&a))
    }

    /// "Literata (usual)".
    pub fn font_default(&self, font: &str) -> String {
        let mut a = FluentArgs::new();
        a.set("font", font);
        self.get("reader-font-default", Some(&a))
    }

    /// "87 of 240".
    pub fn page_of(&self, page: usize, pages: usize) -> String {
        let mut args = FluentArgs::new();
        args.set("page", page);
        args.set("pages", pages);
        self.get("reader-page-of", Some(&args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_built_in() {
        let t = Text {
            bundles: vec![],
            rtl: false,
        };
        assert_eq!(t.get("reader-page-of", None), "reader-page-of");
        let en: LanguageIdentifier = unic_langid::langid!("en");
        let t = Text {
            bundles: bundle(en, ENGLISH.to_owned()).into_iter().collect(),
            rtl: false,
        };
        assert_eq!(t.page_of(87, 240), "87 of 240");
        assert_eq!(
            t.chapter_left("The Night Watch", 31),
            "The Night Watch, 31 pages left"
        );
        assert_eq!(t.chapter_left("Six", 1), "Six, 1 page left");
        assert_eq!(
            t.num("reader-found", &[("places", 38), ("chapters", 6)]),
            "38 places in 6 chapters"
        );
        assert_eq!(
            t.num("reader-found", &[("places", 1), ("chapters", 1)]),
            "1 place in 1 chapter"
        );
    }

    #[test]
    fn hebrew_keeps_inserted_values_apart() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales/he");
        let src = std::fs::read_to_string(root.join(FILE)).unwrap_or_default();
        let he: LanguageIdentifier = unic_langid::langid!("he");
        let t = Text {
            bundles: bundle(he, src).into_iter().collect(),
            rtl: true,
        };
        assert_eq!(
            t.chapter_left("The Night Watch", 2),
            "\u{2068}The Night Watch\u{2069}, נשארו \u{2068}2\u{2069} דפים"
        );
    }

    #[test]
    fn every_language_has_only_english_ids() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
        let ids = |s: &str| -> Vec<String> {
            s.lines()
                .filter(|l| !l.starts_with('#') && l.contains(" = "))
                .map(|l| l.split(" = ").next().unwrap_or("").to_owned())
                .collect()
        };
        let english = ids(ENGLISH);
        for entry in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            let src = std::fs::read_to_string(entry.path().join(FILE)).unwrap_or_default();
            for id in ids(&src) {
                assert!(
                    english.contains(&id),
                    "{id} in {:?} is not in English",
                    entry.path()
                );
            }
            assert!(
                FluentResource::try_new(src).is_ok(),
                "{:?} parses",
                entry.path()
            );
        }
    }
}
