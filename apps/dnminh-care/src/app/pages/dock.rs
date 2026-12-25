//! Lụa Dock, the taskbar beside this app: how it is doing, and the settings worth having here.

use super::{empty, key, line, switch, waiting};
use crate::app::{jobs, App};
use crate::core::dock::{self, Setting, State, TONES};
use crate::core::fmt;
use crate::ui::{Color, Font, Icon, Kind, Rect, Tone, Ui, GUTTER};
use std::time::Instant;

const SILK: Color = Color::hex(dock::SILK);
const GAP: f32 = 14.0;
const ROW: f32 = 56.0;
/// Heights of the two cards with settings.
const GLASS: f32 = 2.0 * ROW + 96.0 + 16.0;
const BAR: f32 = 2.0 * ROW + 16.0;

/// What is known about the Dock.
#[derive(Default)]
pub struct Dock {
    /// Its program. None when this computer has none, or before the first look.
    pub exe: Option<String>,
    pub state: Option<State>,
    /// It has been looked for.
    pub known: bool,
    pub asked: Option<Instant>,
    /// Changes made here so far. An answer from before the last one is out of date.
    pub made: u64,
    pub starting: bool,
}

pub fn draw(a: &mut App, ui: &mut Ui, r: Rect) {
    let Some(exe) = a.dock.exe.clone() else {
        return match a.dock.known {
            true => empty(ui, r, Icon::Dock, "Máy này chưa có Lụa Dock"),
            false => waiting(ui, r, "Đang tìm Lụa Dock", "", None),
        };
    };
    let state = a.dock.state.clone();
    // The picture takes the room the settings leave.
    let high = (r.h - GLASS - BAR - 2.0 * GAP).clamp(136.0, 260.0);
    let mut f = ui.scroll(key("dock"), Rect { w: r.w + GUTTER, ..r });
    if let Some(b) = f.take(high) {
        top(a, ui, Rect { w: r.w, ..b }, &exe, state.as_ref());
    }
    f.skip(GAP);
    if let Some(s) = state {
        // Settings rest while no Dock is there to take them.
        let fade = ui.g.fade;
        if !s.running {
            (ui.enabled, ui.g.fade) = (false, fade * 0.45);
        }
        if let Some(b) = f.take(GLASS) {
            glass(a, ui, Rect { w: r.w, ..b }, &s);
        }
        f.skip(GAP);
        if let Some(b) = f.take(BAR) {
            bar(a, ui, Rect { w: r.w, ..b }, &s);
        }
        (ui.enabled, ui.g.fade) = (true, fade);
    }
    ui.scroll_end(f);
}

/// Name, state and the way to the Dock's own settings, with a picture of the bar.
fn top(a: &mut App, ui: &mut Ui, r: Rect, exe: &str, s: Option<&State>) {
    ui.card(r);
    let (text, muted, warn) = (ui.t.text, ui.t.muted, ui.t.warn);
    let mut c = r.pad(20.0, 16.0);
    let mut l = c.left((c.w * 0.42).clamp(250.0, 420.0)).band(98.0);
    c.left(20.0);
    let mut h = l.top(42.0);
    let at = h.left(42.0);
    ui.g.fill(at, 12.0, SILK.alpha(if ui.t.dark { 0.2 } else { 0.16 }));
    ui.icon(Icon::Dock, at, 23.0, SILK);
    h.left(14.0);
    let mut name = h.top(22.0);
    let w = ui.text("Lụa Dock", Font::Head, name, text);
    name.left(w + 8.0);
    let running = s.is_some_and(|s| s.running);
    let (words, tint) = match s {
        Some(s) if s.running => (format!("Đang chạy · {} MB RAM", fmt::count(s.ram_mb.round() as usize)), muted),
        Some(_) => ("Chưa chạy".to_owned(), warn),
        None if a.dock.known => ("Bản này chưa nói chuyện được với Care".to_owned(), warn),
        None => (String::new(), muted),
    };
    ui.text(s.map_or("", |s| &s.version), Font::Small, name.shift(0.0, 1.0), muted);
    ui.text(&words, Font::Small, h, tint);
    let b = l.end(38.0);
    if running {
        let label = "Cài đặt chi tiết của Dock";
        let w = ui.button_width(label, None).min(b.w);
        if ui.button(key("dock panel"), Rect { w, ..b }, label, None, Kind::Quiet) && !a.demo {
            jobs::dock_panel(&a.mail, exe.to_owned());
        }
    } else if a.dock.starting {
        super::busy(ui, b.x + 19.0, b.y + 19.0, 9.0, None);
    } else if a.dock.known {
        let label = "Mở Lụa Dock";
        let w = ui.button_width(label, Some(Icon::Power));
        if ui.button(key("dock start"), Rect { w, ..b }, label, Some(Icon::Power), Kind::Primary) && !a.demo {
            a.dock.starting = true;
            jobs::start_dock(&a.mail, exe.to_owned(), a.dock.made);
        }
    }
    if let Some(s) = s {
        picture(ui, c, s);
    }
}

/// The bar in small on a made-up desktop, with the tone, depth and tile it has now.
fn picture(ui: &mut Ui, r: Rect, s: &State) {
    let tone = Color::hex(TONES[s.tone as usize].1).alpha(s.depth as f32 / 100.0);
    let pane = |ui: &Ui, b: Rect, radius: f32, bg: Color| {
        ui.g.fill(b, radius, bg);
        ui.g.stroke(b, radius, Color::WHITE.alpha(0.2), 1.0);
    };
    ui.g.fill(r, 12.0, Color::hex(0x2B2750));
    for (i, (high, rgb, wash)) in [(0.34, 0x8E7CE0, 0.42), (0.56, 0x4FA39A, 0.4), (0.76, 0xD9A7C7, 0.3)].into_iter().enumerate() {
        let at = |k: usize| (r.x + r.w * k as f32 / 4.0, r.y + r.h * (high + if (k + i) % 2 == 0 { 0.1 } else { -0.08 }));
        let points: Vec<_> = (0..5).map(at).collect();
        ui.g.curve(&points, 0.6, Color::hex(rgb).alpha(0.5), Some((r.bottom(), wash)));
    }
    let (w, x) = ((r.w - 32.0).min(320.0), r.x + r.w / 2.0);
    let b = Rect::new(x - w / 2.0, r.bottom() - 52.0, w, 40.0);
    // Start shows the same glass, or the plain sheet Windows gives it.
    let menu = Rect::new(b.x, r.y + 10.0, (w * 0.46).min(140.0), b.y - 8.0 - r.y - 10.0);
    if menu.h > 26.0 {
        pane(ui, menu, 8.0, if s.start_glass && !s.glass.is_paused() { tone } else { Color::hex(0x2A2A2C) });
        let rows = ((menu.h - 8.0) / 16.0).floor().min(4.0) as usize;
        for i in 0..rows * 5 {
            let (col, row) = ((i % 5) as f32, (i / 5) as f32);
            let step = (menu.w - 20.0) / 5.0;
            ui.g.fill(
                Rect::new(menu.x + 10.0 + col * step + step / 2.0 - 4.0, menu.y + 9.0 + row * 16.0, 8.0, 8.0),
                2.5,
                Color::WHITE.alpha(0.5),
            );
        }
    }
    pane(ui, b, 13.0, tone);
    let mut c = b.pad(12.0, 9.0);
    for rgb in [0x5B8DEF, 0xF0B84E, 0x5CC08B, 0xE2705F, 0x9C8AEE] {
        ui.g.fill(c.left(22.0), 6.5, Color::hex(rgb));
        c.left(8.0);
    }
    ui.text_right("09:41", Font::Small, c.tail(40.0), Color::WHITE.alpha(0.92));
    if s.gauge && c.w > 46.0 {
        c.tail(8.0);
        let t = c.tail(36.0);
        ui.g.fill(t, 6.5, Color::hex(0x101218).alpha(0.45));
        let wave: Vec<_> = (0..5).map(|k| (t.x + 1.0 + 34.0 * k as f32 / 4.0, t.y + if k % 2 == 0 { 9.0 } else { 13.0 })).collect();
        ui.g.curve(&wave, 1.0, SILK, Some((t.bottom() - 1.0, 0.75)));
    }
    // Rounds off the corners the washes reach.
    let edge = ui.t.surface;
    ui.g.stroke(r.inset(-6.0), 18.0, edge, 6.0);
}

fn glass(a: &mut App, ui: &mut Ui, r: Rect, s: &State) {
    ui.card(r);
    let (text, muted) = (ui.t.text, ui.t.muted);
    let mut c = r.pad(8.0, 8.0);
    let note = s.glass.reason().unwrap_or("Cùng tông với Dock. Nếu menu Start gặp lỗi, Dock tự tắt kính.");
    let mut b = line(ui, c.top(ROW), Icon::Layers, "Kính cho menu Start", note);
    let on = s.start_glass && !s.glass.is_paused();
    if switch(ui, "start glass", b, on) {
        a.set_dock(Setting::StartGlass(!on));
    }
    b.tail(54.0);
    let word = s.glass.label();
    if !word.is_empty() && s.glass != dock::Glass::Off {
        let tone = if s.glass.is_paused() { Tone::Warn } else { Tone::Accent };
        let w = ui.g.width(word, Font::Tiny) + 16.0;
        ui.chip(b.right() - w, b.y + b.h / 2.0, word, tone);
    }
    let row = c.top(96.0).pad(12.0, 0.0);
    let w = row.w / TONES.len() as f32;
    for i in 0..TONES.len() {
        if tone(ui, Rect::new(row.x + i as f32 * w, row.y, w, row.h).pad(5.0, 6.0), i, s.tone as usize == i) {
            a.set_dock(Setting::Tone(i as u8));
        }
    }
    let mut b = c.top(ROW).pad(17.0, 0.0);
    let w = ui.text("Độ đậm", Font::Body, b, text);
    b.left(w + 18.0);
    ui.text_right(&format!("{}%", s.depth), Font::Strong, b.tail(44.0), text);
    b.tail(14.0);
    let w = ui.g.width("Đặc", Font::Small) + 2.0;
    ui.text("Đặc", Font::Small, b.tail(w), muted);
    let w = ui.text("Trong", Font::Small, b, muted);
    b.left(w + 10.0);
    b.tail(10.0);
    if let Some(v) = ui.slider(key("depth"), b.band(30.0), dock::depth_share(s.depth), SILK) {
        let d = dock::depth_at(v);
        if d != s.depth {
            a.set_dock(Setting::Depth(d));
        }
    }
}

/// One glass tone: a pane in its colour with the name below. True when picked.
fn tone(ui: &mut Ui, r: Rect, i: usize, on: bool) -> bool {
    let (name, rgb) = TONES[i];
    let me = key(("tone", i));
    let q = ui.touch(me, r);
    let hover = ui.anim(me ^ 1, if q.hover { 1.0 } else { 0.0 }, 22.0);
    let v = ui.anim(me ^ 3, if on { 1.0 } else { 0.0 }, 22.0);
    let mut c = r;
    let low = c.end(22.0);
    c.end(6.0);
    let color = Color::hex(rgb);
    ui.g.fill(c, 11.0, color.mix(Color::WHITE, 0.1 * hover));
    ui.g.stroke(c, 11.0, Color::WHITE.alpha(0.2), 1.0);
    if v > 0.0 || q.focus {
        ui.g.stroke(c.inset(-3.0), 14.0, SILK.alpha(if q.focus { 1.0 } else { v }), 2.0);
    }
    if v > 0.0 {
        ui.icon(Icon::Check, c, 20.0, Color::WHITE.alpha(v));
    }
    let ink = ui.t.muted.mix(ui.t.text, v.max(hover * 0.6));
    ui.text_mid(name, Font::Small, Rect { x: low.x - 5.0, w: low.w + 10.0, ..low }, ink);
    q.click && !on
}

fn bar(a: &mut App, ui: &mut Ui, r: Rect, s: &State) {
    ui.card(r);
    let mut c = r.pad(8.0, 8.0);
    let b = line(ui, c.top(ROW), Icon::Cpu, "Ô CPU và RAM", "Mặt lụa dâng theo RAM và gợn theo CPU");
    if switch(ui, "gauge", b, s.gauge) {
        a.set_dock(Setting::Gauge(!s.gauge));
    }
    let b = line(ui, c.top(ROW), Icon::Down, "Tự lặn", "Khi có cửa sổ che, chạm đáy màn hình để gọi lại");
    if switch(ui, "auto hide", b, s.auto_hide) {
        a.set_dock(Setting::AutoHide(!s.auto_hide));
    }
}
