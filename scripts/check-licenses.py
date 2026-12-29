# SPDX-License-Identifier: MIT OR Apache-2.0
"""Fail when a Rust crate built into koreink-reader is missing from data/licenses/rust-crates.txt.

The file is made by scripts/licenses.sh (cargo about) and installed with the program, so its
license notices reach the packages. Run that script after changing dependencies.
Usage: python3 -I scripts/check-licenses.py  (from anywhere; needs cargo, works offline)
"""

import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGETS = [
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
]

OURS = ("(/", "(https://github.com/fifthQuark/koreink?")


def shipped(target):
    """Crates built into the program on one target: cargo tree over normal and build edges."""
    out = subprocess.run(
        ["cargo", "tree", "--locked", "--workspace", "--edges", "normal,build", "--target", target,
         "--prefix", "none", "--format", "{p}"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    crates = set()
    for line in out.splitlines():
        words = line.split()
        # Our own crates carry their path in brackets, or Kore Ink's repository, which has the same
        # license and copyright as this one; crates from crates.io do not.
        if len(words) < 2 or (len(words) > 2 and words[2].startswith(OURS)):
            continue
        crates.add((words[0], words[1].removeprefix("v")))
    return crates


def main():
    crates = set()
    for t in TARGETS:
        crates |= shipped(t)
    with open(os.path.join(ROOT, "data", "licenses", "rust-crates.txt"), encoding="utf-8") as f:
        listed = set()
        for line in f:
            if line.startswith("Used by:"):
                words = line.split()[2:]
                listed |= set(zip(words[0::2], words[1::2]))
    missing = sorted(crates - listed)
    if missing:
        print("data/licenses/rust-crates.txt lacks these crates; run scripts/licenses.sh:", file=sys.stderr)
        for name, version in missing:
            print(f"  {name} {version}", file=sys.stderr)
        return 1
    print(f"licenses: all {len(crates)} Rust crates are in data/licenses/rust-crates.txt")
    return 0


if __name__ == "__main__":
    sys.exit(main())
