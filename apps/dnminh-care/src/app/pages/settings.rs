//! A single short list of switches.

use super::{key, label, memory, sheet};
use crate::app::App;
use crate::core::fmt;
use crate::core::settings::Look;
use crate::ui::{Flow, Font, Icon, Rect, Tone, Ui};

const FRESH: [(u32, &str); 4] = [(0, "Không"), (24, "1 ngày"), (72, "3 ngày"), (168, "1 tuần")];

/// One line: sign, words, and the room for a control on the right.
fn line(ui: &mut Ui, f: &mut Flow, icon: Icon, name: &str, note: &str) -> Option<Rect> {
    let b = f.take(56.0)?;
    let (text, faint) = (ui.t.text, ui.t.faint);
    let mut c = b.pad(12.0, 0.0);
    let at = c.left(32.0).band(32.0);
    ui.badge(icon, at, Tone::Accent);
    c.left(14.0);
    if note.is_empty() {
        ui.text(name, Font::Body, c, text);
    } else {
        ui.text(name, Font::Body, Rect { y: b.y + 8.0, h: 20.0, ..c }, text);
        ui.text(note, Font::Small, Rect { y: b.y + 28.0, h: 18.0, ..c }, faint);
    }
    Some(c)
}

fn switch(ui: &mut Ui, name: &str, c: Rect, on: bool) -> bool {
    ui.toggle(key(("set", name)), Rect { x: c.right() - 40.0, w: 40.0, ..c }.band(22.0), on)
}

/// Removable entry, such as an app that is always kept.
fn item(ui: &mut Ui, f: &mut Flow, picture: &str, name: &str) -> bool {
    let Some(b) = f.take(44.0) else { return false };
    let me = key(("item", name));
    ui.row_hover(me, b);
    let mut c = b.pad(16.0, 0.0);
    let pic = c.left(24.0).band(24.0);
    if picture.is_empty() {
        let muted = ui.t.muted;
        ui.icon(Icon::Folder, pic, 19.0, muted);
    } else {
        ui.picture(picture, name, pic);
    }
    c.left(18.0);
    let x = c.tail(32.0).band(32.0);
    let text = ui.t.text;
    ui.text(name, Font::Body, c, text);
    ui.icon_button(me ^ 31, x, Icon::Close, "Bỏ khỏi danh sách", Tone::Plain)
}

pub fn draw(a: &mut App, ui: &mut Ui, r: Rect) {
    let view = sheet(ui, r);
    let mut f = ui.scroll(key("settings"), view);
    let s = a.set.clone();

    if let Some(c) = line(ui, &mut f, Icon::Rocket, "Khởi động cùng Windows", "") {
        let on = a.own_startup();
        if switch(ui, "own", c, on) {
            a.set_own_startup(!on);
        }
    }
    if let Some(c) = line(ui, &mut f, Icon::Home, "Đóng cửa sổ vẫn chạy ở khay", "") {
        if switch(ui, "stay", c, s.stay) {
            a.change(|s| s.stay = !s.stay);
        }
    }
    if let Some(c) = line(ui, &mut f, Icon::Moon, "Giao diện", "") {
        let names = ["Theo máy".to_owned(), "Sáng".to_owned(), "Tối".to_owned()];
        let w = ui.segments_width(&names);
        let at = Rect { x: c.right() - w, w, ..c }.band(36.0);
        if let Some(i) = ui.segments(key("look"), at, &names, s.look as usize) {
            a.change(|s| s.look = [Look::Auto, Look::Light, Look::Dark][i]);
        }
    }

    label(ui, &mut f, "Tự động", "");
    if let Some(c) = line(ui, &mut f, Icon::Memory, "Tự tối ưu RAM", "Chỉ thu gọn app đang rảnh, không đóng app") {
        if switch(ui, "auto", c, s.auto_ram) {
            a.change(|s| s.auto_ram = !s.auto_ram);
        }
        let muted = ui.t.muted;
        let mid = c.y + c.h / 2.0;
        let w = ui.g.width(&format!("{}%", s.ram_limit), Font::Strong) + 36.0;
        let x = c.right() - 40.0 - 16.0 - w;
        memory::auto_limit(a, ui, x, mid);
        ui.text_right("khi vượt", Font::Small, Rect { w: (x - 10.0 - c.x).max(0.0), ..c }, muted);
    }
    if let Some(c) = line(ui, &mut f, Icon::Leaf, "App nền chạy tiết kiệm điện", "Trở lại bình thường ngay khi bạn mở app")
    {
        if switch(ui, "eco", c, s.eco) {
            a.change(|s| s.eco = !s.eco);
        }
    }
    if let Some(c) = line(ui, &mut f, Icon::Sort, "Tự xếp gọn mỗi tuần", "Chỉ chuyển chỗ, không bỏ file nào") {
        if switch(ui, "weekly", c, s.auto_sort) {
            a.change(|s| s.auto_sort = !s.auto_sort);
        }
    }
    if let Some(c) = line(ui, &mut f, Icon::Bell, "Nhắc khi cần", "Ổ sắp đầy, app nền ngốn CPU, app tự thêm vào khởi động")
    {
        if switch(ui, "notify", c, s.notify) {
            a.change(|s| s.notify = !s.notify);
        }
    }

    label(ui, &mut f, "Sắp xếp", "");
    if let Some(c) = line(ui, &mut f, Icon::Clock, "Để yên file mới tải", "") {
        let names: Vec<String> = FRESH.iter().map(|x| x.1.to_owned()).collect();
        let at = FRESH.iter().position(|x| x.0 == s.fresh_hours);
        let value = at.map_or_else(|| fmt::span(s.fresh_hours as i64 * 3600), |i| names[i].clone());
        let w = ui.g.width(&value, Font::Strong) + 36.0;
        if let (_, Some(i)) = ui.select(key("fresh"), c.right() - w, c.y + c.h / 2.0, &value, &names, at) {
            a.change(|s| s.fresh_hours = FRESH[i].0);
            a.sort.job = None;
        }
    }
    for p in &s.folders {
        if item(ui, &mut f, "", &fmt::crumbs(p, &a.home)) {
            a.remove_folder(p);
        }
    }
    if !s.keep.is_empty() {
        label(ui, &mut f, "Luôn giữ lại", "");
        for k in &s.keep {
            let g = a.groups.iter().find(|g| g.key.eq_ignore_ascii_case(k)).cloned();
            let name = g.as_ref().map_or_else(|| kept_name(k), |g| g.name.clone());
            let picture = g.as_ref().map_or_else(|| if k.contains('\\') { k.clone() } else { format!("pkg:{k}") }, super::app_picture);
            if item(ui, &mut f, &picture, &name) {
                a.change(|s| s.keep.retain(|x| x != k));
            }
        }
    }
    if !s.ignore_growth.is_empty() {
        label(ui, &mut f, "Ẩn khỏi Đang phình", "");
        for p in &s.ignore_growth {
            if item(ui, &mut f, "", &fmt::crumbs(p, &a.home)) {
                a.change(|s| s.ignore_growth.retain(|x| x != p));
                a.refresh_growth();
            }
        }
    }
    if let Some(b) = f.take(48.0) {
        let faint = ui.t.faint;
        ui.text_mid(concat!("DNMINH Care ", env!("CARGO_PKG_VERSION"), " · không kết nối mạng"), Font::Small, b, faint);
    }
    ui.scroll_end(f);
}

/// "c:\...\zalo.exe" -> "Zalo"
fn kept_name(key: &str) -> String {
    let file = key.rsplit('\\').next().unwrap_or(key);
    crate::core::apps::display_name("", file.split('_').next().unwrap_or(file))
}
