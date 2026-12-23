//! Friendly names for the folders that usually grow on a Windows laptop.

/// What the user can safely do about a growing place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Advice {
    /// A cache: covered by junk cleaning.
    Cache,
    /// Personal or app data: open it and look.
    Look,
    /// Managed by Windows; leave to Windows settings.
    Windows,
    /// A virtual disk that never shrinks by itself.
    Disk,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    pub advice: Advice,
}

/// (path fragment in lowercase, friendly name, advice). First match wins, so specific rows come first.
const PLACES: &[(&str, &str, Advice)] = &[
    (r"\zalopc\", "Zalo", Advice::Look),
    (r"\zalodata\", "Zalo", Advice::Look),
    (r"\zalo received files\", "Zalo · file nhận", Advice::Look),
    (r"\telegram desktop\tdata\user_data\", "Telegram · bộ nhớ đệm", Advice::Cache),
    (r"\telegram desktop\", "Telegram", Advice::Look),
    (r"\viberdownloads\", "Viber · file nhận", Advice::Look),
    (r"\viberpc\", "Viber", Advice::Look),
    (r"\google\chrome\user data\", "Chrome", Advice::Cache),
    (r"\microsoft\edge\user data\", "Edge", Advice::Cache),
    (r"\coccoc\browser\user data\", "Cốc Cốc", Advice::Cache),
    (r"\bravesoftware\", "Brave", Advice::Cache),
    (r"\mozilla\firefox\", "Firefox", Advice::Cache),
    (r"\discord\", "Discord", Advice::Cache),
    (r"\slack\", "Slack", Advice::Cache),
    (r"\spotify\", "Spotify", Advice::Cache),
    (r"\msteams_", "Teams", Advice::Cache),
    (r"\microsoft\teams\", "Teams", Advice::Cache),
    (r"\code\cache", "VS Code", Advice::Cache),
    (r"\code\user\", "VS Code", Advice::Look),
    (r"\.vscode\", "VS Code · tiện ích", Advice::Look),
    (r"\docker\", "Docker", Advice::Disk),
    (r"\lxss\", "WSL", Advice::Disk),
    (r"\canonicalgroup", "Ubuntu (WSL)", Advice::Disk),
    (r"\ldplayer", "LDPlayer", Advice::Disk),
    (r"\bluestacks", "BlueStacks", Advice::Disk),
    (r"\nox", "Nox", Advice::Disk),
    (r"\microsoft\outlook\", "Outlook · hộp thư", Advice::Look),
    (r"\outlook files\", "Outlook · hộp thư", Advice::Look),
    (r"\adobe\common\media cache", "Adobe · Media Cache", Advice::Cache),
    (r"\apple computer\mobilesync\", "iTunes · bản sao lưu iPhone", Advice::Look),
    (r"\apple\mobilesync\", "iTunes · bản sao lưu iPhone", Advice::Look),
    (r"\capcut\", "CapCut", Advice::Look),
    (r"\steamapps\", "Steam · game", Advice::Look),
    (r"\epic games\", "Epic Games", Advice::Look),
    (r"\riot games\", "Riot Games", Advice::Look),
    (r"\garena\", "Garena", Advice::Look),
    (r"\npm-cache\", "npm · bộ nhớ đệm", Advice::Cache),
    (r"\pnpm\store\", "pnpm · kho gói", Advice::Cache),
    (r"\pip\cache\", "pip · bộ nhớ đệm", Advice::Cache),
    (r"\.gradle\", "Gradle", Advice::Cache),
    (r"\.cargo\registry\", "Cargo", Advice::Cache),
    (r"\.nuget\packages\", "NuGet", Advice::Cache),
    (r"\appdata\local\temp\", "File tạm", Advice::Cache),
    (r"\windows defender\", "Microsoft Defender", Advice::Windows),
    (r"\windows\temp\", "File tạm Windows", Advice::Windows),
    (r"\windows\softwaredistribution\", "Windows Update", Advice::Windows),
    (r"\windows\winsxs\", "Thành phần Windows", Advice::Windows),
    (r"\windows\installer\", "Windows Installer", Advice::Windows),
    (r"\windows\logs\", "Nhật ký Windows", Advice::Windows),
    (r"\windows\livekernelreports\", "Báo cáo lỗi Windows", Advice::Windows),
    (r"\windows.old\", "Windows cũ", Advice::Windows),
    (r"\hiberfil.sys\", "File ngủ đông", Advice::Windows),
    (r"\pagefile.sys\", "Bộ nhớ ảo", Advice::Windows),
    (r"\swapfile.sys\", "Bộ nhớ ảo", Advice::Windows),
    (r"\$recycle.bin\", "Thùng rác", Advice::Cache),
    (r"\onedrive", "OneDrive", Advice::Look),
];

/// Known folders under the user profile.
const HOME: &[(&str, &str)] = &[
    ("downloads", "Downloads"),
    ("desktop", "Desktop"),
    ("documents", "Documents"),
    ("pictures", "Pictures"),
    ("videos", "Videos"),
    ("music", "Music"),
];

pub fn describe(path: &str) -> Place {
    let low = format!("{}\\", path.to_lowercase().trim_end_matches('\\'));
    let last = path.trim_end_matches('\\').rsplit('\\').next().unwrap_or(path);
    for (frag, name, advice) in PLACES {
        if let Some(at) = low.find(frag) {
            // Inside a known place, the last folder still helps: "Zalo · video".
            let rest = &low[at + frag.len()..];
            let deeper = rest.split('\\').filter(|s| !s.is_empty()).count();
            let name = if deeper > 0 && *advice == Advice::Look && !name.contains('·') && last.len() > 2 {
                format!("{name} · {last}")
            } else {
                (*name).to_owned()
            };
            return Place { name, advice: *advice };
        }
    }
    let parts: Vec<&str> = low.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.len() == 4 && parts[1] == "users" {
        if let Some((_, n)) = HOME.iter().find(|(k, _)| *k == parts[3]) {
            return Place { name: (*n).to_owned(), advice: Advice::Look };
        }
    }
    Place { name: last.to_owned(), advice: Advice::Look }
}

/// A place that is one thing to the user, whatever lies inside it.
pub fn is_whole(path: &str) -> bool {
    let low = format!("{}\\", path.to_lowercase().trim_end_matches('\\'));
    PLACES.iter().any(|(frag, _, advice)| *advice != Advice::Look && frag.ends_with('\\') && low.ends_with(frag))
}

/// Folders too broad to blame: the report looks inside them instead.
pub fn is_container(path: &str) -> bool {
    let low = path.to_lowercase();
    let parts: Vec<&str> = low.split('\\').filter(|s| !s.is_empty()).collect();
    match parts.len() {
        0 | 1 => true,
        2 => matches!(parts[1], "users" | "program files" | "program files (x86)" | "programdata" | "windows"),
        3 if parts[1] == "users" => true,
        _ => matches!(
            parts[parts.len() - 1],
            "appdata" | "local" | "roaming" | "locallow" | "packages" | "programs" | "microsoft" | "google" | "adobe"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_known_places() {
        let d = |p: &str| describe(p).name;
        assert_eq!(d(r"C:\Users\a\AppData\Local\Google\Chrome\User Data\Default\Cache"), "Chrome");
        assert_eq!(d(r"C:\Users\a\AppData\Roaming\ZaloData\media\video"), "Zalo · video");
        assert_eq!(d(r"C:\Users\a\Downloads"), "Downloads");
        assert_eq!(d(r"D:\Phim\Bộ mới"), "Bộ mới");
        assert_eq!(d(r"C:\hiberfil.sys"), "File ngủ đông");
        assert_eq!(describe(r"C:\Users\a\AppData\Local\Docker\wsl\disk\docker_data.vhdx").advice, Advice::Disk);
        assert!(is_whole(r"C:\ProgramData\Microsoft\Windows Defender") && is_whole(r"C:\Users\a\AppData\Local\Temp"));
        assert!(!is_whole(r"C:\Users\a\AppData\Local\CapCut") && !is_whole(r"C:\ProgramData\Microsoft"));
    }

    #[test]
    fn containers() {
        for p in [r"C:\", r"C:\Users", r"C:\Users\an", r"C:\Users\an\AppData\Local", r"C:\Program Files"] {
            assert!(is_container(p), "{p}");
        }
        for p in [r"C:\Users\an\Downloads", r"D:\Phim", r"C:\Users\an\AppData\Local\Zalo"] {
            assert!(!is_container(p), "{p}");
        }
    }
}
