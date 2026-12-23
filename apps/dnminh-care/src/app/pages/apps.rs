//! Installed programs: the forgotten ones first.

use super::{empty, head, key, sheet, waiting};
use crate::app::{jobs, App};
use crate::core::fmt;
use crate::core::text::fold;
use crate::sys::installed::App as Program;
use crate::ui::{Font, Icon, Kind, Rect, Ui};

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let now = crate::sys::now();
    let all = a.programs.clone();
    let lost = all.iter().flatten().filter(|p| App::is_forgotten(p, now)).count();
    let mut h = head(&mut r);
    let tabs = [
        if lost > 0 { format!("Lâu không dùng {lost}") } else { "Lâu không dùng".to_owned() },
        "Tất cả".to_owned(),
    ];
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

    let view = sheet(ui, r);
    let Some(all) = all else {
        return waiting(ui, r, "Đang đọc danh sách ứng dụng", "", None);
    };
    let q = fold(a.query.trim());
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
    if list.is_empty() {
        let (icon, text) = if q.is_empty() { (Icon::Check, "Ứng dụng nào cũng được dùng gần đây") } else { (Icon::Search, "Không tìm thấy") };
        return empty(ui, r, icon, text);
    }
    list.sort_by(|x, y| (x.component, y.bytes).cmp(&(y.component, x.bytes)).then_with(|| x.name.to_lowercase().cmp(&y.name.to_lowercase())));

    let (text, muted, faint) = (ui.t.text, ui.t.muted, ui.t.faint);
    let mut f = ui.scroll(key("apps list"), view);
    for p in &list {
        let Some(b) = f.take(56.0) else { continue };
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
        let used = match p.last_used {
            Some(t) => fmt::ago(now - t),
            None => String::new(),
        };
        let old = App::is_forgotten(p, now);
        ui.text_right(&used, Font::Small, c.tail(110.0), if old { ui.t.warn } else { muted });
        c.tail(20.0);
        ui.text(&p.name, Font::Body, Rect { y: b.y + 8.0, h: 20.0, ..c }, text);
        ui.text(&p.publisher, Font::Small, Rect { y: b.y + 28.0, h: 18.0, ..c }, faint);
        if hover || old && a.apps_tab == 0 && q.is_empty() {
            let w = ui.button_width("Gỡ", None).max(64.0);
            let at = Rect { x: act.right() - w, w, ..act }.band(32.0);
            if ui.button(me ^ 31, at, "Gỡ", None, if hover { Kind::Danger } else { Kind::Quiet }) {
                jobs::uninstall(&a.mail, p.clone());
            }
        }
    }
    ui.scroll_end(f);
}
