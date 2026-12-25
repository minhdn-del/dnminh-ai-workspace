//! Tidying a messy folder: look over the plan, then run it.

use super::{at_mouse, busy, empty, file_picture, head, key, sheet, waiting, ROW};
use crate::app::{jobs, App};
use crate::core::areas::Item;
use crate::core::fmt;
use crate::core::organize::{Action, Decision, Reason, Stay};
use crate::sys::files;
use crate::sys::organizer::Job;
use crate::ui::{Color, Flow, Font, Icon, Kind, MenuItem, Rect, Tick, Tone, Ui};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

fn name_of(root: &str) -> &str {
    files::chat_of(root).unwrap_or_else(|| root.trim_end_matches('\\').rsplit('\\').next().unwrap_or(root))
}

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let mut h = head(&mut r);
    let names: Vec<String> = a
        .sort
        .roots
        .iter()
        .map(|p| match a.mess.get(p) {
            Some(n) if *n > 0 => format!("{} {}", name_of(p), fmt::count(*n)),
            _ => name_of(p).to_owned(),
        })
        .collect();
    if !names.is_empty() {
        let w = ui.segments_width(&names).min(h.w - 330.0);
        if let Some(i) = ui.segments(key("roots"), h.left(w), &names, a.sort.at) {
            a.sort.at = i;
            a.analyse();
        }
        h.left(8.0);
    }
    if ui.icon_button(key("add root"), h.left(34.0).band(34.0), Icon::Plus, "Thêm thư mục", Tone::Plain) {
        jobs::pick_folder(&a.mail);
    }

    let job = a.sort.job.take();
    // The main button says exactly what will happen.
    if a.sort.running {
        let b = h.tail(38.0);
        busy(ui, b.x + b.w / 2.0, b.y + b.h / 2.0, 9.0, None);
        h.tail(8.0);
    } else if let Some(j) = &job {
        let on =
            |t: bool| j.plan.decisions.iter().filter(|d| d.on && matches!(d.action, Action::Trash(_)) == t && d.action.is_doing()).count();
        let (moves, trash) = (on(false), on(true));
        let text = match (moves, trash) {
            (0, 0) => String::new(),
            (m, 0) => format!("Xếp {}", fmt::count(m)),
            (0, t) => format!("Bỏ {}", fmt::count(t)),
            (m, t) => format!("Xếp {} · bỏ {}", fmt::count(m), fmt::count(t)),
        };
        if !text.is_empty() {
            let w = ui.button_width(&text, Some(Icon::Sort));
            if ui.button(key("run sort"), h.tail(w), &text, Some(Icon::Sort), Kind::Primary) {
                let todo: Vec<Decision> = j.plan.decisions.iter().filter(|d| d.on && d.action.is_doing()).cloned().collect();
                jobs::sort(&a.mail, j.root.clone(), j.entries.clone(), todo, std::mem::take(&mut a.sort.learned), j.book.clone());
                a.sort.running = true;
            }
            h.tail(8.0);
        }
    }
    let idle = a.sort.reading.is_none() && !a.sort.running;
    if idle && ui.icon_button(key("again"), h.tail(34.0).band(34.0), Icon::Refresh, "Đọc lại", Tone::Plain) {
        a.sort.job = None;
        a.analyse();
        return;
    }
    if !a.history.is_empty() && ui.icon_button(key("history"), h.tail(34.0).band(34.0), Icon::History, "Lịch sử", Tone::Plain) {
        a.sheet = Some(crate::app::Sheet::History);
    }

    let Some(mut job) = job else {
        sheet(ui, r);
        if let Some(p) = &a.sort.reading {
            let share = p.part.load(Ordering::Relaxed) as f32 / 1000.0;
            let name = a.sort.roots.get(a.sort.at).map_or("", |r| name_of(r)).to_owned();
            waiting(ui, r, &format!("Đang đọc {name}"), "", Some(share));
        } else if a.sort.failed {
            empty(ui, r, Icon::Warn, "Không đọc được thư mục này");
        } else {
            empty(ui, r, Icon::Sort, "Chọn một thư mục để xếp gọn");
        }
        return;
    };
    ui.enabled = !a.sort.running;
    plan(a, ui, r, &mut job);
    ui.enabled = true;
    // A click may already have asked for a fresh reading.
    if a.sort.job.is_none() && a.sort.reading.is_none() {
        a.sort.job = Some(job);
    }
}

/// One of the three piles, doubling as a tab: its name, how many files and a remark.
fn pile(ui: &mut Ui, me: u64, r: Rect, (icon, tone): (Icon, Tone), [name, value, note]: [&str; 3], on: bool) -> bool {
    let q = ui.touch(me, r);
    let v = ui.anim(
        me ^ 1,
        if on {
            1.0
        } else if q.hover {
            0.45
        } else {
            0.0
        },
        20.0,
    );
    ui.card(r);
    let accent = ui.t.accent;
    if v > 0.0 {
        ui.g.stroke(r, 16.0, accent.alpha(v), 1.6);
    }
    let mut c = r.pad(16.0, 0.0);
    let at = c.left(36.0).band(36.0);
    ui.badge(icon, at, tone);
    c.left(14.0);
    let (text, muted) = (ui.t.text, ui.t.muted);
    ui.text(name, Font::Small, Rect { y: r.y + 14.0, h: 20.0, ..c }, muted);
    let line = Rect { y: r.y + 34.0, h: 26.0, ..c };
    let w = ui.text(value, Font::Title, line, text);
    let drop = ui.g.drop(Font::Title) - ui.g.drop(Font::Small);
    ui.text(note, Font::Small, Rect { x: line.x + w + 8.0, y: line.y + drop, ..line }, muted);
    q.click
}

fn plan(a: &mut App, ui: &mut Ui, mut r: Rect, j: &mut Job) {
    let moves = j.plan.pick(|x| *x == Action::Move);
    let trash = j.plan.pick(|x| matches!(x, Action::Trash(_)));
    let review = j.plan.pick(|x| matches!(x, Action::Review(_)));
    let stay = j.plan.decisions.len() - moves.len() - trash.len() - review.len();
    if moves.is_empty() && trash.is_empty() && review.is_empty() {
        sheet(ui, r);
        empty(ui, r, Icon::Check, &format!("{} đã gọn", name_of(&j.root)));
        let rest = resting(j);
        if !rest.is_empty() {
            let faint = ui.t.faint;
            ui.text_mid(&reasons(&rest, 4), Font::Small, Rect { y: r.y + r.h / 2.0 + 58.0, h: 20.0, ..r }.pad(20.0, 0.0), faint);
        }
        return;
    }
    let bytes = |v: &[usize]| v.iter().map(|&i| j.entries[j.plan.decisions[i].entry].size).sum::<u64>();
    let (trash_bytes, review_bytes) = (bytes(&trash), bytes(&review));
    let top = r.top(74.0);
    r.skip(14.0);
    let gap = 14.0;
    let w = (top.w - 2.0 * gap) / 3.0;
    let at = |i: usize| Rect { x: top.x + i as f32 * (w + gap), w, ..top };
    let areas = by_area(j).len();
    let small = |n: u64| if n > 0 { fmt::bytes(n) } else { String::new() };
    let piles = [
        (
            (Icon::Folder, Tone::Accent),
            "Xếp gọn",
            moves.len(),
            if moves.is_empty() { String::new() } else { format!("vào {areas} mảng việc") },
        ),
        ((Icon::Trash, Tone::Danger), "Nên bỏ", trash.len(), small(trash_bytes)),
        ((Icon::Eye, Tone::Warn), "Xem lại", review.len(), small(review_bytes)),
    ];
    for (i, (look, name, n, note)) in piles.iter().enumerate() {
        if pile(ui, key(("pile", i)), at(i), *look, [name, &fmt::count(*n), note], a.sort.tab == i) {
            a.sort.tab = i;
            ui.scroll_to_top(key(("sort list", i)));
        }
    }
    let view = sheet(ui, r);
    match a.sort.tab {
        0 if moves.is_empty() && stay == 0 => empty(ui, r, Icon::Check, "Không có gì cần xếp"),
        1 if trash.is_empty() => empty(ui, r, Icon::Check, "Không có gì cần bỏ"),
        2 if review.is_empty() => empty(ui, r, Icon::Check, "Không có gì phải xem lại"),
        0 => homes(a, ui, view, j),
        1 => bin(a, ui, view, j, trash),
        _ => doubts(a, ui, view, j, review),
    }
}

/// One folder items are headed for, inside an area.
struct Home {
    dest: String,
    /// Indexes into the plan's decisions.
    items: Vec<usize>,
    bytes: u64,
}

/// Decisions that have a place, by area in the book's order and then by folder, fullest first.
fn by_area(j: &Job) -> Vec<(usize, Vec<Home>)> {
    let waiting = j.book.waiting();
    let mut m: BTreeMap<usize, BTreeMap<&str, Home>> = BTreeMap::new();
    for (i, d) in j.plan.decisions.iter().enumerate() {
        if d.action == Action::Move || d.action == Action::Stay(Stay::Waiting) {
            let h = m.entry(d.area.unwrap_or(waiting)).or_default().entry(&d.dest).or_insert_with(|| Home {
                dest: d.dest.clone(),
                items: vec![],
                bytes: 0,
            });
            h.items.push(i);
            h.bytes += j.entries[d.entry].size;
        }
    }
    m.into_iter()
        .map(|(a, homes)| {
            let mut v: Vec<Home> = homes.into_values().collect();
            v.sort_by(|x, y| y.items.len().cmp(&x.items.len()).then_with(|| x.dest.cmp(&y.dest)));
            (a, v)
        })
        .collect()
}

/// Items that are left where they are, by reason: what is used as an app first, then the most.
fn resting(j: &Job) -> Vec<(Stay, Vec<usize>)> {
    let mut m: BTreeMap<Stay, Vec<usize>> = BTreeMap::new();
    for (i, d) in j.plan.decisions.iter().enumerate() {
        if let Action::Stay(s) = d.action {
            if s != Stay::Waiting {
                m.entry(s).or_default().push(i);
            }
        }
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by_key(|(s, items)| (*s != Stay::App, std::cmp::Reverse(items.len())));
    v
}

/// "3 đang được dùng làm app · 12 mới tải, chưa đến hạn xếp", at most `n` reasons.
fn reasons(rest: &[(Stay, Vec<usize>)], n: usize) -> String {
    let mut v: Vec<String> = rest.iter().take(n).map(|(s, items)| format!("{} {}", fmt::count(items.len()), s.label())).collect();
    let more: usize = rest.iter().skip(n).map(|(_, items)| items.len()).sum();
    if more > 0 {
        v.push(format!("{} vì lí do khác", fmt::count(more)));
    }
    v.join(" · ")
}

/// Ticks a whole group on or off. Returns whether it was clicked.
fn group_tick(ui: &mut Ui, me: u64, t: Rect, j: &mut Job, items: &[usize]) -> bool {
    let movable: Vec<usize> = items.iter().copied().filter(|&i| j.plan.decisions[i].action == Action::Move).collect();
    let on = movable.iter().filter(|&&i| j.plan.decisions[i].on).count();
    let state = if on == 0 {
        Tick::Off
    } else if on == movable.len() {
        Tick::On
    } else {
        Tick::Some
    };
    let ticked = ui.tick(me, t, state);
    if ticked {
        for i in movable {
            j.plan.decisions[i].on = on == 0;
        }
    }
    ticked
}

/// Where items go: one line per area in its colour, opening to its folders and then to single items.
fn homes(a: &mut App, ui: &mut Ui, view: Rect, j: &mut Job) {
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let book = j.book.clone();
    let groups = by_area(j);
    let mut f = ui.scroll(key(("sort list", 0usize)), view);
    let mut act: Option<(usize, usize)> = None;
    for (area, homes) in &groups {
        let info = &book.areas[*area];
        let all: Vec<usize> = homes.iter().flat_map(|h| h.items.iter().copied()).collect();
        let bytes: u64 = homes.iter().map(|h| h.bytes).sum();
        let open_key = format!("#{}", info.id);
        let open = a.sort.open.contains(&open_key);
        if let Some(r) = f.take(ROW) {
            let me = key(("area", *area));
            let q = ui.row(me, r);
            let mut c = r.pad(14.0, 0.0);
            let t = c.left(18.0).band(18.0);
            let ticked = group_tick(ui, me ^ 33, t, j, &all);
            c.left(16.0);
            let dot = c.left(30.0);
            ui.g.dot(dot.x + 15.0, dot.y + dot.h / 2.0, 8.0, Color::hex(info.color));
            c.left(14.0);
            let turn = c.tail(24.0);
            ui.icon(if open { Icon::Down } else { Icon::Right }, turn, 16.0, faint);
            c.tail(10.0);
            ui.text_right(&fmt::bytes(bytes), Font::Small, c.tail(78.0), muted);
            ui.text_right(&fmt::count(all.len()), Font::Strong, c.tail(60.0), text);
            c.tail(16.0);
            let w = ui.text(&info.name, Font::Strong, c, text);
            let note = if *area == book.waiting() {
                "chưa đủ chắc, bạn chỉ chỗ một lần là Care nhớ".to_owned()
            } else {
                format!("{} thư mục", fmt::count(homes.len()))
            };
            ui.text(&note, Font::Small, Rect { x: c.x + w + 12.0, w: (c.w - w - 12.0).max(0.0), ..c }, faint);
            if q.click && !ticked && !ui.over(t.inset(-6.0)) && !a.sort.open.remove(&open_key) {
                a.sort.open.insert(open_key.clone());
            }
        }
        if !open {
            continue;
        }
        for h in homes {
            // An area without sections lists its items right away.
            let below = h.dest.split_once('\\').map(|x| x.1);
            let shown = match below {
                None => true,
                Some(section) => {
                    let open = a.sort.open.contains(&h.dest);
                    if let Some(r) = f.take(44.0) {
                        let me = key(("home", &h.dest));
                        let q = ui.row(me, r);
                        let mut c = r.pad(14.0, 0.0);
                        c.left(34.0);
                        let t = c.left(16.0).band(16.0);
                        let ticked = group_tick(ui, me ^ 33, t, j, &h.items);
                        c.left(12.0);
                        ui.icon(Icon::Folder, c.left(20.0), 18.0, Color::hex(info.color));
                        c.left(12.0);
                        let turn = c.tail(24.0);
                        ui.icon(if open { Icon::Down } else { Icon::Right }, turn, 14.0, faint);
                        c.tail(10.0);
                        ui.text_right(&fmt::bytes(h.bytes), Font::Small, c.tail(78.0), muted);
                        ui.text_right(&fmt::count(h.items.len()), Font::Body, c.tail(60.0), text);
                        c.tail(16.0);
                        ui.text(&section.replace('\\', " › "), Font::Body, c, text);
                        if q.click && !ticked && !ui.over(t.inset(-6.0)) && !a.sort.open.remove(&h.dest) {
                            a.sort.open.insert(h.dest.clone());
                        }
                    }
                    open
                }
            };
            if shown {
                for &i in &h.items {
                    if let Some(k) = file(a, ui, &mut f, j, i, if below.is_some() { 62.0 } else { 34.0 }) {
                        act = Some((i, k));
                    }
                }
            }
        }
        f.skip(6.0);
    }
    left_alone(a, ui, &mut f, j);
    ui.scroll_end(f);
    if let Some((i, k)) = act {
        file_action(a, ui, j, i, k);
    }
    pick_home(a, ui, j);
}

/// The last group: what Care does not touch, opening to every item with its reason.
fn left_alone(a: &mut App, ui: &mut Ui, f: &mut Flow, j: &Job) {
    const OPEN: &str = "#de-yen";
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let rest = resting(j);
    let count: usize = rest.iter().map(|(_, v)| v.len()).sum();
    if count == 0 {
        return;
    }
    let open = a.sort.open.contains(OPEN);
    if let Some(r) = f.take(ROW) {
        let q = ui.row(key("left alone"), r);
        let mut c = r.pad(14.0, 0.0);
        // In line with the areas above, which begin with a tick.
        c.left(34.0);
        ui.icon(Icon::Pin, c.left(30.0), 16.0, faint);
        c.left(14.0);
        let turn = c.tail(24.0);
        ui.icon(if open { Icon::Down } else { Icon::Right }, turn, 16.0, faint);
        c.tail(10.0);
        c.tail(78.0);
        ui.text_right(&fmt::count(count), Font::Strong, c.tail(60.0), text);
        c.tail(16.0);
        let w = ui.text("Để yên", Font::Strong, c, text);
        ui.text(&reasons(&rest, 2), Font::Small, Rect { x: c.x + w + 12.0, w: (c.w - w - 12.0).max(0.0), ..c }, faint);
        if q.click && !a.sort.open.remove(OPEN) {
            a.sort.open.insert(OPEN.to_owned());
        }
    }
    if !open {
        return;
    }
    for (stay, items) in &rest {
        for &i in items {
            let Some(r) = f.take(46.0) else { continue };
            let e = &j.entries[j.plan.decisions[i].entry];
            let path = j.path(e);
            let me = key(("left alone", i));
            let hover = ui.row_hover(me, r);
            let mut c = r.pad(14.0, 0.0);
            c.left(62.0);
            let pic = c.left(20.0).band(20.0);
            let picture = if e.is_dir { "ext:folder".to_owned() } else { file_picture(&path, &e.name) };
            ui.picture(&picture, &e.name, pic);
            c.left(12.0);
            let go = c.tail(32.0).band(30.0);
            c.tail(2.0);
            ui.text_right(&fmt::bytes(e.size), Font::Small, c.tail(78.0), muted);
            c.tail(16.0);
            ui.text(&e.name, Font::Body, Rect { y: r.y + 4.0, h: 20.0, ..c }, text);
            ui.text(stay.label(), Font::Small, Rect { y: r.y + 23.0, h: 18.0, ..c }, faint);
            if hover && ui.icon_button(me ^ 31, go, Icon::Folder, "Mở vị trí", Tone::Plain) {
                jobs::reveal(&a.mail, path);
            }
        }
    }
}

const MOVE: usize = 0;
const LEAVE: usize = 1;
const DROP: usize = 2;
const SHOW: usize = 3;

/// One item with the line that says why it goes where it goes.
fn file(a: &mut App, ui: &mut Ui, f: &mut Flow, j: &mut Job, i: usize, indent: f32) -> Option<usize> {
    let r = f.take(46.0)?;
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let path = j.path(&j.entries[j.plan.decisions[i].entry]);
    let d = &mut j.plan.decisions[i];
    let e = &j.entries[d.entry];
    let me = key(("file", d.entry));
    let hover = ui.row_hover(me, r);
    let mut c = r.pad(14.0, 0.0);
    c.left(indent);
    let t = c.left(16.0).band(16.0);
    let waits = d.action != Action::Move;
    if !waits && ui.tick(me ^ 33, t, if d.on { Tick::On } else { Tick::Off }) {
        d.on = !d.on;
    }
    c.left(12.0);
    let pic = c.left(20.0).band(20.0);
    let picture = if e.is_dir { "ext:folder".to_owned() } else { file_picture(&path, &e.name) };
    ui.picture(&picture, &e.name, pic);
    c.left(12.0);
    let more = c.tail(32.0).band(30.0);
    c.tail(2.0);
    ui.text_right(&fmt::bytes(e.size), Font::Small, c.tail(78.0), muted);
    c.tail(16.0);
    ui.text(&e.name, Font::Body, Rect { y: r.y + 4.0, h: 20.0, ..c }, if d.on || waits { text } else { muted });
    let why = if waits { format!("đang ở Chờ xếp · {}", d.why) } else { d.why.clone() };
    ui.text(&why, Font::Small, Rect { y: r.y + 23.0, h: 18.0, ..c }, faint);
    let mut open = (hover && ui.i.right).then(|| at_mouse(ui, r));
    if hover && ui.icon_button(me ^ 31, more, Icon::More, "", Tone::Plain) {
        open = Some(more);
    }
    if let Some(at) = open {
        let item = |icon, l: &str, danger| MenuItem { icon: Some(icon), label: l.to_owned(), danger };
        ui.open_menu(
            me,
            at,
            vec![
                item(Icon::Folder, "Chuyển tới…", false),
                item(Icon::Pin, "Để yên", false),
                item(Icon::Trash, "Bỏ vào Thùng rác", true),
                item(Icon::Search, "Mở vị trí", false),
            ],
        );
        a.sort.menu = None;
    }
    ui.picked(me)
}

fn file_action(a: &mut App, ui: &mut Ui, j: &mut Job, i: usize, k: usize) {
    match k {
        MOVE => {
            // First the area, then the folder in it.
            let items = j.book.areas.iter().map(|x| MenuItem { icon: Some(Icon::Folder), label: x.name.clone(), danger: false }).collect();
            let at = at_mouse(ui, ui.area);
            ui.open_menu(key("sort area"), at, items);
            a.sort.menu = Some((i, None));
        }
        LEAVE => j.plan.decisions[i].on = false,
        DROP => {
            let e = &j.entries[j.plan.decisions[i].entry];
            a.ask_trash(vec![(j.path(e), e.size)]);
        }
        SHOW => jobs::reveal(&a.mail, j.path(&j.entries[j.plan.decisions[i].entry])),
        _ => {}
    }
}

/// Puts an item where the user says, area first and then the folder, and remembers it for next time.
fn pick_home(a: &mut App, ui: &mut Ui, j: &mut Job) {
    if let Some(area) = ui.picked(key("sort area")) {
        let Some((i, _)) = a.sort.menu else { return };
        let sections = j.book.sections(area);
        if area >= j.book.areas.len() || sections.is_empty() {
            a.sort.menu = None;
            send(a, j, i, area, "");
        } else {
            let items = sections.iter().map(|s| MenuItem { icon: Some(Icon::Folder), label: s.clone(), danger: false }).collect();
            let at = at_mouse(ui, ui.area);
            ui.open_menu(key("sort section"), at, items);
            a.sort.menu = Some((i, Some(area)));
        }
    }
    if let Some(k) = ui.picked(key("sort section")) {
        let Some((i, Some(area))) = a.sort.menu.take() else { return };
        if let Some(section) = j.book.sections(area).get(k) {
            send(a, j, i, area, section);
        }
    }
}

fn send(a: &mut App, j: &mut Job, i: usize, area: usize, section: &str) {
    let Some(d) = j.plan.decisions.get_mut(i).filter(|_| area < j.book.areas.len()) else { return };
    let e = &j.entries[d.entry];
    let dest = j.book.place(area, section, &Item { name: &e.name, is_dir: e.is_dir, host: &e.host, server: &e.server, pack: None });
    (d.action, d.reason, d.area, d.on, d.sure) = (Action::Move, Reason::Learned, Some(area), true, 100);
    d.why = "bạn vừa chọn chỗ này".to_owned();
    d.dest = dest.clone();
    a.sort.learned.retain(|l| l.0 != d.entry);
    a.sort.learned.push((d.entry, dest.clone()));
    a.sort.open.insert(format!("#{}", j.book.areas[area].id));
    a.sort.open.insert(dest);
}

/// Name, reason and size: shared by the two lists of candidates to remove.
/// Returns the spot where a button may appear under the pointer.
fn suspect(ui: &mut Ui, j: &Job, i: usize, mut c: Rect) -> Rect {
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let d = &j.plan.decisions[i];
    let e = &j.entries[d.entry];
    let (Action::Trash(w) | Action::Review(w)) = &d.action else { return c };
    let pic = c.left(28.0).band(28.0);
    let picture = if e.is_dir { "ext:folder".to_owned() } else { file_picture(&j.path(e), &e.name) };
    ui.picture(&picture, &e.name, pic);
    c.left(14.0);
    ui.text_right(&fmt::bytes(e.size), Font::Strong, c.tail(76.0), text);
    c.tail(18.0);
    let tag = c.tail(110.0);
    let tone = if matches!(d.action, Action::Review(_)) { Tone::Warn } else { Tone::Plain };
    let tw = ui.g.width(w.label(), Font::Tiny) + 16.0;
    ui.chip(tag.right() - tw, tag.y + tag.h / 2.0, w.label(), tone);
    let spare = c.tail(32.0).band(32.0);
    c.tail(10.0);
    let detail = w.detail();
    let detail = if detail.is_empty() && e.modified > 0 { fmt::ago(crate::sys::now() - e.modified) } else { detail };
    ui.text(&e.name, Font::Body, Rect { y: c.y + 6.0, h: 20.0, ..c }, text);
    ui.text(&detail, Font::Small, Rect { y: c.y + 26.0, h: 18.0, ..c }, if d.on { muted } else { faint });
    spare
}

fn bin(a: &mut App, ui: &mut Ui, view: Rect, j: &mut Job, mut v: Vec<usize>) {
    v.sort_by_key(|&i| std::cmp::Reverse(j.entries[j.plan.decisions[i].entry].size));
    let mut f = ui.scroll(key(("sort list", 1usize)), view);
    for i in v {
        let Some(r) = f.take(54.0) else { continue };
        let me = key(("bin", j.plan.decisions[i].entry));
        let q = ui.row(me, r);
        let mut c = r.pad(14.0, 2.0);
        let t = c.left(18.0).band(18.0);
        let on = j.plan.decisions[i].on;
        ui.draw_tick(me, t, if on { Tick::On } else { Tick::Off }, q.hover);
        c.left(16.0);
        let go = suspect(ui, j, i, c);
        let over = ui.over(r);
        if over && ui.icon_button(me ^ 31, go, Icon::Folder, "Mở vị trí", Tone::Plain) {
            jobs::reveal(&a.mail, j.path(&j.entries[j.plan.decisions[i].entry]));
        }
        if q.click && !ui.over(go) {
            j.plan.decisions[i].on = !on;
        }
    }
    ui.scroll_end(f);
}

fn doubts(a: &mut App, ui: &mut Ui, view: Rect, j: &mut Job, mut v: Vec<usize>) {
    v.sort_by_key(|&i| std::cmp::Reverse(j.entries[j.plan.decisions[i].entry].size));
    let mut f = ui.scroll(key(("sort list", 2usize)), view);
    for i in v {
        let Some(r) = f.take(54.0) else { continue };
        let me = key(("doubt", j.plan.decisions[i].entry));
        let over = ui.row_hover(me, r);
        let mut c = r.pad(14.0, 2.0);
        let drop = c.tail(58.0).band(32.0);
        c.tail(6.0);
        let keep = c.tail(58.0).band(32.0);
        c.tail(16.0);
        let go = suspect(ui, j, i, c);
        if over && ui.icon_button(me ^ 31, go, Icon::Folder, "Mở vị trí", Tone::Plain) {
            jobs::reveal(&a.mail, j.path(&j.entries[j.plan.decisions[i].entry]));
        }
        let d = &mut j.plan.decisions[i];
        if ui.button(me ^ 34, drop, "Bỏ", None, Kind::Danger) {
            if let Action::Review(w) = d.action.clone() {
                (d.action, d.on) = (Action::Trash(w), true);
            }
        }
        if ui.button(me ^ 35, keep, "Giữ", None, Kind::Quiet) {
            d.on = !d.dest.is_empty();
            d.action = Action::Move;
        }
    }
    ui.scroll_end(f);
}

/// Past tidy-ups with a way back. Returns whether the panel stays open.
pub fn history(a: &mut App, ui: &mut Ui, mut r: Rect) -> bool {
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let mut h = r.top(30.0);
    let shut = h.tail(32.0).band(32.0);
    ui.text("Lịch sử", Font::Title, h, text);
    let mut open = !ui.icon_button(key("history close"), shut, Icon::Close, "", Tone::Plain);
    r.skip(12.0);
    let view = Rect { w: r.w + 12.0, ..r };
    let now = crate::sys::now();
    let list = a.history.clone();
    let mut f = ui.scroll(key("history list"), view);
    for rec in &list {
        let Some(b) = f.take(56.0) else { continue };
        let me = key(("record", rec.id));
        ui.row_hover(me, b);
        let mut c = b.pad(10.0, 0.0);
        let (moved, (trashed, bytes)) = (rec.moved(), rec.trashed());
        let mut what = Vec::new();
        if moved > 0 {
            what.push(format!("xếp {}", fmt::count(moved)));
        }
        if trashed > 0 {
            what.push(format!("bỏ {} ({})", fmt::count(trashed), fmt::bytes(bytes)));
        }
        let label = "Hoàn tác";
        let w = ui.button_width(label, None);
        let at = c.tail(w).band(32.0);
        if rec.undone {
            ui.text_right("Đã hoàn tác", Font::Small, at, faint);
        } else if ui.button(me ^ 31, at, label, None, Kind::Soft) {
            jobs::undo(&a.mail, rec.id);
            open = false;
        }
        c.tail(12.0);
        ui.text(&format!("{}: {}", name_of(&rec.root), what.join(", ")), Font::Body, Rect { y: b.y + 8.0, h: 20.0, ..c }, text);
        let when = fmt::ago(now - rec.id / 1000);
        let when = if rec.auto { format!("{when} · tự động") } else { when };
        ui.text(&when, Font::Small, Rect { y: b.y + 28.0, h: 18.0, ..c }, muted);
    }
    ui.scroll_end(f);
    open
}
