#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Everything CI checks inside one distribution, in order. POSIX sh.
set -eu
cd "$(dirname "$0")/.."
scripts/check-engine.sh
python3 -I scripts/check-licenses.py
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
