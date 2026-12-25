//! What fills a disk: one tile for everything people know by name, as large as the space it takes.

use super::space::{first_scan, scan_state};
use super::{at_mouse, key, label_dot, size};
use crate::app::{jobs, App, Disk};
use crate::core::fmt;
use crate::core::growth::Makeup;
use crate::core::personal::{self, Owner};
use crate::core::places::{self, Advice};
use crate::core::treemap::{tiles, Tile};
use crate::ui::{Color, Font, Icon, Key, MenuItem, Rect, Ui};

/// A folder that was gone into, under the name of the tile that led there.
struct Stop {
    name: String,
    path: String,
}

/// Where the map stands.
#[derive(Default)]
pub struct Map {
    /// Starts with the drive.
    path: Vec<Stop>,
    pub view: Option<Makeup>,
    pub listing: Option<Makeup>,
    alphabetical: bool,
    /// The tile that was opened, as shares of the map; the next view grows out of it.
    from: Option<Rect>,
}

impl Map {
    /// Starts at the top of a drive.
    pub fn of(drive: char) -> Map {
        Map { path: vec![Stop { name: format!("Ổ {drive}"), path: format!(r"{drive}:\") }], ..Default::default() }
    }

    pub fn shows(&self, drive: char) -> bool {
        self.path.first().is_some_and(|s| s.path.starts_with(drive))
    }

    fn up(&mut self, len: usize) {
        self.path.truncate(len);
        self.view = None;
        self.listing = None;
        self.from = None;
    }
}

struct Block {
    path: String,
    name: String,
    bytes: u64,
    /// None for everything too small to show.
    owner: Option<Owner>,
    is_dir: bool,
    open: bool,
}

const GAP: f32 = 4.0;

fn color(ui: &Ui, o: Option<Owner>) -> Color {
    match o {
        Some(Owner::User) => ui.t.accent,
        Some(Owner::App) => ui.t.info,
        Some(Owner::Cache) => ui.t.warn,
        Some(Owner::Windows) | None => ui.t.faint,
    }
}

fn blocks(a: &App, m: &Makeup) -> Vec<Block> {
    let mut v: Vec<Block> = m
        .parts
        .iter()
        .map(|p| Block {
            path: p.path.clone(),
            name: places::describe(&p.path).name,
            bytes: p.bytes,
            owner: Some(personal::owner(&p.path)),
            is_dir: p.is_dir,
            open: p.open,
        })
        .collect();
    let mut rest = m.rest;
    if let [Stop { path: root, .. }] = &a.map.path[..] {
        // What the scan leaves out: Windows itself, whose files count twice, and what is off limits.
        let known: u64 = v.iter().map(|b| b.bytes).sum::<u64>() + rest;
        let used = a.live.drives.iter().find(|d| root.starts_with(d.letter)).map_or(known, |d| d.total - d.free);
        let hidden = used.saturating_sub(known);
        if a.home.starts_with(&root[..1]) {
            let owner = Some(Owner::Windows);
            v.push(Block { path: String::new(), name: "Windows".into(), bytes: hidden, owner, is_dir: true, open: false });
        } else {
            rest += hidden;
        }
    }
    v.sort_by_key(|b| std::cmp::Reverse(b.bytes));
    let here = a.map.path.last().map_or_else(String::new, |s| s.path.clone());
    v.push(Block { path: here, name: "Phần nhỏ khác".into(), bytes: rest, owner: None, is_dir: true, open: false });
    v.retain(|b| b.bytes > 0);
    v
}

/// Makes sure the map is of a drive that is there.
pub fn settle(a: &mut App) {
    if !a.live.drives.is_empty() && !a.live.drives.iter().any(|d| a.map.shows(d.letter)) {
        let system = a.home.chars().next().unwrap_or('C');
        let first = a.live.drives.iter().find(|d| d.letter == system).unwrap_or(&a.live.drives[0]);
        a.map = Map::of(first.letter);
    }
}

pub fn draw(a: &mut App, ui: &mut Ui, mut h: Rect, r: Rect) {
    scan_state(a, ui, &mut h);
    ui.card(r);
    let Some(g) = a.growth.as_ref().filter(|g| !g.is_empty()) else { return first_scan(a, ui, r) };
    let Some(here) = a.map.path.last() else { return };
    let view = a.map.view.take().unwrap_or_else(|| g.makeup(&here.path, 40));
    let grown = ui.anim_from(key(("map", &here.path)), 0.0, 1.0, 13.0);
    let list = blocks(a, &view);
    a.map.view = Some(view);

    let mut r = r.pad(16.0, 14.0);
    let mut top = r.top(26.0);
    r.skip(12.0);
    legend(ui, &mut top, &list);
    crumbs(a, ui, top);
    if a.map.path.len() > 1 && !ui.has_menu() && a.sheet.is_none() && ui.take_key(Key::Escape) {
        a.map.up(a.map.path.len() - 1);
    }

    let whole: u64 = list.iter().map(|b| b.bytes).sum::<u64>().max(1);
    let from = a.map.from.unwrap_or(Rect::new(0.02, 0.02, 0.96, 0.96));
    let mix = |a: f32, b: f32| a + (b - a) * grown;
    let at = Tile {
        x: r.x + r.w * mix(from.x, 0.0),
        y: r.y + r.h * mix(from.y, 0.0),
        w: r.w * mix(from.w, 1.0) + GAP,
        h: r.h * mix(from.h, 1.0) + GAP,
    };
    let values: Vec<u64> = list.iter().map(|b| b.bytes).collect();
    let (text, muted) = (ui.t.text, ui.t.muted);
    let mut go = None;
    for (b, t) in list.iter().zip(tiles(&values, at)) {
        let t = Rect::new(t.x, t.y, t.w - GAP, t.h - GAP);
        if t.w < 3.0 || t.h < 3.0 {
            continue;
        }
        let me = key(("tile", &b.path, &b.name));
        let c = color(ui, b.owner);
        let known = !b.path.is_empty();
        let q = if known { ui.touch(me, t) } else { Default::default() };
        let v = ui.anim(me, if q.hover { 1.0 } else { 0.0 }, 18.0);
        let strong = if ui.t.dark { 0.24 } else { 0.15 };
        let radius = (t.w.min(t.h) * 0.2).min(10.0);
        ui.g.fill(t, radius, c.alpha((strong + 0.12 * v) * (0.4 + 0.6 * grown)));
        if v > 0.0 || q.focus {
            ui.g.stroke(t.inset(0.5), radius, c.alpha(if q.focus { 1.0 } else { v * 0.8 }), 1.5);
        }
        words(ui, t, b, text.alpha(grown), muted.alpha(grown));
        let over = q.hover || !known && ui.over(t);
        if over {
            let place = if known && b.owner.is_some() { fmt::crumbs(&b.path, &a.home) } else { b.name.clone() };
            let share = fmt::percent(b.bytes as f32 * 100.0 / whole as f32);
            ui.hint(me, t, true, &format!("{place} · {} · {share}", fmt::bytes(b.bytes)));
        } else {
            ui.hint(me, t, false, "-");
        }
        if q.click && b.open {
            let part = |v: f32, lo: f32, all: f32| ((v - lo) / all).clamp(0.0, 1.0);
            a.map.from = Some(Rect::new(part(t.x, r.x, r.w), part(t.y, r.y, r.h), t.w / r.w, t.h / r.h));
            go = Some(Stop { name: b.name.clone(), path: a.growth.as_ref().map_or_else(|| b.path.clone(), |g| g.enter(&b.path)) });
        } else if q.click && b.is_dir {
            jobs::open(&a.mail, vec![b.path.clone()]);
        } else if q.click {
            jobs::reveal(&a.mail, b.path.clone());
        }
        if known && b.owner.is_some() {
            menu(a, ui, me, b, q.alt.then(|| at_mouse(ui, t)));
        }
    }
    if let Some(s) = go {
        a.map.path.push(s);
        a.map.listing = None;
        a.map.view = None;
    }
}

/// A drill-down list shares its current drive and breadcrumbs with the map.
/// The map's tile limit and minimum share do not apply here.
pub fn list(a: &mut App, ui: &mut Ui, mut h: Rect, r: Rect) {
    use crate::ui::Tone;
    scan_state(a, ui, &mut h);
    let mut view = super::sheet(ui, r);
    if a.growth.as_ref().is_none_or(|g| g.is_empty()) {
        return first_scan(a, ui, r);
    }
    let (text, muted, faint, track) = (ui.t.text, ui.t.muted, ui.t.faint, ui.t.track);
    let mut top = view.top(40.0).pad(12.0, 0.0);
    let order = ["Lớn nhất", "Tên A–Z"].map(str::to_owned);
    let w = ui.segments_width(&order);
    if let Some(i) = ui.segments(key("disk order"), top.tail(w).band(34.0), &order, a.map.alphabetical as usize) {
        a.map.alphabetical = i == 1;
        a.map.listing = None;
        ui.scroll_to_top(key("disk rows"));
    }
    top.tail(14.0);
    if a.map.path.len() > 1 {
        if ui.icon_button(key("up folder"), top.left(32.0).band(32.0), Icon::Undo, "Lên một cấp", Tone::Plain)
            || (!ui.has_menu() && a.sheet.is_none() && ui.take_key(Key::Escape))
        {
            a.map.up(a.map.path.len() - 1);
        }
        top.left(8.0);
    }
    crumbs(a, ui, top);
    let Some(here) = a.map.path.last() else { return };
    let Some(g) = a.growth.as_ref() else { return };
    let data = a.map.listing.take().unwrap_or_else(|| {
        ui.scroll_to_top(key("disk rows"));
        let mut data = g.listing(&here.path);
        if a.map.alphabetical {
            data.parts.sort_by_cached_key(|p| crate::core::text::fold(&places::describe(&p.path).name));
        }
        data
    });
    let total = (data.rest + data.parts.iter().map(|p| p.bytes).sum::<u64>()).max(1);
    let summary = format!("{} mục  ·  {} đã đo  ·  File từ 16 MB, thư mục từ 48 MB", fmt::count(data.parts.len()), fmt::bytes(total));
    ui.text(&summary, Font::Small, view.top(28.0).pad(12.0, 0.0), muted);
    view.skip(4.0);
    let mut rows = ui.scroll(key("disk rows"), view);
    let mut enter = None;
    for p in &data.parts {
        let Some(b) = rows.take(58.0) else {
            continue;
        };
        let id = key(("disk entry", &p.path));
        ui.row_hover(id, b);
        let mut c = b.pad(12.0, 0.0);
        let trash = c.tail(34.0).band(32.0);
        let open = c.tail(34.0).band(32.0);
        c.tail(12.0);
        let place = places::describe(&p.path);
        let owner = personal::owner(&p.path);
        let kept = a.spares.iter().any(|s| s.kept == p.path);
        if !p.is_dir && owner == Owner::User && personal::is_users(&p.path) && !kept && !a.trashing {
            if ui.icon_button(id ^ 43, trash, Icon::Trash, "Bỏ vào Thùng rác", Tone::Danger) {
                a.ask_trash(vec![(p.path.clone(), p.bytes)]);
            }
        } else if owner == Owner::Cache {
            if ui.icon_button(id ^ 43, trash, Icon::Broom, "Sang Dọn rác", Tone::Plain) {
                a.space_tab = Disk::Junk;
            }
        } else if p.open {
            if ui.icon_button(id ^ 43, trash, Icon::Right, "Xem bên trong", Tone::Plain) {
                enter = Some(Stop { name: place.name.clone(), path: p.path.clone() });
            }
        } else {
            ui.icon(Icon::Shield, trash, 15.0, faint);
            let over = ui.over(trash);
            ui.hint(id ^ 43, trash, over, if kept { "Bản được giữ lại" } else { "Xem trong File Explorer" });
        }
        if ui.icon_button(id ^ 23, open, Icon::Folder, "Mở vị trí", Tone::Plain) {
            jobs::reveal(&a.mail, p.path.clone());
        }
        let q = ui.touch(id ^ 17, c);
        if q.click {
            if p.open {
                enter = Some(Stop { name: place.name.clone(), path: p.path.clone() });
            } else {
                jobs::reveal(&a.mail, p.path.clone());
            }
        }
        ui.hint(id ^ 19, c, q.hover, &p.path);
        ui.text_right(&fmt::bytes(p.bytes), Font::Strong, c.tail(88.0), text);
        c.tail(10.0);
        let share = p.bytes as f32 / total as f32;
        if c.w > 380.0 {
            ui.text_right(&fmt::percent(share * 100.0), Font::Small, c.tail(58.0), muted);
            c.tail(12.0);
            let bar = c.tail(92.0).band(5.0);
            ui.g.fill(bar, 2.5, track);
            ui.g.fill(Rect { w: (bar.w * share).clamp(3.0, bar.w), ..bar }, 2.5, color(ui, Some(owner)));
            c.tail(20.0);
        }
        let kind = if p.is_dir {
            Icon::Folder
        } else {
            super::category_icon(crate::core::category::Category::of(&crate::core::text::split_ext(&p.path).1, p.bytes))
        };
        ui.badge(kind, c.left(32.0).band(32.0), if owner == Owner::User { Tone::Accent } else { Tone::Plain });
        c.left(12.0);
        ui.text(&place.name, Font::Body, Rect { y: b.y + 8.0, h: 20.0, ..c }, text);
        ui.text(&p.path, Font::Small, Rect { y: b.y + 29.0, h: 18.0, ..c }, muted);
    }
    if data.rest > 0 {
        super::label(ui, &mut rows, "Các mục nhỏ hơn", &fmt::bytes(data.rest));
    }
    ui.scroll_end(rows);
    if let Some(s) = enter {
        a.map.path.push(s);
        a.map.view = None;
    } else {
        a.map.listing = Some(data);
    }
}

/// Name and size, as far as they fit.
fn words(ui: &mut Ui, t: Rect, b: &Block, text: Color, muted: Color) {
    let c = t.pad(if t.w > 90.0 { 12.0 } else { 7.0 }, 0.0);
    if c.w < 30.0 || t.h < 24.0 {
        return;
    }
    let big = t.w > 170.0 && t.h > 90.0 && ui.g.width(&b.name, Font::Head) <= c.w;
    let (font, line) = if big { (Font::Head, 24.0) } else { (Font::SmallStrong, 18.0) };
    // Half a word is worse than none.
    let whole = ui.g.width(&b.name, font);
    if whole > c.w && c.w - 10.0 < whole * 0.6 {
        return;
    }
    let y = t.y + if t.h > 60.0 { 10.0 } else { ((t.h - if t.h >= 44.0 { line + 18.0 } else { line }) / 2.0).max(2.0) };
    ui.text(&b.name, font, Rect { y, h: line, ..c }, text);
    let bytes = fmt::bytes(b.bytes);
    if t.h >= 44.0 && ui.g.width(&bytes, Font::Small) <= c.w {
        ui.text(&bytes, Font::Small, Rect { y: y + line, h: 18.0, ..c }, muted);
    }
}

/// How much belongs to whom; doubles as the key to the colours.
fn legend(ui: &mut Ui, top: &mut Rect, list: &[Block]) {
    let sum = |o: Owner| list.iter().filter(|b| b.owner == Some(o)).map(|b| b.bytes).sum::<u64>();
    let all = [(Owner::User, "Của bạn"), (Owner::App, "Ứng dụng"), (Owner::Cache, "Dọn được"), (Owner::Windows, "Windows")];
    let shown: Vec<(String, Color)> = all
        .into_iter()
        .filter_map(|(o, name)| {
            let (n, u) = Some(sum(o)).filter(|n| *n > 0).map(size)?;
            Some((format!("{name} {n} {u}"), color(ui, Some(o))))
        })
        .collect();
    let muted = ui.t.muted;
    for (s, c) in shown.into_iter().rev() {
        let w = ui.g.width(&s, Font::Small) + 13.0;
        label_dot(ui, top.tail(w), &s, c, muted);
        top.tail(16.0);
    }
}

fn crumbs(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let n = a.map.path.len();
    let mut to = None;
    for (i, Stop { name, .. }) in a.map.path.iter().enumerate() {
        let last = i + 1 == n;
        let font = if last { Font::Strong } else { Font::Body };
        let w = ui.g.width(name, font).min(r.w);
        let b = r.left(w);
        if last {
            ui.text(name, font, b, text);
            break;
        }
        let q = ui.touch(key(("crumb", i)), b.pad(-6.0, 0.0));
        ui.text(name, font, b, if q.hover || q.focus { text } else { muted });
        if q.click {
            to = Some(i + 1);
        }
        let s = r.left(26.0);
        ui.icon(Icon::Right, s, 13.0, faint);
    }
    if let Some(len) = to {
        a.map.up(len);
    }
}

fn menu(a: &mut App, ui: &mut Ui, me: u64, b: &Block, open: Option<Rect>) {
    let item = |icon, l: &str, danger| MenuItem { icon: Some(icon), label: l.to_owned(), danger };
    let mut items = vec![(0, item(Icon::Folder, "Mở vị trí", false))];
    if matches!(places::describe(&b.path).advice, Advice::Cache | Advice::Mixed) {
        items.push((1, item(Icon::Broom, "Sang Dọn rác", false)));
    }
    if !b.is_dir && personal::is_users(&b.path) {
        items.push((2, item(Icon::Trash, "Bỏ vào Thùng rác", true)));
    }
    if let Some(at) = open {
        ui.open_menu(me, at, items.iter().map(|x| x.1.clone()).collect());
    }
    match ui.picked(me).and_then(|k| items.get(k)).map(|x| x.0) {
        Some(0) => jobs::reveal(&a.mail, b.path.clone()),
        Some(1) => a.space_tab = Disk::Junk,
        Some(_) => a.ask_trash(vec![(b.path.clone(), b.bytes)]),
        None => {}
    }
}
