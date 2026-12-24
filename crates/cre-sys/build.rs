// SPDX-License-Identifier: MIT OR Apache-2.0
//! Builds the engine from `engine/crengine`, unmodified (docs/07), with the source list and
//! settings of the KOReader release it comes from, plus our C functions in `cpp/cre.cpp`.
//!
//! The libraries come from the system through pkg-config. A missing one stops the build: the
//! engine would otherwise leave features out quietly and lay pages out differently from KOReader.

use std::path::PathBuf;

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
