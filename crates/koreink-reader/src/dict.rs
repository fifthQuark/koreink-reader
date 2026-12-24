// SPDX-License-Identifier: MIT OR Apache-2.0
//! Looking up words (Kore Ink's docs/17, "Dictionaries"). Dictionaries are StarDict files in
//! `~/.local/share/stardict/dic`, looked up by `sdcv`, a separate program. Kore Ink's
//! Settings > Dictionaries writes `~/.config/koreink/dictionaries.toml`; the reader only reads it.
//!
//! ```toml
//! order = ["Sea Words", "Harbor Terms"]   # lookups follow this order
//! off = ["Word Origins"]                  # left out of lookups
//! similar = true                          # similar words when the word itself is not found
//! history = true                          # keep a list of words looked up
//! [first]                                 # first for books in a language
//! en = "Sea Words"
//! ```

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The settings Kore Ink writes.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Dictionary names in lookup order.
    pub order: Vec<String>,
    /// Dictionaries turned off.
    pub off: Vec<String>,
    /// The first dictionary for books in a language, by language code.
    pub first: Vec<(String, String)>,
    /// Similar words when the word itself is not found.
    pub similar: bool,
    /// Keep a list of words looked up.
    pub history: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            order: Vec::new(),
            off: Vec::new(),
            first: Vec::new(),
            similar: true,
            history: true,
        }
    }
}

/// `~/.config/koreink/dictionaries.toml`.
pub fn config_file() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|c| c.join("koreink/dictionaries.toml"))
}

/// The StarDict folder: `STARDICT_DATA_DIR`, as `sdcv` reads it, or
/// `~/.local/share/stardict/dic`.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("STARDICT_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(d).join("dic");
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/usr/share"))
        .join("stardict/dic")
}

/// A quoted TOML string, or `None`.
fn string(v: &str) -> Option<String> {
    let v = v.trim();
    let inner = v.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// A one-line TOML array of strings.
fn strings(v: &str) -> Vec<String> {
    let v = v.trim();
    let Some(inner) = v.strip_prefix('[').and_then(|v| v.strip_suffix(']')) else {
        return Vec::new();
    };
    // Names hold no commas inside quotes in practice; split on quotes to be safe.
    let mut out = Vec::new();
    let mut rest = inner;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let mut end = None;
        let mut escaped = false;
        for (i, c) in after.char_indices() {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                end = Some(i);
                break;
            }
        }
        let Some(end) = end else { break };
        if let Some(s) = string(&format!("\"{}\"", &after[..end])) {
            out.push(s);
        }
        rest = &after[end + 1..];
    }
    out
}

impl Config {
    /// Read the settings. A missing or odd file gives the defaults.
    pub fn load(file: Option<&Path>) -> Config {
        let mut c = Config::default();
        let Some(text) = file.and_then(|f| std::fs::read_to_string(f).ok()) else {
            return c;
        };
        let mut table = String::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(t) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                t.trim().clone_into(&mut table);
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            // A comment after the value.
            let value = match value.rfind(" #") {
                Some(i) if !value[i..].contains('"') => value[..i].trim(),
                _ => value,
            };
            match (table.as_str(), key) {
                ("", "order") => c.order = strings(value),
                ("", "off") => c.off = strings(value),
                ("", "similar") => c.similar = value != "false",
                ("", "history") => c.history = value != "false",
                ("first", lang) => {
                    if let Some(name) = string(value) {
                        c.first.push((lang.to_owned(), name));
                    }
                }
                _ => {}
            }
        }
        c
    }

    /// The first dictionary for books in `lang`, such as `en` or `he-IL`.
    pub fn first_for(&self, lang: &str) -> Option<&str> {
        let short = lang.split(['-', '_']).next().unwrap_or(lang);
        self.first
            .iter()
            .find(|(l, _)| l.eq_ignore_ascii_case(lang) || l.eq_ignore_ascii_case(short))
            .map(|(_, n)| n.as_str())
    }
}

/// An installed dictionary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dict {
    /// Its name, `bookname` in its `.ifo` file.
    pub name: String,
    /// How many words it has.
    pub words: usize,
}

/// The dictionaries in `dir`, each a folder (or the folder itself) with an `.ifo` file.
pub fn installed(dir: &Path) -> Vec<Dict> {
    let mut out = Vec::new();
    let mut stack = vec![(dir.to_owned(), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() && depth < 2 {
                stack.push((p, depth + 1));
            } else if p.extension().is_some_and(|x| x == "ifo")
                && let Ok(text) = std::fs::read_to_string(&p)
            {
                let field = |k: &str| {
                    text.lines()
                        .find_map(|l| l.strip_prefix(k).and_then(|v| v.strip_prefix('=')))
                        .map(str::trim)
                };
                if let Some(name) = field("bookname").filter(|n| !n.is_empty()) {
                    out.push(Dict {
                        name: name.to_owned(),
                        words: field("wordcount").and_then(|w| w.parse().ok()).unwrap_or(0),
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// One definition found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The dictionary's name.
    pub dict: String,
    /// The word it defines, which may differ from the one held (a base form or a similar word).
    pub word: String,
    /// The definition as plain text.
    pub text: String,
}

/// Hebrew vowel and cantillation marks, left out when the word is not found with them.
fn without_marks(w: &str) -> String {
    w.chars()
        .filter(|c| !('\u{0591}'..='\u{05C7}').contains(c) || *c == '\u{05BE}')
        .collect()
}

/// The forms to try for a held word, best first (docs/17, "Word forms"): the word, then for
/// Hebrew and Arabic the word without marks and without common one-letter prefixes.
pub fn forms(word: &str, lang: &str) -> Vec<String> {
    let w: String = word
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')
        .trim_matches(['\'', '-'])
        .to_owned();
    if w.is_empty() {
        return Vec::new();
    }
    let mut out = vec![w.clone()];
    let lower = w.to_lowercase();
    if lower != w {
        out.push(lower);
    }
    let short = lang.split(['-', '_']).next().unwrap_or(lang);
    let hebrew = short == "he" || w.chars().any(|c| ('\u{05D0}'..='\u{05EA}').contains(&c));
    let arabic = short == "ar" || w.chars().any(|c| ('\u{0621}'..='\u{064A}').contains(&c));
    if hebrew || arabic {
        let bare = if hebrew {
            without_marks(&w)
        } else {
            w.chars()
                .filter(|c| !('\u{064B}'..='\u{0652}').contains(c))
                .collect()
        };
        if bare != w {
            out.push(bare.clone());
        }
        // ו ה ב ל מ ש כ in Hebrew; و ف ب ل ك in Arabic, plus the article ال.
        let prefixes: &[char] = if hebrew {
            &['ו', 'ה', 'ב', 'ל', 'מ', 'ש', 'כ']
        } else {
            &['و', 'ف', 'ب', 'ل', 'ك']
        };
        let mut rest = bare.as_str();
        for _ in 0..3 {
            let mut chars = rest.chars();
            let first = chars.next();
            let tail = chars.as_str();
            if !first.is_some_and(|c| prefixes.contains(&c)) || tail.chars().count() < 2 {
                break;
            }
            out.push(tail.to_owned());
            rest = tail;
        }
        if arabic && let Some(t) = bare.strip_prefix("ال").filter(|t| t.chars().count() >= 2) {
            out.push(t.to_owned());
        }
    }
    let mut seen = Vec::new();
    out.retain(|f| {
        if seen.contains(f) {
            false
        } else {
            seen.push(f.clone());
            true
        }
    });
    out
}

/// A definition as plain text: HTML tags taken out, line breaks kept, common entities read.
/// No scripts or pictures survive, since nothing is drawn as HTML (docs/17).
pub fn plain(definition: &str) -> String {
    let mut out = String::new();
    let mut rest = definition;
    while let Some(i) = rest.find(['<', '&']) {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if rest.starts_with('<') {
            let Some(end) = rest.find('>') else {
                rest = "";
                break;
            };
            let tag = rest[1..end].trim().to_ascii_lowercase();
            let name = tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            // The words inside these are not text to show.
            if !tag.starts_with('/') && matches!(name, "script" | "style") {
                let close = format!("</{name}");
                rest = match rest.to_ascii_lowercase().find(&close) {
                    Some(c) => rest[c..].find('>').map_or("", |e| &rest[c + e + 1..]),
                    None => "",
                };
                continue;
            }
            if matches!(
                name,
                "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4"
            ) && !out.ends_with('\n')
            {
                out.push('\n');
            }
            rest = &rest[end + 1..];
        } else {
            let end = rest.find(';').filter(|e| *e <= 10);
            let entity = end.map(|e| &rest[1..e]);
            let c = match entity {
                Some("amp") => Some('&'),
                Some("lt") => Some('<'),
                Some("gt") => Some('>'),
                Some("quot") => Some('"'),
                Some("apos") | Some("#39") => Some('\''),
                Some("nbsp") => Some('\u{a0}'),
                Some(e) if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16)
                    .ok()
                    .and_then(char::from_u32),
                Some(e) if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            };
            match (c, end) {
                (Some(c), Some(e)) => {
                    out.push(c);
                    rest = &rest[e + 1..];
                }
                _ => {
                    out.push('&');
                    rest = &rest[1..];
                }
            }
        }
    }
    out.push_str(rest);
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    let mut text = lines.join("\n");
    while text.contains("\n\n\n") {
        text = text.replace("\n\n\n", "\n\n");
    }
    text.trim().to_owned()
}

/// Ask `sdcv` for `word` in the dictionaries in `dir`. Exact matches only unless `similar`.
fn ask_sdcv(dir: &Path, word: &str, similar: bool) -> Vec<Found> {
    let mut cmd = Command::new("sdcv"); // text-check: not for people (a program)
    cmd.args(["-n", "-j", "--utf8-input", "--utf8-output", "-x", "-2"])
        .arg(dir);
    if !similar {
        cmd.arg("-e");
    }
    let Ok(out) = cmd.arg("--").arg(word).output() else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_slice::<Value>(&out.stdout) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|i| {
            Some(Found {
                dict: i.get("dict")?.as_str()?.to_owned(),
                word: i.get("word")?.as_str()?.to_owned(),
                text: plain(i.get("definition")?.as_str()?),
            })
        })
        .filter(|f| !f.text.is_empty())
        .collect()
}

/// Look up a held word in the book's language. The dictionaries this book prefers come first,
/// then the first for its language, then Kore Ink's order; those turned off are left out.
pub fn look_up(word: &str, lang: &str, book_order: &[String], c: &Config) -> Vec<Found> {
    look_up_in(&data_dir(), word, lang, book_order, c)
}

fn look_up_in(dir: &Path, word: &str, lang: &str, book_order: &[String], c: &Config) -> Vec<Found> {
    let tries = forms(word, lang);
    let mut found = Vec::new();
    for f in &tries {
        found = ask_sdcv(dir, f, false);
        if !found.is_empty() {
            break;
        }
    }
    if found.is_empty()
        && c.similar
        && let Some(first) = tries.first()
    {
        found = ask_sdcv(dir, first, true);
    }
    found.retain(|f| !c.off.contains(&f.dict));
    let rank = |name: &str| -> usize {
        if let Some(i) = book_order.iter().position(|n| n == name) {
            return i;
        }
        if c.first_for(lang) == Some(name) {
            return 1000;
        }
        2000 + c.order.iter().position(|n| n == name).unwrap_or(1000)
    };
    found.sort_by_key(|f| rank(&f.dict));
    found
}

/// Add a word to the list of words looked up, when that list is kept.
pub fn remember(word: &str, c: &Config) {
    if !c.history || word.trim().is_empty() {
        return;
    }
    let file = crate::book::notes_root()
        .parent()
        .map(|d| d.join("lookups.txt"));
    if let Some(f) = file {
        use std::io::Write;
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(mut out) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&f)
        {
            let _ = writeln!(out, "{}", word.trim());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dicts() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/dict")
    }

    #[test]
    fn settings_are_read() {
        let dir = std::env::temp_dir().join(format!("koreink-dict-conf-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("dictionaries.toml");
        let _ = std::fs::write(
            &f,
            "# written by Kore Ink\norder = [\"Sea Words\", \"Harbor \\\"Terms\\\"\"]\noff = [\"Word Origins\"] # not now\nsimilar = false\n\n[first]\nen = \"Harbor Terms\"\nhe = \"Hebrew Words\"\n",
        );
        let c = Config::load(Some(&f));
        assert_eq!(c.order, ["Sea Words", "Harbor \"Terms\""]);
        assert_eq!(c.off, ["Word Origins"]);
        assert!(!c.similar);
        assert!(c.history);
        assert_eq!(c.first_for("he-IL"), Some("Hebrew Words"));
        assert_eq!(c.first_for("fr"), None);
        assert_eq!(
            Config::load(Some(&dir.join("missing.toml"))),
            Config::default()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn installed_dictionaries_are_listed() {
        let all = installed(&test_dicts());
        let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["Harbor Terms", "Hebrew Words", "Sea Words"]);
        assert_eq!(all[2].words, 3);
    }

    #[test]
    fn word_forms_to_try() {
        assert_eq!(forms("“Quay,”", "en"), ["Quay", "quay"]);
        assert_eq!(forms("keeper's", "en"), ["keeper's"]);
        assert_eq!(forms("...", "en"), Vec::<String>::new());
        // With marks, then without, then without prefixes.
        assert_eq!(forms("וְהַסֵּפֶר", "he"), ["וְהַסֵּפֶר", "והספר", "הספר", "ספר"]);
        assert_eq!(forms("והספר", "en"), ["והספר", "הספר", "ספר"]);
        assert_eq!(forms("ים", "he"), ["ים"]);
    }

    #[test]
    fn definitions_lose_their_html() {
        assert_eq!(
            plain("<b>gull</b><br>A sea bird &amp; a loud one.<script>alert(1)</script>"),
            "gull\nA sea bird & a loud one."
        );
        assert_eq!(
            plain("a &lt;b&gt; &#65;&#x42; &bogus; & c"),
            "a <b> AB &bogus; & c"
        );
        assert_eq!(
            plain("\nline one\n\n\n\nline two\n"),
            "line one\n\nline two"
        );
        assert_eq!(
            plain("<p>one</p><p>two<img src=\"http://x/y.png\"></p>"),
            "one\ntwo"
        );
    }

    /// Needs `sdcv`, as the reader does; the check containers have it.
    #[test]
    fn words_are_looked_up_in_order() {
        if Command::new("sdcv").arg("--version").output().is_err() {
            eprintln!("sdcv is not installed: skipped");
            return;
        }
        let dir = test_dicts();
        let c = Config::default();
        let found = look_up_in(&dir, "Quay,", "en", &[], &c);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found
                .iter()
                .any(|f| f.text.starts_with("quay (n.)\nA landing"))
        );
        // Kore Ink's order, then the book's own.
        let ordered = Config {
            order: vec!["Harbor Terms".into(), "Sea Words".into()],
            ..Config::default()
        };
        assert_eq!(
            look_up_in(&dir, "quay", "en", &[], &ordered)[0].dict,
            "Harbor Terms"
        );
        let mine = ["Sea Words".to_owned()];
        assert_eq!(
            look_up_in(&dir, "quay", "en", &mine, &ordered)[0].dict,
            "Sea Words"
        );
        let first = Config {
            first: vec![("en".into(), "Sea Words".into())],
            ..ordered.clone()
        };
        assert_eq!(
            look_up_in(&dir, "quay", "en", &[], &first)[0].dict,
            "Sea Words"
        );
        // Turned off.
        let off = Config {
            off: vec!["Harbor Terms".into()],
            ..Config::default()
        };
        assert_eq!(look_up_in(&dir, "quay", "en", &[], &off).len(), 1);
        // A Hebrew word with a prefix and marks.
        let he = look_up_in(&dir, "וְהַסֵּפֶר", "he", &[], &c);
        assert_eq!(he.first().map(|f| f.word.as_str()), Some("ספר"), "{he:?}");
        // Similar words only when asked for.
        assert_eq!(look_up_in(&dir, "qay", "en", &[], &c)[0].word, "quay");
        let exact = Config {
            similar: false,
            ..Config::default()
        };
        assert!(look_up_in(&dir, "qay", "en", &[], &exact).is_empty());
    }
}
