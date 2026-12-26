#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# The engine is KOReader's, never modified (Kore Ink's docs/07): each submodule has no local
# changes and sits at the commit engine/RELEASE names. Works offline.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
check() {
    name=$1
    want=$(sed -n "s/^$name = //p" "$root/engine/RELEASE")
    have=$(git -C "$root" ls-files -s "engine/$name" | awk '{print $2}')
    if [ -z "$want" ] || [ "$have" != "$want" ]; then
        echo "engine/$name is at $have, but engine/RELEASE names $want" >&2
        return 1
    fi
    if [ -n "$(git -C "$root/engine/$name" status --porcelain 2>/dev/null)" ]; then
        echo "engine/$name has local changes; it is never modified" >&2
        git -C "$root/engine/$name" status --short >&2
        return 1
    fi
    checked_out=$(git -C "$root/engine/$name" rev-parse HEAD)
    if [ "$checked_out" != "$want" ]; then
        echo "engine/$name has $checked_out checked out, not $want" >&2
        return 1
    fi
}
check crengine
check libunibreak
check lunasvg
