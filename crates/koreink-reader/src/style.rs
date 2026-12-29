// SPDX-License-Identifier: MIT OR Apache-2.0
//! How the reader's own panels look. Kore Ink writes its theme to `~/.cache/koreink/koreink.css`
//! and `theme.json` (Kore Ink's docs/11); the reader uses the same `ki-` classes, so with that file
//! the menu matches the rest of the device. Without it, a plain black and white look is built here.

use std::path::PathBuf;

use gtk::{gdk, gio, glib};
use gtk4 as gtk;

const ICON_PATH: &str = "/org/koreink/reader/icons";
static ICONS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icons.gresource"));

/// Make the bundled icons available to GTK, as `ki-NAME-symbolic`.
pub fn register_icons(display: &gdk::Display) -> Result<(), glib::Error> {
    let resource = gio::Resource::from_data(&glib::Bytes::from_static(ICONS))?;
    gio::resources_register(&resource);
    gtk::IconTheme::for_display(display).add_resource_path(ICON_PATH);
    Ok(())
}

/// Sizes in pixels the reader lays out with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metrics {
    /// Height of a list row.
    pub row: i32,
    /// Smallest size of something to tap.
    pub touch: i32,
    /// Page margin.
    pub margin: i32,
    /// Space between things.
    pub gap: i32,
    /// Body text size.
    pub body: i32,
}

impl Metrics {
    /// The plain look's sizes for a window `width` by `height`.
    pub fn plain(width: i32, height: i32) -> Metrics {
        let h = height.max(200);
        let w = width.max(150);
        Metrics {
            row: h / 16,
            touch: h / 20,
            margin: w / 24,
            gap: h / 64,
            body: (h / 47).max(10),
        }
    }

    /// Kore Ink's sizes from `theme.json`, where they are given, over the plain ones.
    fn from_theme(json: &str, plain: Metrics) -> Metrics {
        let n = |k: &str| number(json, k).filter(|n| *n > 0 && *n < 2000);
        Metrics {
            row: n("row").unwrap_or(plain.row),
            touch: n("touch").unwrap_or(plain.touch),
            margin: n("margin").unwrap_or(plain.margin),
            gap: n("gap").unwrap_or(plain.gap),
            body: n("text_body").unwrap_or(plain.body),
        }
    }
}

/// The whole number after `"key":` in `json`. Kore Ink writes the file; this is not a JSON parser.
fn number(json: &str, key: &str) -> Option<i32> {
    let pat = format!("\"{key}\":");
    let rest = &json[json.find(&pat)? + pat.len()..];
    let rest = rest.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// The font for books that Kore Ink offers readers, and whether books are in bold (Kore Ink's
/// docs/15, Settings > Fonts). The built-in reader follows it unless a font is chosen in its menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// Font family.
    pub font: String,
    /// Books in bold.
    pub bold: bool,
}

/// What Kore Ink offers now, or Literata when it offers nothing.
pub fn offered() -> Offered {
    cache_dir()
        .and_then(|d| std::fs::read_to_string(d.join("theme.json")).ok())
        .map(|j| offered_from(&j))
        .unwrap_or_else(|| offered_from(""))
}

fn offered_from(json: &str) -> Offered {
    let font = text_value(json, "reading_font").filter(|f| {
        !f.is_empty()
            && f.chars().count() <= 64
            && f.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
    });
    let bold = font.is_some() && word(json, "reading_bold") == Some("true");
    Offered {
        font: font.unwrap_or_else(|| crate::book::DEFAULT_FONT.to_owned()),
        bold,
    }
}

/// The text after `"key":` in `json`, when it is a string with no escapes.
fn text_value(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":");
    let rest = json[json.find(&pat)? + pat.len()..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let value = &rest[..rest.find('"')?];
    (!value.contains('\\')).then(|| value.to_owned())
}

/// The bare word after `"key":` in `json`, such as `true` or `null`.
fn word<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\":");
    let rest = json[json.find(&pat)? + pat.len()..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

fn cache_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|c| c.join("koreink"))
}

/// The reader's look: Kore Ink's stylesheet when it is there, else the plain one, and the reader's
/// own few rules. Returns the sizes to lay out with.
pub fn stylesheet(width: i32, height: i32, dark: bool) -> (String, Metrics) {
    let plain = Metrics::plain(width, height);
    let dir = cache_dir();
    let kore_css = dir
        .as_ref()
        .and_then(|d| std::fs::read_to_string(d.join("koreink.css")).ok())
        .filter(|c| c.contains(".ki-row"));
    let theme = dir
        .as_ref()
        .and_then(|d| std::fs::read_to_string(d.join("theme.json")).ok());
    let (fg, bg) = if dark {
        ("#ffffff", "#000000")
    } else {
        ("#000000", "#ffffff")
    };
    match (kore_css, theme) {
        (Some(css), Some(json)) => {
            let m = Metrics::from_theme(&json, plain);
            let text = number_text(&json, "text").unwrap_or_else(|| fg.to_owned());
            let back = number_text(&json, "background").unwrap_or_else(|| bg.to_owned());
            (format!("{css}\n{}", own_rules(&m, &text, &back)), m)
        }
        _ => (
            format!(
                "{}\n{}",
                plain_css(&plain, fg, bg),
                own_rules(&plain, fg, bg)
            ),
            plain,
        ),
    }
}

/// A color string after `"key":` in `json`, such as `"#000000"`.
fn number_text(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":");
    let rest = json[json.find(&pat)? + pat.len()..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let value = &rest[..rest.find('"')?];
    (value.starts_with('#')
        && value.len() == 7
        && value[1..].chars().all(|c| c.is_ascii_hexdigit()))
    .then(|| value.to_owned())
}

/// The reader's own rules: the status line, the menu's panels and the go-to keypad.
fn own_rules(m: &Metrics, fg: &str, bg: &str) -> String {
    let caption = (m.body * 4 / 5).max(9);
    format!(
        "window.koreink-reader {{ background-color: {bg}; color: {fg}; }}
.ki-reader-status {{ background-color: {bg}; color: {fg}; font-size: {caption}px; }}
.ki-reader-top {{ background-color: {bg}; color: {fg}; border-bottom: 3px solid {fg}; border-radius: 0 0 {r}px {r}px; padding: {gap}px {margin}px; }}
.ki-reader-bottom {{ background-color: {bg}; color: {fg}; border-top: 3px solid {fg}; border-radius: {r}px {r}px 0 0; padding: {margin}px; }}
.ki-reader-tabs > button {{ padding: {small}px 0; }}
.ki-reader-title {{ font-size: {title}px; font-weight: 700; }}
.ki-icon-button.flat {{ border: none; background: none; box-shadow: none; }}
.ki-reader-bottom .ki-group {{ margin-bottom: 0; }}
.ki-reader-plain {{ background: none; border: none; padding: 0; min-height: 0; color: {fg}; box-shadow: none; }}
.ki-reader-big {{ font-size: {big}px; font-weight: 700; }}
.ki-reader-key {{ min-height: {key}px; font-size: {keyfont}px; }}
.ki-reader-display {{ min-height: {display}px; }}
.ki-reader-page {{ background-color: {bg}; color: {fg}; padding: {gap}px {margin}px {margin}px {margin}px; }}
.ki-reader-swatch {{ border: 2px solid {fg}; border-radius: {small}px; padding: 0; box-shadow: none; }}
.ki-reader-swatch.selected {{ border-width: {thick}px; }}
.ki-swatch-yellow {{ background: #f6d53a; }}
.ki-swatch-green {{ background: #7ecf9a; }}
.ki-swatch-blue {{ background: #86b8f2; }}
.ki-swatch-purple {{ background: #f0a8ce; }}
.ki-swatch-gray {{ background: #c8c8c8; }}
.ki-reader-shaded {{ background-color: alpha({fg}, 0.2); padding: 0 {tiny}px; }}
.ki-reader-underlined {{ text-decoration: underline; }}
.ki-reader-crossed {{ text-decoration: line-through; }}
.ki-reader-quote {{ font-style: italic; }}
.ki-reader-note {{ border: 2px solid {fg}; border-radius: {small}px; padding: {small}px; background-color: {bg}; color: {fg}; }}
.ki-reader-note text {{ background-color: {bg}; color: {fg}; }}
.ki-reader-link-back {{ margin: 0 0 {margin}px {margin}px; background-color: {bg}; color: {fg}; }}
.ki-reader-dict-name {{ font-weight: 700; }}
.ki-reader-definition {{ padding: {gap}px {margin}px; }}
.ki-reader-indent-1 {{ padding-left: {indent}px; }}
.ki-reader-indent-2 {{ padding-left: {indent2}px; }}
.ki-reader-indent-3 {{ padding-left: {indent3}px; }}
",
        r = m.gap * 2,
        gap = m.gap,
        small = m.gap / 2,
        margin = m.margin,
        big = m.body * 2,
        title = m.body * 3 / 2,
        key = m.row * 6 / 5,
        keyfont = m.body * 3 / 2,
        display = m.row * 7 / 5,
        indent = m.margin,
        indent2 = m.margin * 2,
        indent3 = m.margin * 3,
        thick = (m.gap / 3).max(4),
        tiny = (m.gap / 4).max(2),
    )
}

/// The plain look: Kore Ink's classes in black and white, for when Kore Ink has not written its
/// stylesheet (the reader started alone).
fn plain_css(m: &Metrics, fg: &str, bg: &str) -> String {
    format!(
        "* {{ transition: none; animation: none; box-shadow: none; text-shadow: none; outline-style: none; background-image: none; }}
window.koreink, window.koreink .ki-page {{ background-color: {bg}; color: {fg}; font-size: {body}px; }}
window.koreink button, window.koreink entry {{ color: {fg}; font-weight: 400; }}
.ki-title-row {{ border: 2px solid {fg}; border-radius: {r}px; min-height: {touch}px; font-size: {title}px; }}
.ki-title-row > label {{ font-weight: 700; }}
.ki-tab {{ min-height: {touch}px; padding: 0 {gap}px; border-radius: 0; background: none; color: {fg}; border: none; }}
.ki-tab + .ki-tab {{ border-left: 1px solid {fg}; }}
.ki-tab.selected {{ font-weight: 700; border-bottom: 4px solid {fg}; }}
.ki-button, .ki-icon-button {{ border: 2px solid {fg}; border-radius: {r}px; min-height: {touch}px; min-width: {touch}px; padding: 0 {gap}px; background-color: {bg}; color: {fg}; }}
.ki-button.main {{ background-color: {fg}; color: {bg}; font-weight: 700; }}
.ki-group {{ border: 2px solid {fg}; border-radius: {r}px; }}
.ki-row {{ border: none; min-height: {row}px; padding: 0 {pad}px; background: none; border-radius: 0; color: {fg}; }}
.ki-reader-form-part > .ki-row + .ki-row {{ border-top: 1px solid {fg}; }}
.ki-group > .ki-row + .ki-row {{ border-top: 1px solid {fg}; }}
.ki-row.selected {{ font-weight: 700; }}
.ki-field {{ border: 2px solid {fg}; border-radius: {r}px; min-height: {touch}px; padding: 0 {gap}px; background-color: {bg}; color: {fg}; }}
.ki-field > image {{ min-width: {touch}px; min-height: {touch}px; color: {fg}; opacity: 1; }}
.ki-footer {{ min-height: {touch}px; border-top: 2px solid {fg}; }}
.ki-footer button {{ background: none; border: none; color: {fg}; }}
.ki-footer button.next {{ font-weight: 700; }}
.ki-caption, .ki-note {{ font-size: {caption}px; }}
.ki-segments {{ border: 2px solid {fg}; border-radius: {r}px; }}
.ki-segment {{ min-height: {touch}px; border: none; border-radius: 0; background: none; color: {fg}; }}
.ki-segment + .ki-segment {{ border-left: 2px solid {fg}; }}
.ki-segment.selected {{ background-color: {fg}; color: {bg}; font-weight: 700; }}
.ki-slider trough {{ min-height: 2px; background-color: {fg}; border: none; border-radius: 0; }}
.ki-slider highlight {{ min-height: 6px; margin: 0; background-color: {fg}; border: none; border-radius: 0; }}
.ki-slider slider {{ min-width: {knob}px; min-height: {knob}px; margin: -{knob_margin}px 0; border: 2px solid {fg}; border-radius: 50%; background-color: {bg}; }}
.ki-stepper > button {{ min-width: {touch}px; }}
",
        body = m.body,
        title = m.body * 5 / 4,
        caption = (m.body * 4 / 5).max(9),
        r = m.gap,
        touch = m.touch,
        gap = m.gap,
        row = m.row,
        pad = m.margin * 2 / 3,
        knob = m.touch / 2,
        knob_margin = m.touch / 4,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offered_font_from_kore_inks_theme() {
        let o = offered_from("{\n  \"reading_font\": \"Bitter\",\n  \"reading_bold\": true\n}");
        assert_eq!(o.font, "Bitter");
        assert!(o.bold);
        let o = offered_from("{ \"reading_font\": null, \"reading_bold\": true }");
        assert_eq!(o.font, "Literata");
        assert!(!o.bold, "bold only comes with an offered font");
        assert_eq!(
            offered_from("{ \"reading_font\": \"x;} *{\" }").font,
            "Literata"
        );
        assert_eq!(offered_from("").font, "Literata");
    }

    #[test]
    fn numbers_and_colors_from_kore_inks_theme() {
        let json = r##"{ "colors": { "background": "#fafafa", "text": "#101010" },
            "px": { "row": 52, "touch": 44, "margin": 24, "gap": 12, "text_body": 17 } }"##;
        let m = Metrics::from_theme(json, Metrics::plain(600, 800));
        assert_eq!(
            m,
            Metrics {
                row: 52,
                touch: 44,
                margin: 24,
                gap: 12,
                body: 17
            }
        );
        assert_eq!(number_text(json, "text").as_deref(), Some("#101010"));
        assert_eq!(number_text(json, "background").as_deref(), Some("#fafafa"));
        assert_eq!(number_text(r#"{"text": "red"}"#, "text"), None);
        let plain = Metrics::plain(600, 800);
        assert_eq!(Metrics::from_theme("{}", plain), plain);
    }
}
