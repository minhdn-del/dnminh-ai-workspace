//! Lụa Dock, the taskbar this app can sit beside, as seen from here.
//!
//! The Dock is a program of its own. It answers three commands: `--state <file>` writes what it
//! is doing as JSON, `--set <name> <value>` changes one setting of the running Dock, `--panel`
//! opens its own settings. Everything in this file is plain reasoning about those answers and
//! about carrying the Dock along with the installer; nothing here starts a program.

use serde_json::Value;

pub const EXE: &str = "LuaDock.exe";
/// Folder below this app's own that holds the Dock when it was installed together with it.
pub const FOLDER: &str = "dock";
/// Sign-in task that starts the Dock.
pub const TASK: &str = "Lua Dock";
/// What the Dock remembers: settings, pinned apps and the icons kept on the bar.
pub const CONFIG: [&str; 3] = ["Lua.ini", "ghim.tsv", "khay.txt"];
/// The eight glass tones in the Dock's own order, with the colour of their swatch.
pub const TONES: [(&str, u32); 8] = [
    ("Than khói", 0x2C2F38),
    ("Trong mờ", 0x626A7A),
    ("Bạc đá", 0x4C5566),
    ("Xanh đêm", 0x25416B),
    ("Ngọc trầm", 0x1F4E52),
    ("Cà phê ấm", 0x524036),
    ("Tím lụa", 0x564882),
    ("Đen sâu", 0x14151A),
];
/// Lowest and highest glass depth the Dock takes.
pub const DEPTH: (i32, i32) = (10, 99);
/// The silk violet that marks the Dock's page.
pub const SILK: u32 = 0x8E7CE0;

/// Where the glass behind the Start menu stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glass {
    On,
    Off,
    /// Start crashed with the glass on, so the Dock switched it off.
    Fault,
    /// A new Windows build moved what the glass holds on to.
    Windows,
    /// Switched on, not yet in place.
    Waiting,
    Unknown,
}

impl Glass {
    fn read(word: &str) -> Glass {
        match word {
            "dang-bat" => Glass::On,
            "da-tat" => Glass::Off,
            "tam-tat-vi-loi" => Glass::Fault,
            "tam-tat-ban-windows-moi" => Glass::Windows,
            "chua-gan" => Glass::Waiting,
            _ => Glass::Unknown,
        }
    }

    /// Two or three words beside the switch.
    pub fn label(self) -> &'static str {
        match self {
            Glass::On => "Đang bật",
            Glass::Off => "Đã tắt",
            Glass::Fault | Glass::Windows => "Tạm tắt",
            Glass::Waiting => "Chờ gắn",
            Glass::Unknown => "",
        }
    }

    /// One line that says why the glass is not on although nobody switched it off.
    pub fn reason(self) -> Option<&'static str> {
        match self {
            Glass::Fault => Some("Dock đã tạm tắt kính vì menu Start gặp lỗi. Bật lại công tắc để thử lần nữa."),
            Glass::Windows => Some("Kính chưa hợp bản Windows vừa cập nhật nên Dock đã tạm tắt. Chờ bản Lụa mới hoặc bật lại để thử."),
            Glass::Waiting => Some("Đã bật, kính sẽ hiện khi menu Start mở lần tới."),
            _ => None,
        }
    }

    pub fn is_paused(self) -> bool {
        matches!(self, Glass::Fault | Glass::Windows)
    }
}

/// What `--state` wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub version: String,
    pub running: bool,
    pub start_glass: bool,
    pub glass: Glass,
    /// The CPU and RAM tile on the bar.
    pub gauge: bool,
    pub tone: u8,
    pub depth: i32,
    pub auto_hide: bool,
    pub ram_mb: f64,
}

/// Switches arrive as 0 and 1; true and false are taken as well.
fn flag(v: Option<&Value>) -> Option<bool> {
    match v? {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_f64().map(|x| x != 0.0),
        _ => None,
    }
}

impl State {
    /// Reads the file. None when it is not what a Dock writes; a field a newer Dock adds is
    /// ignored, one an older Dock lacks takes its quiet default.
    pub fn parse(text: &str) -> Option<State> {
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let o = v.as_object()?;
        let running = flag(o.get("dang_chay"))?;
        let number = |name: &str| o.get(name).and_then(Value::as_f64);
        let start_glass = flag(o.get("kinh_start")).unwrap_or(false);
        let glass = match o.get("kinh_tinh_trang").and_then(Value::as_str) {
            Some(word) => Glass::read(word),
            None if start_glass => Glass::On,
            None => Glass::Off,
        };
        Some(State {
            version: o.get("phien_ban").and_then(Value::as_str).unwrap_or_default().to_owned(),
            running,
            start_glass,
            glass,
            gauge: flag(o.get("o_cpu_ram")).unwrap_or(false),
            tone: number("tong_kinh").map_or(0, |n| n.clamp(0.0, (TONES.len() - 1) as f64) as u8),
            depth: number("do_dam_kinh").map_or(62, |n| (n as i32).clamp(DEPTH.0, DEPTH.1)),
            auto_hide: flag(o.get("tu_lan")).unwrap_or(false),
            ram_mb: number("ram_mb").unwrap_or(0.0).max(0.0),
        })
    }

    /// Shows a change at once; the Dock's own word follows with the next `--state`.
    pub fn apply(&mut self, s: Setting) {
        match s {
            Setting::StartGlass(on) => {
                self.start_glass = on;
                self.glass = if on { Glass::Waiting } else { Glass::Off };
            }
            Setting::Gauge(on) => self.gauge = on,
            Setting::Tone(t) => self.tone = t.min((TONES.len() - 1) as u8),
            Setting::Depth(d) => self.depth = d.clamp(DEPTH.0, DEPTH.1),
            Setting::AutoHide(on) => self.auto_hide = on,
        }
    }

    /// The Dock in a few words, for the overview: text, and whether something wants a look.
    pub fn headline(&self) -> (String, bool) {
        if !self.running {
            return ("Lụa Dock chưa chạy".to_owned(), true);
        }
        let glass = match self.glass {
            Glass::On => "kính Start bật",
            Glass::Off => "kính Start tắt",
            Glass::Fault | Glass::Windows => "kính Start tạm tắt",
            Glass::Waiting => "kính Start chờ gắn",
            Glass::Unknown if self.start_glass => "kính Start bật",
            Glass::Unknown => "kính Start tắt",
        };
        (format!("Lụa Dock đang chạy · {glass}"), self.glass.is_paused())
    }
}

/// One thing that can be changed from this app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    StartGlass(bool),
    Gauge(bool),
    /// 0 to 7, see `TONES`.
    Tone(u8),
    Depth(i32),
    AutoHide(bool),
}

impl Setting {
    /// Name and value as the Dock's command line wants them.
    pub fn words(self) -> (&'static str, String) {
        let bit = |on: bool| (on as u8).to_string();
        match self {
            Setting::StartGlass(on) => ("kinh-start", bit(on)),
            Setting::Gauge(on) => ("o-cpu-ram", bit(on)),
            Setting::Tone(t) => ("tong-kinh", t.min((TONES.len() - 1) as u8).to_string()),
            Setting::Depth(d) => ("do-dam-kinh", d.clamp(DEPTH.0, DEPTH.1).to_string()),
            Setting::AutoHide(on) => ("tu-lan", bit(on)),
        }
    }

    pub fn args(self) -> [String; 3] {
        let (name, value) = self.words();
        ["--set".to_owned(), name.to_owned(), value]
    }
}

/// Changes on their way to the Dock. Every change is a short run of its program, so while a
/// slider moves only the latest place is worth sending.
#[derive(Default)]
pub struct Queue {
    todo: Vec<Setting>,
    busy: bool,
}

impl Queue {
    pub const fn new() -> Queue {
        Queue { todo: Vec::new(), busy: false }
    }

    /// Adds a change in place of an older one of the same kind. True when nobody is carrying
    /// changes yet, so the caller has to start.
    pub fn push(&mut self, s: Setting) -> bool {
        self.todo.retain(|x| x.words().0 != s.words().0);
        self.todo.push(s);
        !std::mem::replace(&mut self.busy, true)
    }

    /// The next change to carry. None ends the work, and the next `push` starts it anew.
    pub fn take(&mut self) -> Option<Setting> {
        if self.todo.is_empty() {
            self.busy = false;
            return None;
        }
        Some(self.todo.remove(0))
    }
}

/// How a command to the Dock ended, by its exit code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Done,
    /// The Dock did not know the name or refused the value. Nothing changed.
    Refused,
    NotRunning,
    Failed,
}

impl Outcome {
    pub fn of(code: Option<i32>) -> Outcome {
        match code {
            Some(0) => Outcome::Done,
            Some(2) => Outcome::Refused,
            Some(3) => Outcome::NotRunning,
            _ => Outcome::Failed,
        }
    }

    /// What to tell the user when it did not work.
    pub fn complaint(self) -> Option<&'static str> {
        match self {
            Outcome::Done => None,
            Outcome::Refused => Some("Bản Lụa Dock này chưa nhận cài đặt đó"),
            Outcome::NotRunning => Some("Lụa Dock chưa chạy"),
            Outcome::Failed => Some("Lụa Dock không trả lời"),
        }
    }
}

/// Position of the depth slider, 0 to 1.
pub fn depth_share(depth: i32) -> f32 {
    (depth.clamp(DEPTH.0, DEPTH.1) - DEPTH.0) as f32 / (DEPTH.1 - DEPTH.0) as f32
}

/// Depth for a position on the slider.
pub fn depth_at(share: f32) -> i32 {
    DEPTH.0 + (share.clamp(0.0, 1.0) * (DEPTH.1 - DEPTH.0) as f32).round() as i32
}

/// Which program to talk to: the Dock that runs, else the copy that came with this app, else
/// the place it was first kept. `exists` tells whether a file is there.
pub fn locate(running: Option<&str>, care_dirs: &[&str], exists: impl Fn(&str) -> bool) -> Option<String> {
    if let Some(r) = running.filter(|r| !r.is_empty()) {
        return Some(r.to_owned());
    }
    care_dirs.iter().map(|d| target(d)).chain(std::iter::once(format!(r"D:\LuaDock\App\{EXE}"))).find(|p| exists(p))
}

/// Which page asks for the Dock's state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Watch {
    /// The Dock's own page.
    Page,
    /// The overview, which shows one line about it.
    Overview,
    Elsewhere,
}

/// Seconds between two questions while the Dock's page is open, and while the overview is.
pub const PACE: (u64, u64) = (5, 20);

/// Is it time to ask the Dock again? Never while nobody can see the answer.
pub fn is_due(watch: Watch, visible: bool, since: Option<u64>) -> bool {
    let pace = match watch {
        Watch::Page => PACE.0,
        Watch::Overview => PACE.1,
        Watch::Elsewhere => return false,
    };
    visible && since.is_none_or(|s| s >= pace)
}

// ---- carrying the Dock along with the installer ----------------------------------------------

/// Other programs that take the taskbar's place. Running one of them means the user chose it.
const RIVALS: [(&str, &str); 8] = [
    ("rocketdock.exe", "RocketDock"),
    ("objectdock.exe", "ObjectDock"),
    ("nexus.exe", "Winstep Nexus"),
    ("dock_64.exe", "MyDockFinder"),
    ("taskbarx.exe", "TaskbarX"),
    ("yasb.exe", "YASB"),
    ("seelen-ui.exe", "Seelen UI"),
    ("cairodesktop.exe", "Cairo Desktop"),
];

/// Name of a taskbar replacement among these program files, if one is running.
pub fn rival<'a>(images: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    images.into_iter().find_map(|path| {
        let file = path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase();
        RIVALS.iter().find(|r| r.0 == file).map(|r| r.1)
    })
}

/// What the installer finds on this computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    /// Program file of the Dock that is running.
    pub running: Option<String>,
    /// A Dock on disk that is not running.
    pub found: Option<String>,
    /// Another taskbar replacement that is running.
    pub rival: Option<String>,
    /// Program the sign-in task starts, when there is such a task.
    pub startup: Option<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.replace('/', "\\").eq_ignore_ascii_case(&b.replace('/', "\\"))
}

fn folder_of(exe: &str) -> &str {
    exe.rsplit_once(['\\', '/']).map_or("", |x| x.0)
}

/// Folder of the Dock below this app's folder.
pub fn home(care_dir: &str) -> String {
    format!(r"{}\{FOLDER}", care_dir.trim_end_matches(['\\', '/']))
}

/// Where the Dock goes when it is installed together with this app.
pub fn target(care_dir: &str) -> String {
    format!(r"{}\{EXE}", home(care_dir))
}

/// Should the installer offer to bring the Dock, and is the box ticked to begin with?
/// None: this installer carries no Dock, so nothing about it is shown. Ticked when a Dock
/// already runs here, or when nothing else has taken the taskbar's place.
pub fn offer(carried: bool, m: &Machine) -> Option<bool> {
    carried.then(|| m.running.is_some() || m.rival.is_none())
}

/// One step of bringing the Dock in or taking it out. The steps that touch a running Dock or
/// what starts with Windows only ever appear in a plan made with `with_dock`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    MakeDir(String),
    /// Copies when the source is there and nothing is in the way; what is already kept wins.
    CopyIfMissing {
        from: String,
        to: String,
    },
    /// `<exe> --exit`: the Dock hands the taskbar back and both of its processes end.
    Exit(String),
    /// No process of the Dock that was asked to leave may be left, neither the bar nor its
    /// guard; gives up after this many seconds.
    WaitGone(u32),
    /// Writes the carried Dock to this place.
    Place(String),
    /// The sign-in task starts this program.
    PointStartup(String),
    Start(String),
    /// The sign-in task goes, and the spare shortcut with it, when they lead to this program.
    RemoveStartup(String),
    RemoveFile(String),
    /// Only when it is empty.
    RemoveDir(String),
}

/// A plan, and a word for the user when part of what they asked for is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub note: Option<&'static str>,
}

/// Steps to put the carried Dock below this app's folder.
///
/// Without `with_dock` the file is only laid down, and only when no Dock runs from that very
/// place: nothing that runs or starts with Windows is touched. With it the Dock moves in: its
/// settings come along, the running Dock is asked to leave the way it wants to be replaced
/// (`--exit`, wait for both processes), the file is swapped, the sign-in task points to the new
/// place and the Dock starts again.
pub fn install_plan(m: &Machine, care_dir: &str, with_dock: bool) -> Plan {
    let (dir, to) = (home(care_dir), target(care_dir));
    let here = m.running.as_deref().is_some_and(|r| same(r, &to));
    if !with_dock {
        return if here {
            Plan { steps: vec![], note: Some("Lụa Dock đang chạy từ thư mục này nên chưa thay được tệp") }
        } else {
            Plan { steps: vec![Step::MakeDir(dir), Step::Place(to)], note: None }
        };
    }
    let mut steps = vec![Step::MakeDir(dir.clone())];
    let old = m.running.as_deref().or(m.found.as_deref()).map(folder_of).filter(|d| !d.is_empty() && !same(d, &dir));
    if let Some(old) = old {
        for name in CONFIG {
            steps.push(Step::CopyIfMissing { from: format!(r"{old}\{name}"), to: format!(r"{dir}\{name}") });
        }
    }
    if let Some(r) = &m.running {
        steps.push(Step::Exit(r.clone()));
        steps.push(Step::WaitGone(25));
    }
    steps.extend([Step::Place(to.clone()), Step::PointStartup(to.clone()), Step::Start(to)]);
    Plan { steps, note: None }
}

/// Steps to take the Dock out again when this app is removed. Without `with_dock`: none, the
/// Dock stays as it is. With it, and only for a Dock that lives below this app's folder: the
/// Dock leaves (which brings the Windows taskbar back), its sign-in task goes when it leads
/// here, and its files go; its settings only when `wipe` is set.
pub fn remove_plan(m: &Machine, care_dir: &str, with_dock: bool, wipe: bool) -> Plan {
    if !with_dock {
        return Plan::default();
    }
    let (dir, exe) = (home(care_dir), target(care_dir));
    let mut steps = Vec::new();
    if m.running.as_deref().is_some_and(|r| same(r, &exe)) {
        steps.push(Step::Exit(exe.clone()));
        steps.push(Step::WaitGone(25));
    }
    if m.startup.as_deref().is_some_and(|s| same(s, &exe)) {
        steps.push(Step::RemoveStartup(exe.clone()));
    }
    steps.push(Step::RemoveFile(exe));
    if wipe {
        steps.extend(CONFIG.iter().map(|name| Step::RemoveFile(format!(r"{dir}\{name}"))));
    }
    steps.push(Step::RemoveDir(dir));
    Plan { steps, note: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = r#"{"phien_ban":"1.5.0","dang_chay":true,"kinh_start":1,"kinh_tinh_trang":"dang-bat","o_cpu_ram":1,"tong_kinh":0,"do_dam_kinh":62,"tu_lan":0,"ram_mb":38.4}
"#;

    #[test]
    fn reads_what_the_dock_writes() {
        let s = State::parse(FULL).unwrap();
        assert_eq!(
            s,
            State {
                version: "1.5.0".into(),
                running: true,
                start_glass: true,
                glass: Glass::On,
                gauge: true,
                tone: 0,
                depth: 62,
                auto_hide: false,
                ram_mb: 38.4
            }
        );
        assert_eq!(s.headline(), ("Lụa Dock đang chạy · kính Start bật".to_owned(), false));
    }

    #[test]
    fn a_moving_slider_sends_only_its_latest_place() {
        let mut q = Queue::new();
        assert!(q.push(Setting::Depth(40)), "the first change starts the work");
        assert_eq!(q.take(), Some(Setting::Depth(40)));
        for d in 41..=70 {
            assert!(!q.push(Setting::Depth(d)), "one worker is enough");
        }
        assert!(!q.push(Setting::Tone(3)));
        assert!(!q.push(Setting::Depth(71)));
        assert_eq!((q.take(), q.take(), q.take()), (Some(Setting::Tone(3)), Some(Setting::Depth(71)), None));
        assert!(q.push(Setting::Gauge(true)), "work that ended is started again");
    }

    #[test]
    fn a_dock_that_is_not_running_still_tells_its_settings() {
        let s = State::parse(r#"{"phien_ban":"1.5.0","dang_chay":false,"kinh_start":0,"kinh_tinh_trang":"da-tat","o_cpu_ram":0,"tong_kinh":6,"do_dam_kinh":40,"tu_lan":1,"ram_mb":0.0}"#).unwrap();
        assert!(!s.running && !s.start_glass && !s.gauge && s.auto_hide);
        assert_eq!((s.tone, s.depth, s.glass), (6, 40, Glass::Off));
        assert_eq!(s.headline(), ("Lụa Dock chưa chạy".to_owned(), true));
    }

    #[test]
    fn every_state_of_the_glass_has_its_words() {
        let with =
            |word: &str, on: u8| State::parse(&format!(r#"{{"dang_chay":true,"kinh_start":{on},"kinh_tinh_trang":"{word}"}}"#)).unwrap();
        assert_eq!(with("tam-tat-vi-loi", 0).glass, Glass::Fault);
        assert_eq!(with("tam-tat-ban-windows-moi", 0).glass, Glass::Windows);
        assert_eq!(with("chua-gan", 1).glass, Glass::Waiting);
        assert_eq!(with("mot-chu-moi", 1).glass, Glass::Unknown);
        // A pause is said in one line, and the overview points at it.
        assert!(Glass::Fault.reason().unwrap().contains("Start gặp lỗi"));
        assert!(Glass::Windows.reason().unwrap().contains("Windows"));
        assert!(Glass::On.reason().is_none() && Glass::Off.reason().is_none());
        assert_eq!(with("tam-tat-vi-loi", 0).headline(), ("Lụa Dock đang chạy · kính Start tạm tắt".to_owned(), true));
        assert_eq!(with("da-tat", 0).headline().0, "Lụa Dock đang chạy · kính Start tắt");
        assert_eq!(with("mot-chu-moi", 1).headline().0, "Lụa Dock đang chạy · kính Start bật");
        for g in [Glass::On, Glass::Off, Glass::Fault, Glass::Windows, Glass::Waiting] {
            assert!(!g.label().is_empty());
        }
    }

    #[test]
    fn odd_files_are_read_with_care() {
        // Not a Dock's answer.
        for text in ["", "{}", "[]", "not json", r#"{"dang_chay":"co"}"#, r#"{"phien_ban":"1.5.0"}"#] {
            assert_eq!(State::parse(text), None, "{text}");
        }
        // True and false instead of 1 and 0, a field from the future, values out of range, a byte order mark.
        let s = State::parse("\u{feff}{\"dang_chay\":1,\"kinh_start\":true,\"o_cpu_ram\":false,\"tong_kinh\":42,\"do_dam_kinh\":500,\"tu_lan\":true,\"moi\":[1,2],\"ram_mb\":-3}").unwrap();
        assert!(s.running && s.start_glass && !s.gauge && s.auto_hide);
        assert_eq!((s.tone, s.depth, s.ram_mb), (7, 99, 0.0));
        // Without the word for the glass, the switch decides.
        assert_eq!(s.glass, Glass::On);
        // An older Dock that knows less.
        let s = State::parse(r#"{"dang_chay":true}"#).unwrap();
        assert_eq!((s.start_glass, s.gauge, s.tone, s.depth, s.glass), (false, false, 0, 62, Glass::Off));
        assert_eq!(s.version, "");
    }

    #[test]
    fn each_switch_becomes_the_dock_s_own_words() {
        let line = |s: Setting| s.args().join(" ");
        assert_eq!(line(Setting::StartGlass(true)), "--set kinh-start 1");
        assert_eq!(line(Setting::StartGlass(false)), "--set kinh-start 0");
        assert_eq!(line(Setting::Gauge(true)), "--set o-cpu-ram 1");
        assert_eq!(line(Setting::Gauge(false)), "--set o-cpu-ram 0");
        assert_eq!(line(Setting::Tone(6)), "--set tong-kinh 6");
        assert_eq!(line(Setting::Depth(62)), "--set do-dam-kinh 62");
        assert_eq!(line(Setting::AutoHide(true)), "--set tu-lan 1");
        // Nothing the Dock would refuse is ever sent.
        assert_eq!(line(Setting::Tone(200)), "--set tong-kinh 7");
        assert_eq!(line(Setting::Depth(3)), "--set do-dam-kinh 10");
        assert_eq!(line(Setting::Depth(1000)), "--set do-dam-kinh 99");
        assert_eq!(TONES.len(), 8);
        assert_eq!(TONES.map(|t| t.0), ["Than khói", "Trong mờ", "Bạc đá", "Xanh đêm", "Ngọc trầm", "Cà phê ấm", "Tím lụa", "Đen sâu"]);
    }

    #[test]
    fn a_change_shows_before_the_dock_confirms_it() {
        let mut s = State::parse(FULL).unwrap();
        s.apply(Setting::StartGlass(false));
        assert_eq!((s.start_glass, s.glass), (false, Glass::Off));
        s.apply(Setting::StartGlass(true));
        assert_eq!((s.start_glass, s.glass), (true, Glass::Waiting));
        s.apply(Setting::Gauge(false));
        s.apply(Setting::Tone(6));
        s.apply(Setting::Depth(5));
        s.apply(Setting::AutoHide(true));
        assert_eq!((s.gauge, s.tone, s.depth, s.auto_hide), (false, 6, 10, true));
    }

    #[test]
    fn exit_codes_have_one_meaning_each() {
        assert_eq!(Outcome::of(Some(0)), Outcome::Done);
        assert_eq!(Outcome::of(Some(2)), Outcome::Refused);
        assert_eq!(Outcome::of(Some(3)), Outcome::NotRunning);
        assert_eq!(Outcome::of(Some(1)), Outcome::Failed);
        assert_eq!(Outcome::of(None), Outcome::Failed);
        assert!(Outcome::Done.complaint().is_none());
        for o in [Outcome::Refused, Outcome::NotRunning, Outcome::Failed] {
            assert!(o.complaint().is_some());
        }
    }

    #[test]
    fn the_slider_covers_exactly_the_dock_s_range() {
        assert_eq!((depth_at(0.0), depth_at(1.0), depth_at(-2.0), depth_at(9.0)), (10, 99, 10, 99));
        assert_eq!(depth_share(10), 0.0);
        assert_eq!(depth_share(99), 1.0);
        for d in DEPTH.0..=DEPTH.1 {
            assert_eq!(depth_at(depth_share(d)), d);
        }
    }

    #[test]
    fn the_running_dock_is_asked_first() {
        let care = [r"C:\Users\an\AppData\Local\Programs\DNMINH Care"];
        let beside = r"C:\Users\an\AppData\Local\Programs\DNMINH Care\dock\LuaDock.exe";
        let first = r"D:\LuaDock\App\LuaDock.exe";
        let all = |_: &str| true;
        assert_eq!(locate(Some(r"E:\Thu\LuaDock.exe"), &care, all).as_deref(), Some(r"E:\Thu\LuaDock.exe"));
        assert_eq!(locate(None, &care, all).as_deref(), Some(beside));
        assert_eq!(locate(None, &care, |p| p == first).as_deref(), Some(first));
        assert_eq!(locate(Some(""), &care, |p| p == first).as_deref(), Some(first));
        // A computer without the Dock.
        assert_eq!(locate(None, &care, |_| false), None);
    }

    #[test]
    fn nobody_is_asked_while_the_window_is_away() {
        // Hidden or minimised: never, whatever page was open.
        for w in [Watch::Page, Watch::Overview, Watch::Elsewhere] {
            assert!(!is_due(w, false, None));
            assert!(!is_due(w, false, Some(3600)));
        }
        // Other pages never ask.
        assert!(!is_due(Watch::Elsewhere, true, None));
        // The Dock's page: at once, then no sooner than every five seconds.
        assert!(is_due(Watch::Page, true, None));
        assert!(!is_due(Watch::Page, true, Some(4)));
        assert!(is_due(Watch::Page, true, Some(5)));
        // The overview asks less often.
        assert!(!is_due(Watch::Overview, true, Some(19)));
        assert!(is_due(Watch::Overview, true, Some(20)));
        assert!(PACE.0 >= 5 && PACE.1 >= PACE.0);
    }

    const CARE: &str = r"C:\Users\an\AppData\Local\Programs\DNMINH Care";
    const HERE: &str = r"C:\Users\an\AppData\Local\Programs\DNMINH Care\dock\LuaDock.exe";
    const OLD: &str = r"E:\Dock cu\App\LuaDock.exe";

    #[test]
    fn the_box_shows_only_when_a_dock_is_carried() {
        let none = Machine::default();
        let running = Machine { running: Some(OLD.into()), ..Default::default() };
        let other = Machine { rival: Some("RocketDock".into()), ..Default::default() };
        let both = Machine { running: Some(OLD.into()), rival: Some("RocketDock".into()), ..Default::default() };
        for m in [&none, &running, &other, &both] {
            assert_eq!(offer(false, m), None);
        }
        assert_eq!(offer(true, &none), Some(true));
        assert_eq!(offer(true, &running), Some(true));
        assert_eq!(offer(true, &other), Some(false));
        assert_eq!(offer(true, &both), Some(true));
        assert_eq!(rival([r"C:\Windows\explorer.exe", r"C:\Tools\RocketDock\RocketDock.exe"]), Some("RocketDock"));
        assert_eq!(rival([r"C:\Windows\explorer.exe", OLD]), None);
        assert_eq!(target(CARE), HERE);
        assert_eq!(target(&format!(r"{CARE}\")), HERE);
    }

    fn touchy(s: &Step) -> bool {
        matches!(s, Step::Exit(_) | Step::WaitGone(_) | Step::PointStartup(_) | Step::Start(_) | Step::RemoveStartup(_))
    }

    #[test]
    fn without_the_flag_nothing_running_is_touched() {
        let machines = [
            Machine::default(),
            Machine { running: Some(OLD.into()), startup: Some(OLD.into()), ..Default::default() },
            Machine { running: Some(HERE.into()), startup: Some(HERE.into()), ..Default::default() },
            Machine { found: Some(OLD.into()), ..Default::default() },
        ];
        for m in &machines {
            let p = install_plan(m, CARE, false);
            assert!(!p.steps.iter().any(touchy), "{m:?}");
            assert!(!p.steps.iter().any(|s| matches!(s, Step::CopyIfMissing { .. })), "{m:?}");
            assert_eq!(remove_plan(m, CARE, false, true), Plan::default(), "{m:?}");
        }
        // The file is laid down beside the app.
        assert_eq!(install_plan(&machines[0], CARE, false).steps, vec![Step::MakeDir(home(CARE)), Step::Place(HERE.into())]);
        assert_eq!(install_plan(&machines[1], CARE, false).steps, vec![Step::MakeDir(home(CARE)), Step::Place(HERE.into())]);
        // A Dock that runs from that very place cannot be replaced without asking it to leave.
        let p = install_plan(&machines[2], CARE, false);
        assert!(p.steps.is_empty() && p.note.is_some());
    }

    #[test]
    fn with_the_flag_a_running_dock_moves_in_safely() {
        let m = Machine { running: Some(OLD.into()), startup: Some(OLD.into()), ..Default::default() };
        let dir = home(CARE);
        let copy = |name: &str| Step::CopyIfMissing { from: format!(r"E:\Dock cu\App\{name}"), to: format!(r"{dir}\{name}") };
        assert_eq!(
            install_plan(&m, CARE, true).steps,
            vec![
                Step::MakeDir(dir.clone()),
                copy("Lua.ini"),
                copy("ghim.tsv"),
                copy("khay.txt"),
                Step::Exit(OLD.into()),
                Step::WaitGone(25),
                Step::Place(HERE.into()),
                Step::PointStartup(HERE.into()),
                Step::Start(HERE.into()),
            ]
        );
    }

    #[test]
    fn an_update_in_place_keeps_the_settings_where_they_are() {
        let m = Machine { running: Some(HERE.to_uppercase()), startup: Some(HERE.into()), ..Default::default() };
        let p = install_plan(&m, CARE, true);
        assert!(!p.steps.iter().any(|s| matches!(s, Step::CopyIfMissing { .. })));
        // Leave first, wait, and only then swap the file.
        let at = |f: fn(&Step) -> bool| p.steps.iter().position(f).unwrap();
        let (exit, wait, place, start) = (
            at(|s| matches!(s, Step::Exit(_))),
            at(|s| matches!(s, Step::WaitGone(_))),
            at(|s| matches!(s, Step::Place(_))),
            at(|s| matches!(s, Step::Start(_))),
        );
        assert!(exit < wait && wait < place && place < start);
    }

    #[test]
    fn a_dock_that_rests_on_disk_hands_over_its_settings_without_being_asked_to_leave() {
        let m = Machine { found: Some(OLD.into()), ..Default::default() };
        let p = install_plan(&m, CARE, true);
        assert_eq!(p.steps.iter().filter(|s| matches!(s, Step::CopyIfMissing { .. })).count(), 3);
        assert!(!p.steps.iter().any(|s| matches!(s, Step::Exit(_) | Step::WaitGone(_))));
        assert_eq!(p.steps.last(), Some(&Step::Start(HERE.into())));
        // A computer that never had one: lay down, point the task, start.
        assert_eq!(
            install_plan(&Machine::default(), CARE, true).steps,
            vec![Step::MakeDir(home(CARE)), Step::Place(HERE.into()), Step::PointStartup(HERE.into()), Step::Start(HERE.into())]
        );
    }

    #[test]
    fn removing_hands_the_taskbar_back_and_clears_the_task() {
        let dir = home(CARE);
        let m = Machine { running: Some(HERE.into()), startup: Some(HERE.into()), ..Default::default() };
        assert_eq!(
            remove_plan(&m, CARE, true, false).steps,
            vec![
                Step::Exit(HERE.into()),
                Step::WaitGone(25),
                Step::RemoveStartup(HERE.into()),
                Step::RemoveFile(HERE.into()),
                Step::RemoveDir(dir.clone())
            ]
        );
        // With "erase everything" its settings go too.
        let all = remove_plan(&m, CARE, true, true).steps;
        for name in CONFIG {
            assert!(all.contains(&Step::RemoveFile(format!(r"{dir}\{name}"))));
        }
        assert_eq!(all.last(), Some(&Step::RemoveDir(dir.clone())));
        // A Dock that lives elsewhere is not ours to stop, and neither is its task.
        let elsewhere = Machine { running: Some(OLD.into()), startup: Some(OLD.into()), ..Default::default() };
        let p = remove_plan(&elsewhere, CARE, true, true);
        assert!(!p.steps.iter().any(touchy));
    }
}
