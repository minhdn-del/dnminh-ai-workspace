//! Small files on disk, written so that a crash never leaves a half-written one behind.

use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn sibling(path: &Path, ext: &str) -> PathBuf {
    let mut n = path.file_name().unwrap_or_default().to_os_string();
    n.push(ext);
    path.with_file_name(n)
}

pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = sibling(path, ".new");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

pub fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    write_atomic(path, &serde_json::to_vec(value).map_err(io::Error::other)?)
}

/// Loads a JSON file. A broken file is set aside as `.bad` and the default is used.
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(data) = fs::read(path) else { return T::default() };
    match serde_json::from_slice(&data) {
        Ok(v) => v,
        Err(_) => {
            let _ = fs::rename(path, sibling(path, ".bad"));
            T::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::Settings;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("care-store-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn round_trips() {
        let p = dir("rt").join("sub").join("s.json");
        let s = Settings { ram_limit: 70, ..Default::default() };
        save_json(&p, &s).unwrap();
        save_json(&p, &s).unwrap();
        assert_eq!(load_json::<Settings>(&p), s);
        assert!(!sibling(&p, ".new").exists());
    }

    #[test]
    fn broken_file_is_set_aside() {
        let p = dir("bad").join("s.json");
        fs::write(&p, b"{oops").unwrap();
        assert_eq!(load_json::<Settings>(&p), Settings::default());
        assert!(!p.exists() && sibling(&p, ".bad").exists());
    }
}
