//! Disk space: what keeps growing, what is junk, and the largest files.

use super::{at_mouse, busy, category_icon, empty, file_picture, head, key, label, map, sheet, size, spark, waiting, ROW};
use crate::app::{is_tight, jobs, App, Disk, Sheet};
use crate::core::category::Category;
use crate::core::fmt;
use crate::core::growth::Period;
use crate::core::personal::{self, Owner};
use crate::core::places::{self, Advice};
use crate::core::text::split_ext;
use crate::sys::junk;
use crate::ui::{Font, Icon, Kind, MenuItem, Rect, Tick, Tone, Ui};
use std::sync::atomic::Ordering;

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let mut h = head(&mut r);
    let tabs = ["Đang phình", "Bản đồ", "Danh sách", "File lớn & trùng", "Dọn rác"].map(str::to_owned);
    let order = [Disk::Growing, Disk::Map, Disk::List, Disk::Large, Disk::Junk];
    let w = ui.segments_width(&tabs);
    if let Some(i) = ui.segments(key("space tabs"), h.left(w), &tabs, order.iter().position(|t| *t == a.space_tab).unwrap_or(0)) {
        a.space_tab = order[i];
    }
    if matches!(a.space_tab, Disk::Map | Disk::List) {
        map::settle(a);
    }
    drives(a, ui, r.top(74.0));
    r.skip(14.0);
    match a.space_tab {
        Disk::Growing => growing(a, ui, h, r),
        Disk::Map => map::draw(a, ui, h, r),
        Disk::List => map::list(a, ui, h, r),
        Disk::Large => large(a, ui, h, r),
        Disk::Junk => rubbish(a, ui, h, r),
    }
}

/// The drives; above the map they choose which one it shows.
fn drives(a: &mut App, ui: &mut Ui, r: Rect) {
    let d = a.live.drives.clone();
    let n = d.len().clamp(1, 4);
    let gap = 14.0;
    let w = (r.w - gap * (n - 1) as f32) / n as f32;
    let (text, muted, warn) = (ui.t.text, ui.t.muted, ui.t.warn);
    for (i, d) in d.iter().take(4).enumerate() {
        let b = Rect { x: r.x + i as f32 * (w + gap), w, ..r };
        ui.card(b);
        if matches!(a.space_tab, Disk::Map | Disk::List | Disk::Large) && n > 1 {
            let me = key(("map of", d.letter));
            let on = if a.space_tab == Disk::Large { a.set.duplicate_drive == Some(d.letter) } else { a.map.shows(d.letter) };
            let q = ui.touch(me, b);
            let v = ui.anim(
                me,
                if on {
                    1.0
                } else if q.hover || q.focus {
                    0.45
                } else {
                    0.0
                },
                20.0,
            );
            let accent = ui.t.accent;
            if v > 0.0 {
                ui.g.stroke(b, 16.0, accent.alpha(v), 1.6);
            }
            if q.click {
                if a.space_tab == Disk::Large {
                    set_drive(a, ui, (!on).then_some(d.letter));
                } else {
                    a.map = map::Map::of(d.letter);
                }
            }
        }
        let mut c = b.pad(18.0, 13.0);
        let bar = c.end(8.0);
        c.end(8.0);
        let name = format!("Ổ {}", d.letter);
        let k = ui.text(&name, Font::Strong, c, text);
        let left = a.growth.as_ref().and_then(|g| g.days_left(d.letter));
        let mut note = format!("còn {} / {}", fmt::bytes(d.free), fmt::bytes(d.total));
        if b.w < 260.0 {
            note = format!("còn {}", fmt::bytes(d.free));
        }
        let tight = is_tight(d.free, d.total);
        ui.text_right(&note, Font::Small, c, if tight { warn } else { muted });
        if let Some(n) = left.filter(|_| b.w >= 330.0) {
            let mid = c.y + c.h / 2.0;
            ui.chip(c.x + k + 10.0, mid, &format!("đầy sau ~{n} ngày"), if n <= 14 { Tone::Warn } else { Tone::Plain });
        }
        ui.meter(key(("drive", d.letter)), bar, 1.0 - d.free as f32 / d.total as f32, true);
    }
}

/// Measuring now, or a button to measure again.
pub fn scan_state(a: &mut App, ui: &mut Ui, h: &mut Rect) {
    let b = h.tail(34.0).band(34.0);
    if a.scan.is_some() {
        busy(ui, b.x + 17.0, b.y + 17.0, 8.0, scan_share(a));
        let over = ui.over(b);
        ui.hint(key("scan now"), b, over, "Đang đo ổ đĩa");
    } else {
        if ui.icon_button(key("scan"), b, Icon::Refresh, "Đo lại", Tone::Plain) {
            a.scan = jobs::scan(&a.mail, false);
        }
        // Reads the drives' own tables instead of every folder; Windows asks before it starts.
        let f = h.tail(34.0).band(34.0);
        if ui.icon_button(key("fast scan"), f, Icon::Bolt, "Đo nhanh · cần quyền quản trị", Tone::Plain) && !a.demo {
            a.scan = jobs::scan_fast(&a.mail);
        }
    }
    h.tail(8.0);
}

/// How far the running scan is, judged by the space it has accounted for.
fn scan_share(a: &App) -> Option<f32> {
    let done = a.scan.as_ref()?.bytes.load(Ordering::Relaxed);
    let used: u64 = a.live.drives.iter().map(|d| d.total - d.free).sum();
    // Windows itself is left out of the scan and takes about this much.
    let due = used.saturating_sub(24 * fmt::GB).max(used / 2).max(1);
    Some((done as f32 / due as f32).min(0.97))
}

pub fn first_scan(a: &App, ui: &mut Ui, r: Rect) {
    let n = a.scan.as_ref().map_or(0, |s| s.files.load(Ordering::Relaxed));
    let detail = if n > 0 { format!("{} file", fmt::count(n as usize)) } else { String::new() };
    waiting(ui, r, "Đang đo ổ đĩa", &detail, scan_share(a));
}

fn growing(a: &mut App, ui: &mut Ui, mut h: Rect, mut r: Rect) {
    let periods = ["24 giờ".to_owned(), "7 ngày".to_owned(), "30 ngày".to_owned()];
    let at = a.period as usize;
    let w = ui.segments_width(&periods);
    if h.w < w + 84.0 {
        h = r.top(38.0);
        r.skip(10.0);
    }
    if let Some(i) = ui.segments(key("period"), h.tail(w), &periods, at) {
        a.period = [Period::Day, Period::Week, Period::Month][i];
        a.refresh_growth();
        ui.scroll_to_top(key("growth list"));
    }
    h.tail(8.0);
    scan_state(a, ui, &mut h);

    let view = sheet(ui, r);
    let ready = a.growth.as_ref().is_some_and(|g| !g.is_empty());
    if !ready {
        return first_scan(a, ui, r);
    }
    if a.growers.is_empty() {
        return empty(ui, r, Icon::Check, "Không có gì phình bất thường");
    }
    let (text, muted, faint, accent, line) = (ui.t.text, ui.t.muted, ui.t.faint, ui.t.accent, ui.t.line);
    let list = a.growers.clone();
    let mut f = ui.scroll(key("growth list"), view);
    let mut act = None;
    // Windows looks after its own files; they come last.
    let mine = list.partition_point(|g| personal::owner(&g.path) != Owner::Windows);
    for (i, g) in list.iter().enumerate() {
        if i == mine {
            let sum = list[mine..].iter().map(|g| g.delta).sum();
            label(ui, &mut f, "Windows tự quản", &format!("+{}", fmt::bytes(sum)));
        }
        let Some(b) = f.take(58.0) else { continue };
        let me = key(("grow", &g.path));
        let hover = ui.row_hover(me, b);
        let place = places::describe(&g.path);
        let mut c = b.pad(12.0, 0.0);
        let pic = c.left(34.0).band(34.0);
        let icon = if g.is_dir { Icon::Folder } else { category_icon(Category::of(&split_ext(&g.path).1, g.bytes)) };
        ui.badge(icon, pic, if i < mine { Tone::Accent } else { Tone::Plain });
        c.left(14.0);
        let num = c.tail(92.0);
        ui.text_right(&format!("+{}", fmt::bytes(g.delta)), Font::Strong, Rect { y: b.y + 9.0, h: 20.0, ..num }, text);
        ui.text_right(&fmt::bytes(g.bytes), Font::Small, Rect { y: b.y + 29.0, h: 18.0, ..num }, muted);
        c.tail(6.0);
        let more = c.tail(32.0).band(32.0);
        c.tail(6.0);
        let chart = c.tail(96.0).band(26.0);
        spark(ui, chart, &g.trend, accent, 0.1);
        c.tail(22.0);
        // The path says what the name does not: "Zalo" lies in ZaloPC, "Downloads" is just that.
        let name = places::title(&g.path);
        let folder = g.path.rsplit_once('\\').filter(|x| x.1 == name).map_or(g.path.as_str(), |x| x.0);
        let trail = fmt::crumbs(folder, &a.home);
        if trail.is_empty() {
            ui.text(&name, Font::Body, Rect { y: b.y, h: b.h, ..c }, text);
        } else {
            ui.text(&name, Font::Body, Rect { y: b.y + 9.0, h: 20.0, ..c }, text);
            ui.text(&trail, Font::Small, Rect { y: b.y + 29.0, h: 18.0, ..c }, faint);
        }
        if i + 1 < list.len() && i + 1 != mine {
            ui.g.rule(b.x + 60.0, b.bottom(), b.w - 72.0, line.alpha(0.7));
        }
        let mut open = (hover && ui.i.right).then(|| at_mouse(ui, b));
        if hover && ui.icon_button(me ^ 31, more, Icon::More, "", Tone::Plain) {
            open = Some(more);
        }
        let item = |icon, l: &str, danger| MenuItem { icon: Some(icon), label: l.to_owned(), danger };
        let mut items = vec![(0, item(Icon::Folder, "Mở vị trí", false))];
        if matches!(place.advice, Advice::Cache | Advice::Mixed) {
            items.push((1, item(Icon::Broom, "Sang Dọn rác", false)));
        }
        items.push((2, item(Icon::Eye, "Ẩn khỏi danh sách", false)));
        if !g.is_dir && personal::is_users(&g.path) {
            items.push((3, item(Icon::Trash, "Bỏ vào Thùng rác", true)));
        }
        if let Some(at) = open {
            ui.open_menu(me, at, items.iter().map(|x| x.1.clone()).collect());
        }
        if let Some(k) = ui.picked(me).and_then(|k| items.get(k)) {
            act = Some((k.0, g.clone()));
        }
    }
    if list[0].estimated {
        if let Some(b) = f.take(38.0) {
            ui.text_mid("Ước tính theo ngày tạo file, vài ngày nữa sẽ chính xác", Font::Small, b, faint);
        }
    }
    ui.scroll_end(f);
    match act {
        Some((0, g)) => jobs::reveal(&a.mail, g.path),
        Some((1, _)) => a.space_tab = Disk::Junk,
        Some((2, g)) => {
            a.change(|s| s.ignore_growth.push(g.path));
            a.refresh_growth();
        }
        Some((_, g)) => a.ask_trash(vec![(g.path, g.bytes)]),
        None => {}
    }
}

fn rubbish(a: &mut App, ui: &mut Ui, mut h: Rect, r: Rect) {
    let total = a.junk_total();
    let known = a.junk.len() == junk::KINDS.len();
    if a.cleaning {
        let b = h.tail(38.0);
        busy(ui, b.x + b.w / 2.0, b.y + b.h / 2.0, 9.0, None);
    } else if total >= fmt::MB {
        let text = format!("Dọn {}", fmt::bytes(total));
        let w = ui.button_width(&text, Some(Icon::Broom));
        if ui.button(key("clean"), h.tail(w), &text, Some(Icon::Broom), Kind::Primary) {
            a.clean();
        }
    } else if !known {
        let b = h.tail(38.0);
        busy(ui, b.x + b.w / 2.0, b.y + b.h / 2.0, 9.0, None);
    }
    let (text, muted, faint, accent, track) = (ui.t.text, ui.t.muted, ui.t.faint, ui.t.accent, ui.t.track);
    let most = junk::KINDS.iter().filter_map(|k| a.junk.get(k.id)).map(|t| t.bytes).max().unwrap_or(1).max(1);
    let view = sheet(ui, r);
    let mut f = ui.scroll(key("junk list"), view);
    for k in junk::KINDS {
        let Some(b) = f.take(ROW) else { continue };
        let me = key(("junk", k.id));
        let q = ui.row(me, b);
        let on = a.junk_is_on(&k);
        let mut c = b.pad(14.0, 0.0);
        let t = c.left(18.0).band(18.0);
        ui.draw_tick(me, t, if on { Tick::On } else { Tick::Off }, q.hover);
        c.left(16.0);
        let num = c.tail(84.0);
        let bytes = a.junk.get(k.id).map(|t| t.bytes);
        match bytes {
            Some(n) if n >= fmt::MB => ui.text_right(&fmt::bytes(n), Font::Strong, num, text),
            Some(_) => ui.text_right("Trống", Font::Small, num, faint),
            None => ui.text_right("…", Font::Body, num, faint),
        };
        c.tail(16.0);
        let bar = c.tail(150.0).band(4.0);
        let share = ui.anim(me ^ 9, bytes.unwrap_or(0) as f32 / most as f32, 9.0);
        ui.g.fill(bar, 2.0, track);
        if share > 0.004 {
            ui.g.fill(Rect { w: (bar.w * share).max(4.0), ..bar }, 2.0, if on { accent } else { faint.alpha(0.6) });
        }
        c.tail(20.0);
        let w = ui.text(k.name, Font::Body, c, text);
        c.left(w + 8.0);
        if k.admin {
            let at = Rect::new(c.x, c.y + c.h / 2.0 - 8.0, 16.0, 16.0);
            ui.icon(Icon::Shield, at, 15.0, faint);
            let over = ui.over(at);
            ui.hint(me ^ 10, at, over, "Cần quyền quản trị");
        } else if k.id == "recycle" {
            ui.text("xóa hẳn", Font::Small, c, muted);
        }
        if q.click {
            a.toggle_junk(&k);
        }
    }
    ui.scroll_end(f);
}

enum FileInfo<'a> {
    Age(&'a str),
    Kept(&'a str),
}

/// Tick, picture, name, a line below, age and size of one large file.
fn file_row(a: &mut App, ui: &mut Ui, b: Rect, path: &str, bytes: u64, note: &str, info: FileInfo<'_>) {
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let me = key(("big", path));
    let q = ui.row(me, b);
    ui.hint(me ^ 78, b, q.hover, path);
    let on = a.big_on.contains(path);
    let mut c = b.pad(14.0, 0.0);
    let t = c.left(18.0).band(18.0);
    ui.draw_tick(me, t, if on { Tick::On } else { Tick::Off }, q.hover);
    c.left(16.0);
    let name = path.rsplit('\\').next().unwrap_or(path);
    let pic = c.left(30.0).band(30.0);
    ui.picture(&file_picture(path, name), name, pic);
    c.left(14.0);
    let go = c.tail(32.0).band(32.0);
    if ui.icon_button(me ^ 31, go, Icon::Folder, "Mở vị trí", Tone::Plain) {
        jobs::reveal(&a.mail, path.to_owned());
    }
    if let FileInfo::Kept(other) = info {
        let show = c.tail(32.0).band(32.0);
        if ui.icon_button(me ^ 32, show, Icon::Copy, &format!("Mở bản giữ lại · {other}"), Tone::Plain) {
            jobs::reveal(&a.mail, other.to_owned());
        }
    }
    c.tail(10.0);
    ui.text_right(&fmt::bytes(bytes), Font::Strong, c.tail(74.0), text);
    c.tail(16.0);
    if let FileInfo::Age(age) = info {
        ui.text_right(age, Font::Small, c.tail(104.0), muted);
        c.tail(20.0);
    }
    ui.text(name, Font::Body, Rect { y: b.y + 8.0, h: 20.0, ..c }, text);
    ui.text(note, Font::Small, Rect { y: b.y + 28.0, h: 18.0, ..c }, faint);
    if q.click && !ui.over(go) && !a.big_on.remove(path) {
        a.big_on.insert(path.to_owned());
    }
}

fn set_drive(a: &mut App, ui: &mut Ui, choice: Option<char>) {
    if a.set.duplicate_drive != choice {
        a.change(|s| s.duplicate_drive = choice);
        a.compare_drive();
        ui.scroll_to_top(key("big list"));
    }
}

fn large(a: &mut App, ui: &mut Ui, mut h: Rect, mut r: Rect) {
    scan_state(a, ui, &mut h);
    let mut h = r.top(42.0);
    r.skip(8.0);
    let mut names = vec!["Tất cả ổ cục bộ".to_owned()];
    names.extend(a.live.drives.iter().map(|d| format!("Chỉ ổ {}", d.letter)));
    let value = a.set.duplicate_drive.map_or_else(|| names[0].clone(), |d| format!("Chỉ ổ {d}"));
    let at = names.iter().position(|s| s == &value);
    let (w, choice) = ui.select(key("scope"), h.x, h.y + h.h / 2.0, &value, &names, at);
    if let Some(i) = choice {
        set_drive(a, ui, i.checked_sub(1).and_then(|k| a.live.drives.get(k)).map(|d| d.letter));
    }
    h.left(w + 14.0);
    let all = a.big.iter().map(|b| (&b.0, b.1)).chain(a.spares.iter().map(|s| (&s.path, s.bytes)));
    let picked: Vec<(String, u64)> = all.filter(|b| a.big_on.contains(b.0)).map(|b| (b.0.clone(), b.1)).collect();
    if a.trashing {
        let b = h.tail(34.0);
        busy(ui, b.x + 16.0, b.y + b.h / 2.0, 8.0, None);
    } else if !picked.is_empty() {
        let (n, u) = size(picked.iter().map(|p| p.1).sum());
        let text = format!("Bỏ {} file · {n} {u}", picked.len());
        let w = ui.button_width(&text, Some(Icon::Trash));
        if ui.button(key("trash big"), h.tail(w), &text, Some(Icon::Trash), Kind::Danger) {
            a.ask_trash(picked);
        }
        h.tail(8.0);
    }
    let muted = ui.t.muted;
    let note = if a.trashing {
        "Đang kiểm tra lại trước khi đưa vào Thùng rác…"
    } else if a.comparing.is_some() {
        busy(ui, h.x + 10.0, h.y + h.h / 2.0, 7.0, None);
        h.left(26.0);
        "Đang so nội dung file…"
    } else {
        "So file từ 16 MB · Bỏ qua ổ đám mây"
    };
    ui.text(note, Font::Small, h, muted);
    let view = sheet(ui, r);
    let ready = a.growth.as_ref().is_some_and(|g| !g.is_empty());
    if !ready {
        return first_scan(a, ui, r);
    }
    if a.big.is_empty() && a.spares.is_empty() {
        return empty(
            ui,
            r,
            Icon::Check,
            if a.comparing.is_some() {
                "Đang kiểm tra file trùng…"
            } else {
                "Không thấy file lớn hoặc trùng trong phạm vi này"
            },
        );
    }
    let hour = (crate::sys::now() / 3600) as u32;
    let (list, spares) = (std::mem::take(&mut a.big), std::mem::take(&mut a.spares));
    let mut f = ui.scroll(key("big list"), view);
    let dir = |p: &str, home: &str| fmt::crumbs(p.rsplit_once('\\').map_or("", |x| x.0), home);
    if !spares.is_empty() {
        if let Some(b) = f.take(42.0) {
            let n = spares.iter().filter(|s| a.big_on.contains(&s.path)).count();
            let state = if n == 0 {
                Tick::Off
            } else if n < spares.len() {
                Tick::Some
            } else {
                Tick::On
            };
            let mut c = b.pad(14.0, 0.0);
            if ui.tick(key("all spares"), c.left(18.0).band(18.0), state) {
                for s in &spares {
                    if state == Tick::On {
                        a.big_on.remove(&s.path);
                    } else {
                        a.big_on.insert(s.path.clone());
                    }
                }
            }
            c.left(16.0);
            let (muted, faint) = (ui.t.muted, ui.t.faint);
            let w = ui.text("Trùng nhau", Font::SmallStrong, c, muted);
            c.left(w + 8.0);
            let sum = spares.iter().map(|s| s.bytes).sum();
            ui.text(&format!("{} file · {}", spares.len(), fmt::bytes(sum)), Font::Small, c, faint);
        }
        for s in &spares {
            let Some(b) = f.take(56.0) else { continue };
            let (here, there) = (dir(&s.path, &a.home), dir(&s.kept, &a.home));
            let other = if here == there {
                format!("giống {}", s.kept.rsplit('\\').next().unwrap_or(&s.kept))
            } else {
                format!("còn bản ở {there}")
            };
            let note = format!("{here}  ·  {other}");
            file_row(a, ui, b, &s.path, s.bytes, &note, FileInfo::Kept(&s.kept));
        }
    }
    if !list.is_empty() && list.len() + spares.len() > 1 {
        let sum = list.iter().map(|b| b.1).sum();
        label(ui, &mut f, "Trên 200 MB", &format!("{} file · {}", list.len(), fmt::bytes(sum)));
    }
    for (path, bytes, written) in &list {
        let Some(b) = f.take(56.0) else { continue };
        let age = fmt::ago(hour.saturating_sub(*written) as i64 * 3600);
        file_row(a, ui, b, path, *bytes, &dir(path, &a.home), FileInfo::Age(&age));
    }
    ui.scroll_end(f);
    a.big = list;
    a.spares = spares;
}

/// Title and detail for the question before files go to the Recycle Bin.
pub fn trash_sheet(items: Vec<(String, u64)>, spares: Vec<crate::sys::twins::Spare>) -> Sheet {
    let sum: u64 = items.iter().map(|i| i.1).sum();
    let title = if items.len() == 1 {
        format!("Bỏ {}?", items[0].0.rsplit('\\').next().unwrap_or(&items[0].0))
    } else {
        format!("Bỏ {} file?", items.len())
    };
    let detail = if !spares.is_empty() {
        format!("{} · Kiểm tra lại nội dung và giữ bản gốc", fmt::bytes(sum))
    } else {
        format!("{} · đưa vào Thùng rác", fmt::bytes(sum))
    };
    Sheet::Trash { title, detail, items, spares }
}
