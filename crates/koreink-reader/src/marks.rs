// SPDX-License-Identifier: MIT OR Apache-2.0
//! Bookmarks, highlights and notes, kept as KOReader keeps them: the `annotations` list in the
//! book's settings file (Kore Ink's docs/07, "Highlights, notes and bookmarks"). Every field of an
//! entry is kept as read, so KOReader's own fields survive; only the ones named here are changed.

use sdr::{Key, Table, Value};

/// How a highlight is drawn: KOReader's `drawer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// `lighten`: a colored band behind the words.
    Shaded,
    /// `underscore`.
    Underline,
    /// `strikeout`.
    CrossedOut,
    /// `invert`, which KOReader offers and this reader shows but does not offer.
    Inverted,
}

impl Style {
    /// The styles offered, in the order shown.
    pub const OFFERED: [Style; 3] = [Style::Shaded, Style::Underline, Style::CrossedOut];

    /// KOReader's name.
    pub fn drawer(self) -> &'static str {
        match self {
            Style::Shaded => "lighten",
            Style::Underline => "underscore",
            Style::CrossedOut => "strikeout",
            Style::Inverted => "invert",
        }
    }

    fn from_drawer(d: &str) -> Option<Style> {
        Some(match d {
            "lighten" => Style::Shaded,
            "underscore" => Style::Underline,
            "strikeout" => Style::CrossedOut,
            "invert" => Style::Inverted,
            _ => return None,
        })
    }
}

/// The colors offered, by KOReader's names, in the order shown (docs/design `ReaderSelect`).
/// KOReader has no pink; its purple is drawn in the design's pink.
pub const COLORS: [&str; 5] = ["yellow", "green", "blue", "purple", "gray"];

/// How a color is drawn, as 0xRRGGBB. KOReader's other names are shown too; an unknown name is
/// drawn gray and kept as it is.
pub fn rgb(color: &str) -> u32 {
    match color {
        "yellow" => 0xf6_d5_3a,
        "green" => 0x7e_cf_9a,
        "blue" => 0x86_b8_f2,
        "purple" => 0xf0_a8_ce,
        "red" => 0xf2_8b_82,
        "orange" => 0xf7_b2_67,
        "olive" => 0xc5_d8_6d,
        "cyan" => 0x8e_e3_ef,
        _ => 0xc8_c8_c8,
    }
}

/// One entry of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// Its place in the list, for changing it.
    pub index: usize,
    /// Where it starts: `pos0` for a highlight, `page` for a bookmark.
    pub start: String,
    /// Where a highlight ends. `None` for a bookmark.
    pub end: Option<String>,
    /// The words highlighted.
    pub text: String,
    /// The note written on it, if any.
    pub note: Option<String>,
    /// The chapter it is in, as written when it was made.
    pub chapter: String,
    /// How it is drawn. `None` for a bookmark, and for a style this reader does not know.
    pub style: Option<Style>,
    /// Its color, by KOReader's name.
    pub color: String,
    /// When it was made, as KOReader writes it.
    pub made: String,
}

impl Mark {
    /// True for a bookmark: an entry without `drawer`.
    pub fn is_bookmark(&self) -> bool {
        self.end.is_none()
    }
}

/// The list as read from the settings file, with each entry's fields kept.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    entries: Vec<Table>,
}

fn text(t: &Table, name: &str) -> String {
    t.text(name).unwrap_or_default().to_owned()
}

impl Marks {
    /// The list from a book's settings. Entries that are not tables are left out of the list
    /// and dropped when it is written, as KOReader would.
    pub fn read(settings: &Table) -> Marks {
        let entries = settings
            .table("annotations")
            .map(|a| {
                a.array()
                    .into_iter()
                    .filter_map(|v| match v {
                        Value::Table(t) => Some(t.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        Marks { entries }
    }

    /// Put the list into a book's settings, and tell KOReader to sort it and count its pages
    /// again.
    pub fn write(&self, settings: &mut Table) {
        let mut list = Table::new();
        for (i, e) in self.entries.iter().enumerate() {
            list.set(Key::Number((i + 1) as f64), Value::Table(e.clone()));
        }
        settings.set_field("annotations", Value::Table(list));
        settings.set_field("annotations_externally_modified", Value::Bool(true));
    }

    /// Every entry, in the order kept.
    pub fn all(&self) -> Vec<Mark> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, t)| {
                let drawer = t.text("drawer");
                let start = match drawer {
                    Some(_) => t.text("pos0").or_else(|| t.text("page"))?,
                    None => t.text("page")?,
                };
                let end = drawer.map(|_| t.text("pos1").unwrap_or(start).to_owned());
                Some(Mark {
                    index,
                    start: start.to_owned(),
                    end,
                    text: text(t, "text"),
                    note: t.text("note").filter(|n| !n.is_empty()).map(str::to_owned),
                    chapter: text(t, "chapter"),
                    style: drawer.and_then(Style::from_drawer),
                    color: t.text("color").unwrap_or("gray").to_owned(),
                    made: text(t, "datetime"),
                })
            })
            .collect()
    }

    /// Add a bookmark at `place`, the start of the page shown.
    pub fn add_bookmark(&mut self, place: &str, page_number: usize, chapter: &str, now: &str) {
        let mut t = Table::new();
        t.set_field("chapter", Value::text(chapter));
        t.set_field("datetime", Value::text(now));
        t.set_field("page", Value::text(place));
        t.set_field("pageno", Value::Number(page_number as f64));
        self.entries.push(t);
    }

    /// Add a highlight; returns its index.
    #[allow(clippy::too_many_arguments)]
    pub fn add_highlight(
        &mut self,
        start: &str,
        end: &str,
        words: &str,
        style: Style,
        color: &str,
        page_number: usize,
        chapter: &str,
        now: &str,
    ) -> usize {
        let mut t = Table::new();
        t.set_field("chapter", Value::text(chapter));
        t.set_field("color", Value::text(color));
        t.set_field("datetime", Value::text(now));
        t.set_field("drawer", Value::text(style.drawer()));
        t.set_field("page", Value::text(start));
        t.set_field("pageno", Value::Number(page_number as f64));
        t.set_field("pos0", Value::text(start));
        t.set_field("pos1", Value::text(end));
        t.set_field("text", Value::text(words));
        self.entries.push(t);
        self.entries.len() - 1
    }

    /// Write or clear the note on an entry.
    pub fn set_note(&mut self, index: usize, note: Option<&str>, now: &str) {
        if let Some(t) = self.entries.get_mut(index) {
            let note = note.map(str::trim).filter(|n| !n.is_empty());
            t.set_field("note", note.map_or(Value::Nil, Value::text));
            t.set_field("datetime_updated", Value::text(now));
        }
    }

    /// Change how a highlight looks.
    pub fn set_look(&mut self, index: usize, style: Style, color: &str, now: &str) {
        if let Some(t) = self.entries.get_mut(index)
            && t.text("drawer").is_some()
        {
            t.set_field("drawer", Value::text(style.drawer()));
            t.set_field("color", Value::text(color));
            t.set_field("datetime_updated", Value::text(now));
        }
    }

    /// Remove an entry.
    pub fn remove(&mut self, index: usize) {
        if index < self.entries.len() {
            self.entries.remove(index);
        }
    }
}

/// Now, as KOReader writes it: `2026-12-24 10:42:07`, local time.
pub fn now() -> String {
    gtk4::glib::DateTime::now_local()
        .and_then(|d| d.format("%Y-%m-%d %H:%M:%S"))
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// The notes as a Markdown file: the title, then each entry with its page and chapter. `pages`
/// gives each entry's page from 1 as the book is laid out now.
pub fn as_markdown(title: &str, marks: &[(Mark, usize)], words: &MarkdownWords) -> String {
    let mut out = format!("# {}\n", title.trim());
    for (m, page) in marks {
        out.push('\n');
        let at = (words.page)(*page);
        let head = if m.chapter.is_empty() {
            at
        } else {
            format!("{at}, {}", m.chapter)
        };
        out.push_str(&format!("## {head}\n\n"));
        if m.is_bookmark() {
            out.push_str(&format!("{}\n", words.bookmark));
        } else {
            for line in m.text.lines() {
                out.push_str(&format!("> {line}\n"));
            }
        }
        if let Some(n) = &m.note {
            out.push_str(&format!("\n{n}\n"));
        }
    }
    out
}

/// The words a Markdown file uses, in the person's language.
pub struct MarkdownWords<'a> {
    /// "Page 12".
    pub page: &'a dyn Fn(usize) -> String,
    /// "Bookmark".
    pub bookmark: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koreader_entry() -> Table {
        // A highlight as KOReader writes it, with fields this reader does not use.
        let mut t = Table::new();
        t.set_field("chapter", Value::text("Chapter 2"));
        t.set_field("color", Value::text("olive"));
        t.set_field("datetime", Value::text("2026-11-02 21:04:11"));
        t.set_field("drawer", Value::text("invert"));
        t.set_field(
            "page",
            Value::text("/body/DocFragment[2]/body/p[3]/text().4"),
        );
        t.set_field("pageno", Value::Number(7.0));
        t.set_field(
            "pos0",
            Value::text("/body/DocFragment[2]/body/p[3]/text().4"),
        );
        t.set_field(
            "pos1",
            Value::text("/body/DocFragment[2]/body/p[3]/text().19"),
        );
        t.set_field("text", Value::text("a few words here"));
        t.set_field("koreader_only", Value::text("kept"));
        t
    }

    #[test]
    fn koreader_entries_are_read_and_kept() {
        let mut settings = Table::new();
        let mut list = Table::new();
        list.set(Key::Number(1.0), Value::Table(koreader_entry()));
        list.set(Key::Number(2.0), Value::text("not an entry"));
        settings.set_field("annotations", Value::Table(list));
        let mut marks = Marks::read(&settings);
        let all = marks.all();
        assert_eq!(all.len(), 1);
        let h = &all[0];
        assert_eq!(h.style, Some(Style::Inverted));
        assert_eq!(h.color, "olive");
        assert_eq!(h.text, "a few words here");
        assert_eq!(
            h.end.as_deref(),
            Some("/body/DocFragment[2]/body/p[3]/text().19")
        );
        assert!(!h.is_bookmark());

        // A note and a new look change only those fields.
        marks.set_note(
            0,
            Some("  compare with chapter one "),
            "2026-12-24 10:00:00",
        );
        marks.set_look(0, Style::Underline, "yellow", "2026-12-24 10:00:01");
        marks.write(&mut settings);
        let list = settings
            .table("annotations")
            .map(Table::array)
            .unwrap_or_default();
        let Some(Value::Table(e)) = list.first() else {
            panic!("an entry")
        };
        assert_eq!(e.text("koreader_only"), Some("kept"));
        assert_eq!(e.text("note"), Some("compare with chapter one"));
        assert_eq!(e.text("drawer"), Some("underscore"));
        assert_eq!(e.text("color"), Some("yellow"));
        assert_eq!(e.text("datetime"), Some("2026-11-02 21:04:11"));
        assert_eq!(e.text("datetime_updated"), Some("2026-12-24 10:00:01"));
        assert_eq!(
            settings.field("annotations_externally_modified"),
            Some(&Value::Bool(true))
        );
        // An empty note clears it.
        marks.set_note(0, Some(" "), "now");
        assert_eq!(marks.all()[0].note, None);
    }

    #[test]
    fn bookmarks_and_highlights_are_added_and_removed() {
        let mut m = Marks::default();
        m.add_bookmark(
            "/body/DocFragment[3]/body/p[1]/text().0",
            12,
            "The Key",
            "t",
        );
        let i = m.add_highlight(
            "/a.1",
            "/a.9",
            "the tide",
            Style::Shaded,
            "yellow",
            44,
            "Slow Water",
            "t",
        );
        let all = m.all();
        assert!(all[0].is_bookmark());
        assert_eq!(all[0].start, "/body/DocFragment[3]/body/p[1]/text().0");
        assert_eq!(all[1].index, i);
        assert_eq!(all[1].style, Some(Style::Shaded));
        // A bookmark has no look to change.
        m.set_look(0, Style::Underline, "blue", "t");
        assert!(m.all()[0].style.is_none());
        m.remove(0);
        assert_eq!(m.all().len(), 1);
        assert_eq!(m.all()[0].text, "the tide");
        m.remove(5);
        assert_eq!(m.all().len(), 1);
    }

    #[test]
    fn notes_save_as_markdown() {
        let mut m = Marks::default();
        m.add_bookmark("/b", 12, "The Key", "t");
        let i = m.add_highlight(
            "/a",
            "/z",
            "the tide book",
            Style::Shaded,
            "gray",
            44,
            "",
            "t",
        );
        m.set_note(i, Some("only early"), "t");
        let page = |p: usize| format!("Page {p}");
        let words = MarkdownWords {
            page: &page,
            bookmark: "Bookmark".to_owned(),
        };
        let all: Vec<(Mark, usize)> = m.all().into_iter().zip([12, 44]).collect();
        let md = as_markdown("The Harbor Clock", &all, &words);
        assert_eq!(
            md,
            "# The Harbor Clock\n\n## Page 12, The Key\n\nBookmark\n\n## Page 44\n\n> the tide book\n\nonly early\n"
        );
    }
}
