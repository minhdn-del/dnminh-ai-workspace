//! Overview: one figure, three facts, and the few things worth doing now.

use super::{busy, figure, key, size, spark};
use crate::app::{is_tight, App, Disk, Page, Sheet};
use crate::core::advisor::{Tip, Topic};
use crate::core::{dock, fmt};
use crate::ui::{Color, Font, Icon, Kind, Rect, Tone, Ui};

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let tip_rows = a.tips.len().max(1) as f32;
    let need = 34.0 + tip_rows * 52.0 + 16.0;
    let mut top = r.top((r.h - 16.0 - need).clamp(300.0, 372.0));
    r.skip(16.0);
    let left = top.left((top.w * 0.42).clamp(320.0, 460.0));
    top.left(16.0);
    ring(a, ui, left);
    tiles(a, ui, top);
    tips(a, ui, r);
}

fn ring(a: &mut App, ui: &mut Ui, r: Rect) {
    ui.card(r);
    let m = a.live.memory;
    let share = m.load as f32 / 100.0;
    let radius = ((r.h - 124.0) / 2.0).clamp(84.0, 112.0);
    // Centred in the room above the button.
    let (x, y) = (r.x + r.w / 2.0, r.y + (r.h - 62.0) / 2.0);
    let (color, track) = if m.load >= 92 {
        (ui.t.danger, ui.t.danger_soft)
    } else if m.load >= 80 {
        (ui.t.warn, ui.t.warn_soft)
    } else {
        (ui.t.accent, ui.t.track)
    };
    let v = ui.anim_from(key("ram ring"), 0.0, share, 7.0);
    ui.g.ring(x, y, radius, 1.0, 13.0, track);
    ui.g.ring(x, y, radius, v, 13.0, color);
    let (text, muted) = (ui.t.text, ui.t.muted);
    let row = |dy: f32, h: f32| Rect::new(x - radius, y + dy, radius * 2.0, h);
    ui.text_mid("RAM", Font::SmallStrong, row(-52.0, 20.0), muted);
    ui.text_mid(&fmt::percent(v * 100.0), Font::Hero, row(-36.0, 64.0), text);
    if m.total > 0 {
        ui.text_mid(&fmt::part_of(m.used(), m.total), Font::Small, row(30.0, 20.0), muted);
    }
    let b = Rect::new(x - 84.0, r.bottom() - 64.0, 168.0, 42.0);
    if a.optimizing {
        let soft = ui.t.accent_soft;
        ui.g.fill(b, 12.0, soft);
        busy(ui, b.x + b.w / 2.0, b.y + b.h / 2.0, 9.0, None);
    } else if ui.button(key("optimize"), b, "Tối ưu", Some(Icon::Bolt), Kind::Primary) {
        a.optimize();
    }
}

/// Card that leads to another page. Returns the room below its label.
fn tile(ui: &mut Ui, me: u64, r: Rect, icon: Icon, label: &str) -> (Rect, bool) {
    let q = ui.touch(me, r);
    let h = ui.anim(me ^ 1, if q.hover { 1.0 } else { 0.0 }, 20.0);
    ui.card(r);
    let (accent, muted) = (ui.t.accent, ui.t.muted);
    if h > 0.0 || q.focus {
        ui.g.stroke(r, 16.0, accent.alpha(if q.focus { 1.0 } else { 0.55 * h }), 1.4);
    }
    let mut c = r.pad(18.0, 15.0);
    let mut t = c.top(20.0);
    let at = t.left(18.0);
    ui.icon(icon, at, 18.0, muted);
    t.left(8.0);
    ui.text(label, Font::SmallStrong, t, muted);
    (c, q.click)
}

fn tiles(a: &mut App, ui: &mut Ui, r: Rect) {
    let gap = 16.0;
    let half = (r.w - gap) / 2.0;
    let row = (r.h - gap) / 2.0;
    let cell = |i: usize| Rect::new(r.x + (i % 2) as f32 * (half + gap), r.y + (i / 2) as f32 * (row + gap), half, row);

    let drives = a.live.drives.clone();
    let mut slot = 0;
    let battery = a.live.battery;
    for d in drives.iter().take(if battery.is_some() { 1 } else { 2 }) {
        let (mut c, hit) = tile(ui, key(("tile drive", d.letter)), cell(slot), Icon::Disk, &format!("Ổ {}", d.letter));
        slot += 1;
        let bar = c.end(8.0);
        let low = c.end(26.0);
        let (n, u) = size(d.free);
        let mid = Rect { y: c.y + (c.h - 36.0) / 2.0 + 2.0, h: 36.0, ..c };
        let w = figure(ui, mid, &n, u, Font::Big);
        let (muted, warn) = (ui.t.muted, ui.t.warn);
        let tight = is_tight(d.free, d.total);
        let drop = ui.g.drop(Font::Big) - ui.g.drop(Font::Small);
        ui.text("trống", Font::Small, Rect { x: mid.x + w + 6.0, y: mid.y + drop, ..mid }, if tight { warn } else { muted });
        ui.text(&fmt::bytes(d.total), Font::Small, Rect { y: low.y - 2.0, ..low }, muted);
        ui.meter(key(("drive", d.letter)), bar, 1.0 - d.free as f32 / d.total as f32, true);
        if hit {
            a.map = super::Map::of(d.letter);
            a.space_tab = Disk::Map;
            a.go(Page::Space);
        }
    }
    if let Some(b) = battery {
        let (mut c, hit) = tile(ui, key("tile battery"), cell(slot), if b.plugged { Icon::Plug } else { Icon::Battery }, "Pin");
        slot += 1;
        let bar = c.end(8.0);
        let low = c.end(26.0);
        let mid = Rect { y: c.y + (c.h - 36.0) / 2.0 + 2.0, h: 36.0, ..c };
        figure(ui, mid, &b.percent.to_string(), "%", Font::Big);
        let muted = ui.t.muted;
        let note = match (b.charging, b.plugged, b.left) {
            (true, _, _) => "Đang sạc".to_owned(),
            (_, true, _) => "Đang cắm sạc".to_owned(),
            (_, _, Some(s)) => format!("còn {}", fmt::hours_minutes(s)),
            _ => "Đang dùng pin".to_owned(),
        };
        ui.text(&note, Font::Small, Rect { y: low.y - 2.0, ..low }, muted);
        let v = b.percent as f32 / 100.0;
        let me = key("battery bar");
        let v = ui.anim_from(me, 0.0, v, 9.0);
        let low = b.percent <= 20 && !b.plugged;
        let (fill, track) = if low { (ui.t.warn, ui.t.warn_soft) } else { (ui.t.accent, ui.t.track) };
        ui.g.fill(bar, 4.0, track);
        ui.g.fill(Rect { w: (bar.w * v).max(8.0), ..bar }, 4.0, fill);
        if hit {
            a.open(Page::Perf, Some(1));
        }
    }
    // The processor takes whatever is left of the grid.
    let last = cell(slot);
    let wide = Rect { w: if slot % 2 == 0 { r.w } else { half }, ..last };
    let (mut c, hit) = tile(ui, key("tile cpu"), wide, Icon::Cpu, "CPU");
    let text = c.left(104.0);
    let mid = Rect { y: text.y + (text.h - 36.0) / 2.0 - 4.0, h: 36.0, ..text };
    figure(ui, mid, &format!("{:.0}", a.live.cpu), "%", Font::Big);
    let v: Vec<f32> = a.cpu.iter().map(|x| x / 100.0).collect();
    let accent = ui.t.accent;
    c.skip(6.0);
    spark(ui, c, &v, accent, 0.1);
    if hit {
        a.open(Page::Perf, Some(1));
    }
}

fn topic_look(t: Topic, urgent: bool) -> (Icon, Tone) {
    let icon = match t {
        Topic::Background => Icon::Layers,
        Topic::Leak => Icon::Trend,
        Topic::Hog => Icon::Cpu,
        Topic::Short => Icon::Memory,
        Topic::Junk => Icon::Broom,
        Topic::Spares => Icon::Copy,
        Topic::Sort => Icon::Sort,
        Topic::Growth => Icon::Trend,
        Topic::Drive => Icon::Disk,
        Topic::Forgotten => Icon::Apps,
        Topic::Restart => Icon::Power,
        Topic::Startup => Icon::Rocket,
        Topic::Backup => Icon::Disk,
    };
    (icon, if urgent { Tone::Warn } else { Tone::Accent })
}

/// What a tip can do on the spot, in the word its button says. The others lead to a page.
fn deed(t: Topic) -> Option<&'static str> {
    match t {
        Topic::Junk => Some("Dọn"),
        Topic::Background => Some("Đóng"),
        Topic::Restart => Some("Khởi động lại"),
        _ => None,
    }
}

/// One quiet line about the Dock, with a dot that turns warm when something wants a look.
fn dock_line(a: &mut App, ui: &mut Ui, r: Rect) {
    let Some((words, look)) = a.dock.state.as_ref().map(|s| s.headline()) else { return };
    let w = ui.g.width(&words, Font::Small) + 24.0;
    let b = Rect { x: r.right() - w, w, ..r };
    let me = key("dock line");
    let q = ui.touch(me, b);
    let h = ui.anim(me ^ 1, if q.hover || q.focus { 1.0 } else { 0.0 }, 20.0);
    let ink = ui.t.muted.mix(ui.t.text, h);
    let dot = if look { ui.t.warn } else { Color::hex(dock::SILK) };
    super::label_dot(ui, b.pad(4.0, 0.0), &words, dot, ink);
    if q.click {
        a.go(Page::Dock);
    }
}

fn tips(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let tips = a.tips.clone();
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let head = r.top(26.0);
    dock_line(a, ui, head);
    ui.text("Nên làm", Font::SmallStrong, head.pad(4.0, 0.0), muted);
    if tips.is_empty() {
        r.skip(6.0);
        let b = Rect { h: 76.0f32.min(r.h), ..r };
        ui.card(b);
        let mut c = b.pad(20.0, 0.0);
        let at = c.left(36.0).band(36.0);
        c.left(14.0);
        if a.is_checked() {
            ui.badge(Icon::Check, at, Tone::Accent);
            ui.text("Máy đang ổn, chưa có gì cần làm", Font::Head, c, text);
        } else {
            // Good news has to wait until everything has been looked at.
            busy(ui, at.x + 18.0, at.y + 18.0, 11.0, None);
            ui.text("Đang xem máy", Font::Head, c, muted);
        }
        return;
    }
    r.skip(6.0);
    let fit = ((r.h - 12.0) / 52.0).floor().max(1.0) as usize;
    let shown = tips.len().min(fit);
    let card = Rect { h: shown as f32 * 52.0 + 12.0, ..r };
    ui.card(card);
    let mut c = card.pad(6.0, 6.0);
    let (mut chosen, mut done) = (None, None);
    for (i, t) in tips.iter().take(shown).enumerate() {
        let b = c.top(52.0);
        let q = ui.row(key(("tip", t.topic as usize)), b);
        let (icon, tone) = topic_look(t.topic, t.urgent);
        let mut c = b.pad(12.0, 0.0);
        let at = c.left(32.0).band(32.0);
        ui.badge(icon, at, tone);
        c.left(14.0);
        if let Some(word) = deed(t.topic) {
            let w = ui.button_width(word, None).max(72.0);
            let at = c.tail(w).band(34.0);
            if t.topic == Topic::Junk && a.cleaning || t.topic == Topic::Background && a.closing {
                busy(ui, at.x + at.w / 2.0, at.y + at.h / 2.0, 8.0, None);
            } else if ui.button(key(("do", t.topic as usize)), at, word, None, Kind::Soft) {
                done = Some(t.topic);
            }
            c.tail(14.0);
        } else {
            let go = c.tail(18.0);
            ui.icon(Icon::Right, go, 16.0, faint);
            c.tail(10.0);
        }
        let w = ui.g.width(&t.value, Font::Strong) + 2.0;
        let v = c.tail(w);
        ui.text_right(&t.value, Font::Strong, v, if t.urgent { ui.t.warn } else { text });
        c.tail(12.0);
        ui.text(&t.title, Font::Body, c, text);
        if i + 1 < shown {
            let line = ui.t.line;
            ui.g.rule(b.x + 58.0, b.bottom(), b.w - 70.0, line);
        }
        if q.click {
            chosen = Some(t.clone());
        }
    }
    match (done, chosen) {
        (Some(Topic::Junk), _) => a.clean(),
        (Some(Topic::Background), _) => a.close_unneeded(),
        (Some(_), _) => a.sheet = Some(Sheet::Restart),
        (None, Some(t)) => follow(a, &t),
        _ => {}
    }
}

/// Goes to the place where a tip can be acted on.
fn follow(a: &mut App, t: &Tip) {
    let page = match t.topic {
        Topic::Background => {
            a.bg_tab = 0;
            Page::Background
        }
        Topic::Startup => {
            a.bg_tab = 1;
            Page::Background
        }
        Topic::Leak | Topic::Short => Page::Memory,
        Topic::Hog => {
            a.bg_tab = 0;
            Page::Background
        }
        Topic::Junk => {
            a.space_tab = Disk::Junk;
            Page::Space
        }
        Topic::Spares => {
            a.space_tab = Disk::Large;
            Page::Space
        }
        Topic::Drive => {
            a.space_tab = Disk::Map;
            Page::Space
        }
        Topic::Growth => {
            a.space_tab = Disk::Growing;
            Page::Space
        }
        Topic::Sort => {
            if a.sort.at != 0 {
                a.sort.at = 0;
                a.sort.job = None;
            }
            Page::Sort
        }
        Topic::Forgotten => {
            a.apps_tab = 0;
            Page::Apps
        }
        Topic::Restart => {
            a.sheet = Some(Sheet::Restart);
            return;
        }
        Topic::Backup => {
            a.perf_tab = 1;
            Page::Perf
        }
    };
    a.go(page);
}
