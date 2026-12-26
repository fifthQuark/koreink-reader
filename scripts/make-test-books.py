#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Writes the small test books in tests/books/. The text is written for these tests and is CC0.

    python3 scripts/make-test-books.py
"""
import pathlib
import struct
import zipfile
import zlib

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


def hebrew() -> None:
    """A Hebrew book of three pages or more, read from right to left."""
    words = "השעון שמעל משרד הנמל טעה כבר אחת עשרה שנים ואיש בעיר לא רצה לשמוע על תיקונו".split()
    paras = "\n".join(
        f"<p>שורה {n}. " + " ".join(words[(n + i) % len(words)] for i in range(70)) + ".</p>"
        for n in range(1, 25))
    one = f"""<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="he" dir="rtl"><head><title>פרק א</title></head>
<body><h1>פרק א</h1>
{paras}
</body></html>
"""
    opf = """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>שעון הנמל</dc:title><dc:creator>Test Author</dc:creator>
<dc:language>he</dc:language><dc:identifier id="id">koreink-reader-test-hebrew</dc:identifier>
</metadata>
<manifest><item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/></manifest>
<spine page-progression-direction="rtl"><itemref idref="c1"/></spine>
</package>
"""
    container = """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>
"""
    with zipfile.ZipFile(ROOT / "hebrew.epub", "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype", (2026, 1, 1, 0, 0, 0)), "application/epub+zip",
                   compress_type=zipfile.ZIP_STORED)
        files = {"META-INF/container.xml": container, "OEBPS/content.opf": opf,
                 "OEBPS/c1.xhtml": one}
        for name, text in files.items():
            z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), text,
                       compress_type=zipfile.ZIP_DEFLATED)


def png(width: int, height: int, gray: int) -> bytes:
    """A gray PNG of one shade."""
    def chunk(kind: bytes, data: bytes) -> bytes:
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff))
    rows = b"".join(b"\0" + bytes([gray]) * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def covers() -> None:
    """A cover page as Calibre and Sigil write it, a picture wrapped in an <svg>, then one as a
    plain <img>. Both pictures are black, so a drawn page is mostly dark."""
    svg_page = """<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en"><head><title>Cover</title>
<style type="text/css">body { margin: 0; padding: 0; text-align: center; }</style></head>
<body><div>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" version="1.1"
 width="100%" height="100%" viewBox="0 0 300 400" preserveAspectRatio="xMidYMid meet">
<image width="300" height="400" xlink:href="cover.png"/>
</svg>
</div></body></html>
"""
    img_page = """<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en"><head><title>Picture</title></head>
<body><div><img src="cover.png" alt="" style="width: 100%"/></div></body></html>
"""
    opf = """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>Covers</dc:title><dc:creator>Test Author</dc:creator>
<dc:language>en</dc:language><dc:identifier id="id">koreink-reader-test-covers</dc:identifier>
<meta name="cover" content="cover-image"/>
</metadata>
<manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
<item id="cover-image" href="cover.png" media-type="image/png"/>
<item id="titlepage" href="titlepage.xhtml" media-type="application/xhtml+xml"/>
<item id="picture" href="picture.xhtml" media-type="application/xhtml+xml"/>
<item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine toc="ncx"><itemref idref="titlepage"/><itemref idref="picture"/><itemref idref="c1"/></spine>
</package>
"""
    ncx = """<?xml version="1.0" encoding="utf-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
<head><meta name="dtb:uid" content="koreink-reader-test-covers"/></head>
<docTitle><text>Covers</text></docTitle>
<navMap><navPoint id="n1" playOrder="1"><navLabel><text>Chapter 1</text></navLabel>
<content src="c1.xhtml"/></navPoint></navMap>
</ncx>
"""
    container = """<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>
"""
    out = ROOT / "covers.epub"
    with zipfile.ZipFile(out, "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype", (2026, 1, 1, 0, 0, 0)), "application/epub+zip",
                   compress_type=zipfile.ZIP_STORED)
        files = {"META-INF/container.xml": container, "OEBPS/content.opf": opf,
                 "OEBPS/toc.ncx": ncx, "OEBPS/titlepage.xhtml": svg_page,
                 "OEBPS/picture.xhtml": img_page, "OEBPS/c1.xhtml": chapter(1),
                 "OEBPS/cover.png": png(300, 400, 0)}
        for name, data in files.items():
            z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data,
                       compress_type=zipfile.ZIP_DEFLATED)


def stardict(folder: str, name: str, kind: str, entries: dict) -> None:
    """A tiny StarDict dictionary in tests/dict/<folder>: .ifo, .idx and .dict, written here."""
    out = ROOT.parent / "dict" / folder
    out.mkdir(parents=True, exist_ok=True)
    # StarDict sorts by ASCII case-folded bytes, then by bytes.
    words = sorted(entries, key=lambda w: (w.encode().lower(), w.encode()))
    data = b""
    index = b""
    for w in words:
        body = entries[w].encode()
        index += w.encode() + b"\0" + len(data).to_bytes(4, "big") + len(body).to_bytes(4, "big")
        data += body
    (out / f"{folder}.dict").write_bytes(data)
    (out / f"{folder}.idx").write_bytes(index)
    (out / f"{folder}.ifo").write_text(
        "StarDict's dict ifo file\nversion=2.4.2\n"
        f"bookname={name}\nwordcount={len(words)}\nidxfilesize={len(index)}\n"
        f"sametypesequence={kind}\ndescription=Written for Kore Ink Reader's tests. CC0.\n")


def dictionaries() -> None:
    stardict("sea-words", "Sea Words", "m", {
        "quay": "noun. A hard edge beside the water where boats tie up, load and unload.\nSaid like \"key\".",
        "tide": "noun. The rise and fall of the sea, twice a day.",
        "keeper": "noun. Someone who looks after a place, such as a lighthouse.",
    })
    stardict("harbor-terms", "Harbor Terms", "h", {
        "quay": "<b>quay</b> <i>(n.)</i><br>A landing place built along the water.",
        "gull": "<b>gull</b><br>A sea bird &amp; a loud one.",
    })
    stardict("hebrew-words", "Hebrew Words", "m", {
        "ספר": "שם עצם. דפים כתובים הכרוכים יחד.",
        "ים": "שם עצם. מים מלוחים רבים.",
    })


if __name__ == "__main__":
    ROOT.mkdir(parents=True, exist_ok=True)
    plain()
    links()
    hebrew()
    covers()
    dictionaries()
