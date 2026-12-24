#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Writes the small test books in tests/books/. The text is written for these tests and is CC0.

    python3 scripts/make-test-books.py
"""
import pathlib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent / "tests" / "books"

WORDS = ("the harbor clock rang over quiet water while gulls turned above the old stone wall "
         "and the keeper wrote each tide into a narrow book of ruled pages").split()


def paragraph(chapter: int, n: int) -> str:
    words = [WORDS[(chapter * 7 + n * 3 + i) % len(WORDS)] for i in range(60)]
    words[0] = words[0].capitalize()
    return f"<p id=\"c{chapter}p{n}\">Chapter {chapter} line {n}. " + " ".join(words) + ".</p>"


def chapter(c: int) -> str:
    body = "\n".join(paragraph(c, n) for n in range(1, 13))
    return f"""<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en"><head><title>Chapter {c}</title></head>
<body><h1>Chapter {c}</h1>
{body}
<p>Marker{c} ends chapter {c}.</p>
</body></html>
"""


def plain() -> None:
    chapters = 5
    manifest = "\n".join(
        f'<item id="c{c}" href="c{c}.xhtml" media-type="application/xhtml+xml"/>'
        for c in range(1, chapters + 1))
    spine = "\n".join(f'<itemref idref="c{c}"/>' for c in range(1, chapters + 1))
    nav = "\n".join(
        f'<navPoint id="n{c}" playOrder="{c}"><navLabel><text>Chapter {c}</text></navLabel>'
        f'<content src="c{c}.xhtml"/></navPoint>' for c in range(1, chapters + 1))
    opf = f"""<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>The Harbor Clock</dc:title><dc:creator>Test Author</dc:creator>
<dc:language>en</dc:language><dc:identifier id="id">koreink-reader-test-plain</dc:identifier>
</metadata>
<manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
{manifest}
</manifest>
<spine toc="ncx">
{spine}
</spine>
</package>
"""
    ncx = f"""<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
<head><meta name="dtb:uid" content="koreink-reader-test-plain"/></head>
<docTitle><text>The Harbor Clock</text></docTitle>
<navMap>
{nav}
</navMap>
</ncx>
"""
    container = """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>
"""
    out = ROOT / "plain.epub"
    with zipfile.ZipFile(out, "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype", (2026, 1, 1, 0, 0, 0)), "application/epub+zip",
                   compress_type=zipfile.ZIP_STORED)
        files = {"META-INF/container.xml": container, "OEBPS/content.opf": opf,
                 "OEBPS/toc.ncx": ncx}
        files.update({f"OEBPS/c{c}.xhtml": chapter(c) for c in range(1, chapters + 1)})
        for name, text in files.items():
            z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), text,
                       compress_type=zipfile.ZIP_DEFLATED)


def links() -> None:
    """A two-chapter book with a footnote, a link to the next chapter and a link to a web page."""
    one = """<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="en">
<head><title>One</title></head>
<body><h1>One</h1>
<p>The keeper wrote each tide<a id="r1" href="#fn1" epub:type="noteref">1</a> into a narrow book.</p>
<p>The rest is in <a href="c2.xhtml#start">the second chapter</a>, and the tides are on
<a href="https://example.org/tides">a web page</a>.</p>
<aside id="fn1" epub:type="footnote"><p>Twice a day, except in the long summer.</p></aside>
</body></html>
"""
    two = """<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en"><head><title>Two</title></head>
<body><h1 id="start">Two</h1><p>Marker2 starts the second chapter.</p></body></html>
"""
    opf = """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>Tide Notes</dc:title><dc:creator>Test Author</dc:creator>
<dc:language>en</dc:language><dc:identifier id="id">koreink-reader-test-links</dc:identifier>
</metadata>
<manifest>
<item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/>
<item id="c2" href="c2.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>
"""
    container = """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>
"""
    with zipfile.ZipFile(ROOT / "links.epub", "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype", (2026, 1, 1, 0, 0, 0)), "application/epub+zip",
                   compress_type=zipfile.ZIP_STORED)
        files = {"META-INF/container.xml": container, "OEBPS/content.opf": opf,
                 "OEBPS/c1.xhtml": one, "OEBPS/c2.xhtml": two}
        for name, text in files.items():
            z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), text,
                       compress_type=zipfile.ZIP_DEFLATED)


if __name__ == "__main__":
    ROOT.mkdir(parents=True, exist_ok=True)
    plain()
    links()
