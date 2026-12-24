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

}  // extern "C"
