// SPDX-License-Identifier: MIT OR Apache-2.0
//! A strict reader for the Lua that KOReader writes: `return` and one constant value.

use crate::{Key, MAX_DEPTH, MAX_FILE, Table, Value};

/// Why a file cannot be read. It is then left alone (docs/07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Byte offset where reading stopped.
    pub at: usize,
    /// What was wrong, for logs.
    pub what: &'static str,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.what, self.at)
    }
}

impl std::error::Error for Error {}

/// Read a settings file: comments, `return`, one value, nothing else.
pub fn parse(src: &[u8]) -> Result<Value, Error> {
    if src.len() > MAX_FILE {
        return Err(Error {
            at: 0,
            what: "file too large",
        });
    }
    let mut p = Parser {
        s: src,
        i: 0,
        entries: 0,
    };
    p.skip_space()?;
    if !p.eat_word(b"return") {
        return Err(p.err("expected return"));
    }
    let v = p.value(0)?;
    p.skip_space()?;
    if p.peek() == Some(b';') {
        p.i += 1;
        p.skip_space()?;
    }
    if p.i != src.len() {
        return Err(p.err("text after the value"));
    }
    Ok(v)
}

/// Most table entries in one file.
const MAX_ENTRIES: usize = 2_000_000;

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    entries: usize,
}

fn is_name_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}

fn is_name(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

impl Parser<'_> {
    fn err(&self, what: &'static str) -> Error {
        Error { at: self.i, what }
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn peek_at(&self, n: usize) -> Option<u8> {
        self.s.get(self.i + n).copied()
    }

    /// The level of a long bracket starting here (`[[` is 0, `[=[` is 1), without moving.
    fn long_bracket(&self) -> Option<usize> {
        if self.peek() != Some(b'[') {
            return None;
        }
        let mut n = 0;
        while self.peek_at(1 + n) == Some(b'=') {
            n += 1;
        }
        (self.peek_at(1 + n) == Some(b'[')).then_some(n)
    }

    /// Read a long bracket's body, from its opening.
    fn long_body(&mut self, level: usize) -> Result<Vec<u8>, Error> {
        self.i += level + 2;
        // A newline right after the opening is skipped, as in Lua.
        if self.peek() == Some(b'\r') {
            self.i += 1;
            if self.peek() == Some(b'\n') {
                self.i += 1;
            }
        } else if self.peek() == Some(b'\n') {
            self.i += 1;
            if self.peek() == Some(b'\r') {
                self.i += 1;
            }
        }
        let start = self.i;
        while self.i < self.s.len() {
            if self.s[self.i] == b']' {
                let mut n = 0;
                while self.peek_at(1 + n) == Some(b'=') {
                    n += 1;
                }
                if n == level && self.peek_at(1 + n) == Some(b']') {
                    let body = self.s[start..self.i].to_vec();
                    self.i += level + 2;
                    return Ok(body);
                }
            }
            self.i += 1;
        }
        Err(self.err("long bracket not closed"))
    }

    fn skip_space(&mut self) -> Result<(), Error> {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) => self.i += 1,
                Some(b'-') if self.peek_at(1) == Some(b'-') => {
                    self.i += 2;
                    if let Some(level) = self.long_bracket() {
                        self.long_body(level)?;
                    } else {
                        while let Some(c) = self.peek() {
                            if c == b'\n' {
                                break;
                            }
                            self.i += 1;
                        }
                    }
                }
                // A first line starting with # is skipped by Lua.
                Some(b'#') if self.i == 0 => {
                    while let Some(c) = self.peek() {
                        if c == b'\n' {
                            break;
                        }
                        self.i += 1;
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn word(&self) -> &[u8] {
        let mut j = self.i;
        if j < self.s.len() && is_name_start(self.s[j]) {
            while j < self.s.len() && is_name(self.s[j]) {
                j += 1;
            }
        }
        &self.s[self.i..j]
    }

    fn eat_word(&mut self, w: &[u8]) -> bool {
        if self.word() == w {
            self.i += w.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        self.skip_space()?;
        match self.peek() {
            Some(b'{') => self.table(depth + 1).map(Value::Table),
            Some(b'"' | b'\'') => self.short_string().map(Value::Str),
            Some(b'[') if self.long_bracket().is_some() => {
                let level = self.long_bracket().unwrap_or(0);
                self.long_body(level).map(Value::Str)
            }
            Some(b'-' | b'.' | b'0'..=b'9') => self.number().map(Value::Number),
            _ => match self.word() {
                b"nil" => {
                    self.i += 3;
                    Ok(Value::Nil)
                }
                b"true" => {
                    self.i += 4;
                    Ok(Value::Bool(true))
                }
                b"false" => {
                    self.i += 5;
                    Ok(Value::Bool(false))
                }
                _ => Err(self.err("expected a constant value")),
            },
        }
    }

    fn table(&mut self, depth: usize) -> Result<Table, Error> {
        if depth > MAX_DEPTH {
            return Err(self.err("tables nested too deeply"));
        }
        self.i += 1; // {
        let mut t = Table::new();
        let mut next_index = 1.0f64;
        loop {
            self.skip_space()?;
            if self.peek() == Some(b'}') {
                self.i += 1;
                return Ok(t);
            }
            self.entries += 1;
            if self.entries > MAX_ENTRIES {
                return Err(self.err("too many entries"));
            }
            let (key, value) = if self.peek() == Some(b'[') && self.long_bracket().is_none() {
                self.i += 1;
                let key = match self.value(depth)? {
                    Value::Number(n) if !n.is_nan() => Key::Number(n),
                    Value::Str(s) => Key::Str(s),
                    Value::Bool(b) => Key::Bool(b),
                    _ => return Err(self.err("key must be a number, string or boolean")),
                };
                self.skip_space()?;
                if self.peek() != Some(b']') {
                    return Err(self.err("expected ]"));
                }
                self.i += 1;
                self.expect_equals()?;
                (key, self.value(depth)?)
            } else if self.peek().is_some_and(is_name_start)
                && !matches!(self.word(), b"nil" | b"true" | b"false")
            {
                let name = self.word().to_vec();
                self.i += name.len();
                self.expect_equals()?;
                (Key::Str(name), self.value(depth)?)
            } else {
                let v = self.value(depth)?;
                let k = Key::Number(next_index);
                next_index += 1.0;
                (k, v)
            };
            t.set(key, value);
            self.skip_space()?;
            match self.peek() {
                Some(b',' | b';') => self.i += 1,
                Some(b'}') => {}
                _ => return Err(self.err("expected , or }")),
            }
        }
    }

    fn expect_equals(&mut self) -> Result<(), Error> {
        self.skip_space()?;
        if self.peek() != Some(b'=') || self.peek_at(1) == Some(b'=') {
            return Err(self.err("expected ="));
        }
        self.i += 1;
        Ok(())
    }

    fn number(&mut self) -> Result<f64, Error> {
        let negative = if self.peek() == Some(b'-') {
            self.i += 1;
            self.skip_space()?;
            true
        } else {
            false
        };
        let start = self.i;
        let n = if self.peek() == Some(b'0') && matches!(self.peek_at(1), Some(b'x' | b'X')) {
            self.i += 2;
            let digits = self.i;
            let mut v = 0f64;
            while let Some(d) = self.peek().and_then(|c| char::from(c).to_digit(16)) {
                v = v * 16.0 + f64::from(d);
                self.i += 1;
            }
            if self.i == digits {
                return Err(self.err("bad number"));
            }
            v
        } else {
            while let Some(c) = self.peek() {
                let sign_after_e = (c == b'+' || c == b'-')
                    && self.i > start
                    && matches!(self.s[self.i - 1], b'e' | b'E');
                if c.is_ascii_digit() || c == b'.' || c == b'e' || c == b'E' || sign_after_e {
                    self.i += 1;
                } else {
                    break;
                }
            }
            let text =
                std::str::from_utf8(&self.s[start..self.i]).map_err(|_| self.err("bad number"))?;
            text.parse::<f64>().map_err(|_| self.err("bad number"))?
        };
        if self.peek().is_some_and(is_name) {
            return Err(self.err("bad number"));
        }
        Ok(if negative { -n } else { n })
    }

    fn short_string(&mut self) -> Result<Vec<u8>, Error> {
        let quote = self.s[self.i];
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.err("string not closed"));
            };
            self.i += 1;
            match c {
                c if c == quote => return Ok(out),
                b'\n' | b'\r' => return Err(self.err("line break in a string")),
                b'\\' => {
                    let Some(e) = self.peek() else {
                        return Err(self.err("string not closed"));
                    };
                    self.i += 1;
                    match e {
                        b'a' => out.push(7),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'v' => out.push(11),
                        b'\\' | b'"' | b'\'' => out.push(e),
                        b'\n' | b'\r' => {
                            out.push(b'\n');
                            // \r\n and \n\r count as one line break.
                            if let Some(n) = self.peek()
                                && (n == b'\n' || n == b'\r')
                                && n != e
                            {
                                self.i += 1;
                            }
                        }
                        b'0'..=b'9' => {
                            let mut v = u32::from(e - b'0');
                            for _ in 0..2 {
                                match self.peek() {
                                    Some(d @ b'0'..=b'9') => {
                                        v = v * 10 + u32::from(d - b'0');
                                        self.i += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(u8::try_from(v).map_err(|_| self.err("escape too large"))?);
                        }
                        b'x' => {
                            let h = |c: Option<u8>| c.and_then(|c| char::from(c).to_digit(16));
                            let (Some(a), Some(b)) = (h(self.peek()), h(self.peek_at(1))) else {
                                return Err(self.err("bad \\x escape"));
                            };
                            self.i += 2;
                            out.push(u8::try_from(a * 16 + b).unwrap_or(0));
                        }
                        b'z' => {
                            while matches!(
                                self.peek(),
                                Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
                            ) {
                                self.i += 1;
                            }
                        }
                        b'u' => {
                            if self.peek() != Some(b'{') {
                                return Err(self.err("bad \\u escape"));
                            }
                            self.i += 1;
                            let mut v: u32 = 0;
                            let mut digits = 0;
                            while let Some(d) = self.peek().and_then(|c| char::from(c).to_digit(16))
                            {
                                v = v
                                    .checked_mul(16)
                                    .and_then(|v| v.checked_add(d))
                                    .ok_or_else(|| self.err("bad \\u escape"))?;
                                digits += 1;
                                self.i += 1;
                            }
                            if digits == 0 || self.peek() != Some(b'}') {
                                return Err(self.err("bad \\u escape"));
                            }
                            self.i += 1;
                            let ch = char::from_u32(v).ok_or_else(|| self.err("bad \\u escape"))?;
                            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        _ => return Err(self.err("unknown escape")),
                    }
                }
                c => out.push(c),
            }
        }
    }
}
