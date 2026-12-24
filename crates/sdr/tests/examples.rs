// SPDX-License-Identifier: MIT OR Apache-2.0
//! Files written by KOReader's own `dump.lua` (see `examples/make-examples.lua`): read them, and
//! write them back byte for byte.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sdr::{Key, MAX_DEPTH, Value, parse, write};

fn example(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/tests/examples/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn first_line_path(src: &[u8]) -> String {
    let line = src.split(|b| *b == b'\n').next().unwrap();
    String::from_utf8(line[3..].to_vec()).unwrap()
}

#[test]
fn koreader_files_round_trip() {
    for name in ["metadata.epub.lua", "empty.lua", "mixed.lua"] {
        let src = example(name);
        let v = parse(&src).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(write(&first_line_path(&src), &v), src, "{name}");
    }
}

#[test]
fn fields_read_as_koreader_wrote_them() {
    let Value::Table(t) = parse(&example("metadata.epub.lua")).unwrap() else {
        panic!()
    };
    assert_eq!(
        t.text("last_xpointer"),
        Some("/body/DocFragment[3]/body/p[2]/text().0")
    );
    assert_eq!(t.number("percent_finished"), Some(0.3625));
    assert_eq!(t.number("cre_dom_version"), Some(20240114.0));
    assert_eq!(
        t.table("summary").and_then(|s| s.text("status")),
        Some("reading")
    );
    let notes = t.table("annotations").unwrap().array();
    assert_eq!(notes.len(), 3);
    let Value::Table(third) = notes[2] else {
        panic!()
    };
    assert_eq!(
        third.text("note"),
        Some("Line one\nLine two with \"quotes\" and a \\ backslash\r\nTab:\tend\0x")
    );
    assert_eq!(third.text("text"), Some("日本語のテキスト and עברית"));
    // The second has no drawer: a bookmark.
    let Value::Table(second) = notes[1] else {
        panic!()
    };
    assert!(second.field("drawer").is_none());
    let Value::Table(control) =
        parse(b"return { a = \"\\1\\2\\31\\127 then 9: \\0019 end\" }").unwrap()
    else {
        panic!()
    };
    assert_eq!(
        control.field("a"),
        Some(&Value::Str(b"\x01\x02\x1f\x7f then 9: \x019 end".to_vec()))
    );
}

#[test]
fn changing_a_field_keeps_the_others() {
    let src = example("metadata.epub.lua");
    let Value::Table(mut t) = parse(&src).unwrap() else {
        panic!()
    };
    t.set_field(
        "last_xpointer",
        Value::text("/body/DocFragment[4]/body/p[1]/text().0"),
    );
    t.set_field("percent_finished", Value::Number(0.5));
    let out = write(&first_line_path(&src), &Value::Table(t));
    let before = String::from_utf8(src).unwrap();
    let after = String::from_utf8(out).unwrap();
    let changed: Vec<(&str, &str)> = before
        .lines()
        .zip(after.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(changed.len(), 2, "{changed:?}");
    assert_eq!(before.lines().count(), after.lines().count());
}

#[test]
fn other_lua_forms_that_are_still_constants() {
    let src = br#"#!/shebang line
-- a comment
--[==[ a long
comment ]==]
return {
  name = 'single \'quoted\'',
  [ "spaced key" ] = [[long
string]],
  "first", "second";
  nested = { x = -1.5e3, y = 0x1F, z = .5, w = nil },
  esc = "\x41\u{263A}\z
         joined\65",
};"#;
    let Value::Table(t) = parse(src).unwrap() else {
        panic!()
    };
    assert_eq!(t.text("name"), Some("single 'quoted'"));
    assert_eq!(t.text("spaced key"), Some("long\nstring"));
    assert_eq!(t.get(&Key::Number(2.0)), Some(&Value::text("second")));
    let n = t.table("nested").unwrap();
    assert_eq!(n.number("x"), Some(-1500.0));
    assert_eq!(n.number("y"), Some(31.0));
    assert_eq!(n.number("z"), Some(0.5));
    assert!(n.field("w").is_none());
    assert_eq!(t.text("esc"), Some("A☺joinedA"));
}

#[test]
fn programs_are_refused() {
    for src in [
        "",
        "return",
        "return x",
        "os.execute('rm -rf /') return {}",
        "return { a = os.getenv('HOME') }",
        "return { a = 1 + 2 }",
        "return { a = function() end }",
        "return { a = \"unclosed }",
        "return { a = 1 } extra()",
        "return { a = \"line\nbreak\" }",
        "return { [nil] = 1 }",
        "return { [{}] = 1 }",
        "return { a == 1 }",
        "return { a = \"\\999\" }",
        "return { a = 12abc }",
        "return { a = 1 ",
        "return \"x\"..\"y\"",
        "return {}; return {}",
    ] {
        assert!(parse(src.as_bytes()).is_err(), "{src:?}");
    }
}

#[test]
fn limits() {
    let deep = format!(
        "return {}{}",
        "{".repeat(MAX_DEPTH + 1),
        "}".repeat(MAX_DEPTH + 1)
    );
    assert!(parse(deep.as_bytes()).is_err());
    let ok = format!("return {}{}", "{".repeat(MAX_DEPTH), "}".repeat(MAX_DEPTH));
    assert!(parse(ok.as_bytes()).is_ok());
    let huge = vec![b' '; sdr::MAX_FILE + 1];
    assert!(parse(&huge).is_err());
}

#[test]
fn numbers_as_luajit_prints_them() {
    for (n, s) in [
        (0.0, "0"),
        (-0.0, "-0"),
        (100.0, "100"),
        (-42.0, "-42"),
        (0.3625, "0.3625"),
        (1.0 / 3.0, "0.33333333333333"),
        (1e15, "1e+15"),
        (123456789012345678.0, "1.2345678901235e+17"),
        (2f64.powi(53), "9.007199254741e+15"),
        (1e-7, "1e-07"),
        (3.25e-300, "3.25e-300"),
        (99999999999999.0, "99999999999999"),
        (0.0001, "0.0001"),
        (20240114.0, "20240114"),
    ] {
        assert_eq!(
            sdr::write("x", &Value::Number(n))
                .split(|b| *b == b'\n')
                .nth(1)
                .map(|l| String::from_utf8_lossy(l).into_owned()),
            Some(format!("return {s}")),
            "{n}"
        );
    }
}

/// Changed bytes from the examples, many times over: never a panic, and whatever parses is written
/// the same way after reading it back.
#[test]
fn damaged_files() {
    let sources: Vec<Vec<u8>> = ["metadata.epub.lua", "mixed.lua"]
        .iter()
        .map(|n| example(n))
        .collect();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut parsed = 0;
    for round in 0..20_000 {
        let mut s = sources[round % sources.len()].clone();
        for _ in 0..(1 + next() % 4) {
            let at = (next() as usize) % s.len();
            match next() % 3 {
                0 => s[at] = (next() & 0xff) as u8,
                1 => {
                    s.remove(at);
                }
                _ => s.insert(at, b"{}[]\"\\=,-.0e\n"[(next() % 13) as usize]),
            }
        }
        if let Ok(v) = parse(&s) {
            parsed += 1;
            let once = write("x", &v);
            assert_eq!(write("x", &parse(&once).unwrap()), once);
        }
    }
    assert!(parsed > 100, "some damaged files still parse ({parsed})");
}
