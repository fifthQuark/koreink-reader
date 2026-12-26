// SPDX-License-Identifier: MIT OR Apache-2.0
//! Sync my place (Kore Ink's docs/07, "Reading-progress sync stays in the reader"): KOReader's
//! progress sync, which KOReader's own server and CrossPoint Sync both speak. A book is known by
//! KOReader's partial MD5 of its file, and a place by the engine's XPointer, which is the same
//! engine as KOReader's, so a place saved in KOReader opens here and back.
//!
//! The account is kept in `~/.config/koreink/reader-sync.conf`: the server, the user name and
//! the key, which is the MD5 of the password as the protocol wants it; never the password. Kore
//! Ink's Settings > Accounts keeps the same file, with lines of its own that are kept as they
//! are. There is no built-in server: the owner types their own server's address (Kore Ink's
//! D84). How often to sync and whether to sync before sleep are in the file too, and set in
//! either place.
//! No GTK here, so it can be tested alone; the calls block and run off the main thread.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use gtk4::glib;

/// How often the place can be synced by itself while a book is open, in minutes; 0 is never.
pub const EVERY_CHOICES: [u32; 4] = [0, 15, 30, 60];

/// How often unless changed, in minutes, as in Kore Ink.
pub const EVERY_DEFAULT: u32 = 30;

/// How long a call may take.
const TIMEOUT: Duration = Duration::from_secs(15);

/// A sync account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The server, such as `https://sync.example.org`, with no slash at the end.
    pub server: String,
    /// The user name.
    pub user: String,
    /// MD5 of the password, in lower case hex.
    pub key: String,
    /// This device's id, made once.
    pub device_id: String,
    /// Sync is on.
    pub on: bool,
    /// The server also speaks CrossPoint Sync's API, so it can forget a book.
    pub extended: bool,
    /// Sync the place by itself this often, in minutes, while a book is open; 0 is never.
    pub every: u32,
    /// Send the place before the device sleeps.
    pub on_sleep: bool,
    /// Lines this reader does not use, such as Kore Ink's own, kept as they are.
    extra: Vec<(String, String)>,
}

impl Default for Account {
    fn default() -> Account {
        Account {
            server: String::new(),
            user: String::new(),
            key: String::new(),
            device_id: String::new(),
            on: false,
            extended: false,
            every: EVERY_DEFAULT,
            on_sleep: true,
            extra: Vec::new(),
        }
    }
}

/// A place another device saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    /// The engine's XPointer.
    pub progress: String,
    /// 0 to 1.
    pub percentage: f64,
    /// The other device's name.
    pub device: String,
    /// The other device's id.
    pub device_id: String,
}

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    /// No answer: no network, or the server is down.
    Offline(String),
    /// The server says the user name or password is wrong.
    Unauthorized,
    /// The user name is taken, when creating an account.
    Taken,
    /// Any other answer.
    Server(u32),
}

fn config_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("koreink").join("reader-sync.conf"))
}

/// Servers that older versions filled in by themselves.
const OLD_BUILT_IN: [&str; 2] = [
    "https://sync.koreader.rocks",
    "https://sync.crosspointreader.com",
];

impl Account {
    /// The saved account, or an empty one with a new device id.
    pub fn load() -> Account {
        let mut a = config_file()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| Account::parse(&s))
            .unwrap_or_default();
        if a.device_id.is_empty() {
            a.device_id = glib::uuid_string_random().replace('-', "");
            let _ = a.save();
        }
        a
    }

    fn parse(text: &str) -> Account {
        let mut a = Account::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim().to_owned();
            match k.trim() {
                "server" => a.server = v.trim_end_matches('/').to_owned(),
                "user" => a.user = v,
                "key" => a.key = v,
                "device_id" => a.device_id = v,
                "on" => a.on = v == "true",
                "extended" => a.extended = v == "true",
                "sync_every" => {
                    a.every = v
                        .parse()
                        .ok()
                        .filter(|m| EVERY_CHOICES.contains(m))
                        .unwrap_or(EVERY_DEFAULT);
                }
                "sync_on_sleep" => a.on_sleep = v != "false",
                k if !k.is_empty() && !k.starts_with('#') => a.extra.push((k.to_owned(), v)),
                _ => {}
            }
        }
        // Older versions filled in another project's server before anyone signed in. With no
        // sign-in behind it, that address is not the owner's choice, so it is not shown.
        if a.key.is_empty() && OLD_BUILT_IN.contains(&a.server.as_str()) {
            a.server.clear();
        }
        a
    }

    /// Keep the account, readable only by its owner.
    pub fn save(&self) -> std::io::Result<()> {
        let p = config_file().ok_or_else(|| std::io::Error::other("no home folder"))?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let text = self.format();
        let tmp = p.with_extension("conf.new");
        std::fs::write(&tmp, text)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(tmp, p)
    }

    /// The file's text.
    fn format(&self) -> String {
        let mut text = format!(
            "server = {}\nuser = {}\nkey = {}\ndevice_id = {}\non = {}\nextended = {}\nsync_every = {}\nsync_on_sleep = {}\n",
            self.server,
            self.user,
            self.key,
            self.device_id,
            self.on,
            self.extended,
            self.every,
            self.on_sleep
        );
        for (k, v) in &self.extra {
            text.push_str(&format!("{k} = {v}\n"));
        }
        text
    }

    /// Signed in: a server, a user and a key.
    pub fn signed_in(&self) -> bool {
        !self.server.is_empty() && !self.user.is_empty() && !self.key.is_empty()
    }

    /// The key for `password`, as the protocol wants it.
    pub fn key_for(password: &str) -> String {
        md5_hex(password.as_bytes())
    }

    /// Check the user name and key with the server.
    pub fn check(&self) -> Result<(), SyncError> {
        let (code, _) = self.request("GET", "/users/auth", None)?;
        match code {
            200 => Ok(()),
            401 | 403 => Err(SyncError::Unauthorized),
            c => Err(SyncError::Server(c)),
        }
    }

    /// Make a new account on the server, with this user name and key.
    pub fn create(&self) -> Result<(), SyncError> {
        let body = serde_json::json!({ "username": self.user, "password": self.key });
        let (code, _) = self.request("POST", "/users/create", Some(&body.to_string()))?;
        match code {
            200 | 201 => Ok(()),
            402 | 409 => Err(SyncError::Taken),
            401 | 403 => Err(SyncError::Unauthorized),
            c => Err(SyncError::Server(c)),
        }
    }

    /// Save this device's place in `document`.
    pub fn push(&self, document: &str, progress: &str, percentage: f64) -> Result<(), SyncError> {
        let body = serde_json::json!({
            "document": document,
            "progress": progress,
            "percentage": (percentage.clamp(0.0, 1.0) * 10_000.0).round() / 10_000.0,
            "device": device_name(),
            "device_id": self.device_id,
        });
        let (code, _) = self.request("PUT", "/syncs/progress", Some(&body.to_string()))?;
        match code {
            200..=202 => Ok(()),
            401 | 403 => Err(SyncError::Unauthorized),
            c => Err(SyncError::Server(c)),
        }
    }

    /// The last place saved for `document` by any device, if any.
    pub fn pull(&self, document: &str) -> Result<Option<Remote>, SyncError> {
        let (code, body) = self.request("GET", &format!("/syncs/progress/{document}"), None)?;
        match code {
            200 => Ok(parse_remote(&body)),
            401 | 403 => Err(SyncError::Unauthorized),
            404 => Ok(None),
            c => Err(SyncError::Server(c)),
        }
    }

    /// True when the server can forget a book, as CrossPoint Sync can.
    pub fn can_forget(&self) -> bool {
        self.signed_in() && self.extended
    }

    /// Whether the server speaks CrossPoint Sync's API as well, asked once after signing in.
    pub fn speaks_extended(&self) -> bool {
        matches!(self.request("GET", "/api/v1/progress", None), Ok((200, _)))
    }

    /// Ask CrossPoint Sync to forget `document`: its place on every device, its highlights,
    /// notes and statistics. Only CrossPoint Sync can; KOReader's own server keeps places.
    pub fn forget(&self, document: &str) -> Result<(), SyncError> {
        let (code, _) = self.request("DELETE", &format!("/api/v1/progress/{document}"), None)?;
        match code {
            200..=204 | 404 => Ok(()),
            401 | 403 => Err(SyncError::Unauthorized),
            c => Err(SyncError::Server(c)),
        }
    }

    fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
    ) -> Result<(u32, String), SyncError> {
        let offline = |e: curl::Error| SyncError::Offline(e.to_string());
        let mut h = curl::easy::Easy::new();
        h.url(&format!("{}{path}", self.server.trim_end_matches('/')))
            .map_err(offline)?;
        h.timeout(TIMEOUT).map_err(offline)?;
        h.useragent("koreink-reader").map_err(offline)?;
        let mut headers = curl::easy::List::new();
        for line in [
            "Accept: application/vnd.koreader.v1+json".to_owned(),
            "Content-Type: application/json".to_owned(),
            format!("x-auth-user: {}", self.user),
            format!("x-auth-key: {}", self.key),
        ] {
            headers.append(&line).map_err(offline)?;
        }
        h.http_headers(headers).map_err(offline)?;
        let send = body.unwrap_or("").as_bytes().to_vec();
        match method {
            "GET" => h.get(true).map_err(offline)?,
            "POST" => h.post(true).map_err(offline)?,
            _ => h.custom_request(method).map_err(offline)?,
        }
        if body.is_some() {
            h.post_field_size(send.len() as u64).map_err(offline)?;
            if method != "POST" {
                h.upload(true).map_err(offline)?;
                h.in_filesize(send.len() as u64).map_err(offline)?;
            }
        }
        let mut answer = Vec::new();
        {
            let mut out = &send[..];
            let mut t = h.transfer();
            t.read_function(move |buf| Ok(out.read(buf).unwrap_or(0)))
                .map_err(offline)?;
            t.write_function(|data| {
                if answer.len() < 64 * 1024 {
                    answer.extend_from_slice(data);
                }
                Ok(data.len())
            })
            .map_err(offline)?;
            t.perform().map_err(offline)?;
        }
        let code = h.response_code().map_err(offline)?;
        Ok((code, String::from_utf8_lossy(&answer).into_owned()))
    }
}

fn parse_remote(body: &str) -> Option<Remote> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let progress = v.get("progress")?.as_str()?.to_owned();
    if progress.is_empty() {
        return None;
    }
    let percentage = v.get("percentage").and_then(|p| {
        p.as_f64()
            .or_else(|| p.as_str().and_then(|s| s.parse().ok()))
    })?;
    Some(Remote {
        progress,
        percentage: percentage.clamp(0.0, 1.0),
        device: v
            .get("device")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
        device_id: v
            .get("device_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned(),
    })
}

/// The name other devices see: the machine's own name, or Kore Ink.
pub fn device_name() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s.len() < 64)
        .unwrap_or_else(|| "Kore Ink".to_owned())
}

fn md5_hex(data: &[u8]) -> String {
    glib::Checksum::new(glib::ChecksumType::Md5)
        .and_then(|mut c| {
            c.update(data);
            c.string()
        })
        .unwrap_or_default()
}

/// KOReader's partial MD5 of a book file: 1 KiB at 0, then at 1 KiB, 4 KiB, 16 KiB and on, up to
/// 1 GiB, as far as the file goes. This is the book's name on the server.
pub fn document_id(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut c = glib::Checksum::new(glib::ChecksumType::Md5)?;
    let mut buf = vec![0_u8; 1024];
    for i in -1_i32..=10 {
        let offset: u64 = if i < 0 { 0 } else { 1024_u64 << (2 * i) };
        f.seek(SeekFrom::Start(offset)).ok()?;
        let mut got = 0;
        while got < buf.len() {
            match f.read(&mut buf[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(_) => return None,
            }
        }
        if got == 0 {
            break;
        }
        c.update(&buf[..got]);
    }
    c.string()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn an_old_built_in_server_with_no_sign_in_is_dropped() {
        let a = Account::parse("server = https://sync.crosspointreader.com/\n");
        assert_eq!(a.server, "");
        let a = Account::parse("server = https://sync.koreader.rocks\nuser = a\nkey = k\n");
        assert_eq!(a.server, "https://sync.koreader.rocks");
        let a = Account::parse("server = https://sync.example.org\n");
        assert_eq!(a.server, "https://sync.example.org");
    }

    #[test]
    fn keys_and_ids_match_koreader() {
        assert_eq!(
            Account::key_for("secret"),
            "5ebe2294ecd0e0f08eab7690d2a6ee69"
        );
        let p = std::env::temp_dir().join(format!("koreink-sync-{}", std::process::id()));
        let data: Vec<u8> = (0..20_000_u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&p, &data).unwrap();
        // The same as KOReader's util.partialMD5 on this file, worked out by hand: the parts at
        // 0, 1024, 4096 and 16384 (the last one shorter).
        let mut c = glib::Checksum::new(glib::ChecksumType::Md5).unwrap();
        for (start, end) in [(0, 1024), (1024, 2048), (4096, 5120), (16384, 17408)] {
            c.update(&data[start..end]);
        }
        assert_eq!(document_id(&p), c.string());
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn remote_places_are_read() {
        let r = parse_remote(
            r#"{"document":"x","progress":"/body/DocFragment[3]/body/p[2]/text().0","percentage":0.36,"device":"boox","device_id":"A1","timestamp":1}"#,
        )
        .unwrap();
        assert_eq!(r.percentage, 0.36);
        assert_eq!(r.device, "boox");
        assert_eq!(parse_remote("{}"), None);
        assert_eq!(parse_remote(r#"{"progress":"","percentage":0}"#), None);
    }

    #[test]
    fn the_account_file_reads_back() {
        let a = Account {
            server: "https://sync.example.org".into(),
            user: "lane".into(),
            key: "abc".into(),
            device_id: "d1".into(),
            on: true,
            extended: true,
            every: 15,
            on_sleep: false,
            extra: Vec::new(),
        };
        assert_eq!(Account::parse(&a.format()), a);
        assert!(a.signed_in());
        assert!(a.can_forget());
        // A file from before: how often and before sleep are as in Kore Ink unless set.
        let old = Account::parse("server = https://sync.example.org/\nuser = lane\n");
        assert_eq!(old.server, "https://sync.example.org");
        assert_eq!((old.every, old.on_sleep), (EVERY_DEFAULT, true));
        assert_eq!(Account::parse("sync_every = 5\n").every, EVERY_DEFAULT);
    }

    #[test]
    fn kore_inks_own_lines_are_kept() {
        // Kore Ink's Settings > Accounts writes lines this reader does not use; saving here
        // must not lose them.
        let text = "server = https://sync.example.org\nuser = lane\nkey = abc\nsync_highlights = false\nlast_sync = 1752345678\n";
        let a = Account::parse(text);
        let saved = a.format();
        assert!(saved.contains("sync_highlights = false\n"), "{saved}");
        assert!(saved.contains("last_sync = 1752345678\n"), "{saved}");
        assert_eq!(Account::parse(&saved), a);
    }
}
