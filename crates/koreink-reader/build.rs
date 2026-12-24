// SPDX-License-Identifier: MIT OR Apache-2.0
//! Pack the Phosphor icons in `icons/` into a GResource, as Kore Ink's shell does, so they ship
//! inside the program and take the text color as symbolic icons. Names get a `ki-` prefix.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let dir =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default()).join("icons");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    println!("cargo::rerun-if-changed=icons");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|r| {
            r.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with("-symbolic.svg"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gresources>\n  <gresource prefix=\"/org/koreink/reader/icons/scalable/actions\">\n",
    );
    for n in &names {
        let _ = writeln!(xml, "    <file alias=\"ki-{n}\">{n}</file>");
    }
    xml.push_str("  </gresource>\n</gresources>\n");
    let xml_path = out.join("icons.gresource.xml");
    if let Err(e) = std::fs::write(&xml_path, xml) {
        println!("cargo::error=cannot write {}: {e}", xml_path.display());
        return;
    }
    let target = out.join("icons.gresource");
    let status = Command::new("glib-compile-resources")
        .arg(format!("--sourcedir={}", dir.display()))
        .arg(format!("--target={}", target.display()))
        .arg(&xml_path)
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => println!("cargo::error=glib-compile-resources failed: {s}"),
        Err(e) => println!("cargo::error=glib-compile-resources not found: {e}"),
    }
}
