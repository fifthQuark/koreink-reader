// SPDX-License-Identifier: MIT OR Apache-2.0
//! How the page looks, as chosen in the menu's Text, Spacing, Page and Style tabs (Kore Ink's
//! docs/17, `ReaderMenu.png`). Choices for all books are kept in `~/.config/koreink/reader.conf`;
//! choices for one book in its notes file, under KOReader's own names where the meaning is the
//! same (`font_face`, `copt_font_size`, `copt_font_gamma`, ...), and under `koreink_` names where
//! it is not. No GTK here, so it can be tested alone.

use std::path::{Path, PathBuf};

use sdr::{Table, Value};

/// Thickness steps: KOReader's font weight change, in steps of a weight (100).
pub const WEIGHTS: [f64; 6] = [-1.0, -0.5, 0.0, 0.5, 1.0, 3.0];
/// Line spacing steps, in percent.
pub const LINE_SPACINGS: [u32; 12] = [80, 85, 90, 95, 100, 105, 110, 115, 120, 130, 140, 150];
/// Text sizes in points.
pub const SIZES: std::ops::RangeInclusive<u32> = 6..=40;

/// Text contrast (KOReader's gamma index: 10 is 0.8, 15 is 1.0, 25 is 1.45).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Contrast {
    /// Lighter strokes.
    Softer,
    /// As the font is drawn.
    #[default]
    Normal,
    /// Darker strokes.
    Darker,
}

impl Contrast {
    /// KOReader's gamma index.
    pub fn gamma_index(self) -> i32 {
        match self {
            Contrast::Softer => 10,
            Contrast::Normal => 15,
            Contrast::Darker => 25,
        }
    }

    fn from_index(i: f64) -> Contrast {
        if i < 13.0 {
            Contrast::Softer
        } else if i > 20.0 {
            Contrast::Darker
        } else {
            Contrast::Normal
        }
    }
}

/// A choice of three sizes, for margins and word spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Three {
    /// Less.
    Small,
    /// The usual.
    #[default]
    Medium,
    /// More.
    Large,
}

impl Three {
    fn key(self) -> &'static str {
        match self {
            Three::Small => "small",
            Three::Medium => "medium",
            Three::Large => "large",
        }
    }

    fn from_key(k: &str) -> Option<Three> {
        match k {
            "small" => Some(Three::Small),
            "medium" => Some(Three::Medium),
            "large" => Some(Three::Large),
            _ => None,
        }
    }
}

/// Everything the menu sets.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Font face, or `None` for the reader's own choice.
    pub font: Option<String>,
    /// Text size in points.
    pub size: u32,
    /// Thickness, one of [`WEIGHTS`].
    pub weight: f64,
    /// Contrast.
    pub contrast: Contrast,
    /// Line spacing in percent, one of [`LINE_SPACINGS`].
    pub line_spacing: u32,
    /// Space between words.
    pub word_spacing: Three,
    /// Side margins.
    pub margins: Three,
    /// Top and bottom margins.
    pub top_bottom: Three,
    /// Show the status line under the page.
    pub status_line: bool,
    /// Use the book's own styles.
    pub book_styles: bool,
    /// Use the book's own fonts.
    pub book_fonts: bool,
    /// Break long words at line ends.
    pub hyphenation: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            font: None,
            size: 12,
            weight: 0.0,
            contrast: Contrast::Normal,
            line_spacing: 100,
            word_spacing: Three::Medium,
            margins: Three::Medium,
            top_bottom: Three::Medium,
            status_line: true,
            book_styles: true,
            book_fonts: true,
            hyphenation: true,
        }
    }
}

/// One setting's name in a notes file and in `reader.conf`.
const KEYS: [&str; 12] = [
    "font_face",
    "copt_font_size",
    "copt_font_base_weight",
    "copt_font_gamma",
    "copt_line_spacing",
    "koreink_word_spacing",
    "koreink_margins",
    "koreink_top_bottom",
    "koreink_status_line",
    "copt_embedded_css",
    "copt_embedded_fonts",
    "hyphenation",
];

/// A setting's value, as kept.
#[derive(Debug, Clone, PartialEq)]
enum Kept {
    Text(String),
    Number(f64),
}

impl Settings {
    fn pairs(&self) -> Vec<(&'static str, Option<Kept>)> {
        let b = |v: bool| Some(Kept::Number(if v { 1.0 } else { 0.0 }));
        vec![
            ("font_face", self.font.clone().map(Kept::Text)),
            ("copt_font_size", Some(Kept::Number(f64::from(self.size)))),
            ("copt_font_base_weight", Some(Kept::Number(self.weight))),
            (
                "copt_font_gamma",
                Some(Kept::Number(f64::from(self.contrast.gamma_index()))),
            ),
            (
                "copt_line_spacing",
                Some(Kept::Number(f64::from(self.line_spacing))),
            ),
            (
                "koreink_word_spacing",
                Some(Kept::Text(self.word_spacing.key().to_owned())),
            ),
            (
                "koreink_margins",
                Some(Kept::Text(self.margins.key().to_owned())),
            ),
            (
                "koreink_top_bottom",
                Some(Kept::Text(self.top_bottom.key().to_owned())),
            ),
            ("koreink_status_line", b(self.status_line)),
            ("copt_embedded_css", b(self.book_styles)),
            ("copt_embedded_fonts", b(self.book_fonts)),
            ("hyphenation", b(self.hyphenation)),
        ]
    }

    /// Take one kept value. Values out of range are left as they were.
    fn take(&mut self, key: &str, v: &Kept) {
        let num = |v: &Kept| match v {
            Kept::Number(n) if n.is_finite() => Some(*n),
            Kept::Text(t) => t.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
            Kept::Number(_) => None,
        };
        let text = |v: &Kept| match v {
            Kept::Text(t) => Some(t.clone()),
            Kept::Number(_) => None,
        };
        let flag = |v: &Kept| num(v).map(|n| n != 0.0);
        match key {
            "font_face" => {
                if let Some(t) = text(v).filter(|t| !t.trim().is_empty() && t.len() < 200) {
                    self.font = Some(t);
                }
            }
            "copt_font_size" => {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "range checked"
                )]
                if let Some(n) = num(v).filter(|n| SIZES.contains(&(n.round() as u32)) && *n > 0.0)
                {
                    self.size = n.round() as u32;
                }
            }
            "copt_font_base_weight" => {
                if let Some(n) = num(v) {
                    // The nearest step.
                    if let Some(w) = WEIGHTS
                        .iter()
                        .min_by(|a, b| (*a - n).abs().total_cmp(&(*b - n).abs()))
                    {
                        self.weight = *w;
                    }
                }
            }
            "copt_font_gamma" => {
                if let Some(n) = num(v) {
                    self.contrast = Contrast::from_index(n);
                }
            }
            "copt_line_spacing" => {
                if let Some(n) = num(v)
                    && let Some(s) = LINE_SPACINGS.iter().min_by(|a, b| {
                        (f64::from(**a) - n)
                            .abs()
                            .total_cmp(&(f64::from(**b) - n).abs())
                    })
                {
                    self.line_spacing = *s;
                }
            }
            "koreink_word_spacing" => {
                if let Some(t) = text(v).as_deref().and_then(Three::from_key) {
                    self.word_spacing = t;
                }
            }
            "koreink_margins" => {
                if let Some(t) = text(v).as_deref().and_then(Three::from_key) {
                    self.margins = t;
                }
            }
            "koreink_top_bottom" => {
                if let Some(t) = text(v).as_deref().and_then(Three::from_key) {
                    self.top_bottom = t;
                }
            }
            "koreink_status_line" => {
                if let Some(f) = flag(v) {
                    self.status_line = f;
                }
            }
            "copt_embedded_css" => {
                if let Some(f) = flag(v) {
                    self.book_styles = f;
                }
            }
            "copt_embedded_fonts" => {
                if let Some(f) = flag(v) {
                    self.book_fonts = f;
                }
            }
            "hyphenation" => {
                if let Some(f) = flag(v) {
                    self.hyphenation = f;
                }
            }
            _ => {}
        }
    }

    /// Read the settings for all books from `reader.conf`'s text, over the defaults.
    pub fn from_conf(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            let kept = match v.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
                Some(t) => Kept::Text(t.replace("\\\"", "\"").replace("\\\\", "\\")),
                None => match v.parse::<f64>() {
                    Ok(n) => Kept::Number(n),
                    Err(_) => Kept::Text(v.to_owned()),
                },
            };
            s.take(k, &kept);
        }
        s
    }

    /// The settings for all books as `reader.conf`'s text.
    pub fn to_conf(&self) -> String {
        let mut out = String::from(
            "# Kore Ink Reader: how pages look in every book. Written by the reader.\n",
        );
        for (k, v) in self.pairs() {
            match v {
                Some(Kept::Text(t)) => {
                    out.push_str(&format!(
                        "{k} = \"{}\"\n",
                        t.replace('\\', "\\\\").replace('"', "\\\"")
                    ));
                }
                Some(Kept::Number(n)) => out.push_str(&format!("{k} = {n}\n")),
                None => {}
            }
        }
        out
    }

    /// These settings with one book's own choices over them.
    pub fn with_book(&self, notes: &Table) -> Settings {
        let mut s = self.clone();
        for k in KEYS {
            match notes.field(k) {
                Some(Value::Str(b)) => {
                    s.take(k, &Kept::Text(String::from_utf8_lossy(b).into_owned()))
                }
                Some(Value::Number(n)) => s.take(k, &Kept::Number(*n)),
                Some(Value::Bool(b)) => s.take(k, &Kept::Number(if *b { 1.0 } else { 0.0 })),
                _ => {}
            }
        }
        s
    }

    /// True when the book's notes hold any of its own choices.
    #[cfg(test)]
    pub fn book_has_own(notes: &Table) -> bool {
        KEYS.iter().any(|k| notes.field(k).is_some())
    }

    /// Write these settings into a book's notes, as its own choices.
    pub fn write_book(&self, notes: &mut Table) {
        for (k, v) in self.pairs() {
            match v {
                Some(Kept::Text(t)) => notes.set_field(k, Value::text(&t)),
                Some(Kept::Number(n)) => notes.set_field(k, Value::Number(n)),
                None => notes.set_field(k, Value::Nil),
            }
        }
    }

    /// Take a book's own choices out of its notes, so it follows all books again.
    pub fn clear_book(notes: &mut Table) {
        for k in KEYS {
            notes.set_field(k, Value::Nil);
        }
    }

    /// The text size in pixels for a page `height` pixels tall: 12 points is a 34th of it.
    pub fn font_px(&self, height: usize) -> i32 {
        let h = f64::from(u32::try_from(height).unwrap_or(800));
        #[expect(clippy::cast_possible_truncation, reason = "a font size")]
        let px = (h / 34.0 * f64::from(self.size) / 12.0).round() as i32;
        px.max(6)
    }

    /// Side margins in pixels for a page `width` pixels wide.
    pub fn side_px(&self, width: usize) -> i32 {
        let w = i32::try_from(width).unwrap_or(600);
        match self.margins {
            Three::Small => w / 40,
            Three::Medium => w * 3 / 40,
            Three::Large => w * 6 / 40,
        }
    }

    /// Top and bottom margins in pixels for a page `height` pixels tall.
    pub fn top_bottom_px(&self, height: usize) -> (i32, i32) {
        let h = i32::try_from(height).unwrap_or(800);
        match self.top_bottom {
            Three::Small => (h / 40, h / 160),
            Three::Medium => (h / 20, h / 80),
            Three::Large => (h / 10, h / 30),
        }
    }

    /// The engine's word spacing, in percent.
    pub fn word_spacing_percent(&self) -> i32 {
        match self.word_spacing {
            Three::Small => 80,
            Three::Medium => 100,
            Three::Large => 130,
        }
    }

    /// The engine's font weight: 400, or 700 when Kore Ink offers books in bold, and the
    /// thickness steps.
    pub fn weight_value(&self, bold: bool) -> i32 {
        let base = if bold { 700.0 } else { 400.0 };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a weight between 100 and 900"
        )]
        let w = (base + self.weight * 100.0).round().clamp(100.0, 900.0) as i32;
        w
    }
}

/// `~/.config/koreink/reader.conf`.
pub fn conf_file() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|c| c.join("koreink/reader.conf"))
}

/// Read `reader.conf`, or the defaults.
pub fn load_all_books(file: Option<&Path>) -> Settings {
    file.and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| Settings::from_conf(&t))
        .unwrap_or_default()
}

/// Write `reader.conf`, beside the old one and then over it.
pub fn save_all_books(file: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("conf.tmp");
    std::fs::write(&tmp, s.to_conf())?;
    std::fs::rename(&tmp, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conf_round_trip_and_bad_values() {
        let s = Settings {
            font: Some("Noto \"Serif\"".to_owned()),
            size: 14,
            weight: 0.5,
            contrast: Contrast::Darker,
            line_spacing: 120,
            word_spacing: Three::Large,
            margins: Three::Small,
            top_bottom: Three::Large,
            status_line: false,
            book_styles: false,
            book_fonts: true,
            hyphenation: false,
        };
        assert_eq!(Settings::from_conf(&s.to_conf()), s);
        let odd = Settings::from_conf(
            "copt_font_size = 900\ncopt_line_spacing = 123\nkoreink_margins = \"huge\"\nnonsense\n",
        );
        assert_eq!(odd.size, 12, "out of range is ignored");
        assert_eq!(odd.line_spacing, 120, "the nearest step");
        assert_eq!(odd.margins, Three::Medium);
    }

    #[test]
    fn a_book_overrides_all_books_under_koreader_names() {
        let all = Settings {
            size: 14,
            ..Settings::default()
        };
        let mut notes = Table::new();
        assert!(!Settings::book_has_own(&notes));
        assert_eq!(all.with_book(&notes), all);
        let mine = Settings {
            font: Some("Literata".into()),
            size: 18,
            contrast: Contrast::Softer,
            ..all.clone()
        };
        mine.write_book(&mut notes);
        assert!(Settings::book_has_own(&notes));
        assert_eq!(notes.number("copt_font_size"), Some(18.0));
        assert_eq!(notes.number("copt_font_gamma"), Some(10.0));
        assert_eq!(notes.text("font_face"), Some("Literata"));
        assert_eq!(all.with_book(&notes), mine);
        Settings::clear_book(&mut notes);
        assert!(!Settings::book_has_own(&notes));
        assert_eq!(all.with_book(&notes), all);
    }

    #[test]
    fn sizes_in_pixels() {
        let s = Settings::default();
        assert_eq!(s.font_px(800), 24);
        assert_eq!(
            Settings {
                size: 24,
                ..s.clone()
            }
            .font_px(800),
            47
        );
        assert_eq!(s.side_px(600), 45);
        assert_eq!(s.weight_value(false), 400);
        assert_eq!(s.weight_value(true), 700);
        let thicker = Settings { weight: 3.0, ..s };
        assert_eq!(thicker.weight_value(false), 700);
        assert_eq!(thicker.weight_value(true), 900);
    }

    #[test]
    fn all_books_file() {
        let dir = std::env::temp_dir().join(format!("koreink-reader-conf-{}", std::process::id()));
        let f = dir.join("koreink/reader.conf");
        assert_eq!(load_all_books(Some(&f)), Settings::default());
        let s = Settings {
            size: 16,
            ..Settings::default()
        };
        save_all_books(&f, &s).unwrap();
        assert_eq!(load_all_books(Some(&f)), s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
