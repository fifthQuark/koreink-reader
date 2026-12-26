// SPDX-License-Identifier: MIT OR Apache-2.0
//! Builds the engine from `engine/crengine`, unmodified (docs/07), with the source list and
//! settings of the KOReader release it comes from, plus our C functions in `cpp/cre.cpp`.
//!
//! SVG pictures are drawn by LunaSVG, as KOReader draws them: `engine/lunasvg` at the version that
//! KOReader release builds, with KOReader's two patches and its extra sources from
//! `engine/lunasvg-koreader`, patched into the build folder so the submodule stays unmodified.
//!
//! The libraries come from the system through pkg-config. A missing one stops the build: the
//! engine would otherwise leave features out quietly and lay pages out differently from KOReader.

use std::path::{Path, PathBuf};

/// Engine sources, as KOReader builds them, less the formats version 1 does not open.
const SOURCES: &[&str] = &[
    "qimagescale/qimagescale.cpp",
    "src/chmfmt.cpp",
    "src/cp_stats.cpp",
    "src/cri18n.cpp",
    "src/crtxtenc.cpp",
    "src/docxfmt.cpp",
    "src/epubfmt.cpp",
    "src/fb3fmt.cpp",
    "src/hist.cpp",
    "src/hyphman.cpp",
    "src/lstridmap.cpp",
    "src/lvdocview.cpp",
    "src/lvdrawbuf.cpp",
    "src/lvfnt.cpp",
    "src/lvfntman.cpp",
    "src/lvimg.cpp",
    "src/lvmemman.cpp",
    "src/lvopc.cpp",
    "src/lvpagesplitter.cpp",
    "src/lvrend.cpp",
    "src/lvstream.cpp",
    "src/lvstring.cpp",
    "src/lvstsheet.cpp",
    "src/lvstyles.cpp",
    "src/lvtextfm.cpp",
    "src/lvtinydom.cpp",
    "src/lvxml.cpp",
    "src/mathml.cpp",
    "src/mdfmt.cpp",
    "src/odtfmt.cpp",
    "src/odxutil.cpp",
    "src/pdbfmt.cpp",
    "src/props.cpp",
    "src/renderutil.cpp",
    "src/rtfimp.cpp",
    "src/textlang.cpp",
    "src/txtselector.cpp",
    "src/wordfmt.cpp",
];

/// libunibreak at the version KOReader builds (engine/RELEASE), compiled in. The distributions
/// have other versions, and line breaking must match KOReader.
const UNIBREAK: &[&str] = &[
    "unibreakbase.c",
    "unibreakdef.c",
    "linebreak.c",
    "linebreakdata.c",
    "linebreakdef.c",
    "eastasianwidthdef.c",
    "emojidef.c",
    "graphemebreak.c",
    "wordbreak.c",
];

/// Libraries by pkg-config name, with the oldest version the engine is known to work with.
const LIBRARIES: &[(&str, &str)] = &[
    ("freetype2", "2.10"),
    ("harfbuzz", "8.0"),
    ("fribidi", "1.0"),
    ("libutf8proc", "2.0"),
    ("zlib", "1.2"),
    ("libzstd", "1.4"),
    ("libxxhash", "0.8"),
    ("libpng", "1.6"),
    ("libjpeg", "2.0"),
    ("libwebp", "1.0"),
    ("libwebpdemux", "1.0"),
];

/// LunaSVG sources, as its own build lists them.
const LUNASVG: &[&str] = &[
    "source/lunasvg.cpp",
    "source/element.cpp",
    "source/property.cpp",
    "source/parser.cpp",
    "source/layoutcontext.cpp",
    "source/canvas.cpp",
    "source/clippathelement.cpp",
    "source/defselement.cpp",
    "source/gelement.cpp",
    "source/geometryelement.cpp",
    "source/graphicselement.cpp",
    "source/maskelement.cpp",
    "source/markerelement.cpp",
    "source/paintelement.cpp",
    "source/stopelement.cpp",
    "source/styledelement.cpp",
    "source/styleelement.cpp",
    "source/svgelement.cpp",
    "source/symbolelement.cpp",
    "source/useelement.cpp",
];

/// plutovg, LunaSVG's drawing library, which comes with it.
const PLUTOVG: &[&str] = &[
    "plutovg.c",
    "plutovg-paint.c",
    "plutovg-geometry.c",
    "plutovg-blend.c",
    "plutovg-rle.c",
    "plutovg-dash.c",
    "plutovg-ft-raster.c",
    "plutovg-ft-stroker.c",
    "plutovg-ft-math.c",
];

/// KOReader's extra LunaSVG sources (`xtended/CMakeLists.txt`), for text and pictures in SVG.
const XTENDED: &[&str] = &["ximageelement.cpp", "xtextelement.cpp", "xtspanelement.cpp"];

/// KOReader's patches, in the order its build applies them.
const LUNASVG_PATCHES: &[&str] = &["cmake_tweaks.patch", "extended.patch"];

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let engine = root.join("../../engine/crengine/crengine");
    let setup = root.join("cpp/crsetup.h");
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=../../engine/crengine");
    if !engine.join("include/crengine.h").is_file() {
        eprintln!("engine/crengine is empty: run `git submodule update --init`");
        std::process::exit(1);
    }

    let unibreak = root.join("../../engine/libunibreak/src");
    if !unibreak.join("linebreak.h").is_file() {
        eprintln!("engine/libunibreak is empty: run `git submodule update --init`");
        std::process::exit(1);
    }
    println!("cargo:rerun-if-changed=../../engine/libunibreak");
    let luna = lunasvg(&root);
    let mut ub = cc::Build::new();
    ub.warnings(false)
        .flag("-w")
        .flag("-fvisibility=hidden")
        .include(&unibreak);
    for s in UNIBREAK {
        ub.file(unibreak.join(s));
    }
    ub.compile("unibreak");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .warnings(false)
        .flag("-w")
        .flag("-fvisibility=hidden")
        .flag("-fvisibility-inlines-hidden")
        .flag("-include")
        .flag(setup.to_string_lossy().as_ref())
        .include(engine.join("include"))
        .include(&unibreak)
        .include(luna.join("include"))
        .include(root.join("../../engine/lunasvg-koreader/xtended"))
        .define("NDEBUG", None);
    for (name, version) in LIBRARIES {
        match pkg_config::Config::new()
            .atleast_version(version)
            .probe(name)
        {
            Ok(lib) => {
                for p in lib.include_paths {
                    build.include(p);
                }
            }
            Err(e) => {
                eprintln!("{name} {version} or newer is needed: {e}");
                std::process::exit(1);
            }
        }
    }
    // giflib installs no pkg-config file on every distribution.
    println!("cargo:rustc-link-lib=gif");
    for s in SOURCES {
        build.file(engine.join(s));
    }
    build.file(root.join("cpp/cre.cpp"));
    build.compile("crengine");
}

/// Copies LunaSVG into the build folder, patches it as KOReader does, and compiles it with
/// KOReader's extra sources. Returns the patched copy.
fn lunasvg(root: &Path) -> PathBuf {
    let upstream = root.join("../../engine/lunasvg");
    let koreader = root.join("../../engine/lunasvg-koreader");
    println!("cargo:rerun-if-changed=../../engine/lunasvg");
    println!("cargo:rerun-if-changed=../../engine/lunasvg-koreader");
    if !upstream.join("include/lunasvg.h").is_file() {
        eprintln!("engine/lunasvg is empty: run `git submodule update --init`");
        std::process::exit(1);
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("lunasvg");
    let _ = std::fs::remove_dir_all(&out);
    for part in ["CMakeLists.txt", "include", "source", "3rdparty/plutovg"] {
        copy(&upstream.join(part), &out.join(part));
    }
    for p in LUNASVG_PATCHES {
        if let Err(e) = apply(&out, &koreader.join(p)) {
            eprintln!("engine/lunasvg-koreader/{p} does not apply to engine/lunasvg: {e}");
            std::process::exit(1);
        }
    }
    let plutovg = out.join("3rdparty/plutovg");
    let xtended = koreader.join("xtended");
    let mut c = cc::Build::new();
    c.warnings(false)
        .flag("-w")
        .flag("-fvisibility=hidden")
        .include(&plutovg);
    for s in PLUTOVG {
        c.file(plutovg.join(s));
    }
    c.compile("plutovg");
    let mut cpp = cc::Build::new();
    cpp.cpp(true)
        .std("c++17")
        .warnings(false)
        .flag("-w")
        .flag("-fvisibility=hidden")
        .flag("-fvisibility-inlines-hidden")
        .include(out.join("include"))
        .include(out.join("source"))
        .include(&plutovg)
        .include(&xtended);
    for s in LUNASVG {
        cpp.file(out.join(s));
    }
    for s in XTENDED {
        cpp.file(xtended.join(s));
    }
    cpp.compile("lunasvg");
    out
}

/// Copies a file or a folder.
fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        let _ = std::fs::create_dir_all(to);
        if let Ok(entries) = std::fs::read_dir(from) {
            for e in entries.flatten() {
                copy(&e.path(), &to.join(e.file_name()));
            }
        }
    } else {
        if let Some(d) = to.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Err(e) = std::fs::copy(from, to) {
            eprintln!("cannot copy {}: {e}", from.display());
            std::process::exit(1);
        }
    }
}

/// Applies a patch made by `git diff` to the files under `dir`, so the build needs no `patch`
/// program. Each hunk's old lines must be there exactly, at the line it names or near it.
fn apply(dir: &Path, patch: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(patch).map_err(|e| e.to_string())?;
    let lines: Vec<&str> = text.split('\n').collect();
    let mut i = 0;
    while i < lines.len() {
        let Some(name) = lines[i].strip_prefix("+++ b/") else {
            i += 1;
            continue;
        };
        let path = dir.join(name);
        let old = std::fs::read_to_string(&path).map_err(|e| format!("{name}: {e}"))?;
        let mut file: Vec<String> = old.split('\n').map(str::to_owned).collect();
        let mut shift: isize = 0;
        i += 1;
        while i < lines.len() && lines[i].starts_with("@@ ") {
            let at = hunk_start(lines[i]).ok_or_else(|| format!("{name}: {}", lines[i]))?;
            i += 1;
            let (mut from, mut to) = (Vec::new(), Vec::new());
            while i < lines.len() && !lines[i].starts_with("@@ ") && !lines[i].starts_with("diff ")
            {
                let l = lines[i];
                match l.chars().next() {
                    Some('+') => to.push(&l[1..]),
                    Some('-') => from.push(&l[1..]),
                    Some(' ') => {
                        from.push(&l[1..]);
                        to.push(&l[1..]);
                    }
                    Some('\\') => {}
                    None if i + 1 < lines.len() => {
                        from.push("");
                        to.push("");
                    }
                    _ => {}
                }
                i += 1;
            }
            let want = (at as isize - 1 + shift).max(0) as usize;
            let found = (0..=file.len())
                .flat_map(|d| [want.checked_sub(d), Some(want + d)])
                .flatten()
                .find(|&s| {
                    s + from.len() <= file.len()
                        && file[s..s + from.len()]
                            .iter()
                            .zip(&from)
                            .all(|(a, b)| a == b)
                })
                .ok_or_else(|| format!("{name}: a hunk at line {at} does not match"))?;
            file.splice(
                found..found + from.len(),
                to.iter().map(|s| (*s).to_owned()),
            );
            shift += to.len() as isize - from.len() as isize;
        }
        std::fs::write(&path, file.join("\n")).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// The old file's first line in a hunk header such as `@@ -38,3 +38,7 @@`.
fn hunk_start(header: &str) -> Option<usize> {
    let old = header.strip_prefix("@@ -")?.split([',', ' ']).next()?;
    old.parse().ok()
}
