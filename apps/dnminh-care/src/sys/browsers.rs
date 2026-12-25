//! Where browsers save downloads, as each profile's own settings say.

use super::{files, long};
use serde::Deserialize;

#[derive(Deserialize, Default)]
struct Prefs {
    #[serde(default)]
    download: Download,
}

#[derive(Deserialize, Default)]
struct Download {
    #[serde(default)]
    default_directory: String,
}

/// The download folder a profile names, from the text of its Preferences file. That one entry is
/// all that is taken from the file; a profile that never changed it names none.
pub fn download_dir(prefs: &[u8]) -> Option<String> {
    let p: Prefs = serde_json::from_slice(prefs).ok()?;
    let d = p.download.default_directory.trim().trim_end_matches('\\').to_owned();
    (d.len() > 3 && d.as_bytes()[1] == b':').then_some(d)
}

/// Download folders of every profile of Chrome and its relatives, each once.
pub fn download_dirs() -> Vec<String> {
    let local = files::local();
    let mut out: Vec<String> = Vec::new();
    for base in
        [r"Google\Chrome\User Data", r"Microsoft\Edge\User Data", r"CocCoc\Browser\User Data", r"BraveSoftware\Brave-Browser\User Data"]
    {
        let root = format!(r"{local}\{base}");
        files::each(&root, |i| {
            if !i.is_dir() || !(i.name == "Default" || i.name.starts_with("Profile ")) {
                return;
            }
            let path = long(&format!(r"{root}\{}\Preferences", i.name));
            // Settings files run to a few megabytes at most.
            if !std::fs::metadata(&path).is_ok_and(|m| m.len() <= 64 << 20) {
                return;
            }
            if let Some(d) = std::fs::read(&path).ok().and_then(|b| download_dir(&b)) {
                if !out.iter().any(|x| x.eq_ignore_ascii_case(&d)) {
                    out.push(d);
                }
            }
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_download_folder() {
        let prefs = br#"{"browser":{"window_placement":{"left":10}},"download":{"default_directory":"D:\\Download\\Chrome Download\\","directory_upgrade":true},"profile":{"name":"Minh","password":"x"}}"#;
        assert_eq!(download_dir(prefs).as_deref(), Some(r"D:\Download\Chrome Download"));
        assert_eq!(download_dir(br#"{"download":{"prompt_for_download":true}}"#), None);
        assert_eq!(download_dir(br#"{"profile":{"name":"x"}}"#), None);
        assert_eq!(download_dir(br#"{"download":{"default_directory":"relative\\path"}}"#), None);
        assert_eq!(download_dir(b"not json"), None);
    }
}
