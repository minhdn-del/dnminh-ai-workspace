//! Friendly names for the folders that usually grow on a Windows laptop.

/// What the user can safely do about a growing place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Advice {
    /// Nothing but cache, and covered by junk cleaning.
    Cache,
    /// Program data that is partly cache, such as a browser profile.
    Mixed,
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
    (r"\telegram desktop\tdata\user_data\", "Telegram · bộ nhớ đệm", Advice::Look),
    (r"\telegram desktop\", "Telegram", Advice::Look),
    (r"\viberdownloads\", "Viber · file nhận", Advice::Look),
    (r"\viberpc\", "Viber", Advice::Look),
    (r"\whatsappdesktop_", "WhatsApp", Advice::Look),
    (r"\wechat files\", "WeChat · file nhận", Advice::Look),
    (r"\documents\zoom\", "Zoom · bản ghi", Advice::Look),
    (r"\google\chrome\user data\", "Chrome", Advice::Mixed),
    (r"\microsoft\edge\user data\", "Edge", Advice::Mixed),
    (r"\coccoc\browser\user data\", "Cốc Cốc", Advice::Mixed),
    (r"\bravesoftware\", "Brave", Advice::Mixed),
    (r"\mozilla\firefox\", "Firefox", Advice::Mixed),
    (r"\discord\", "Discord", Advice::Mixed),
    (r"\slack\", "Slack", Advice::Mixed),
    (r"\spotify\", "Spotify", Advice::Mixed),
    (r"\msteams_", "Teams", Advice::Mixed),
    (r"\microsoft\teams\", "Teams", Advice::Mixed),
    (r"\code\cache", "VS Code", Advice::Cache),
    (r"\code\user\", "VS Code", Advice::Look),
    (r"\appdata\roaming\code\", "VS Code", Advice::Mixed),
    (r"\appdata\roaming\cursor\", "Cursor", Advice::Mixed),
    (r"\.vscode\", "VS Code · tiện ích", Advice::Look),
    (r"\docker\", "Docker", Advice::Disk),
    (r"\lxss\", "WSL", Advice::Disk),
    (r"\canonicalgroup", "Ubuntu (WSL)", Advice::Disk),
    (r"\ldplayer", "LDPlayer", Advice::Disk),
    (r"\bluestacks", "BlueStacks", Advice::Disk),
    (r"\nox", "Nox", Advice::Disk),
    (r"\virtualbox vms\", "VirtualBox", Advice::Disk),
    (r"\virtual machines\", "VMware", Advice::Disk),
    (r"\.android\avd\", "Android · máy ảo", Advice::Disk),
    (r"\android\sdk\", "Android SDK", Advice::Look),
    (r"\.ollama\", "Ollama · mô hình AI", Advice::Look),
    (r"\.lmstudio\", "LM Studio · mô hình AI", Advice::Look),
    (r"\.cache\huggingface\", "Hugging Face · mô hình AI", Advice::Look),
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
    (r"\hoyoplay\", "HoYoPlay", Advice::Look),
    (r"\.minecraft\", "Minecraft", Advice::Look),
    (r"\roblox\", "Roblox", Advice::Look),
    (r"\npm-cache\", "npm · bộ nhớ đệm", Advice::Cache),
    (r"\pnpm\store\", "pnpm · kho gói", Advice::Look),
    (r"\pip\cache\", "pip · bộ nhớ đệm", Advice::Cache),
    (r"\.gradle\", "Gradle", Advice::Mixed),
    (r"\.cargo\registry\", "Cargo", Advice::Mixed),
    (r"\.nuget\packages\", "NuGet", Advice::Look),
    (r"\appdata\local\temp\", "File tạm", Advice::Cache),
    (r"\d3dscache\", "Bộ nhớ đệm đồ họa", Advice::Cache),
    (r"\nvidia\dxcache\", "Bộ nhớ đệm đồ họa", Advice::Cache),
    (r"\appdata\local\crashdumps\", "Báo cáo lỗi", Advice::Cache),
    (r"\microsoft\search\data\", "Chỉ mục tìm kiếm", Advice::Windows),
    (r"\windowsapps\", "App từ Microsoft Store", Advice::Look),
    (r"\windows defender\", "Microsoft Defender", Advice::Windows),
    (r"\windows\temp\", "File tạm Windows", Advice::Windows),
    (r"\windows\softwaredistribution\", "Windows Update", Advice::Windows),
    (r"\windows\winsxs\", "Thành phần Windows", Advice::Windows),
    (r"\windows\installer\", "Windows Installer", Advice::Windows),
    (r"\windows\logs\", "Nhật ký Windows", Advice::Windows),
    (r"\windows\livekernelreports\", "Báo cáo lỗi Windows", Advice::Windows),
    (r"\windows.old\", "Windows cũ", Advice::Windows),
    (r"\$windows.~bt\", "Bản nâng cấp Windows", Advice::Windows),
    (r"\system volume information\", "Điểm khôi phục", Advice::Windows),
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

/// Folder names that say nothing without the one above them.
const VAGUE: &[&str] = &[
    "app",
    "application",
    "apps",
    "assets",
    "bin",
    "blob",
    "blobs",
    "build",
    "cache",
    "cached",
    "caches",
    "content",
    "contents",
    "current",
    "data",
    "db",
    "debug",
    "default",
    "dist",
    "file",
    "files",
    "indexeddb",
    "latest",
    "lib",
    "lib64",
    "libs",
    "log",
    "logs",
    "media",
    "objects",
    "out",
    "packages",
    "profiles",
    "program",
    "release",
    "releases",
    "res",
    "resources",
    "src",
    "storage",
    "store",
    "temp",
    "tmp",
    "user data",
    "version",
    "versions",
    "win32",
    "win64",
    "x64",
    "x86",
];

/// A checksum or identifier rather than a name.
fn is_code(name: &str) -> bool {
    let hex = name.chars().filter(|c| c.is_ascii_hexdigit()).count();
    name.starts_with('{') || hex >= 12 && name.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, '-' | '_'))
}

fn is_vague(name: &str) -> bool {
    is_code(name) || !name.chars().any(char::is_alphabetic) || VAGUE.contains(&name.to_lowercase().as_str())
}

/// Name for a line that stands on its own: "bin" alone tells nothing, "Blender · bin" does.
pub fn title(path: &str) -> String {
    let name = describe(path).name;
    let parts: Vec<&str> = path.split('\\').filter(|s| !s.is_empty()).collect();
    match parts[..] {
        [_, ref above @ .., last] if name == last && is_vague(last) => match above.iter().rev().find(|p| !is_vague(p)) {
            Some(p) if is_code(last) => (*p).to_owned(),
            Some(p) => format!("{p} · {last}"),
            None => name,
        },
        _ => name,
    }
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
    fn a_line_on_its_own_gets_a_telling_name() {
        for (path, want) in [
            (r"C:\actions-runner\cached\2.338.2\bin", "actions-runner · bin"),
            (r"C:\Program Files\Microsoft Visual Studio\18", "Microsoft Visual Studio · 18"),
            (r"D:\Anh\2024", "Anh · 2024"),
            (r"C:\Users\An\AppData\Local\Foo\9f86d081884c7d65-9a2f", "Foo"),
            (r"C:\Users\An\AppData\Local\CapCut", "CapCut"),
            (r"C:\Tools\node.exe", "node.exe"),
            (r"D:\2024", "2024"),
            (r"D:\", "D:"),
        ] {
            assert_eq!(title(path), want, "{path}");
        }
    }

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
