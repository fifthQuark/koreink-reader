// SPDX-License-Identifier: MIT OR Apache-2.0
// Plain C functions around the engine (docs/07, "Between them"). Every call that reaches the
// engine is inside try/catch, because a C++ exception must never cross into Rust. Strings go out
// as UTF-8 that the caller frees with cre_free.

#include <cstdint>
#include <cstdlib>
#include <cstring>

#include "crengine.h"
#include "lvdocview.h"
#include "lvdocviewprops.h"

extern const int gDOMVersionCurrent;

extern "C" {

struct cre_view {
    LVDocView *view;
};

static char *dup8(const lString8 &s) {
    char *out = static_cast<char *>(std::malloc(s.length() + 1));
    if (out) {
        std::memcpy(out, s.c_str(), s.length());
        out[s.length()] = 0;
    }
    return out;
}

static char *dup32(const lString32 &s) { return dup8(UnicodeToUtf8(s)); }

void cre_free(char *s) { std::free(s); }

int cre_latest_dom_version(void) { return gDOMVersionCurrent; }

int cre_init(void) {
    try {
        return InitFontManager(lString8::empty_str) ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

int cre_add_font(const char *path) {
    try {
        return fontMan && fontMan->RegisterFont(lString8(path)) ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

int cre_font_count(void) {
    try {
        return fontMan ? fontMan->GetFontCount() : 0;
    } catch (...) {
        return 0;
    }
}

int cre_set_fallback_fonts(const char *faces) {
    try {
        return fontMan && fontMan->SetFallbackFontFaces(lString8(faces)) ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

int cre_hyphenation_dir(const char *dir) {
    try {
        return HyphMan::initDictionaries(Utf8ToUnicode(dir)) ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

cre_view *cre_view_new(int width, int height) {
    try {
        cre_view *v = new cre_view;
        v->view = new LVDocView(32, true);
        v->view->setViewMode(DVM_PAGES, 1);
        v->view->setPageHeaderInfo(0);
        CRPropRef props = LVCreatePropsContainer();
        props->setInt(PROP_REQUESTED_DOM_VERSION, gDOMVersionCurrent);
        // 1: no top bar from the engine, as in KOReader when its own status line is used.
        props->setInt(PROP_STATUS_LINE, 1);
        v->view->propsApply(props);
        v->view->Resize(width, height);
        return v;
    } catch (...) {
        return nullptr;
    }
}

void cre_view_free(cre_view *v) {
    if (!v) {
        return;
    }
    try {
        delete v->view;
    } catch (...) {
    }
    delete v;
}

int cre_view_set_int(cre_view *v, const char *name, int value) {
    try {
        CRPropRef props = LVCreatePropsContainer();
        props->setInt(name, value);
        CRPropRef unknown = v->view->propsApply(props);
        return unknown->getCount() == 0 ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

int cre_view_set_string(cre_view *v, const char *name, const char *value) {
    try {
        CRPropRef props = LVCreatePropsContainer();
        props->setString(name, value);
        CRPropRef unknown = v->view->propsApply(props);
        return unknown->getCount() == 0 ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

int cre_view_resize(cre_view *v, int width, int height) {
    try {
        v->view->Resize(width, height);
        return 1;
    } catch (...) {
        return 0;
    }
}

int cre_view_open(cre_view *v, const char *path) {
    try {
        if (!v->view->LoadDocument(path)) {
            return 0;
        }
        v->view->checkRender();
        return 1;
    } catch (...) {
        return 0;
    }
}

int cre_view_page_count(cre_view *v) {
    try {
        v->view->checkRender();
        return v->view->getPageCount();
    } catch (...) {
        return 0;
    }
}

int cre_view_page(cre_view *v) {
    try {
        v->view->checkRender();
        return v->view->getCurPage();
    } catch (...) {
        return 0;
    }
}

int cre_view_go_to_page(cre_view *v, int page) {
    try {
        v->view->checkRender();
        return v->view->goToPage(page) ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

int cre_view_move(cre_view *v, int pages) {
    try {
        v->view->checkRender();
        return v->view->moveByPage(pages) ? 1 : 0;
    } catch (...) {
        return 0;
    }
}

// Draw the current page into `pixels`, `height` rows of `stride` bytes, as 0xAARRGGBB words
// with full alpha (Cairo's ARGB32).
int cre_view_draw(cre_view *v, uint32_t *pixels, int width, int height, int stride) {
    try {
        if (width <= 0 || height <= 0 || stride < width * 4) {
            return 0;
        }
        v->view->checkRender();
        LVColorDrawBuf buf(width, height, 32);
        v->view->Draw(buf, false);
        for (int y = 0; y < height; y++) {
            const lUInt32 *src = reinterpret_cast<const lUInt32 *>(buf.GetScanLine(y));
            uint32_t *dst = reinterpret_cast<uint32_t *>(reinterpret_cast<uint8_t *>(pixels) +
                                                         static_cast<size_t>(y) * stride);
            for (int x = 0; x < width; x++) {
                dst[x] = 0xff000000u | (src[x] & 0x00ffffffu);
            }
        }
        return 1;
    } catch (...) {
        return 0;
    }
}

char *cre_view_position(cre_view *v) {
    try {
        v->view->checkRender();
        ldomXPointer p = v->view->getBookmark();
        if (p.isNull()) {
            return nullptr;
        }
        return dup32(p.toString());
    } catch (...) {
        return nullptr;
    }
}

int cre_view_go_to_position(cre_view *v, const char *xpointer) {
    try {
        v->view->checkRender();
        ldomDocument *doc = v->view->getDocument();
        if (!doc) {
            return 0;
        }
        ldomXPointer p = doc->createXPointer(Utf8ToUnicode(xpointer));
        if (p.isNull()) {
            return 0;
        }
        v->view->goToBookmark(p);
        return 1;
    } catch (...) {
        return 0;
    }
}

char *cre_view_title(cre_view *v) {
    try {
        return dup32(v->view->getTitle());
    } catch (...) {
        return nullptr;
    }
}

char *cre_view_authors(cre_view *v) {
    try {
        return dup32(v->view->getAuthors());
    } catch (...) {
        return nullptr;
    }
}

// The book's language as its metadata gives it, such as "en" or "he-IL".
char *cre_view_language(cre_view *v) {
    try {
        return dup32(v->view->getLanguage());
    } catch (...) {
        return nullptr;
    }
}

// Words on the current page, for search checks and the label of a highlight.
char *cre_view_page_text(cre_view *v) {
    try {
        v->view->checkRender();
        return dup32(v->view->getPageText(false));
    } catch (...) {
        return nullptr;
    }
}

char *cre_view_chapter(cre_view *v) {
    try {
        v->view->checkRender();
        LVTocItem *toc = v->view->getToc();
        if (!toc) {
            return nullptr;
        }
        int page = v->view->getCurPage();
        // The deepest entry that starts on or before this page.
        LVTocItem *best = nullptr;
        LVTocItem *level = toc;
        for (;;) {
            LVTocItem *next = nullptr;
            for (int i = 0; i < level->getChildCount(); i++) {
                LVTocItem *c = level->getChild(i);
                if (c->getPage() <= page) {
                    next = c;
                } else {
                    break;
                }
            }
            if (!next) {
                break;
            }
            best = next;
            level = next;
        }
        return best ? dup32(best->getName()) : nullptr;
    } catch (...) {
        return nullptr;
    }
}

// Tabs and line ends inside a text would break the lines handed to Rust.
static void flatten(lString32 &s) {
    lChar32 *p = s.modify();
    for (int i = 0; i < s.length(); i++) {
        if (p[i] == U'\t' || p[i] == U'\n' || p[i] == U'\r') {
            p[i] = U' ';
        }
    }
}

static void toc_lines(LVTocItem *item, lString32 &out) {
    for (int i = 0; i < item->getChildCount(); i++) {
        LVTocItem *c = item->getChild(i);
        lString32 name = c->getName();
        flatten(name);
        out << lString32::itoa(c->getLevel()) << U"\t" << lString32::itoa(c->getPage()) << U"\t"
            << c->getPath() << U"\t" << name << U"\n";
        toc_lines(c, out);
    }
}

// The contents, one entry a line: level, page (from 0), place, title, separated by tabs.
char *cre_view_toc(cre_view *v) {
    try {
        v->view->checkRender();
        LVTocItem *toc = v->view->getToc();
        if (!toc) {
            return dup8(lString8::empty_str);
        }
        lString32 out;
        toc_lines(toc, out);
        return dup32(out);
    } catch (...) {
        return nullptr;
    }
}

// The page (from 0) a place is on, or -1.
int cre_view_page_of(cre_view *v, const char *xpointer) {
    try {
        v->view->checkRender();
        ldomXPointer p = v->view->getDocument()->createXPointer(Utf8ToUnicode(xpointer));
        if (p.isNull()) {
            return -1;
        }
        return v->view->getBookmarkPage(p);
    } catch (...) {
        return -1;
    }
}

// Every match of `pattern` in the whole book, ignoring case (and accents, with `ignore_accents`), at most
// `most`, with spaces, apostrophes and hyphens folded: one a line, page (from 0), place, then a few
// words around it, separated by tabs.
char *cre_view_find(cre_view *v, const char *pattern, int most, int ignore_accents) {
    try {
        v->view->checkRender();
        lString32 pat = Utf8ToUnicode(pattern);
        if (pat.empty()) {
            return dup8(lString8::empty_str);
        }
        ldomXRangeList matches;
        lString32 out;
        lUInt32 flags = LDOM_FIND_TEXT_MATCH_ACROSS_TEXT_NODES | LDOM_FIND_TEXT_COLLAPSE_CONSECUTIVE_SPACES |
                        LDOM_FIND_TEXT_FOLD_SPACES | LDOM_FIND_TEXT_FOLD_APOSTROPHES | LDOM_FIND_TEXT_FOLD_HYPHENS;
        if (ignore_accents) {
            flags |= LDOM_FIND_TEXT_IGNORE_DIACRITICS;
        }
        if (v->view->getDocument()->findText(pat, true, false, -1, -1, matches, most, -1, -1, false, flags)) {
            for (int i = 0; i < matches.length(); i++) {
                ldomXRange *r = matches[i];
                int page = v->view->getBookmarkPage(r->getStart());
                // A few words before and after, as KOReader shows them.
                ldomXPointerEx a = r->getStart();
                for (int w = 0; w < 6 && a.prevVisibleWordStart(); w++) {
                }
                ldomXPointerEx b = r->getEnd();
                for (int w = 0; w < 6 && b.nextVisibleWordEnd(); w++) {
                }
                ldomXRange before(a, r->getStart());
                ldomXRange after(r->getEnd(), b);
                lString32 words = before.getRangeText(' ') + r->getRangeText(' ') + after.getRangeText(' ');
                flatten(words);
                out << lString32::itoa(page) << U"\t" << r->getStart().toString() << U"\t" << words << U"\n";
            }
        }
        return dup32(out);
    } catch (...) {
        return nullptr;
    }
}

// Font faces the engine knows, one a line.
// ----- Selecting and marking text (docs/17, "Selected text") -----

// The word under a point of the page, in window pixels, or a null pointer when there is none.
static bool word_at(LVDocView *view, int x, int y, ldomXPointerEx &start, ldomXPointerEx &end) {
    ldomXPointer p = view->getNodeByPoint(lvPoint(x, y), false, true);
    if (p.isNull()) {
        return false;
    }
    ldomXPointerEx s(p);
    ldomXPointerEx e(p);
    if (!s.isVisibleWordChar()) {
        // Between words: the one after, as KOReader does.
        if (!s.nextVisibleWordStart(true)) {
            return false;
        }
        e = s;
    }
    if (!s.isVisibleWordStart()) {
        s.prevVisibleWordStart(true);
    }
    if (!e.isVisibleWordEnd()) {
        e.nextVisibleWordEnd(true);
    }
    start = s;
    end = e;
    return !start.isNull() && !end.isNull();
}

// The words from the one at (x1, y1) to the one at (x2, y2), in either order, as
// "start\tend\ttext". Empty when no word is there.
char *cre_view_select(cre_view *v, int x1, int y1, int x2, int y2) {
    try {
        v->view->checkRender();
        ldomXPointerEx a0, a1, b0, b1;
        if (!word_at(v->view, x1, y1, a0, a1)) {
            return dup8(lString8::empty_str);
        }
        if (!word_at(v->view, x2, y2, b0, b1)) {
            b0 = a0;
            b1 = a1;
        }
        ldomXPointerEx start = a0.compare(b0) <= 0 ? a0 : b0;
        ldomXPointerEx end = a1.compare(b1) >= 0 ? a1 : b1;
        ldomXRange r(start, end);
        lString32 text = r.getRangeText(' ');
        flatten(text);
        lString32 out = start.toString() + U"\t" + end.toString() + U"\t" + text;
        return dup32(out);
    } catch (...) {
        return nullptr;
    }
}

// The text between two places, with spaces between paragraphs.
char *cre_view_text_between(cre_view *v, const char *from, const char *to) {
    try {
        v->view->checkRender();
        ldomDocument *doc = v->view->getDocument();
        ldomXPointerEx a = doc->createXPointer(Utf8ToUnicode(from));
        ldomXPointerEx b = doc->createXPointer(Utf8ToUnicode(to));
        if (a.isNull() || b.isNull()) {
            return dup8(lString8::empty_str);
        }
        ldomXRange r(a, b);
        r.sort();
        lString32 text = r.getRangeText(' ');
        flatten(text);
        return dup32(text);
    } catch (...) {
        return nullptr;
    }
}

// The boxes, one line of "x y width height" each in window pixels, that the text between two
// places covers on the page shown. Empty when none of it is on the page.
char *cre_view_boxes(cre_view *v, const char *from, const char *to) {
    try {
        v->view->checkRender();
        ldomDocument *doc = v->view->getDocument();
        ldomXPointerEx a = doc->createXPointer(Utf8ToUnicode(from));
        ldomXPointerEx b = doc->createXPointer(Utf8ToUnicode(to));
        lString32 out;
        if (a.isNull() || b.isNull()) {
            return dup32(out);
        }
        ldomXRange r(a, b);
        r.sort();
        LVArray<lvRect> rects;
        r.getSegmentRects(rects);
        for (int i = 0; i < rects.length(); i++) {
            lvPoint tl = rects[i].topLeft();
            lvPoint br = rects[i].bottomRight();
            if (v->view->docToWindowPoint(tl, false, true) && v->view->docToWindowPoint(br, true, true)) {
                out << lString32::itoa(tl.x) << U" " << lString32::itoa(tl.y) << U" "
                    << lString32::itoa(br.x - tl.x) << U" " << lString32::itoa(br.y - tl.y) << U"\n";
            }
        }
        return dup32(out);
    } catch (...) {
        return nullptr;
    }
}

// Move the end of a selection: `words` words on (or back, when negative, never before the first
// word), or with `words` 0 to the end of the sentence, or of the next one when it already ends a
// sentence. Gives "end\ttext" for the new selection, or empty when it did not change.
char *cre_view_grow(cre_view *v, const char *from, const char *to, int words) {
    try {
        v->view->checkRender();
        ldomDocument *doc = v->view->getDocument();
        ldomXPointerEx a = doc->createXPointer(Utf8ToUnicode(from));
        ldomXPointerEx b = doc->createXPointer(Utf8ToUnicode(to));
        if (a.isNull() || b.isNull()) {
            return dup8(lString8::empty_str);
        }
        ldomXPointerEx first = a;
        if (!first.isVisibleWordEnd()) {
            first.nextVisibleWordEnd(true);
        }
        ldomXPointerEx e = b;
        if (words > 0) {
            for (int i = 0; i < words && e.nextVisibleWordEnd(false); i++) {
            }
        } else if (words < 0) {
            for (int i = 0; i < -words; i++) {
                ldomXPointerEx back = e;
                if (!back.prevVisibleWordEnd(false) || back.compare(first) < 0) {
                    break;
                }
                e = back;
            }
        } else {
            ldomXPointerEx s = e;
            if (!s.thisSentenceEnd() || s.compare(e) <= 0) {
                s = e;
                if (!s.nextSentenceEnd()) {
                    return dup8(lString8::empty_str);
                }
            }
            e = s;
        }
        if (e.compare(b) == 0) {
            return dup8(lString8::empty_str);
        }
        ldomXRange r(a, e);
        lString32 text = r.getRangeText(' ');
        flatten(text);
        return dup32(e.toString() + U"\t" + text);
    } catch (...) {
        return nullptr;
    }
}

// Which of two places comes first in the book: -1, 0 or 1, or 0 when either is not found.
int cre_view_compare(cre_view *v, const char *a, const char *b) {
    try {
        v->view->checkRender();
        ldomDocument *doc = v->view->getDocument();
        ldomXPointerEx x = doc->createXPointer(Utf8ToUnicode(a));
        ldomXPointerEx y = doc->createXPointer(Utf8ToUnicode(b));
        if (x.isNull() || y.isNull()) {
            return 0;
        }
        int c = x.compare(y);
        return c < 0 ? -1 : (c > 0 ? 1 : 0);
    } catch (...) {
        return 0;
    }
}

// ----- Links and footnotes (docs/17, "Footnotes") -----

static bool says_note(ldomNode *n, const lChar32 *word) {
    if (!n || n->isText()) {
        return false;
    }
    lString32 t = n->getAttributeValue((const lChar32 *)NULL, U"type");
    lString32 r = n->getAttributeValue((const lChar32 *)NULL, U"role");
    t.lowercase();
    r.lowercase();
    return t.pos(word) >= 0 || r.pos(word) >= 0;
}

// A short link text such as "1", "[12]", "*" or "iv", as footnote calls are written.
static bool looks_like_call(lString32 text) {
    text.trim();
    if (text.empty() || text.length() > 5) {
        return false;
    }
    for (int i = 0; i < text.length(); i++) {
        lChar32 c = text[i];
        bool ok = (c >= '0' && c <= '9') || c == '[' || c == ']' || c == '(' || c == ')' || c == '*' ||
                  c == U'\u2020' || c == U'\u2021' || c == 'i' || c == 'v' || c == 'x';
        if (!ok) {
            return false;
        }
    }
    return true;
}

// The link under a point of the page, in window pixels, as
// "kind\thref\ttarget\ttext": kind is "note" for a footnote call, "web" for an address outside the
// book, "page" for a place in it; target is the place it goes to; text is a footnote's words.
// Empty when there is no link there.
char *cre_view_link_at(cre_view *v, int x, int y) {
    try {
        v->view->checkRender();
        ldomXPointer p = v->view->getNodeByPoint(lvPoint(x, y), true, false);
        if (p.isNull()) {
            return dup8(lString8::empty_str);
        }
        ldomXPointer a;
        lString32 href = p.getHRef(a);
        if (href.empty()) {
            return dup8(lString8::empty_str);
        }
        lString32 kind = U"page";
        lString32 target;
        lString32 text;
        if (href[0] != '#' && href.pos(":") >= 0) {
            kind = U"web";
        } else if (href[0] == '#' && href.length() > 1) {
            ldomDocument *doc = v->view->getDocument();
            lString32 id = href.substr(1);
            ldomNode *node = doc->getNodeById(doc->getAttrValueIndex(id.c_str()));
            if (node) {
                target = ldomXPointer(node, 0).toString();
                ldomNode *link = a.isNull() ? NULL : a.getNode();
                if (link && link->isText()) {
                    link = link->getParentNode();
                }
                ldomNode *block = node;
                // An anchor inside a paragraph: the paragraph holds the note's words.
                if (block->getText().trim().length() < 2 && block->getParentNode()) {
                    block = block->getParentNode();
                }
                bool note = says_note(link, U"noteref") || says_note(node, U"note") ||
                            says_note(node->getParentNode(), U"note") ||
                            (link && looks_like_call(link->getText()));
                if (note) {
                    kind = U"note";
                    text = block->getText(' ', 8000);
                    flatten(text);
                }
            }
        }
        lString32 out = kind + U"\t" + href + U"\t" + target + U"\t" + text;
        return dup32(out);
    } catch (...) {
        return nullptr;
    }
}

// The engine's own stylesheet for a kind of book, as KOReader sets it before laying out.
int cre_view_set_css(cre_view *v, const char *css) {
    try {
        v->view->setStyleSheet(lString8(css));
        return 1;
    } catch (...) {
        return 0;
    }
}

char *cre_font_faces(void) {
    try {
        if (!fontMan) {
            return nullptr;
        }
        lString32Collection faces;
        fontMan->getFaceList(faces);
        lString32 out;
        for (int i = 0; i < faces.length(); i++) {
            out << faces[i] << U"\n";
        }
        return dup32(out);
    } catch (...) {
        return nullptr;
    }
}

// Text contrast: KOReader's gamma index (crengine's table, 15 is 1.0).
int cre_set_gamma_index(int index) {
    try {
        if (!fontMan) {
            return 0;
        }
        fontMan->SetGammaIndex(index);
        return 1;
    } catch (...) {
        return 0;
    }
}

}  // extern "C"
