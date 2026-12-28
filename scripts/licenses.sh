#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Write data/licenses/rust-crates.txt: the license texts of the Rust crates built into
# koreink-reader, installed beside the program's own (scripts/install.sh). Needs cargo-about.
# Run after changing dependencies; scripts/check-licenses.py fails until it is run.
set -eu
cd "$(dirname "$0")/.."
cargo about generate about.hbs --workspace > data/licenses/rust-crates.txt.new
mv data/licenses/rust-crates.txt.new data/licenses/rust-crates.txt
