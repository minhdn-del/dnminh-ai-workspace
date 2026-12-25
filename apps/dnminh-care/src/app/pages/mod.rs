//! The nine pages. Each one draws what `App` knows and turns clicks into jobs.

mod apps;
mod background;
mod dock;
mod home;
mod map;
mod memory;
mod perf;
mod power;
mod settings;
mod sort;
mod space;

pub use dock::Dock;
pub use map::Map;
pub use sort::history;
pub use space::trash_sheet;

use super::jobs;
use super::monitor::Cmd;
use super::{App, Page};
use crate::core::apps::Group;
use crate::core::category::Category;
use crate::core::fmt;
use crate::ui::{id, Color, Flow, Font, Icon, Id, MenuItem, Rect, Tone, Ui, GUTTER};
use std::hash::Hash;

pub fn draw(a: &mut App, ui: &mut Ui, r: Rect) {
    match a.page {
        Page::Home => home::draw(a, ui, r),
        Page::Perf => perf::draw(a, ui, r),
        Page::Memory => memory::draw(a, ui, r),
        Page::Background => background::draw(a, ui, r),
        Page::Space => space::draw(a, ui, r),
        Page::Sort => sort::draw(a, ui, r),
        Page::Apps => apps::draw(a, ui, r),
        Page::Dock => dock::draw(a, ui, r),
        Page::Settings => settings::draw(a, ui, r),
    }
}

/// Height of a list row.
const ROW: f32 = 50.0;

/// The strip with tabs and the main action above a page's content.
fn head(r: &mut Rect) -> Rect {
    let h = r.top(38.0);
    r.skip(14.0);
    h
}

/// Card that holds a scrolling list. Returns the view inside it.
fn sheet(ui: &mut Ui, r: Rect) -> Rect {
    ui.card(r);
    // Rows keep the same distance to both edges; the bar uses the space on the right.
    Rect { x: r.x + 8.0, y: r.y + 8.0, w: r.w - 16.0 + (GUTTER - 4.0), h: r.h - 16.0 }
}

/// One setting: sign, words, and the room for a control on the right.
fn line(ui: &mut Ui, b: Rect, icon: Icon, name: &str, note: &str) -> Rect {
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
    c
}

/// Switch at the right end of such a line.
fn switch(ui: &mut Ui, name: &str, c: Rect, on: bool) -> bool {
    ui.toggle(key(("set", name)), Rect { x: c.right() - 40.0, w: 40.0, ..c }.band(22.0), on)
}

/// Quiet heading between groups of rows. Returns the space left on the right.
fn label(ui: &mut Ui, f: &mut Flow, text: &str, value: &str) -> Option<Rect> {
    let mut r = f.take(34.0)?.pad(12.0, 0.0);
    r.skip(6.0);
    let (muted, faint) = (ui.t.muted, ui.t.faint);
    let w = ui.text(text, Font::SmallStrong, r, muted);
    r.left(w + 8.0);
    ui.text(value, Font::Small, r, faint);
    Some(r)
}

/// Picture and calm line where a list has nothing to show.
fn empty(ui: &mut Ui, r: Rect, icon: Icon, text: &str) {
    let r = r.middle(r.w, 96.0);
    ui.badge(icon, Rect::new(r.x + r.w / 2.0 - 26.0, r.y, 52.0, 52.0), Tone::Accent);
    let muted = ui.t.muted;
    ui.text_mid(text, Font::Body, Rect::new(r.x, r.y + 64.0, r.w, 24.0), muted);
}

/// Turning arc, with an optional known share of the work done.
pub fn busy(ui: &mut Ui, x: f32, y: f32, radius: f32, share: Option<f32>) {
    let (track, accent) = (ui.t.track, ui.t.accent);
    let w = (radius * 0.2).max(2.0);
    ui.g.ring(x, y, radius, 1.0, w, track);
    match share {
        Some(s) => ui.g.ring(x, y, radius, s.clamp(0.02, 1.0), w, accent),
        None => {
            let t = ui.time() % 1.1 / 1.1;
            ui.g.arc(x, y, radius, t, 0.28, w, accent);
        }
    }
    ui.wake_in(33);
}

/// Waiting state in the middle of a list.
fn waiting(ui: &mut Ui, r: Rect, text: &str, detail: &str, share: Option<f32>) {
    let r = r.middle(r.w, 116.0);
    let mid = r.x + r.w / 2.0;
    busy(ui, mid, r.y + 26.0, 22.0, share);
    let (c, m) = (ui.t.text, ui.t.muted);
    ui.text_mid(text, Font::Body, Rect::new(r.x, r.y + 64.0, r.w, 24.0), c);
    ui.text_mid(detail, Font::Small, Rect::new(r.x, r.y + 88.0, r.w, 20.0), m);
}

/// Coloured dot with a word next to it.
fn label_dot(ui: &mut Ui, mut r: Rect, text: &str, dot: Color, ink: Color) {
    ui.g.dot(r.x + 4.0, r.y + r.h / 2.0, 4.0, dot);
    r.left(13.0);
    ui.text(text, Font::Small, r, ink);
}

/// Small line chart without axes; `v` is 0 to 1.
fn spark(ui: &mut Ui, r: Rect, v: &[f32], color: Color, wash: f32) {
    if v.len() < 2 {
        return;
    }
    let r = r.pad(1.0, 2.0);
    let step = r.w / (v.len() - 1) as f32;
    let p: Vec<(f32, f32)> = v.iter().enumerate().map(|(i, y)| (r.x + step * i as f32, r.bottom() - y.clamp(0.0, 1.0) * r.h)).collect();
    ui.g.curve(&p, 1.6, color, (wash > 0.0).then_some((r.bottom(), wash)));
}

/// Number and unit in two sizes on one baseline. Returns the width used.
fn figure(ui: &mut Ui, r: Rect, value: &str, unit: &str, big: Font) -> f32 {
    let (text, muted) = (ui.t.text, ui.t.muted);
    let w = ui.text(value, big, r, text);
    let small = if big == Font::Hero { Font::Title } else { Font::Head };
    // Both sit on one baseline.
    let drop = ui.g.drop(big) - ui.g.drop(small);
    let u = ui.text(unit, small, Rect { x: r.x + w + 5.0, y: r.y + drop, ..r }, muted);
    w + 5.0 + u
}

fn category_icon(c: Category) -> Icon {
    match c {
        Category::Document => Icon::Doc,
        Category::Image => Icon::Image,
        Category::Video => Icon::Video,
        Category::Audio => Icon::Audio,
        Category::Software => Icon::Package,
        Category::Archive => Icon::Archive,
        Category::Design => Icon::Design,
        Category::Data => Icon::Data,
        Category::Other => Icon::File,
    }
}

/// Icon address of a file: programs show their own picture, other files that of their type.
fn file_picture(path: &str, name: &str) -> String {
    match name.rsplit_once('.').map(|x| x.1.to_lowercase()) {
        Some(e) if matches!(e.as_str(), "exe" | "lnk" | "ico") => path.to_owned(),
        Some(e) if !e.is_empty() && e.len() <= 12 => format!("ext:{e}"),
        _ => "ext:file".to_owned(),
    }
}

fn app_picture(g: &Group) -> String {
    if !g.package.is_empty() {
        format!("pkg:{}", g.package)
    } else {
        g.path.clone()
    }
}

// ---- what can be done with a running app -------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Do {
    Trim,
    Close,
    Keep,
    Reveal,
}

fn app_actions(a: &App, g: &Group) -> Vec<(Do, MenuItem)> {
    let item = |icon, label: &str, danger| MenuItem { icon: Some(icon), label: label.to_owned(), danger };
    let mut v = Vec::new();
    if g.can_close() {
        if !crate::core::relief::candidates(std::slice::from_ref(g), true).is_empty() {
            v.push((Do::Trim, item(Icon::Memory, "Thu gọn RAM", false)));
        }
        let kept = a.set.is_kept(&g.key);
        v.push((Do::Keep, item(Icon::Pin, if kept { "Bỏ giữ lại" } else { "Luôn giữ lại" }, false)));
    }
    if !g.path.is_empty() && !g.is_windows() {
        v.push((Do::Reveal, item(Icon::Folder, "Mở vị trí", false)));
    }
    if g.can_close() {
        v.push((Do::Close, item(Icon::Close, "Đóng app", true)));
    }
    v
}

/// Opens the menu of an app row and carries out what was picked from it.
fn app_menu(a: &mut App, ui: &mut Ui, me: Id, g: &Group, open: Option<Rect>) {
    if let Some(at) = open {
        let items: Vec<MenuItem> = app_actions(a, g).into_iter().map(|x| x.1).collect();
        if !items.is_empty() {
            ui.open_menu(me, at, items);
        }
    }
    let Some(i) = ui.picked(me) else { return };
    match app_actions(a, g).get(i).map(|x| x.0) {
        Some(Do::Trim) => a.tell(Cmd::Trim(g.key.clone())),
        Some(Do::Close) => {
            a.closing = true;
            a.tell(Cmd::Close(vec![g.key.clone()]));
        }
        Some(Do::Keep) => {
            let key = g.key.clone();
            a.change(|s| {
                s.toggle_keep(&key);
            });
        }
        Some(Do::Reveal) => jobs::reveal(&a.mail, g.path.clone()),
        None => {}
    }
}

/// Where a right-click menu opens: at the pointer.
fn at_mouse(ui: &Ui, r: Rect) -> Rect {
    let (x, y) = ui.i.mouse.unwrap_or(r.center());
    Rect::new(x, y, 0.0, 0.0)
}

fn key(parts: impl Hash) -> Id {
    id(parts)
}

/// "9,8 GB" as ("9,8", "GB").
fn size(n: u64) -> (String, &'static str) {
    fmt::split_bytes(n)
}
