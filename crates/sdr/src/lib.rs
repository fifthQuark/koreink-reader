// SPDX-License-Identifier: MIT OR Apache-2.0
//! KOReader's book settings file, `metadata.<extension>.lua` in `<book>.sdr/` (docs/07, "Highlights,
//! notes and bookmarks").
//!
//! KOReader loads the file as a Lua program. This crate never runs it: [`parse`] accepts only
//! `return` followed by one value made of strings, numbers, `true`, `false`, `nil` and tables, under
//! limits on size and depth, and anything else is an error. Every field is kept, known or not, so
//! the file can be written back with only the fields the reader changed.
//!
//! [`write`] gives what KOReader itself writes (its `frontend/dump.lua` with ordered keys): the same
//! key order, number format and string escapes, byte for byte, as `tests/examples` shows.
#![forbid(unsafe_code)]

pub mod file;
mod parse;
mod write;

pub use parse::{Error, parse};
pub use write::{number, write};

/// Largest file read.
pub const MAX_FILE: usize = 32 * 1024 * 1024;
/// Deepest nesting of tables.
pub const MAX_DEPTH: usize = 32;

/// A Lua value as KOReader stores it. LuaJIT has one number type, a double.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `nil`.
    Nil,
    /// `true` or `false`.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A string: bytes, usually UTF-8.
    Str(Vec<u8>),
    /// A table, with its entries in the order read.
    Table(Table),
}

/// A table key. Lua also allows other kinds; a file with one is refused.
#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    /// A number, such as an array index.
    Number(f64),
    /// A string.
    Str(Vec<u8>),
    /// `true` or `false`.
    Bool(bool),
}

/// Entries of a table, in the order read. A key appears once; a later duplicate replaces it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    entries: Vec<(Key, Value)>,
}

impl Table {
    /// An empty table.
    pub fn new() -> Table {
        Table::default()
    }

    /// The entries in order.
    pub fn entries(&self) -> &[(Key, Value)] {
        &self.entries
    }

    /// The value for `key`.
    pub fn get(&self, key: &Key) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The value for a string key.
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.get(&Key::Str(name.as_bytes().to_vec()))
    }

    /// A string field as text, if it is valid UTF-8.
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.field(name)? {
            Value::Str(s) => std::str::from_utf8(s).ok(),
            _ => None,
        }
    }

    /// A number field.
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.field(name)? {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// A table field.
    pub fn table(&self, name: &str) -> Option<&Table> {
        match self.field(name)? {
            Value::Table(t) => Some(t),
            _ => None,
        }
    }

    /// Set `key` to `value`, keeping its place if it is already there. Setting `nil` removes it, as
    /// in Lua.
    pub fn set(&mut self, key: Key, value: Value) {
        if matches!(value, Value::Nil) {
            self.entries.retain(|(k, _)| *k != key);
            return;
        }
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 = value,
            None => self.entries.push((key, value)),
        }
    }

    /// Set a string key.
    pub fn set_field(&mut self, name: &str, value: Value) {
        self.set(Key::Str(name.as_bytes().to_vec()), value);
    }

    /// The array part: values at keys 1, 2, 3 and on, until the first gap.
    pub fn array(&self) -> Vec<&Value> {
        let mut out = Vec::new();
        let mut i = 1.0;
        while let Some(v) = self.get(&Key::Number(i)) {
            out.push(v);
            i += 1.0;
        }
        out
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Value {
    /// A string value from text.
    pub fn text(s: &str) -> Value {
        Value::Str(s.as_bytes().to_vec())
    }
}
