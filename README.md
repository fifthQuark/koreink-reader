# Kore Ink Reader

`koreink-reader`, the built-in reader of [Kore Ink](https://github.com/fifthQuark/koreink): a GTK 4 front end in Rust on
CREngine, the book engine KOReader uses, taken unmodified at the commit of a KOReader release. Its design is in Kore
Ink's `docs/07-readers.md` and `docs/17-reader.md`.

Status: milestone M4R. The reader opens EPUB and other books with CREngine, turns pages, keeps the place in KOReader's
notes format, and has its menu: Contents, Notes, Search, Go to and the slider at the top; Text, Spacing, Page and Style
at the bottom, kept for this book or all books; More with Sync My Place. Holding a word selects it, for a highlight, a
note, Copy or Search, and pages can be bookmarked; these are kept in KOReader's `annotations` list. Holding a word looks it up with `sdcv` in the StarDict dictionaries Kore Ink manages. Page pictures are still to come. Footnotes open in a panel; other links go to their place, with Back.

## Building

The engine and libunibreak are git submodules at the commits of the KOReader release named in `engine/RELEASE`, and are
never modified:

    git submodule update --init
    scripts/ci.sh alpine          # engine check, format, clippy and tests in Alpine 3.24
    scripts/ci.sh debian          # the same in Debian 14

`scripts/ci.sh` needs `podman`. With the libraries in `ci/Containerfile.*` installed, `scripts/check.sh` works directly.
Test books are written by `scripts/make-test-books.py`.

## Icons

The icons in `crates/koreink-reader/icons` are from [Phosphor Icons](https://phosphoricons.com) 2.1.1, bold weight,
under the MIT license (`crates/koreink-reader/icons/LICENSE`), the same set Kore Ink's shell uses. The filled bookmark
is the fill weight.

## License

The files written for this repository are licensed under either of

- Apache License, Version 2.0 (`LICENSE-APACHE` or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license (`LICENSE-MIT` or <https://opensource.org/licenses/MIT>)

at your option.

The engine is under the GNU GPL, so the finished `koreink-reader` program is distributed under the GNU General Public
License, version 3 or later (`COPYING`). Nothing from this repository is copied into Kore Ink, which starts the reader
as a separate program.

The license does not cover the name. "Kore Ink" stays with the project; forks should use another name.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion by you, as defined in the
Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
