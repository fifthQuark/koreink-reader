#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Installs the reader, for the packages:
#
#   scripts/install.sh DESTDIR [PREFIX] [BUILD_DIR]
#
# DESTDIR is the staging folder, PREFIX defaults to /usr, BUILD_DIR to target/release.
# English is built into the program; other languages are files. POSIX sh and BusyBox install only.
set -eu
dest=$1
prefix=${2:-/usr}
build=${3:-target/release}
root=$(cd "$(dirname "$0")/.." && pwd)
install -D -m 755 "$build/koreink-reader" "$dest$prefix/bin/koreink-reader"
install -D -m 644 "$root/data/org.koreink.Reader.desktop" \
    "$dest$prefix/share/applications/org.koreink.Reader.desktop"
for l in he; do
    install -D -m 644 "$root/locales/$l/koreink-reader.ftl" \
        "$dest$prefix/share/koreink-reader/locales/$l/koreink-reader.ftl"
done
for f in COPYING LICENSE-MIT LICENSE-APACHE README.md; do
    install -D -m 644 "$root/$f" "$dest$prefix/share/doc/koreink-reader/$f"
done
# LunaSVG, built in: its license, plutovg's FreeType parts, and KOReader's patches' license.
install -D -m 644 "$root/engine/lunasvg/LICENSE" "$dest$prefix/share/doc/koreink-reader/LICENSE.lunasvg"
install -D -m 644 "$root/engine/lunasvg/3rdparty/plutovg/FTL.TXT" "$dest$prefix/share/doc/koreink-reader/FTL.TXT"
install -D -m 644 "$root/engine/lunasvg-koreader/COPYING" "$dest$prefix/share/doc/koreink-reader/COPYING.AGPL"
