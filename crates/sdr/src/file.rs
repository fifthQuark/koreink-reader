// SPDX-License-Identifier: MIT OR Apache-2.0
//! Where the file lives and how it is replaced, as KOReader does it (docs/07).

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::{Value, parse, write};

/// `<book without its last extension>.sdr`, beside the book or under `root` when notes are not
/// shared (`~/.local/share/koreink-reader/notes`, mirroring the book's full path the way KOReader's
/// `docsettings` folder does).
pub fn sidecar_dir(book: &Path, root: Option<&Path>) -> PathBuf {
    let stem = match (book.parent(), book.file_stem()) {
        (Some(dir), Some(stem)) => dir.join(stem),
        _ => book.to_owned(),
    };
    let mut name = stem.into_os_string();
    name.push(".sdr");
    let dir = PathBuf::from(name);
    match root {
        Some(r) => {
            let rel = dir.strip_prefix("/").unwrap_or(&dir);
            r.join(rel)
        }
        None => dir,
    }
}

/// `metadata.<last extension>.lua`, or `metadata._.lua` for a book without one.
pub fn file_name(book: &Path) -> String {
    let ext = book.extension().and_then(|e| e.to_str()).unwrap_or("_");
    format!("metadata.{ext}.lua")
}

/// Why loading or saving failed.
#[derive(Debug)]
pub enum FileError {
    /// Reading or writing.
    Io(std::io::Error),
    /// The file is not one this crate can read. It is left alone.
    Unreadable(crate::Error),
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileError::Io(e) => e.fmt(f),
            FileError::Unreadable(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for FileError {}

/// The file's value, or `None` when there is no file yet.
pub fn load(file: &Path) -> Result<Option<Value>, FileError> {
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(FileError::Io(e)),
    };
    parse(&bytes).map(Some).map_err(FileError::Unreadable)
}

/// Replace the file: the old one is kept as `.old`, the new one is written to a temporary file,
/// flushed and renamed into place, so a power cut leaves one whole file.
pub fn save(file: &Path, value: &Value) -> Result<(), FileError> {
    let dir = file.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(FileError::Io)?;
    let mut tmp_name = file.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    {
        let mut f = std::fs::File::create(&tmp).map_err(FileError::Io)?;
        f.write_all(&write(&file.to_string_lossy(), value))
            .map_err(FileError::Io)?;
        f.sync_all().map_err(FileError::Io)?;
    }
    if file.exists() {
        let mut old = file.as_os_str().to_owned();
        old.push(".old");
        std::fs::copy(file, PathBuf::from(old)).map_err(FileError::Io)?;
    }
    std::fs::rename(&tmp, file).map_err(FileError::Io)?;
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places() {
        let b = Path::new("/mnt/books/The Harbor Clock.epub");
        assert_eq!(
            sidecar_dir(b, None),
            Path::new("/mnt/books/The Harbor Clock.sdr")
        );
        assert_eq!(
            sidecar_dir(
                b,
                Some(Path::new("/home/me/.local/share/koreink-reader/notes"))
            ),
            Path::new("/home/me/.local/share/koreink-reader/notes/mnt/books/The Harbor Clock.sdr")
        );
        assert_eq!(file_name(b), "metadata.epub.lua");
        assert_eq!(file_name(Path::new("/x/README")), "metadata._.lua");
        assert_eq!(
            sidecar_dir(Path::new("/x/a.b.pdf"), None),
            Path::new("/x/a.b.sdr")
        );
    }

    #[test]
    fn save_keeps_the_old_file() {
        let dir = std::env::temp_dir().join(format!("sdr-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = dir.join("book.sdr/metadata.epub.lua");
        assert!(matches!(load(&f), Ok(None)));
        let mut t = crate::Table::new();
        t.set_field("percent_finished", Value::Number(0.25));
        assert!(save(&f, &Value::Table(t.clone())).is_ok());
        t.set_field("percent_finished", Value::Number(0.5));
        assert!(save(&f, &Value::Table(t.clone())).is_ok());
        assert_eq!(load(&f).ok().flatten(), Some(Value::Table(t)));
        let old =
            std::fs::read_to_string(dir.join("book.sdr/metadata.epub.lua.old")).unwrap_or_default();
        assert!(old.contains("0.25"));
        std::fs::write(&f, "return os.exit()").ok();
        assert!(matches!(load(&f), Err(FileError::Unreadable(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
