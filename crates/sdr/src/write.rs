// SPDX-License-Identifier: MIT OR Apache-2.0
//! Writing as KOReader does: `-- <path>`, then `return` and the value from its `dump.lua` with
//! ordered keys.

use crate::{Key, Table, Value};

/// The whole file for `value`, with `path` (where KOReader would put the file) in the first line.
pub fn write(path: &str, value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"-- ");
    // The path is a comment: a line break in it would end the comment.
    out.extend(
        path.bytes()
            .map(|b| if b == b'\n' || b == b'\r' { b' ' } else { b }),
    );
    out.extend_from_slice(b"\nreturn ");
    value_into(value, 0, &mut out);
    out.push(b'\n');
    out
}

fn value_into(v: &Value, indent: usize, out: &mut Vec<u8>) {
    match v {
        Value::Nil => out.extend_from_slice(b"nil"),
        Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::Number(n) => out.extend_from_slice(number(*n).as_bytes()),
        Value::Str(s) => quoted(s, out),
        Value::Table(t) => table_into(t, indent, out),
    }
}

fn key_into(k: &Key, out: &mut Vec<u8>) {
    match k {
        Key::Number(n) => out.extend_from_slice(number(*n).as_bytes()),
        Key::Str(s) => quoted(s, out),
        Key::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
    }
}

/// Lua's `tostring` of a key, which KOReader's sort uses when two keys differ in type.
fn key_string(k: &Key) -> Vec<u8> {
    match k {
        Key::Number(n) => number(*n).into_bytes(),
        Key::Str(s) => s.clone(),
        Key::Bool(b) => {
            if *b {
                b"true".to_vec()
            } else {
                b"false".to_vec()
            }
        }
    }
}

/// KOReader's order: keys of one type by `<`, keys of different types by their text.
fn ordered(t: &Table) -> Vec<&(Key, Value)> {
    let mut v: Vec<&(Key, Value)> = t.entries().iter().collect();
    v.sort_by(|(a, _), (b, _)| match (a, b) {
        (Key::Number(x), Key::Number(y)) => x.total_cmp(y),
        (Key::Str(x), Key::Str(y)) => x.cmp(y),
        (Key::Bool(x), Key::Bool(y)) => x.cmp(y),
        _ => key_string(a).cmp(&key_string(b)),
    });
    v
}

fn table_into(t: &Table, indent: usize, out: &mut Vec<u8>) {
    out.push(b'{');
    let entries = ordered(t);
    for (k, v) in &entries {
        out.push(b'\n');
        out.extend(std::iter::repeat_n(b' ', 4 * (indent + 1)));
        out.push(b'[');
        key_into(k, out);
        out.extend_from_slice(b"] = ");
        value_into(v, indent + 1, out);
        out.push(b',');
    }
    if !entries.is_empty() {
        out.push(b'\n');
        out.extend(std::iter::repeat_n(b' ', 4 * indent));
    }
    out.push(b'}');
}

/// LuaJIT's `tostring` of a number: C's `%.14g`.
pub fn number(n: f64) -> String {
    if n.is_nan() {
        // Not a value Lua can read back; KOReader never stores one.
        return "nil".into();
    }
    if n.is_infinite() {
        return if n > 0.0 {
            "1e999".into()
        } else {
            "-1e999".into()
        };
    }
    if n == 0.0 {
        return if n.is_sign_negative() {
            "-0".into()
        } else {
            "0".into()
        };
    }
    const P: i32 = 14;
    // The exponent after rounding to P significant digits decides the style.
    let sci = format!("{:.*e}", (P - 1) as usize, n);
    let (mantissa, exp) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..P).contains(&exp) {
        let m = trim_zeros(mantissa);
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{m}e{sign}{:02}", exp.abs())
    } else {
        let decimals = usize::try_from(P - 1 - exp).unwrap_or(0);
        trim_zeros(&format!("{n:.decimals$}")).to_owned()
    }
}

fn trim_zeros(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

/// `string.format("%q", s)` as LuaJIT does it.
fn quoted(s: &[u8], out: &mut Vec<u8>) {
    out.push(b'"');
    for (i, &c) in s.iter().enumerate() {
        match c {
            b'"' | b'\\' => {
                out.push(b'\\');
                out.push(c);
            }
            b'\n' => out.extend_from_slice(b"\\\n"),
            c if c < 0x20 || c == 0x7f => {
                let next_digit = s.get(i + 1).is_some_and(u8::is_ascii_digit);
                let text = if next_digit {
                    format!("\\{c:03}")
                } else {
                    format!("\\{c}")
                };
                out.extend_from_slice(text.as_bytes());
            }
            c => out.push(c),
        }
    }
    out.push(b'"');
}
