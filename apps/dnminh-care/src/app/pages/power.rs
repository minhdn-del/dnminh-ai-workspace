//! Battery wear, power mode, what drains it, and the state of the SSD.

use super::{app_menu, app_picture, at_mouse, busy, figure, key, memory, sheet, ROW};
use crate::app::{jobs, App};
use crate::core::apps::Group;
use crate::core::fmt;
use crate::sys::battery::Mode;
use crate::ui::{Font, Icon, Rect, Tone, Ui};

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let mut top = r.top(224.0);
    r.skip(16.0);
    let p = a.power.clone();
    let battery = p.as_ref().and_then(|p| p.battery);
    if let Some(h) = battery.as_ref().and_then(|b| b.health()) {
        let b = battery.unwrap();
        let c = top.left((top.w * 0.4).clamp(300.0, 420.0));
        top.left(16.0);
        health(ui, c, h, b.full, b.design, b.cycles);
    }
    facts(a, ui, top);
    drains(a, ui, r);
}

fn health(ui: &mut Ui, r: Rect, percent: u8, full: u32, design: u32, cycles: u32) {
    ui.card(r);
    let (text, muted) = (ui.t.text, ui.t.muted);
    let radius = 66.0;
    let (x, y) = (r.x + 30.0 + radius, r.y + r.h / 2.0);
    let (color, track) = if percent < 60 { (ui.t.warn, ui.t.warn_soft) } else { (ui.t.accent, ui.t.track) };
    let v = ui.anim_from(key("health"), 0.0, percent as f32 / 100.0, 7.0);
    ui.g.ring(x, y, radius, 1.0, 11.0, track);
    ui.g.ring(x, y, radius, v, 11.0, color);
    ui.text_mid(&fmt::percent(v * 100.0), Font::Big, Rect::new(x - radius, y - 18.0, radius * 2.0, 36.0), text);
    let mut c = Rect::new(x + radius + 26.0, r.y, r.right() - x - radius - 40.0, r.h).band(92.0);
    ui.text("Sức khỏe pin", Font::Head, c.top(26.0), text);
    let wh = |n: u32| fmt::one(n as f64 / 1000.0);
    ui.text(&format!("{} / {} Wh", wh(full), wh(design)), Font::Small, c.top(24.0), muted);
    if cycles > 0 {
        ui.text(&format!("{cycles} lần sạc"), Font::Small, c.top(22.0), muted);
    }
}

fn facts(a: &mut App, ui: &mut Ui, r: Rect) {
    ui.card(r);
    let Some(p) = a.power.clone() else {
        busy(ui, r.x + r.w / 2.0, r.y + r.h / 2.0, 14.0, None);
        return;
    };
    let muted = ui.t.muted;
    let mut c = r.pad(24.0, 20.0);
    if p.mode.is_some() {
        let low = c.end(38.0);
        let names = ["Tiết kiệm".to_owned(), "Cân bằng".to_owned(), "Hiệu năng".to_owned()];
        let modes = [Mode::Saver, Mode::Balanced, Mode::Performance];
        let at = modes.iter().position(|m| Some(*m) == p.mode).unwrap_or(1);
        if let Some(i) = ui.segments(key("power mode"), low, &names, at) {
            if let Some(p) = &mut a.power {
                p.mode = Some(modes[i]);
            }
            jobs::set_mode(&a.mail, modes[i]);
        }
        c.end(16.0);
    }
    // Up to four facts in a two by two grid, only what this machine reports.
    let mut v: Vec<(Icon, &str, String, String, bool)> = Vec::new();
    if let Some(b) = p.battery {
        let live = a.live.battery.unwrap_or(b);
        if let (Some(w), true) = (b.watts, b.charging) {
            v.push((Icon::Plug, "Đang sạc", fmt::one(w as f64), "W".into(), false));
        } else if let Some(w) = b.watts {
            v.push((Icon::Bolt, "Đang tốn", fmt::one(w as f64), "W".into(), false));
        } else {
            v.push((Icon::Battery, if live.plugged { "Đang cắm sạc" } else { "Pin" }, live.percent.to_string(), "%".into(), false));
        }
        if let Some(s) = live.left.or(b.left) {
            let (h, m) = (s / 3600, s % 3600 / 60);
            v.push((Icon::Clock, "Dùng được", format!("{h}:{m:02}"), "giờ".into(), false));
        }
    }
    if let Some(s) = p.ssd {
        let hot = s.celsius >= 70;
        let note = if s.celsius > 0 { format!(" · {}°C", s.celsius) } else { String::new() };
        let name = if s.is_worrying() { "SSD yếu, nên sao lưu" } else { "Tuổi thọ SSD" };
        v.push((Icon::Disk, name, s.life.to_string(), format!("%{note}"), hot || s.life < 15 || s.failing));
    }
    let days = p.uptime / fmt::DAY;
    let (n, u) = if days > 0 { (days.to_string(), "ngày") } else { ((p.uptime / fmt::HOUR).max(1).to_string(), "giờ") };
    v.push((Icon::Power, "Chưa khởi động lại", n, u.into(), days >= 10));
    v.truncate(4);
    let cols = if v.len() == 1 { 1 } else { 2 };
    let rows = v.len().div_ceil(cols);
    let (w, h) = (c.w / cols as f32, c.h / rows as f32);
    for (i, (icon, name, value, unit, bad)) in v.iter().enumerate() {
        let cell = Rect::new(c.x + (i % cols) as f32 * w, c.y + (i / cols) as f32 * h, w, h).band(56.0f32.min(h));
        let mut l = cell;
        let at = l.left(36.0).band(36.0);
        ui.badge(*icon, at, if *bad { Tone::Warn } else { Tone::Accent });
        l.left(14.0);
        ui.text(name, Font::Small, l.top(22.0), muted);
        figure(ui, l.top(32.0), value, unit, Font::Title);
    }
}

fn drains(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let (text, muted, accent, track) = (ui.t.text, ui.t.muted, ui.t.accent, ui.t.track);
    let h = r.top(24.0);
    ui.text("Dùng CPU nhiều nhất", Font::SmallStrong, h.pad(4.0, 0.0), muted);
    r.skip(6.0);
    let view = sheet(ui, r);
    let groups = a.groups.clone();
    let mut v: Vec<&Group> = groups.iter().filter(|g| g.cpu >= 0.05).collect();
    v.sort_by(|x, y| y.cpu.total_cmp(&x.cpu));
    if v.is_empty() {
        return super::empty(ui, r, Icon::Leaf, "Máy đang nghỉ");
    }
    let most = v[0].cpu.max(10.0);
    let mut f = ui.scroll(key("drain list"), view);
    for g in v.iter().take(12) {
        let Some(b) = f.take(ROW) else { continue };
        let me = key(("drain", &g.key));
        let hover = ui.row_hover(me, b);
        let mut c = b.pad(12.0, 0.0);
        let pic = c.left(28.0).band(28.0);
        ui.picture(&app_picture(g), &g.name, pic);
        c.left(14.0);
        let cpu = if g.cpu < 0.95 { fmt::one(g.cpu as f64) } else { format!("{:.0}", g.cpu) };
        ui.text_right(&format!("{cpu}%"), Font::Strong, c.tail(56.0), text);
        c.tail(6.0);
        let more = c.tail(32.0).band(32.0);
        c.tail(6.0);
        let bar = c.tail(160.0).band(4.0);
        let share = ui.anim(me ^ 9, (g.cpu / most).min(1.0), 6.0);
        ui.g.fill(bar, 2.0, track);
        ui.g.fill(Rect { w: (bar.w * share).max(4.0), ..bar }, 2.0, accent);
        c.tail(20.0);
        ui.text(if g.is_windows() { "Hệ thống" } else { g.state.label() }, Font::Small, c.tail(120.0), muted);
        let w = ui.text(&g.name, Font::Body, Rect { w: c.w - 50.0, ..c }, text).min(c.w - 50.0);
        let mut x = c.x + w + 10.0;
        if a.live.hog.as_ref().is_some_and(|h| h.key == g.key) {
            x += ui.chip(x, b.y + b.h / 2.0, "Chạy nền lâu", Tone::Warn) + 8.0;
        }
        memory::marks(a, ui, g, x, b.y + b.h / 2.0);
        let mut open = (hover && ui.i.right).then(|| at_mouse(ui, b));
        if hover && g.can_close() && ui.icon_button(me ^ 31, more, Icon::More, "", Tone::Plain) {
            open = Some(more);
        }
        app_menu(a, ui, me, g, open);
    }
    ui.scroll_end(f);
}
