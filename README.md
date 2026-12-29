# Kore Ink Reader

`koreink-reader`, the built-in reader of [Kore Ink](https://github.com/fifthQuark/koreink): a GTK 4 front end in Rust on
CREngine, the book engine KOReader uses, taken unmodified at the commit of a KOReader release. Its design is in Kore
Ink's `docs/07-readers.md` and `docs/17-reader.md`.

Status: version 1 is complete and merged, tagged `v1-canary` together with Kore Ink until it has run on a real device.
The reader opens EPUB books with CREngine, turns pages, and keeps the place, highlights and notes in KOReader's
`.sdr` format, so KOReader can read them. Its menu has Contents, Notes, Search and Go to, and Text, Spacing, Page
and Style, kept for this book or for all books. Version 1 also has:

- Bookmarks, highlights and notes, saved as Markdown when asked.
- Footnotes in a panel, and links with Back to Page.
- Looking up a word by holding it, with `sdcv` in the StarDict dictionaries that Kore Ink manages.
- Sync My Place with your own KOReader Sync or CrossPoint Sync server, every so often and around sleep.
- Book status and an end-of-book prompt.
- Buttons from Kore Ink plugins on selected words, on a word looked up and in More, with the forms, lists and messages
  they answer with, and words they mark.
- Hebrew, with the menus mirrored and pages turned right to left in right-to-left books.
- The font for books that Kore Ink offers in its Settings > Fonts.

How it works, crate by crate and file by file, with where it keeps things: `docs/how-it-works.md`.

## Building

The engine, libunibreak and LunaSVG are git submodules at the commits of the KOReader release named in `engine/RELEASE`,
and are never modified. KOReader's own LunaSVG patches are in `engine/lunasvg-koreader`, and the build applies them to a
copy:

    git submodule update --init
    scripts/ci.sh alpine          # engine check, format, clippy and tests in Alpine 3.24
    scripts/ci.sh debian          # the same in Debian 14

`scripts/ci.sh` needs `podman`. With the libraries in `ci/Containerfile.*` installed, `scripts/check.sh` works directly.
Test books are written by `scripts/make-test-books.py`.

## Installing

There is no package yet. Build with `cargo build --release --locked`, then install `target/release/koreink-reader` in
`/usr/bin`, `data/org.koreink.Reader.desktop` in `/usr/share/applications`, and `locales/he/koreink-reader.ftl` in
`/usr/share/koreink-reader/locales/he/` (English is built in). Kore Ink lists the reader for EPUB books through its
desktop file. Kore Ink's `docs/plans/m5.md` has the same steps for the Boox.

## Icons

The icons in `crates/koreink-reader/icons` are from [Phosphor Icons](https://phosphoricons.com) 2.1.1, bold weight,
under the MIT license (`crates/koreink-reader/icons/LICENSE`), the same set Kore Ink's shell uses. The filled bookmark
is the fill weight.

## License

The files written for this repository are licensed under either of

- Apache License, Version 2.0 (`LICENSE-APACHE` or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license (`LICENSE-MIT` or <https://opensource.org/licenses/MIT>)

at your option.

The engine is under the GNU GPL, version 2 or later (`COPYING` has version 3), and KOReader's LunaSVG patches, which
draw SVG pictures as KOReader does, are under the GNU Affero GPL, version 3, so the finished `koreink-reader` program
is distributed under the GNU Affero General Public License, version 3 (`LICENSE`). The program says so under
More > Kore Ink Reader. The Rust crates built into it keep their own licenses, whose texts are in
`data/licenses/rust-crates.txt` (made by `scripts/licenses.sh`, checked by `scripts/check-licenses.py`); the packages
install it as `/usr/share/doc/koreink-reader/rust-crates.txt`. Nothing from this repository is copied into Kore Ink, which starts the reader
as a separate program.

The license does not cover the name. "Kore Ink" stays with the project; forks should use another name.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion by you, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
