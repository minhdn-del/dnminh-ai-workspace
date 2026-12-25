//! Installed programs: the forgotten ones first, then the largest.

use super::{empty, figure, head, key, label, sheet, waiting};
use crate::app::{jobs, App};
use crate::core::fmt;
use crate::core::text::fold;
use crate::sys::installed::App as Program;
use crate::ui::{Flow, Font, Icon, Kind, Rect, Tone, Ui};

/// Fewer forgotten programs than this leave room to name the largest ones too.
const FEW: usize = 6;

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let now = crate::sys::now();
    let all = a.programs.clone();
    let lost = all.iter().flatten().filter(|p| App::is_forgotten(p, now)).count();
    let mut h = head(&mut r);
    let tabs = [if lost > 0 { format!("Lâu không dùng {lost}") } else { "Lâu không dùng".to_owned() }, "Tất cả".to_owned()];
    let w = ui.segments_width(&tabs);
    if let Some(i) = ui.segments(key("apps tabs"), h.left(w), &tabs, a.apps_tab) {
        a.apps_tab = i;
        ui.scroll_to_top(key("apps list"));
    }
    let field = h.tail(240.0f32.min(h.w - 20.0));
    let before = a.query.clone();
    ui.search(key("apps search"), field, &mut a.query, "Gõ để tìm");
    if before != a.query {
        ui.scroll_to_top(key("apps list"));
    }

    let Some(all) = all else {
        sheet(ui, r);
        return waiting(ui, r, "Đang đọc danh sách ứng dụng", "", None);
    };
    summary(ui, r.top(84.0), &all, now);
    r.skip(14.0);
    let view = sheet(ui, r);
    let q = fold(a.query.trim());
    let forgotten = a.apps_tab == 0 && q.is_empty();
    let largest = if forgotten && lost < FEW { largest(&all, now) } else { vec![] };
    let mut list: Vec<Program> = all
        .into_iter()
        .filter(|p| {
            if q.is_empty() {
                a.apps_tab == 1 || App::is_forgotten(p, now)
            } else {
                // Typing searches everything, whichever tab is open.
                fold(&p.name).contains(&q) || fold(&p.publisher).contains(&q)
            }
        })
        .collect();
    if list.is_empty() && largest.is_empty() {
        let (icon, text) =
            if q.is_empty() { (Icon::Check, "Chưa thấy app nào bị bỏ quên") } else { (Icon::Search, "Không tìm thấy") };
        return empty(ui, r, icon, text);
    }
    list.sort_by(|x, y| {
        (x.component, y.bytes).cmp(&(y.component, x.bytes)).then_with(|| x.name.to_lowercase().cmp(&y.name.to_lowercase()))
    });

    let mut f = ui.scroll(key("apps list"), view);
    if list.is_empty() {
        if let Some(b) = f.take(56.0) {
            let mut c = b.pad(12.0, 0.0);
            let at = c.left(34.0).band(34.0);
            ui.badge(Icon::Check, at, Tone::Accent);
            c.left(14.0);
            let text = ui.t.text;
            ui.text("Chưa thấy app nào bị bỏ quên", Font::Body, c, text);
        }
    }
    for p in &list {
        row(a, ui, &mut f, p, now, forgotten);
    }
    if !largest.is_empty() {
        label(ui, &mut f, "Chiếm nhiều chỗ nhất", "");
        for p in &largest {
            row(a, ui, &mut f, p, now, false);
        }
    }
    ui.scroll_end(f);
}

/// The largest programs still in use.
fn largest(all: &[Program], now: i64) -> Vec<Program> {
    let mut v: Vec<&Program> = all.iter().filter(|p| !p.component && p.bytes > 0 && !App::is_forgotten(p, now)).collect();
    v.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    v.into_iter().take(8).cloned().collect()
}

/// Everything installed in three figures.
fn summary(ui: &mut Ui, r: Rect, all: &[Program], now: i64) {
    ui.card(r);
    let own: Vec<&Program> = all.iter().filter(|p| !p.component).collect();
    let bytes = |v: &[&Program]| v.iter().map(|p| p.bytes).sum::<u64>();
    let lost: Vec<&Program> = own.iter().copied().filter(|p| App::is_forgotten(p, now)).collect();
    let (total, idle) = (fmt::split_bytes(bytes(&own)), fmt::split_bytes(bytes(&lost)));
    let facts = [
        (Icon::Apps, "Đã cài", fmt::count(own.len()), "app"),
        (Icon::Disk, "Chiếm trên ổ", total.0, total.1),
        (Icon::Clock, "Lâu không dùng", idle.0, idle.1),
    ];
    let muted = ui.t.muted;
    let w = (r.w - 24.0) / facts.len() as f32;
    for (i, (icon, name, value, unit)) in facts.into_iter().enumerate() {
        let mut c = Rect::new(r.x + 12.0 + i as f32 * w, r.y, w, r.h).pad(12.0, 0.0).band(52.0);
        let at = c.left(36.0).band(36.0);
        ui.badge(icon, at, Tone::Accent);
        c.left(14.0);
        ui.text(name, Font::Small, c.top(20.0), muted);
        figure(ui, c, &value, unit, Font::Title);
    }
}

/// One program. `offer`: its button shows without the pointer.
fn row(a: &App, ui: &mut Ui, f: &mut Flow, p: &Program, now: i64, offer: bool) {
    let Some(b) = f.take(56.0) else { return };
    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let me = key(("app", &p.name, &p.version, &p.package));
    let hover = ui.row_hover(me, b);
    let mut c = b.pad(12.0, 0.0);
    let pic = c.left(34.0).band(34.0);
    ui.picture(&p.icon, &p.name, pic);
    c.left(14.0);
    let act = c.tail(92.0);
    c.tail(14.0);
    ui.text_right(&if p.bytes > 0 { fmt::bytes(p.bytes) } else { String::new() }, Font::Strong, c.tail(78.0), text);
    c.tail(18.0);
    let used = p.last_used.map_or(String::new(), |t| fmt::ago(now - t));
    let old = App::is_forgotten(p, now);
    ui.text_right(&used, Font::Small, c.tail(110.0), if old { ui.t.warn } else { muted });
    c.tail(20.0);
    ui.text(&p.name, Font::Body, Rect { y: b.y + 8.0, h: 20.0, ..c }, text);
    ui.text(&p.publisher, Font::Small, Rect { y: b.y + 28.0, h: 18.0, ..c }, faint);
    if hover || offer {
        let w = ui.button_width("Gỡ", None).max(64.0);
        let at = Rect { x: act.right() - w, w, ..act }.band(32.0);
        if ui.button(me ^ 31, at, "Gỡ", None, if hover { Kind::Danger } else { Kind::Quiet }) {
            jobs::uninstall(&a.mail, p.clone());
        }
    }
}
