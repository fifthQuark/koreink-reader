# KOReader's LunaSVG build files

These files are copied unchanged from KOReader's `koreader-base` repository, folder
`thirdparty/lunasvg`, at the commit `engine/RELEASE` names for `koreader-base`. They are how that
KOReader release builds LunaSVG, the library that draws SVG pictures in books:

- `CMakeLists.txt`: which LunaSVG version KOReader builds (v2.3.9) and which patches it applies.
  Kept for reference; `crates/cre-sys/build.rs` does the same without CMake.
- `cmake_tweaks.patch` and `extended.patch`: applied, in that order, to a copy of
  `engine/lunasvg` in the build folder, so the submodule itself stays unmodified.
- `xtended/`: KOReader's extra sources for text and pictures inside SVG.

When the engine moves to a newer KOReader release, copy this folder again from
that release's `koreader-base`, and move `engine/lunasvg` to the version its `CMakeLists.txt`
names.
