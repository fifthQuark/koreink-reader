// SPDX-License-Identifier: MIT OR Apache-2.0
// Engine settings for Kore Ink Reader, given to every engine source file with -include, before the
// engine's own crsetup.h (whose include guard this shares, so that one is skipped). The values
// follow the build of the KOReader release the engine comes from (docs/07: "use only what KOReader
// itself uses"), except where a line says otherwise.
#ifndef CRSETUP_H_INCLUDED
#define CRSETUP_H_INCLUDED

#define LINUX 1
#define _LINUX 1

// Compression.
#define USE_ZLIB 1
#define USE_ZSTD 1

// Document cache.
#define DOCUMENT_CACHING_MIN_SIZE 0x10000
#define DOCUMENT_CACHING_SIZE_THRESHOLD 0x100000

// Formats. Version 1 opens EPUB only (docs/17); CHM, Word and Markdown are off until each is
// offered and tested.
#define CHM_SUPPORT_ENABLED 0
#define ENABLE_ANTIWORD 0
#define USE_MD4C 0

#define CR_EMULATE_GETTEXT 1

// Pictures. SVG is drawn by LunaSVG with KOReader's own patches, built as that release builds it
// (build.rs, docs/07), which also draws covers that books wrap in an <svg>.
#define ARBITRARY_IMAGE_SCALE_ENABLED 1
#define MAX_IMAGE_SCALE_MUL 2
#define USE_GIF 1
#define USE_LIBJPEG 1
#define USE_LIBPNG 1
#define USE_LIBWEBP 1
#define USE_LUNASVG 1
#define USE_NANOSVG 0

// MathML as in KOReader. Regular expressions in search need SRELL, which neither distribution
// packages; plain search works without it.
#define MATHML_SUPPORT 1
#define USE_SRELL_REGEX 0

// Pages are drawn in 32-bit color; Kore Ink maps them to the panel (docs/07).
#define COLOR_BACKBUFFER 1
#define CR_INTERNAL_PAGE_ORIENTATION 1
#define GRAY_BACKBUFFER_BITS 2
#define GRAY_INVERSE 0

// Files.
#define HAVE_STAT64 1
#define _LARGEFILE64_SOURCE 1
#define LVLONG_FILE_SUPPORT 0
#define USE_ANSI_FILES 1
#define FILE_STREAM_BUFFER_SIZE 0x20000
#define ZIP_STREAM_BUFFER_SIZE 0x40000

// One worker thread owns the engine (docs/07).
#define CR_USE_THREADS 0
#define LDOM_USE_OWN_MEM_MAN 1

// Text.
#define USE_LIMITED_FONT_SIZES_SET 0
#define USE_BITMAP_FONTS 0
#define USE_WIN32_FONTS 0
#define USE_GLYPHCACHE_HASHTABLE 0
#define GLYPH_CACHE_SIZE 0x40000
#define ALLOW_KERNING 1
#define USE_FONTCONFIG 0
#define USE_FREETYPE 1
#define USE_FRIBIDI 1
#define USE_HARFBUZZ 1
#define USE_LIBUNIBREAK 1
#define USE_UTF8PROC 1

#define CR_ENABLE_PAGE_IMAGE_CACHE 0

#endif
