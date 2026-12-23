//! What well-known programs do, so the app can tell a keyboard driver from a leftover updater.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// Part of Windows.
    System,
    /// Vietnamese typing tools and other input methods.
    Input,
    /// Audio, touchpad, graphics, hotkey and power helpers.
    Driver,
    Security,
    /// Digital-signature tokens used by tax and banking sites.
    Signer,
    Cloud,
    Chat,
    /// Game stores and launchers.
    Launcher,
    /// Only checks for updates.
    Updater,
    /// Preloads another app, reports crashes or shows offers.
    Helper,
    Remote,
    Downloader,
    Browser,
    Media,
    Emulator,
    Tool,
}

impl Role {
    /// Never offered for closing, slowing down or trimming.
    pub fn is_protected(self) -> bool {
        matches!(self, Role::System | Role::Input | Role::Driver | Role::Security)
    }

    /// Resident without doing anything for the user while no window is open.
    pub fn is_dead_weight(self) -> bool {
        matches!(self, Role::Updater | Role::Helper | Role::Launcher | Role::Emulator | Role::Browser)
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::System => "Windows",
            Role::Input => "Bộ gõ",
            Role::Driver => "Thiết bị",
            Role::Security => "Bảo mật",
            Role::Signer => "Chữ ký số",
            Role::Cloud => "Đồng bộ",
            Role::Chat => "Nhắn tin",
            Role::Launcher => "Trình game",
            Role::Updater => "Cập nhật",
            Role::Helper => "Tiện ích phụ",
            Role::Remote => "Điều khiển xa",
            Role::Downloader => "Tải file",
            Role::Browser => "Trình duyệt",
            Role::Media => "Nghe nhìn",
            Role::Emulator => "Giả lập",
            Role::Tool => "Công cụ",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Known {
    pub role: Role,
    /// Friendlier than the name in the file, when the file's own name is unhelpful.
    pub name: Option<&'static str>,
}

type Row = (&'static str, Role, &'static str);

/// Executable stems in lowercase. A trailing `*` matches any ending.
const PROGRAMS: &[Row] = &[
    // Typing
    ("unikeynt", Role::Input, "UniKey"),
    ("unikey*", Role::Input, "UniKey"),
    ("evkey*", Role::Input, "EVKey"),
    ("openkey*", Role::Input, "OpenKey"),
    ("gotiengviet", Role::Input, "GoTiengViet"),
    ("vietkey*", Role::Input, "Vietkey"),
    ("ctfmon", Role::Input, ""),
    // Security
    ("msmpeng", Role::Security, "Microsoft Defender"),
    ("securityhealth*", Role::Security, ""),
    ("nissrv", Role::Security, ""),
    ("avp", Role::Security, "Kaspersky"),
    ("avpui", Role::Security, "Kaspersky"),
    ("ekrn", Role::Security, "ESET"),
    ("egui*", Role::Security, "ESET"),
    ("bkav*", Role::Security, "Bkav"),
    ("avast*", Role::Security, "Avast"),
    ("avg*", Role::Security, "AVG"),
    ("bdagent", Role::Security, "Bitdefender"),
    ("bdservicehost", Role::Security, "Bitdefender"),
    ("mbam*", Role::Security, "Malwarebytes"),
    ("mcafee*", Role::Security, "McAfee"),
    ("norton*", Role::Security, "Norton"),
    ("360tray", Role::Security, "360 Total Security"),
    ("qhactivedefense", Role::Security, "360 Total Security"),
    ("cmc*av*", Role::Security, "CMC"),
    // Audio, touchpad, graphics, hotkeys
    ("rtkauduservice64", Role::Driver, "Realtek Audio"),
    ("rthdvcpl", Role::Driver, "Realtek Audio"),
    ("ravcpl64", Role::Driver, "Realtek Audio"),
    ("ravbg64", Role::Driver, "Realtek Audio"),
    ("waves*", Role::Driver, "MaxxAudio"),
    ("maxxaudio*", Role::Driver, "MaxxAudio"),
    ("dolby*", Role::Driver, "Dolby"),
    ("dax3api", Role::Driver, "Dolby"),
    ("nahimic*", Role::Driver, "Nahimic"),
    ("smartaudio*", Role::Driver, "SmartAudio"),
    ("syntp*", Role::Driver, "Synaptics"),
    ("etdctrl*", Role::Driver, "ELAN"),
    ("etdservice", Role::Driver, "ELAN"),
    ("igfx*", Role::Driver, "Intel Graphics"),
    ("intelgraphicssoftware*", Role::Driver, "Intel Graphics"),
    ("igcctray", Role::Driver, "Intel Graphics"),
    ("nvcontainer", Role::Driver, "NVIDIA"),
    ("nvdisplay*", Role::Driver, "NVIDIA"),
    ("nvidia web helper", Role::Helper, "NVIDIA Web Helper"),
    ("nvidia share", Role::Helper, "NVIDIA Overlay"),
    ("nvidia overlay", Role::Helper, "NVIDIA Overlay"),
    ("nvsphelper64", Role::Helper, "NVIDIA Overlay"),
    ("radeonsoftware", Role::Driver, "AMD Radeon"),
    ("amdrsserv", Role::Driver, "AMD Radeon"),
    ("atieclxx", Role::Driver, "AMD Radeon"),
    ("atkosd*", Role::Driver, "ASUS Hotkey"),
    ("asushotkey*", Role::Driver, "ASUS Hotkey"),
    ("asusoptimization*", Role::Driver, "ASUS"),
    ("asusosd*", Role::Driver, "ASUS"),
    ("asussplendid*", Role::Driver, "ASUS"),
    ("hphotkey*", Role::Driver, "HP Hotkey"),
    ("hpaudioswitch", Role::Driver, "HP Audio"),
    ("hpsystemevent*", Role::Driver, "HP"),
    ("lenovoutility*", Role::Driver, "Lenovo Hotkeys"),
    ("fnhotkey*", Role::Driver, "Lenovo Hotkeys"),
    ("tphkload", Role::Driver, "ThinkPad Hotkeys"),
    ("tposd", Role::Driver, "ThinkPad Hotkeys"),
    ("quickaccess*", Role::Driver, "Acer Quick Access"),
    ("qaagent", Role::Driver, "Acer Quick Access"),
    ("dellosd*", Role::Driver, "Dell"),
    ("quickset", Role::Driver, "Dell QuickSet"),
    ("esif*", Role::Driver, "Intel Thermal"),
    ("ipf*", Role::Driver, "Intel Thermal"),
    ("logioptionsplus*", Role::Driver, "Logi Options+"),
    ("setpoint", Role::Driver, "Logitech"),
    ("btserver", Role::Driver, ""),
    // Digital signatures
    ("vnpt*ca*", Role::Signer, "VNPT-CA"),
    ("vnpt*sign*", Role::Signer, "VNPT Sign"),
    ("viettel*ca*", Role::Signer, "Viettel-CA"),
    ("esigner*", Role::Signer, "eSigner"),
    ("bkavca*", Role::Signer, "BkavCA"),
    ("misa*", Role::Signer, "MISA"),
    ("fpt*ca*", Role::Signer, "FPT-CA"),
    ("tokenmanager*", Role::Signer, "Token Manager"),
    // Chat
    ("zalo", Role::Chat, "Zalo"),
    ("telegram", Role::Chat, "Telegram"),
    ("discord", Role::Chat, "Discord"),
    ("viber", Role::Chat, "Viber"),
    ("skype*", Role::Chat, "Skype"),
    ("slack", Role::Chat, "Slack"),
    ("whatsapp*", Role::Chat, "WhatsApp"),
    ("messenger", Role::Chat, "Messenger"),
    ("ms-teams*", Role::Chat, "Microsoft Teams"),
    ("teams", Role::Chat, "Microsoft Teams"),
    ("zoom", Role::Chat, "Zoom"),
    ("wechat*", Role::Chat, "WeChat"),
    ("weixin*", Role::Chat, "WeChat"),
    ("line", Role::Chat, "LINE"),
    ("kakaotalk", Role::Chat, "KakaoTalk"),
    ("lark", Role::Chat, "Lark"),
    ("olk", Role::Chat, "Outlook"),
    // Cloud
    ("onedrive*", Role::Cloud, "OneDrive"),
    ("googledrivefs", Role::Cloud, "Google Drive"),
    ("dropbox*", Role::Cloud, "Dropbox"),
    ("icloud*", Role::Cloud, "iCloud"),
    ("megasync", Role::Cloud, "MEGA"),
    ("synologydrive*", Role::Cloud, "Synology Drive"),
    // Remote control
    ("ultraviewer*", Role::Remote, "UltraViewer"),
    ("teamviewer*", Role::Remote, "TeamViewer"),
    ("anydesk", Role::Remote, "AnyDesk"),
    ("rustdesk", Role::Remote, "RustDesk"),
    ("parsecd", Role::Remote, "Parsec"),
    ("hopto*", Role::Remote, "HopToDesk"),
    // Downloads
    ("idman", Role::Downloader, "Internet Download Manager"),
    ("iemonitor", Role::Helper, "IDM Monitor"),
    ("utorrent*", Role::Downloader, "µTorrent"),
    ("bittorrent*", Role::Downloader, "BitTorrent"),
    ("qbittorrent", Role::Downloader, "qBittorrent"),
    ("fdm", Role::Downloader, "Free Download Manager"),
    // Browsers
    ("chrome", Role::Browser, "Google Chrome"),
    ("msedge", Role::Browser, "Microsoft Edge"),
    ("firefox", Role::Browser, "Firefox"),
    ("brave", Role::Browser, "Brave"),
    ("opera", Role::Browser, "Opera"),
    ("vivaldi", Role::Browser, "Vivaldi"),
    // Media
    ("spotify", Role::Media, "Spotify"),
    ("zingmp3", Role::Media, "Zing MP3"),
    ("itunes", Role::Media, "iTunes"),
    ("obs64", Role::Media, "OBS Studio"),
    // Game stores
    ("steam", Role::Launcher, "Steam"),
    ("steamwebhelper", Role::Launcher, "Steam"),
    ("epicgameslauncher", Role::Launcher, "Epic Games"),
    ("epicwebhelper", Role::Launcher, "Epic Games"),
    ("eadesktop", Role::Launcher, "EA"),
    ("ealauncher", Role::Launcher, "EA"),
    ("origin*", Role::Launcher, "EA Origin"),
    ("upc", Role::Launcher, "Ubisoft Connect"),
    ("ubisoftconnect", Role::Launcher, "Ubisoft Connect"),
    ("riotclient*", Role::Launcher, "Riot Client"),
    ("vgtray", Role::Tool, "Riot Vanguard"),
    ("battle.net", Role::Launcher, "Battle.net"),
    ("galaxyclient*", Role::Launcher, "GOG Galaxy"),
    ("garena*", Role::Launcher, "Garena"),
    ("rockstarservice", Role::Launcher, "Rockstar"),
    ("xboxpcapp*", Role::Launcher, "Xbox"),
    ("xboxapp*", Role::Launcher, "Xbox"),
    ("overwolf*", Role::Launcher, "Overwolf"),
    // Emulators
    ("hd-player", Role::Emulator, "BlueStacks"),
    ("bluestacks*", Role::Emulator, "BlueStacks"),
    ("bstk*", Role::Emulator, "BlueStacks"),
    ("dnplayer", Role::Emulator, "LDPlayer"),
    ("ldvboxheadless", Role::Emulator, "LDPlayer"),
    ("ld9boxheadless", Role::Emulator, "LDPlayer"),
    ("nox*", Role::Emulator, "Nox"),
    ("memu*", Role::Emulator, "MEmu"),
    ("mumu*", Role::Emulator, "MuMu"),
    // Resident extras
    ("ccxprocess", Role::Helper, "Adobe CCXProcess"),
    ("cclibrary", Role::Helper, "Adobe CC Library"),
    ("coresync", Role::Helper, "Adobe Core Sync"),
    ("creative cloud*", Role::Helper, "Creative Cloud"),
    ("adobe desktop service", Role::Helper, "Creative Cloud"),
    ("adobeipcbroker", Role::Helper, "Adobe IPC Broker"),
    ("adobenotificationclient", Role::Helper, "Adobe Notification"),
    ("adobecollabsync", Role::Helper, "Adobe Collaboration"),
    ("adobegcclient", Role::Helper, "Adobe Genuine"),
    ("acrotray", Role::Helper, "Acrobat Tray"),
    ("wpscloudsvr", Role::Helper, "WPS Office"),
    ("wpscenter", Role::Helper, "WPS Office"),
    ("wps", Role::Tool, "WPS Office"),
    ("ituneshelper", Role::Helper, "iTunes Helper"),
    ("applemobiledevice*", Role::Helper, "Apple Mobile Device"),
    ("gamebar*", Role::Helper, "Xbox Game Bar"),
    ("widgets", Role::Helper, "Widgets"),
    ("widgetservice", Role::Helper, "Widgets"),
    ("phoneexperiencehost", Role::Helper, "Phone Link"),
    ("crossdeviceservice", Role::Helper, "Cross Device"),
    ("yourphone*", Role::Helper, "Phone Link"),
    ("copilot*", Role::Helper, "Copilot"),
    ("cortana", Role::Helper, "Cortana"),
    ("ccleaner*", Role::Helper, "CCleaner"),
    ("driverbooster*", Role::Helper, "Driver Booster"),
    ("ascservice", Role::Helper, "Advanced SystemCare"),
    ("asc", Role::Helper, "Advanced SystemCare"),
    ("mspcmanager*", Role::Helper, "PC Manager"),
    ("jusched", Role::Updater, "Java Update"),
    ("jucheck", Role::Updater, "Java Update"),
    ("supportassist*", Role::Helper, "Dell SupportAssist"),
    ("lenovovantage*", Role::Helper, "Lenovo Vantage"),
    ("armourycrate*", Role::Helper, "Armoury Crate"),
    ("myasus*", Role::Helper, "MyASUS"),
    ("mcupdate*", Role::Updater, ""),
    // Updaters
    ("googleupdate*", Role::Updater, "Google Update"),
    ("googlecrashhandler*", Role::Helper, "Google Crash Handler"),
    ("microsoftedgeupdate*", Role::Updater, "Edge Update"),
    ("coccocupdate*", Role::Updater, "Cốc Cốc Update"),
    ("coccoccrashhandler*", Role::Helper, "Cốc Cốc Crash Handler"),
    ("adobearm", Role::Updater, "Adobe Update"),
    ("armsvc", Role::Updater, "Adobe Update"),
    ("adobeupdateservice", Role::Updater, "Adobe Update"),
    ("agsservice", Role::Helper, "Adobe Genuine"),
    ("foxitpdfreaderupdateservice", Role::Updater, "Foxit Update"),
    ("bravecrashhandler*", Role::Helper, "Brave Crash Handler"),
    ("braveupdate*", Role::Updater, "Brave Update"),
    ("zaloupdate*", Role::Updater, "Zalo Update"),
    // Everyday tools whose own name is unhelpful
    ("code", Role::Tool, "Visual Studio Code"),
    ("winword", Role::Tool, "Word"),
    ("excel", Role::Tool, "Excel"),
    ("powerpnt", Role::Tool, "PowerPoint"),
    ("outlook", Role::Chat, "Outlook"),
    ("onenote*", Role::Tool, "OneNote"),
    ("docker desktop", Role::Tool, "Docker"),
    ("com.docker*", Role::Tool, "Docker"),
    ("vmmemwsl", Role::System, "WSL"),
    ("vmmem", Role::System, "WSL"),
];

/// Core Windows processes, protected even when their path cannot be read.
const WINDOWS: &[&str] = &[
    "system", "registry", "secure system", "memory compression", "memcompression", "smss", "csrss", "wininit",
    "winlogon", "services", "lsass", "lsaiso", "svchost", "fontdrvhost", "dwm", "explorer", "sihost", "taskhostw",
    "taskhost", "conhost", "runtimebroker", "shellexperiencehost", "startmenuexperiencehost", "searchhost",
    "searchapp", "searchindexer", "searchprotocolhost", "searchfilterhost", "textinputhost",
    "applicationframehost", "systemsettings", "audiodg", "dllhost", "wudfhost", "spoolsv", "lockapp", "wmiprvse",
    "taskmgr", "userinit", "smartscreen", "backgroundtaskhost", "comppkgsrv", "dashost", "wlanext", "unsecapp",
    "useroobebroker", "shellhost", "crossdeviceresume", "aggregatorhost", "sppsvc", "trustedinstaller", "tiworker",
    "mousocoreworker", "usoclient", "consent", "logonui", "ntoskrnl", "idle", "system idle process", "rundll32",
];

fn matches(pattern: &str, s: &str) -> bool {
    // Patterns use `*` as "anything"; at most two of them.
    let mut rest = s;
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(r) = rest.strip_prefix(first) else { return false };
    rest = r;
    let tail: Vec<&str> = parts.collect();
    if tail.is_empty() {
        return rest.is_empty();
    }
    for (i, p) in tail.iter().enumerate() {
        if p.is_empty() {
            continue;
        }
        if i + 1 == tail.len() {
            return rest.ends_with(p);
        }
        match rest.find(p) {
            Some(at) => rest = &rest[at + p.len()..],
            None => return false,
        }
    }
    true
}

/// `stem` is the lowercase file name without ".exe"; `path` the lowercase full path or "".
pub fn lookup(stem: &str, path: &str) -> Option<Known> {
    if WINDOWS.contains(&stem) {
        // A look-alike outside the Windows folder is not Windows.
        let genuine = path.is_empty() || path.contains(r"\windows\") || path.contains(r"\windowsapps\");
        if genuine {
            return Some(Known { role: Role::System, name: None });
        }
    }
    if stem == "browser" && path.contains("coccoc") {
        return Some(Known { role: Role::Browser, name: Some("Cốc Cốc") });
    }
    PROGRAMS
        .iter()
        .find(|(p, _, _)| matches(p, stem))
        .map(|(_, role, name)| Known { role: *role, name: (!name.is_empty()).then_some(*name) })
}

/// Falls back to telling words when the program itself is unknown.
pub fn guess(stem: &str, description: &str) -> Option<Role> {
    let d = description.to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| stem.contains(w) || d.contains(w));
    if any(&["updater", "autoupdate", "auto update", "update service", "updateservice"]) || stem.ends_with("update") {
        Some(Role::Updater)
    } else if any(&["crashhandler", "crash handler", "crashpad", "crash report", "crashreporter", "telemetry"]) {
        Some(Role::Helper)
    } else if any(&["hotkey", "touchpad", "audio service", "realtek", "synaptics"]) {
        Some(Role::Driver)
    } else if any(&["antivirus", "endpoint security"]) {
        Some(Role::Security)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_tools_are_protected() {
        for s in ["unikeynt", "evkey64", "evkey32", "openkey64"] {
            assert!(lookup(s, "").unwrap().role.is_protected(), "{s}");
        }
    }

    #[test]
    fn windows_lookalikes_are_not_trusted() {
        assert_eq!(lookup("svchost", r"c:\windows\system32\svchost.exe").unwrap().role, Role::System);
        assert!(lookup("svchost", r"c:\users\a\appdata\roaming\svchost.exe").is_none());
    }

    #[test]
    fn patterns() {
        assert!(matches("vnpt*ca*", "vnpt-ca plugin"));
        assert!(matches("abc", "abc") && !matches("abc", "abcd"));
        assert!(matches("abc*", "abc") && matches("abc*", "abcd"));
        assert!(!matches("cmc*av*", "cmcfoo"));
        assert_eq!(lookup("browser", r"c:\x\coccoc\browser\application\browser.exe").unwrap().name, Some("Cốc Cốc"));
        assert!(lookup("browser", r"c:\x\other\browser.exe").is_none());
    }

    #[test]
    fn guesses_from_words() {
        assert_eq!(guess("fooupdate", ""), Some(Role::Updater));
        assert_eq!(guess("foo", "Foo Crash Handler"), Some(Role::Helper));
        assert_eq!(guess("foo", "Foo"), None);
    }

    #[test]
    fn no_program_is_listed_as_both_protected_and_not() {
        for (i, a) in PROGRAMS.iter().enumerate() {
            for b in &PROGRAMS[i + 1..] {
                assert!(a.0 != b.0, "duplicate row {}", a.0);
            }
        }
    }
}
