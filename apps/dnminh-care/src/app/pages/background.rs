//! Apps running without a window, and what starts together with Windows.

use super::{app_menu, app_picture, at_mouse, busy, empty, head, key, label, memory, sheet, waiting, ROW};
use crate::app::App;
use crate::core::apps::{Group, Verdict};
use crate::core::boot;
use crate::core::fmt;
use crate::core::knowledge::Role;
use crate::ui::{Flow, Font, Icon, Kind, Rect, Tick, Tone, Ui};

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let mut h = head(&mut r);
    let tabs = ["Đang chạy".to_owned(), "Khởi động cùng máy".to_owned()];
    let w = ui.segments_width(&tabs);
    if let Some(i) = ui.segments(key("bg tabs"), h.left(w), &tabs, a.bg_tab) {
        a.bg_tab = i;
    }
    if a.bg_tab == 0 {
        running(a, ui, h, r);
    } else {
        startup(a, ui, h, r);
    }
}

fn running(a: &mut App, ui: &mut Ui, mut h: Rect, r: Rect) {
    let groups = a.groups.clone();
    if groups.is_empty() {
        sheet(ui, r);
        waiting(ui, r, "Đang đọc danh sách app", "", None);
        return;
    }
    let of = |v: Verdict| groups.iter().filter(move |g| g.verdict == v);
    let extra: Vec<&Group> = of(Verdict::Unneeded).collect();
    let kept: Vec<&Group> = groups.iter().filter(|g| g.kept && g.state.is_background() && g.verdict != Verdict::Protected).collect();
    let mut maybe: Vec<&Group> = of(Verdict::Optional).filter(|g| g.state.is_background() && !g.kept).collect();
    // The one that keeps the machine warm comes first, however little memory it takes.
    let hog = a.live.hog.as_ref().map(|h| h.key.clone());
    maybe.sort_by_key(|g| Some(&g.key) != hog.as_ref());
    let needed: Vec<&Group> = of(Verdict::Protected).collect();
    let sum = |v: &[&Group]| v.iter().map(|g| g.memory).sum::<u64>();

    let on: Vec<&Group> = extra.iter().copied().filter(|g| !a.spared.contains(&g.key)).collect();
    if a.closing {
        let b = h.tail(38.0);
        busy(ui, b.x + b.w / 2.0, b.y + b.h / 2.0, 9.0, None);
    } else if !on.is_empty() {
        let text = format!("Đóng {} app · {}", on.len(), fmt::bytes(sum(&on)));
        let w = ui.button_width(&text, None);
        if ui.button(key("close all"), h.tail(w), &text, None, Kind::Primary) {
            a.close_unneeded();
        }
    }
    // Says what the leaf beside a name means.
    let thrifty = groups.iter().filter(|g| a.live.eco.contains(&g.key)).count();
    if thrifty > 0 {
        let (accent, muted) = (ui.t.accent, ui.t.muted);
        let words = format!("{thrifty} app đang chạy tiết kiệm điện");
        h.left(18.0);
        h.tail(14.0);
        if ui.g.width(&words, Font::Small) + 22.0 <= h.w {
            let at = h.left(15.0);
            ui.icon(Icon::Leaf, at, 15.0, accent);
            h.left(7.0);
            ui.text(&words, Font::Small, h, muted);
        }
    }

    let view = sheet(ui, r);
    let mut f = ui.scroll(key("bg list"), view);
    if extra.is_empty() {
        if let Some(b) = f.take(64.0) {
            let mut c = b.pad(12.0, 0.0);
            let at = c.left(34.0).band(34.0);
            ui.badge(Icon::Check, at, Tone::Accent);
            c.left(12.0);
            let text = ui.t.text;
            ui.text("Không có app nào chạy thừa", Font::Body, c, text);
        }
    } else {
        label(ui, &mut f, "Không cần", &fmt::bytes(sum(&extra)));
        for g in &extra {
            row(a, ui, &mut f, g, true);
        }
    }
    if !maybe.is_empty() {
        label(ui, &mut f, "Tùy bạn", &fmt::bytes(sum(&maybe)));
        for g in &maybe {
            row(a, ui, &mut f, g, false);
        }
    }
    if !kept.is_empty() {
        label(ui, &mut f, "Luôn giữ lại", &fmt::bytes(sum(&kept)));
        for g in &kept {
            row(a, ui, &mut f, g, false);
        }
    }
    if !needed.is_empty() {
        if let Some(b) = f.take(ROW) {
            let q = ui.row(key("bg needed"), b);
            let mut c = b.pad(12.0, 0.0);
            let at = c.left(28.0);
            let (muted, faint) = (ui.t.muted, ui.t.faint);
            ui.icon(Icon::Shield, at, 20.0, muted);
            c.left(14.0);
            let turn = c.tail(24.0);
            ui.icon(if a.show_rest { Icon::Down } else { Icon::Right }, turn, 16.0, faint);
            c.tail(8.0);
            ui.text_right(&fmt::bytes(sum(&needed)), Font::Small, c, muted);
            let w = ui.text("Cần cho máy", Font::Body, c, muted);
            c.left(w + 8.0);
            ui.text(&needed.len().to_string(), Font::Small, c, faint);
            if q.click {
                a.show_rest = !a.show_rest;
            }
        }
        if a.show_rest {
            for g in &needed {
                row(a, ui, &mut f, g, false);
            }
        }
    }
    ui.scroll_end(f);
}

fn row(a: &mut App, ui: &mut Ui, f: &mut Flow, g: &Group, ticks: bool) {
    let Some(b) = f.take(ROW) else { return };
    let me = key(("bg", &g.key));
    let (text, muted) = (ui.t.text, ui.t.muted);
    let hover = ui.row_hover(me, b);
    let mut c = b.pad(12.0, 0.0);
    if ticks {
        let on = !a.spared.contains(&g.key);
        let t = c.left(18.0).band(18.0);
        if ui.tick(me ^ 33, t, if on { Tick::On } else { Tick::Off }) && !a.spared.remove(&g.key) {
            a.spared.insert(g.key.clone());
        }
        c.left(14.0);
    }
    let pic = c.left(28.0).band(28.0);
    ui.picture(&app_picture(g), &g.name, pic);
    c.left(14.0);
    let value = c.tail(74.0);
    ui.text_right(&fmt::bytes(g.memory), Font::Strong, value, text);
    c.tail(14.0);
    // Why it is here, in one or two words. Buttons take the end of the line under the pointer.
    let mut side = c.tail(236.0);
    if hover && g.can_close() {
        memory::row_buttons(a, ui, me, g, &mut side);
        side.tail(8.0);
    }
    let kind = g.role.map_or(g.state.label(), Role::label);
    let note = match g.unused {
        Some(s) if s > 2 * fmt::HOUR && !g.is_windows() && g.verdict != Verdict::Protected => {
            format!("{kind} · {} không dùng", fmt::span(s))
        }
        _ => kind.to_owned(),
    };
    ui.text(&note, Font::Small, side, muted);
    let w = ui.text(&g.name, Font::Body, Rect { w: c.w - 50.0, ..c }, text).min(c.w - 50.0);
    let mid = b.y + b.h / 2.0;
    let mut x = c.x + w + 10.0;
    if a.live.hog.as_ref().is_some_and(|h| h.key == g.key) {
        x += ui.chip(x, mid, "Ngốn CPU", Tone::Warn) + 8.0;
    }
    memory::marks(a, ui, g, x, mid);
    let open = (hover && ui.i.right).then(|| at_mouse(ui, b));
    app_menu(a, ui, me, g, open);
}

fn startup(a: &mut App, ui: &mut Ui, mut h: Rect, r: Rect) {
    let Some(mut list) = a.startup.clone() else {
        sheet(ui, r);
        waiting(ui, r, "Đang đọc mục khởi động", "", None);
        return;
    };
    if list.is_empty() {
        sheet(ui, r);
        empty(ui, r, Icon::Rocket, "Không có app nào khởi động cùng máy");
        return;
    }
    // The dearest first, by what was measured the last time Windows started.
    let boot = a.boot.clone();
    let cost = |e: &crate::sys::startup::Entry| boot.cost(&e.path).filter(|_| e.on);
    let cpu = |e: &crate::sys::startup::Entry| cost(e).map_or(0, |c| c.0);
    let rank = |e: &crate::sys::startup::Entry| (!a.is_startup_waste(e), !e.on, std::cmp::Reverse(cpu(e)), e.name.to_lowercase());
    list.sort_by_key(rank);
    let waste: Vec<_> = list.iter().filter(|e| a.is_startup_waste(e)).cloned().collect();
    if waste.len() > 1 {
        let text = format!("Tắt {} mục nên tắt", waste.len());
        let w = ui.button_width(&text, None);
        if ui.button(key("startup all"), h.tail(w), &text, None, Kind::Primary) {
            for e in waste {
                a.set_startup(&e, false);
            }
        }
    }
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let view = sheet(ui, r);
    let mut f = ui.scroll(key("startup list"), view);
    let mut was = None;
    let mut explained = false;
    for e in &list {
        let part = if a.is_startup_waste(e) {
            "Nên tắt"
        } else if e.on {
            "Đang bật"
        } else {
            "Đã tắt"
        };
        if was != Some(part) {
            was = Some(part);
            let same: Vec<_> = list.iter().filter(|x| (a.is_startup_waste(x), x.on) == (a.is_startup_waste(e), e.on)).collect();
            // Two entries that start the same program are one cost.
            let mut once = std::collections::HashSet::new();
            let spent: u32 = same.iter().filter(|x| once.insert(x.path.to_lowercase())).map(|x| cpu(x)).sum();
            let mut value = same.len().to_string();
            if spent >= 100 {
                // Said in full once; further down the figure speaks for itself.
                value += &format!(" · {}{}", seconds(spent), if explained { "" } else { " CPU lúc mở máy" });
                explained = true;
            }
            label(ui, &mut f, part, &value);
        }
        let Some(b) = f.take(ROW) else { continue };
        let me = key(("start", &e.id, &e.path));
        ui.row_hover(me, b);
        let mut c = b.pad(12.0, 0.0);
        let pic = c.left(28.0).band(28.0);
        ui.picture(&e.path, &e.name, pic);
        c.left(14.0);
        let sw = c.tail(40.0).band(22.0);
        // Security tools and parts of Windows stay on.
        let fixed = matches!(e.role, Some(Role::System | Role::Security));
        if fixed {
            let at = Rect { x: sw.right() - 22.0, w: 22.0, ..sw };
            ui.icon(Icon::Shield, at, 18.0, faint);
            let over = ui.over(at);
            ui.hint(me ^ 40, at, over, "Cần cho máy");
        } else if ui.toggle(me ^ 41, sw, e.on) {
            a.set_startup(e, !e.on);
        }
        c.tail(14.0);
        let sh = c.tail(20.0);
        if e.needs_admin() && !fixed {
            ui.icon(Icon::Shield, sh, 15.0, faint);
            let over = ui.over(sh.band(20.0));
            ui.hint(me ^ 42, sh.band(20.0), over, "Cần quyền quản trị");
        }
        c.tail(10.0);
        let at = c.tail(64.0);
        if let Some((ms, io)) = cost(e).filter(|c| c.0 >= 100) {
            let s = seconds(ms);
            if boot::is_heavy(ms, io) {
                let w = ui.g.width(&s, Font::Tiny) + 16.0;
                ui.chip(at.right() - w, at.y + at.h / 2.0, &s, Tone::Warn);
            } else {
                ui.text_right(&s, Font::Small, at, muted);
            }
            let over = ui.over(at);
            ui.hint(me ^ 43, at, over, "CPU dùng trong 3 phút đầu lúc mở máy");
        }
        c.tail(14.0);
        let side = c.tail(150.0);
        ui.text(e.role.map_or("", Role::label), Font::Small, side, muted);
        ui.text(&e.name, Font::Body, c, if e.on { text } else { muted });
    }
    ui.scroll_end(f);
}

/// "6,4 s"
fn seconds(ms: u32) -> String {
    let s = ms as f64 / 1000.0;
    format!("{} s", fmt::one(if s >= 10.0 { s.round() } else { s }))
}
