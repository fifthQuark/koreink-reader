// SPDX-License-Identifier: MIT OR Apache-2.0
//! Telling Kore Ink which book is open, so it can keep reading times (Kore Ink's docs/01, the
//! control socket's `reading` command), and when a page was turned, so it redraws the whole
//! screen with the new page rather than only the text that changed (`page-turned`). Nothing
//! happens when the reader runs without Kore Ink.

use std::io::Write as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Kore Ink's control socket, as `koreinkctl` finds it.
fn socket_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KOREINK_SOCKET").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(d).join("koreink.sock"))
}

/// A JSON string.
fn json_string(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if u32::from(c) < 0x20 => o.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// The line sent for `path`.
fn line(path: &Path) -> Option<String> {
    let p = path.to_str()?;
    (path.is_absolute() && p.len() <= 4096)
        .then(|| format!("{{\"cmd\":\"reading\",\"path\":{}}}\n", json_string(p)))
}

/// Say that `path` is open, in the background.
pub fn reading(path: &Path) {
    let (Some(sock), Some(line)) = (socket_path(), line(path)) else {
        return;
    };
    std::thread::spawn(move || {
        if let Ok(mut s) = UnixStream::connect(sock) {
            let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
            let _ = s.write_all(line.as_bytes());
        }
    });
}

/// The line sent when a page was turned.
const PAGE_TURNED: &str = "{\"cmd\":\"page-turned\"}\n";

/// Say that a page was turned. Sent before the new page is drawn and without waiting for a
/// thread, so Kore Ink has it by the time the page arrives; a socket that does not take it at
/// once is given up on.
pub fn page_turned() {
    let Some(sock) = socket_path() else {
        return;
    };
    if let Ok(mut s) = UnixStream::connect(sock) {
        let _ = s.set_write_timeout(Some(Duration::from_millis(50)));
        let _ = s.write_all(PAGE_TURNED.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_kore_ink_reads() {
        assert_eq!(
            line(Path::new("/b/a \"q\"\\.epub")).as_deref(),
            Some("{\"cmd\":\"reading\",\"path\":\"/b/a \\\"q\\\"\\\\.epub\"}\n")
        );
        assert_eq!(line(Path::new("relative.epub")), None);
    }

    #[test]
    fn the_page_turned_line() {
        assert_eq!(PAGE_TURNED, "{\"cmd\":\"page-turned\"}\n");
    }

    #[test]
    fn sends_one_line_to_the_socket() {
        use std::io::Read as _;
        let dir = std::env::temp_dir().join(format!("koreink-reader-sock-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let sock = dir.join("koreink.sock");
        let _ = std::fs::remove_file(&sock);
        let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        let (mut conn, _) = {
            let s = sock.clone();
            let l = line(Path::new("/books/x.epub")).unwrap();
            std::thread::spawn(move || {
                let mut c = UnixStream::connect(s).unwrap();
                c.write_all(l.as_bytes()).unwrap();
            });
            listener.accept().unwrap()
        };
        let mut got = String::new();
        conn.read_to_string(&mut got).unwrap();
        assert_eq!(got, "{\"cmd\":\"reading\",\"path\":\"/books/x.epub\"}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
