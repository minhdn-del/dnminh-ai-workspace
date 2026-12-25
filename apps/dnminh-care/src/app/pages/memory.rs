//! RAM: what is in use now, the last two minutes, and who holds it.

use super::{app_menu, app_picture, at_mouse, figure, head, key, sheet, size, ROW};
use crate::app::App;
use crate::core::fmt;
use crate::ui::{Font, Icon, Kind, Rect, Tone, Ui};

pub const LIMITS: [u8; 5] = [70, 75, 80, 85, 90];

/// "Tự tối ưu khi RAM vượt 80%": the switch, its words and the limit. Shared with settings.
pub fn auto_limit(a: &mut App, ui: &mut Ui, x: f32, mid: f32) -> f32 {
    let names: Vec<String> = LIMITS.iter().map(|l| format!("{l}%")).collect();
    let at = LIMITS.iter().position(|l| *l == a.set.ram_limit);
    let (w, picked) = ui.select(key("ram limit"), x, mid, &format!("{}%", a.set.ram_limit), &names, at);
    if let Some(i) = picked {
        a.change(|s| {
            s.ram_limit = LIMITS[i];
            s.auto_ram = true;
        });
    }
    w
}

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let (text, muted) = (ui.t.text, ui.t.muted);
    let mut h = head(&mut r);
    let w = ui.button_width("Tối ưu", Some(Icon::Bolt));
    let b = h.tail(w);
    if a.optimizing {
        let soft = ui.t.accent_soft;
        ui.g.fill(b, 11.0, soft);
        super::busy(ui, b.x + b.w / 2.0, b.y + b.h / 2.0, 8.0, None);
    } else if ui.button(key("optimize"), b, "Tối ưu", Some(Icon::Bolt), Kind::Primary) {
        a.optimize();
    }
    h.left(4.0);
    let t = h.left(40.0).band(22.0);
    if ui.toggle(key("auto ram"), t, a.set.auto_ram) {
        a.change(|s| s.auto_ram = !s.auto_ram);
    }
    h.left(12.0);
    let w = ui.text("Tự tối ưu khi RAM duy trì từ", Font::Body, h, if a.set.auto_ram { text } else { muted });
    h.left(w + 10.0);
    let w = auto_limit(a, ui, h.x, h.y + h.h / 2.0);
    h.left(w + 14.0);
    if a.live.freed_today > 50 * fmt::MB {
        ui.text(&format!("hôm nay trả lại {}", fmt::bytes(a.live.freed_today)), Font::Small, h, muted);
    }

    let top = r.top(196.0);
    r.skip(14.0);
    ui.card(top);
    let mut c = top.pad(22.0, 18.0);
    let left = c.left(276.0);
    c.left(26.0);
    summary(a, ui, left);
    chart(a, ui, c);
    list(a, ui, r);
}

fn summary(a: &App, ui: &mut Ui, mut r: Rect) {
    let m = a.live.memory;
    if m.total == 0 {
        return;
    }
    let muted = ui.t.muted;
    let (n, u) = size(m.used());
    let fig = r.top(66.0);
    figure(ui, fig, &n, u, Font::Hero);
    ui.text(&format!("trên {}  ·  còn {} khả dụng", fmt::bytes(m.total), fmt::bytes(m.available)), Font::Small, r.top(20.0), muted);
    let mut low = r.end(38.0);
    // Used, cache Windows hands back on demand, and truly empty.
    let accent = ui.t.accent;
    let second = accent.mix(ui.t.surface, 0.55);
    let track = ui.t.track;
    let parts = [
        ("Đang dùng", m.used(), accent),
        ("Đệm", m.cached, second),
        ("Trống", m.available - m.cached, track),
    ];
    let bar = low.top(8.0);
    let mut x = bar.x;
    let room = bar.w - 4.0;
    let shown: Vec<f32> =
        parts.iter().enumerate().map(|(i, p)| ui.anim(key(("mem part", i)), p.1 as f32 / m.total as f32, 9.0) * room).collect();
    for (i, w) in shown.iter().enumerate() {
        let b = Rect { x, w: w.max(2.0), ..bar };
        ui.g.fill(b, 4.0, parts[i].2);
        x += w + 2.0;
    }
    let mut c = Rect { y: low.y + 10.0, h: 20.0, ..low };
    for (name, bytes, color) in parts {
        ui.g.dot(c.x + 4.0, c.y + c.h / 2.0, 4.0, color);
        c.left(13.0);
        let w = ui.text(&format!("{name} {}", fmt::one(bytes as f64 / fmt::GB as f64)), Font::Small, c, muted);
        c.left(w + 13.0);
    }
}

fn chart(a: &App, ui: &mut Ui, r: Rect) {
    let (line, faint, accent, surface, warn) = (ui.t.line, ui.t.faint, ui.t.accent, ui.t.surface, ui.t.warn);
    let mut p = r.pad(0.0, 4.0);
    p.tail(34.0);
    let y = |v: f32| p.bottom() - p.h * v / 100.0;
    for v in [0.0f32, 50.0, 100.0] {
        ui.g.rule(p.x, y(v), p.w, line);
        ui.text_right(&format!("{v:.0}"), Font::Tiny, Rect::new(p.right(), y(v) - 8.0, 30.0, 16.0), faint);
    }
    if a.set.auto_ram {
        let v = a.set.ram_limit as f32;
        ui.g.rule(p.x, y(v), p.w, warn.alpha(0.55));
        if (v - 100.0).abs() > 8.0 {
            ui.text_right(&format!("{v:.0}"), Font::Tiny, Rect::new(p.right(), y(v) - 8.0, 30.0, 16.0), warn);
        }
    }
    let step = p.w / 120.0;
    let n = a.ram.len();
    let pts: Vec<(f32, f32)> = a.ram.iter().enumerate().map(|(i, v)| (p.right() - step * (n - 1 - i) as f32, y(*v))).collect();
    ui.g.curve(&pts, 2.0, accent, Some((p.bottom(), 0.1)));
    if let Some(l) = pts.last() {
        ui.g.dot(l.0, l.1, 6.0, surface);
        ui.g.dot(l.0, l.1, 4.0, accent);
    }
    // Reading any moment: the nearest second under the pointer.
    let Some(m) = ui.i.mouse.filter(|m| p.contains(*m) && !ui.has_menu()) else { return };
    let ago = ((p.right() - m.0) / step).round() as usize;
    let Some(i) = (n > ago).then(|| n - 1 - ago) else { return };
    let (x, v) = (pts[i].0, a.ram[i]);
    ui.g.fill(Rect::new(ui.g.snap(x), p.y, ui.g.hair(), p.h), 0.0, faint.alpha(0.7));
    ui.g.dot(x, pts[i].1, 6.0, surface);
    ui.g.dot(x, pts[i].1, 4.0, accent);
    let when = if ago == 0 { "bây giờ".to_owned() } else { format!("{ago} giây trước") };
    ui.note(x, pts[i].1 - 12.0, &format!("{v:.0}% · {when}"));
}

fn list(a: &mut App, ui: &mut Ui, r: Rect) {
    let view = sheet(ui, r);
    let groups = a.groups.clone();
    if groups.is_empty() {
        super::waiting(ui, r, "Đang đọc danh sách app", "", None);
        return;
    }
    let most = groups[0].memory.max(1);
    let (text, muted, accent, track) = (ui.t.text, ui.t.muted, ui.t.accent, ui.t.track);
    let mut f = ui.scroll(key("memory list"), view);
    for g in groups.iter() {
        let Some(b) = f.take(ROW) else { continue };
        let me = key(("mem", &g.key));
        let hover = ui.row_hover(me, b);
        let mut c = b.pad(12.0, 0.0);
        let pic = c.left(28.0).band(28.0);
        ui.picture(&app_picture(g), &g.name, pic);
        c.left(14.0);
        let value = c.tail(74.0);
        ui.text_right(&fmt::bytes(g.memory), Font::Strong, value, text);
        c.tail(16.0);
        // Under the pointer the bar gives way to what can be done.
        let mut acts = c.tail(110.0);
        let busy = hover && g.can_close();
        if !busy {
            let bar = acts.band(4.0);
            ui.g.fill(bar, 2.0, track);
            ui.g.fill(Rect { w: (bar.w * g.memory as f32 / most as f32).max(4.0), ..bar }, 2.0, accent);
        }
        c.tail(20.0);
        let side = c.tail(118.0);
        ui.text(if g.is_windows() { "Hệ thống" } else { g.state.label() }, Font::Small, side, muted);
        let mut x = c.x + ui.text(&g.name, Font::Body, Rect { w: c.w - 90.0, ..c }, text).min(c.w - 90.0) + 10.0;
        let mid = b.y + b.h / 2.0;
        if a.live.leak.as_ref().is_some_and(|l| l.1 == g.key) {
            x += ui.chip(x, mid, "Tăng dần", Tone::Warn) + 8.0;
        }
        x += marks(a, ui, g, x, mid);
        let _ = x;
        if busy {
            row_buttons(a, ui, me, g, &mut acts);
        }
        let open = (hover && ui.i.right).then(|| at_mouse(ui, b));
        app_menu(a, ui, me, g, open);
    }
    ui.scroll_end(f);
}

/// Close and "more", at the right end of `r`.
pub fn row_buttons(a: &mut App, ui: &mut Ui, me: u64, g: &crate::core::apps::Group, r: &mut Rect) {
    let close = r.tail(32.0).band(32.0);
    if ui.icon_button(me ^ 32, close, Icon::Close, "Đóng", Tone::Danger) {
        a.close_app(g);
    }
    r.tail(2.0);
    let more = r.tail(32.0).band(32.0);
    if ui.icon_button(me ^ 31, more, Icon::More, "", Tone::Plain) {
        app_menu(a, ui, me, g, Some(more));
    }
}

/// Small signs after a name: on low power, or kept by the user. Returns the width used.
pub fn marks(a: &App, ui: &mut Ui, g: &crate::core::apps::Group, x: f32, mid: f32) -> f32 {
    let mut w = 0.0;
    if a.set.is_kept(&g.key) {
        let r = Rect::new(x, mid - 8.0, 16.0, 16.0);
        let c = ui.t.faint;
        ui.icon(Icon::Pin, r, 15.0, c);
        let over = ui.over(r);
        ui.hint(key(("pin", &g.key)), r, over, "Luôn giữ lại");
        w += 22.0;
    }
    if a.live.eco.contains(&g.key) {
        let r = Rect::new(x + w, mid - 8.0, 16.0, 16.0);
        let c = ui.t.accent;
        ui.icon(Icon::Leaf, r, 15.0, c);
        let over = ui.over(r);
        ui.hint(key(("eco", &g.key)), r, over, "Đang chạy tiết kiệm điện");
        w += 22.0;
    }
    w
}
