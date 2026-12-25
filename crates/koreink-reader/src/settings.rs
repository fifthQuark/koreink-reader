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
/// Text sizes, in KOReader's own unit (`copt_font_size`), so a size means the same in both
/// readers: pixels on a screen 600 pixels across, larger in step with larger screens. KOReader's
/// default is 22.
pub const SIZES: std::ops::RangeInclusive<u32> = 12..=72;
/// Earlier versions kept the size in points, 12 by default, under the same name. Read them as
/// the same size in KOReader's unit.
fn size_from_points(pt: f64) -> f64 {
    (pt * 22.0 / 12.0)
        .round()
        .clamp(f64::from(*SIZES.start()), f64::from(*SIZES.end()))
}
/// Written beside the size, so a size kept in KOReader's unit is never read as points.
const SIZE_UNIT_KEY: &str = "koreink_size_unit";
const SIZE_UNIT: &str = "koreader";
/// Space between words, in percent of the font's own.
pub const WORD_SPACINGS: [u32; 13] = [50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 175, 200];
/// Side margins, in percent of the page's width.
pub const SIDE_MARGINS: [u32; 13] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15];
/// Top margin, in percent of the page's height; the bottom one is a quarter of it.
pub const TOP_MARGINS: [u32; 11] = [1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 15];

/// The step of `steps` nearest to `n`.
pub fn nearest(steps: &[u32], n: f64) -> Option<u32> {
    steps.iter().copied().min_by(|a, b| {
        (f64::from(*a) - n)
            .abs()
            .total_cmp(&(f64::from(*b) - n).abs())
    })
}

/// The step `by` steps away from `now` in `steps`, stopping at the ends.
pub fn step(steps: &[u32], now: u32, by: i32) -> u32 {
    let i = steps
        .iter()
        .position(|s| *s == now)
        .or_else(|| nearest(steps, f64::from(now)).and_then(|n| steps.iter().position(|s| *s == n)))
        .unwrap_or(0);
    let j = i
        .saturating_add_signed(by as isize)
        .min(steps.len().saturating_sub(1));
    steps.get(j).copied().unwrap_or(now)
}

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

/// Kept by earlier versions instead of a number: Small, Medium or Large, for word spacing and
/// margins. Read as the number nearest to what it meant.
fn old_three(k: &str, small: u32, medium: u32, large: u32) -> Option<u32> {
    match k {
        "small" => Some(small),
        "medium" => Some(medium),
        "large" => Some(large),
        _ => None,
    }
}

/// `kept` for `key`, with a size in points turned into KOReader's unit.
fn in_points_or(kept: Kept, key: &str, in_points: bool) -> Kept {
    match kept {
        Kept::Number(n) if in_points && key == "copt_font_size" && (6.0..=40.0).contains(&n) => {
            Kept::Number(size_from_points(n))
        }
        other => other,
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
    /// Space between words in percent, one of [`WORD_SPACINGS`].
    pub word_spacing: u32,
    /// Side margins in percent of the page's width, one of [`SIDE_MARGINS`].
    pub margins: u32,
    /// Top margin in percent of the page's height, one of [`TOP_MARGINS`].
    pub top_bottom: u32,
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
            size: 22,
            weight: 0.0,
            contrast: Contrast::Normal,
            line_spacing: 100,
            word_spacing: 100,
            margins: 8,
            top_bottom: 5,
            status_line: true,
            book_styles: true,
            book_fonts: true,
            hyphenation: true,
        }
    }
}

/// One setting's name in a notes file and in `reader.conf`.
const KEYS: [&str; 13] = [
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
    SIZE_UNIT_KEY,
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
                Some(Kept::Number(f64::from(self.word_spacing))),
            ),
            (
                "koreink_margins",
                Some(Kept::Number(f64::from(self.margins))),
            ),
            (
                "koreink_top_bottom",
                Some(Kept::Number(f64::from(self.top_bottom))),
            ),
            ("koreink_status_line", b(self.status_line)),
            ("copt_embedded_css", b(self.book_styles)),
            ("copt_embedded_fonts", b(self.book_fonts)),
            ("hyphenation", b(self.hyphenation)),
            (SIZE_UNIT_KEY, Some(Kept::Text(SIZE_UNIT.to_owned()))),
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
                let old = text(v).and_then(|t| old_three(&t, 80, 100, 130));
                if let Some(n) = old.or_else(|| num(v).and_then(|n| nearest(&WORD_SPACINGS, n))) {
                    self.word_spacing = n;
                }
            }
            "koreink_margins" => {
                let old = text(v).and_then(|t| old_three(&t, 2, 8, 15));
                if let Some(n) = old.or_else(|| num(v).and_then(|n| nearest(&SIDE_MARGINS, n))) {
                    self.margins = n;
                }
            }
            "koreink_top_bottom" => {
                let old = text(v).and_then(|t| old_three(&t, 2, 5, 10));
                if let Some(n) = old.or_else(|| num(v).and_then(|n| nearest(&TOP_MARGINS, n))) {
                    self.top_bottom = n;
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
        // Only Kore Ink Reader writes this file, so a size with no unit beside it is in points.
        let in_points = !text.lines().any(|l| {
            l.split_once('=')
                .is_some_and(|(k, v)| k.trim() == SIZE_UNIT_KEY && v.contains(SIZE_UNIT))
        });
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
            s.take(k, &in_points_or(kept, k, in_points));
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
        // A book's notes are shared with KOReader. Earlier versions of this reader wrote the size
        // in points, always with `koreink_word_spacing` and never with the unit; KOReader writes
        // neither.
        let in_points =
            notes.field(SIZE_UNIT_KEY).is_none() && notes.field("koreink_word_spacing").is_some();
        for k in KEYS {
            match notes.field(k) {
                Some(Value::Str(b)) => {
                    s.take(k, &Kept::Text(String::from_utf8_lossy(b).into_owned()))
                }
                Some(Value::Number(n)) => {
                    s.take(k, &in_points_or(Kept::Number(*n), k, in_points));
                }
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

    /// The text size in pixels for a page `width` by `height`, as KOReader works it out: the
    /// size is in pixels on a screen 600 pixels across its shorter side, and grows with it.
    pub fn font_px(&self, width: usize, height: usize) -> i32 {
        let short = f64::from(u32::try_from(width.min(height)).unwrap_or(600).max(1));
        #[expect(clippy::cast_possible_truncation, reason = "a font size")]
        let px = (f64::from(self.size) * short / 600.0).round() as i32;
        px.max(6)
    }

    /// Side margins in pixels for a page `width` pixels wide.
    pub fn side_px(&self, width: usize) -> i32 {
        let w = i64::try_from(width).unwrap_or(600);
        i32::try_from(w * i64::from(self.margins) / 100).unwrap_or(0)
    }

    /// Top and bottom margins in pixels for a page `height` pixels tall: the bottom one is a
    /// quarter of the top one, as the status line sits under it.
    pub fn top_bottom_px(&self, height: usize) -> (i32, i32) {
        let h = i64::try_from(height).unwrap_or(800);
        let top = i32::try_from(h * i64::from(self.top_bottom) / 100).unwrap_or(0);
        (top, top / 4)
    }

    /// The engine's word spacing, in percent.
    pub fn word_spacing_percent(&self) -> i32 {
        i32::try_from(self.word_spacing).unwrap_or(100)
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
            word_spacing: 130,
            margins: 2,
            top_bottom: 10,
            status_line: false,
            book_styles: false,
            book_fonts: true,
            hyphenation: false,
        };
        assert_eq!(Settings::from_conf(&s.to_conf()), s);
        let odd = Settings::from_conf(
            "copt_font_size = 900\ncopt_line_spacing = 123\nkoreink_margins = \"huge\"\nnonsense\n",
        );
        assert_eq!(odd.size, 22, "out of range is ignored");
        assert_eq!(odd.line_spacing, 120, "the nearest step");
        assert_eq!(odd.margins, 8);
    }

    #[test]
    fn spacing_and_margins_are_numbers_and_old_sizes_still_read() {
        let old = Settings::from_conf(
            "koreink_word_spacing = \"large\"\nkoreink_margins = \"small\"\nkoreink_top_bottom = \"medium\"\n",
        );
        assert_eq!((old.word_spacing, old.margins, old.top_bottom), (130, 2, 5));
        let odd = Settings::from_conf(
            "koreink_word_spacing = 133\nkoreink_margins = 11\nkoreink_top_bottom = 99\n",
        );
        assert_eq!(
            (odd.word_spacing, odd.margins, odd.top_bottom),
            (130, 10, 15)
        );
        assert_eq!(step(&SIDE_MARGINS, 8, 1), 9);
        assert_eq!(step(&SIDE_MARGINS, 15, 1), 15, "stops at the end");
        assert_eq!(step(&SIDE_MARGINS, 0, -1), 0, "stops at the start");
        assert_eq!(step(&WORD_SPACINGS, 104, -1), 90, "from the nearest step");
    }

    #[test]
    fn sizes_in_points_from_earlier_versions_become_koreaders_unit() {
        // reader.conf from an earlier version: 12 points is KOReader's 22.
        assert_eq!(Settings::from_conf("copt_font_size = 12\n").size, 22);
        assert_eq!(Settings::from_conf("copt_font_size = 18\n").size, 33);
        let now = Settings::default().to_conf();
        assert!(now.contains("koreink_size_unit = \"koreader\""));
        assert_eq!(
            Settings::from_conf(&now.replace("copt_font_size = 22", "copt_font_size = 30")).size,
            30
        );
        // A book's notes written by an earlier version of this reader.
        let all = Settings::default();
        let mut ours = Table::new();
        ours.set_field("copt_font_size", Value::Number(12.0));
        ours.set_field("koreink_word_spacing", Value::text("medium"));
        assert_eq!(all.with_book(&ours).size, 22);
        // Written by KOReader: its own unit already.
        let mut koreader = Table::new();
        koreader.set_field("copt_font_size", Value::Number(26.0));
        assert_eq!(all.with_book(&koreader).size, 26);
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
        assert_eq!(s.font_px(600, 800), 22);
        assert_eq!(s.font_px(1264, 1680), 46, "the Boox, as KOReader has it");
        assert_eq!(
            Settings {
                size: 24,
                ..s.clone()
            }
            .font_px(600, 800),
            24
        );
        assert_eq!(s.side_px(600), 48);
        assert_eq!(s.top_bottom_px(800), (40, 10));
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
