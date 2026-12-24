#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Run the checks, or another command, in the Debian or Alpine container that CI uses.
#   scripts/ci.sh debian|alpine [command ...]     default command: scripts/check.sh
set -eu
distro=${1:?usage: scripts/ci.sh debian|alpine [command ...]}
shift
root=$(cd "$(dirname "$0")/.." && pwd)
podman build -t "koreink-reader-ci:$distro" -f "$root/ci/Containerfile.$distro" "$root/ci"
[ $# -gt 0 ] || set -- scripts/check.sh
exec podman run --rm -v "$root:/src:Z" -w /src -e CARGO_TARGET_DIR="/src/target-$distro" \
    "koreink-reader-ci:$distro" "$@"
