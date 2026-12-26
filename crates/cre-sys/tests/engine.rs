// SPDX-License-Identifier: MIT OR Apache-2.0
//! The engine opens a book, turns pages, draws in color, and finds saved positions again at
//! another font size (Kore Ink's docs/07, "Checked in December 2026", repeated here).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use cre_sys::{Engine, Link, Selection, View, prop};

fn book() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/books/plain.epub")
}

/// A font from the system: `KOREINK_TEST_FONT`, or DejaVu Sans where the distribution puts it.
fn font() -> PathBuf {
    if let Some(p) = std::env::var_os("KOREINK_TEST_FONT") {
        return p.into();
    }
    for p in [
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ] {
        if Path::new(p).is_file() {
            return p.into();
        }
    }
    panic!("no test font: install DejaVu Sans or set KOREINK_TEST_FONT");
}

#[test]
fn one_engine_opens_pages_draws_and_keeps_positions() {
    let mut engine = Engine::new().unwrap();
    assert!(Engine::new().is_err(), "only one engine at a time");
    engine.add_font(&font()).unwrap();
    assert!(engine.font_count() >= 1);
    assert!(engine.latest_dom_version() >= 20_200_223);

    let faces = engine.font_faces();
    assert!(faces.iter().any(|f| f == "DejaVu Sans"), "{faces:?}");
    engine.set_gamma_index(15).unwrap();

    let mut view = engine.view(600, 800).unwrap();
    view.set_string(prop::FONT_FACE, "DejaVu Sans").unwrap();
    view.set_int(prop::FONT_SIZE, 22).unwrap();
    view.set_css(cre_sys::EPUB_CSS).unwrap();
    view.open(&book()).unwrap();
    assert_eq!(view.title(), "The Harbor Clock");
    assert_eq!(view.language(), "en");
    assert_eq!(view.authors(), "Test Author");
    let pages = view.page_count();
    assert!(pages >= 5, "{pages} pages");
    assert!(view.page_text().contains("Chapter 1"));

    // Turning pages.
    view.turn(1).unwrap();
    assert_eq!(view.page(), 1);
    view.go_to_page(pages - 1).unwrap();
    assert_eq!(view.page(), pages - 1);
    assert!(view.page_text().contains("Marker5"));
    // The chapter the page is in, from the contents.
    assert_eq!(view.chapter().as_deref(), Some("Chapter 5"));
    view.go_to_page(0).unwrap();
    assert_eq!(view.chapter().as_deref(), Some("Chapter 1"));

    // The contents, with each chapter's page, and finding its place again.
    let toc = view.toc();
    assert_eq!(toc.len(), 5, "{toc:?}");
    assert_eq!(toc[0].title, "Chapter 1");
    assert_eq!((toc[0].level, toc[0].page), (1, 0));
    assert!(toc.windows(2).all(|w| w[0].page <= w[1].page), "{toc:?}");
    assert_eq!(view.page_of(&toc[4].place), Some(toc[4].page));
    view.go_to_position(&toc[4].place).unwrap();
    assert_eq!(view.chapter().as_deref(), Some("Chapter 5"));

    // Searching the whole book, ignoring case.
    let found = view.find("marker5", 10, true);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].page, toc[4].page.max(found[0].page));
    assert!(found[0].words.contains("Marker5"), "{found:?}");
    assert_eq!(view.page_of(&found[0].place), Some(found[0].page));
    assert!(view.find("no such words anywhere", 10, true).is_empty());
    assert!(view.find("", 10, true).is_empty());

    // Drawing: dark text on a light page, every pixel opaque.
    let mut pixels = vec![0u32; 600 * 800];
    view.go_to_page(0).unwrap();
    view.draw(&mut pixels).unwrap();
    assert!(pixels.iter().all(|p| p >> 24 == 0xff));
    let dark = pixels.iter().filter(|p| (*p & 0xff) < 0x40).count();
    let light = pixels.iter().filter(|p| (*p & 0xff) > 0xc0).count();
    assert!(dark > 1000 && light > dark, "dark {dark}, light {light}");
    assert!(
        view.draw(&mut [0u32; 10]).is_err(),
        "too small a buffer is refused"
    );

    // Colors come through as set (docs/07: draw in 32-bit color).
    view.set_int(prop::PAGE_COLOR, 0x00ff_eedd).unwrap();
    view.draw(&mut pixels).unwrap();
    assert_eq!(pixels[0], 0xffff_eedd);

    // A position saved at one size points at the same words at another.
    view.go_to_page(pages / 2).unwrap();
    let words = view.page_text();
    let first = words
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    let saved = view.position().unwrap();
    assert!(saved.starts_with("/body/DocFragment["), "{saved}");
    view.set_int(prop::FONT_SIZE, 30).unwrap();
    assert!(view.page_count() > pages, "bigger text, more pages");
    view.go_to_position(&saved).unwrap();
    let again = view.page_text();
    assert!(
        again.contains(&first),
        "{first:?} not on the page found again: {again:?}"
    );
    assert!(view.go_to_position("/body/nothing[99]").is_err());

    // Selecting words by pointing at them, and the boxes they cover on the page.
    view.go_to_page(1).unwrap();
    let pages_text = view.page_text();
    let word = view
        .select((300, 400), (300, 400))
        .unwrap_or_else(|| panic!("a word in the middle of the page"));
    assert!(
        !word.text.is_empty() && !word.text.contains(' '),
        "{word:?}"
    );
    assert!(pages_text.contains(&word.text), "{word:?}");
    let span = view
        .select((300, 400), (100, 200))
        .unwrap_or_else(|| panic!("words from lower to higher"));
    assert!(span.text.split(' ').count() > 3, "{span:?}");
    assert!(
        span.text.ends_with(&word.text),
        "{span:?} ends with {word:?}"
    );
    assert_eq!(
        view.compare(&span.start, &span.end),
        std::cmp::Ordering::Less
    );
    assert_eq!(
        view.compare(&span.end, &span.start),
        std::cmp::Ordering::Greater
    );
    assert_eq!(view.text_between(&span.start, &span.end), span.text);
    assert_eq!(
        view.text_between(&span.end, &span.start),
        span.text,
        "either order"
    );
    let longer = view
        .grow(&word, 2)
        .unwrap_or_else(|| panic!("two more words"));
    assert_eq!(longer.text.split(' ').count(), 3, "{longer:?}");
    let back = view
        .grow(&longer, -1)
        .unwrap_or_else(|| panic!("one word back"));
    assert_eq!(back.text.split(' ').count(), 2, "{back:?}");
    assert!(
        view.grow(&word, -1).is_none(),
        "never shorter than the first word"
    );
    let sentence = view
        .grow(&word, 0)
        .unwrap_or_else(|| panic!("to the sentence end"));
    assert!(sentence.text.len() > word.text.len(), "{sentence:?}");
    let boxes = view.boxes(&span.start, &span.end);
    assert!(boxes.len() >= 2, "more than one line: {boxes:?}");
    assert!(
        boxes
            .iter()
            .any(|b| b.x <= 300 && 300 <= b.x + b.width && b.y <= 400 && 400 <= b.y + b.height),
        "the boxes cover the point: {boxes:?}"
    );
    view.go_to_page(3).unwrap();
    assert!(
        view.boxes(&span.start, &span.end).is_empty(),
        "not on this page"
    );

    // Links: a footnote with its words, a place in the book, and a web page.
    let links = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/books/links.epub");
    view.open(&links).unwrap();
    view.go_to_page(0).unwrap();
    let box_of = |view: &mut View, words: &str| {
        let found = view.find(words, 1, true);
        let start = found[0].place.clone();
        let one = Selection {
            start: start.clone(),
            end: start.clone(),
            text: String::new(),
        };
        let end = view
            .grow(&one, 1)
            .map(|s| s.end)
            .unwrap_or_else(|| start.clone());
        view.boxes(&start, &end)[0]
    };
    // The call "1" follows "tide" with no space: its box starts where that word's ends.
    let call = box_of(&mut view, "1 into");
    let note = view.link_at(call.x + 2, call.y + call.height / 2);
    match note {
        Some(Link::Note { text, .. }) => {
            assert_eq!(text, "Twice a day, except in the long summer.")
        }
        other => panic!("a footnote: {other:?}"),
    }
    let chapter = box_of(&mut view, "second chapter");
    match view.link_at(chapter.x + 3, chapter.y + chapter.height / 2) {
        Some(Link::Place(place)) => {
            view.go_to_position(&place).unwrap();
            assert!(view.page_text().contains("Marker2"), "{}", view.page_text());
        }
        other => panic!("a place in the book: {other:?}"),
    }
    view.go_to_page(0).unwrap();
    let web = box_of(&mut view, "web page");
    assert_eq!(
        view.link_at(web.x + 3, web.y + web.height / 2),
        Some(Link::Web("https://example.org/tides".to_owned()))
    );
    assert_eq!(view.link_at(5, 5), None, "no link in the margin");

    // Cover pages: a picture wrapped in an <svg>, as Calibre and Sigil write covers, is drawn
    // (by LunaSVG) as well as a plain <img>. Both pictures are black.
    view.open(&book().with_file_name("covers.epub")).unwrap();
    let mut pixels = vec![0u32; 600 * 800];
    for page in [0, 1] {
        view.go_to_page(page).unwrap();
        view.draw(&mut pixels).unwrap();
        let dark = pixels.iter().filter(|p| (*p & 0xff) < 0x40).count();
        assert!(
            dark > pixels.len() / 3,
            "page {page}: only {dark} dark pixels, so the cover was not drawn"
        );
    }

    // A file that is not a book fails cleanly.
    assert!(view.open(Path::new("/nonexistent/book.epub")).is_err());
}
