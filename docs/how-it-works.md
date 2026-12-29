# How Kore Ink Reader works

Kore Ink Reader is one program, `koreink-reader BOOK`, that shows one book. It is a GTK 4 window in Rust drawn around
CREngine, the book engine KOReader uses, taken unmodified. The design is in Kore Ink's `docs/07-readers.md` and
`docs/17-reader.md`; this page is the map of the code.

## The three crates

| Crate | What it is |
|---|---|
| `crates/cre-sys` | The engine, built from `engine/crengine` by `build.rs` with KOReader's settings (`cpp/crsetup.h`), and a small C layer (`cpp/cre.cpp`) with safe Rust types around it: open, lay out, draw a page into a pixel buffer, positions, contents, search, selection, links |
| `crates/sdr` | KOReader's book settings file, `metadata.<ext>.lua` in `<book>.sdr/`: a strict reader for the Lua KOReader writes, and a writer that writes it the way KOReader does, so both read each other's notes |
| `crates/koreink-reader` | The program: the window, the page, the menu and its pages, notes, dictionaries, sync |

## The engine

`engine/` holds the engine and what it is built with, as git submodules at the commits of the KOReader release named
in `engine/RELEASE`, never changed (`scripts/check-engine.sh` checks):

- `engine/crengine`: CREngine.
- `engine/libunibreak`: line breaking, at KOReader's version, because the distributions' differ and pages must break
  as they do in KOReader.
- `engine/lunasvg` and `engine/lunasvg-koreader`: LunaSVG, which draws SVG pictures, such as covers that books wrap in
  an `<svg>`, with KOReader's own patches and extra sources. `build.rs` applies the patches to a copy in the build
  folder, as KOReader's build does.

The other libraries (FreeType, HarfBuzz, FriBiDi, libpng, libjpeg, libwebp, giflib, zlib, zstd, xxhash, utf8proc) come
from the system. A missing one stops the build, rather than leaving a feature out quietly.

There is one engine in a program at a time, and it is used from the GTK main thread only.

## How a page gets to the screen

1. `main.rs` reads the options (`BOOK`, `--dark`, `--light`), makes the window and the `Reader`, which holds
   everything about the open book.
2. The first time the window has a size, `Book::open` (`book.rs`) opens the book in the engine at that size, with
   the settings for all books from `reader.conf` and this book's own from its notes, and goes to the saved place.
3. The drawing area's draw function asks the engine for the page as pixels and paints them. The page is drawn in
   color; Kore Ink maps it to the panel.
4. A tap or a page key turns the page: the engine moves, `control.rs` tells Kore Ink a page was turned (so it does a
   clean page-turn refresh), the page is drawn, and the place is saved two seconds after the turns stop.

## The files in `crates/koreink-reader/src`

| File | What it does |
|---|---|
| `main.rs` | Options, the window, the `Reader`, touch and keys, opening and saving |
| `book.rs` | One open book: the engine view, the page as pixels, positions, its notes file |
| `settings.rs` | How the page looks (Text, Spacing, Page, Style), for this book or all books, in KOReader's units |
| `menu.rs` | The menu: Contents, Notes, Search, Go to, and the Text, Spacing, Page and Style tabs |
| `marks.rs`, `marks_ui.rs` | Bookmarks, highlights and notes, kept as KOReader keeps them, and selecting text |
| `links_ui.rs` | Footnotes in a panel, links to other places with Back to Page, web links |
| `dict.rs`, `dict_ui.rs` | Looking up a held word with `sdcv` in the StarDict dictionaries Kore Ink manages |
| `plugins.rs`, `plugins_ui.rs` | Plugins that work with the open book: running them with Kore Ink's `koreink-plugin`, telling them only what they may see, their buttons, and the panels and forms they answer with |
| `status_ui.rs` | The book's status, and the question at the end of the book |
| `sync.rs`, `sync_ui.rs` | Sync My Place: the account, the KOReader Sync protocol, when the place is sent and fetched |
| `sleep.rs` | Around sleep: saving and sending the place before the device sleeps, fetching after it wakes |
| `control.rs` | Telling Kore Ink which book is open and when a page was turned, through its control socket |
| `style.rs` | The look of the reader's own panels: Kore Ink's theme when it is there, plain black and white without |
| `text.rs` | Words for people, from `locales/<lang>/koreink-reader.ftl` |
| `parts.rs` | Small building blocks for the menu's pages |

## Where things are kept

| What | Where |
|---|---|
| Settings for all books | `~/.config/koreink/reader.conf` |
| Each book's place, settings, highlights and notes | KOReader's `.sdr` format, in `~/.local/share/koreink-reader/notes/`, and beside the book when Kore Ink's sync shares them with KOReader |
| The sync account, shared with Kore Ink's Settings > Accounts | `~/.config/koreink/reader-sync.conf`; only the key, never the password |
| Dark mode | Read from Kore Ink's `~/.config/koreink/shell.toml` |
| The look | Kore Ink's theme in `~/.cache/koreink/koreink.css` |
| Dictionaries | `~/.local/share/stardict/dic`, managed by Kore Ink |

## With Kore Ink, and without it

The reader is an ordinary app: Kore Ink starts it from `data/org.koreink.Reader.desktop` as the default reader for
EPUB. With Kore Ink running it also:

- says which book is open and when a page turns, on Kore Ink's control socket (`$XDG_RUNTIME_DIR/koreink.sock`);
- uses Kore Ink's theme, dark mode, book fonts and dictionaries;
- shares the sync account and its settings with Settings > Accounts, and Kore Ink's sync reads the reader's notes.

Without Kore Ink, on any Linux desktop, it reads books, keeps notes and syncs the same way; only the parts above are
missing.

## Sync My Place

The place in each book is sent to the person's own server, one that speaks KOReader Sync or CrossPoint Sync; there is
no built-in server. A book is known by KOReader's partial MD5 of its file and a place by the engine's XPointer, so a
place saved in KOReader opens here and back. The place is fetched when a book opens, sent a while after page turns
stop and when the book closes, both every so often while the book is open, and around sleep (`sleep.rs`). A place
from another device is offered, never jumped to.

## Testing

- `cargo test` runs the tests, including the engine test (`crates/cre-sys/tests/engine.rs`) on the small books in
  `tests/books`, which `scripts/make-test-books.py` writes.
- `scripts/check.sh` runs the engine check, format, clippy and tests; `scripts/ci.sh alpine` and `scripts/ci.sh debian`
  run it in the containers CI uses.
- `--press NAME` and `--type NAME=TEXT` press buttons and type into fields by name after the book opens, for pictures
  and tests of the menus.
