//! The small window that installs or removes the app.

use super::install::{self, Choice, VERSION};
use super::logo;
use crate::ui::{id, Font, Kind, Rect, Ui};
use std::sync::mpsc::{channel, Receiver};

pub struct Setup {
    removing: bool,
    /// Version already here.
    old: Option<String>,
    autostart: bool,
    desktop: bool,
    wipe: bool,
    work: Option<Receiver<Result<(), String>>>,
    error: String,
}

/// Inside size of the window.
pub const SIZE: (f32, f32) = (400.0, 412.0);

impl Setup {
    pub fn install() -> Setup {
        let old = install::installed();
        let new = old.is_none();
        Setup {
            removing: false,
            autostart: new || crate::sys::startup::own_on(),
            desktop: new || install::has_desktop_link(),
            old,
            wipe: true,
            work: None,
            error: String::new(),
        }
    }

    pub fn remove() -> Setup {
        Setup { removing: true, ..Setup::install() }
    }

    pub fn is_busy(&self) -> bool {
        self.work.is_some()
    }

    fn begin(&mut self) {
        // The copy with made-up data shows this window, it never installs or removes.
        if cfg!(feature = "demo") {
            return;
        }
        let (tx, rx) = channel();
        let (removing, wipe) = (self.removing, self.wipe);
        let c = Choice { autostart: self.autostart, desktop: self.desktop };
        self.error.clear();
        self.work = Some(rx);
        std::thread::spawn(move || {
            let r = if removing {
                install::leave(wipe).map_err(|e| format!("Không gỡ được: {e}"))
            } else {
                install::install(&c).inspect(|_| install::open())
            };
            let _ = tx.send(r);
        });
    }

    /// Returns true when the window has done its job.
    pub fn draw(&mut self, ui: &mut Ui) -> bool {
        if let Some(r) = self.work.as_ref().and_then(|w| w.try_recv().ok()) {
            self.work = None;
            match r {
                Ok(()) => return true,
                Err(e) => self.error = e,
            }
        }
        let (text, muted, danger) = (ui.t.text, ui.t.muted, ui.t.danger);
        let mut c = ui.area.pad(34.0, 0.0);
        c.skip(50.0);
        logo(ui, c.top(76.0).middle(76.0, 76.0));
        c.skip(18.0);
        let title = if self.removing { "Gỡ DNMINH Care?" } else { "DNMINH Care" };
        ui.text_mid(title, Font::Title, c.top(30.0), text);
        let note = match &self.old {
            _ if self.removing => "File đã sắp xếp vẫn ở nguyên chỗ mới".to_owned(),
            Some(v) if v == VERSION => format!("Phiên bản {v} đã có trên máy"),
            Some(v) => format!("{v} → {VERSION}"),
            None => format!("Phiên bản {VERSION}"),
        };
        ui.text_mid(&note, Font::Small, c.top(22.0), muted);
        c.skip(20.0);
        let busy = self.is_busy();
        ui.enabled = !busy;
        if self.removing {
            c.skip(20.0);
            line(ui, &mut c, "Xóa cả cài đặt và lịch sử", &mut self.wipe);
            c.skip(20.0);
        } else {
            line(ui, &mut c, "Khởi động cùng Windows", &mut self.autostart);
            line(ui, &mut c, "Lối tắt trên Desktop", &mut self.desktop);
        }
        ui.enabled = true;

        let mut b = Rect::new(c.x, ui.area.h - 34.0 - 46.0, c.w, 46.0);
        if !self.error.is_empty() {
            ui.text_mid(&self.error, Font::Small, b.shift(0.0, -30.0), danger);
        }
        if busy {
            super::pages::busy(ui, b.x + b.w / 2.0, b.y + b.h / 2.0, 11.0, None);
            return false;
        }
        if self.removing {
            let half = b.left((b.w - 10.0) / 2.0);
            b.left(10.0);
            if ui.button(id("setup go"), half, "Gỡ", None, Kind::Danger) {
                self.begin();
            }
            return ui.button(id("setup back"), b, "Để lại", None, Kind::Quiet);
        }
        let go = match &self.old {
            None => "Cài đặt",
            Some(v) if v == VERSION => "Cài lại",
            Some(_) => "Cập nhật",
        };
        if ui.button(id("setup go"), b, go, None, Kind::Primary) || ui.take_key(crate::ui::Key::Enter) {
            self.begin();
            ui.again();
        }
        false
    }
}

fn line(ui: &mut Ui, c: &mut Rect, name: &str, on: &mut bool) {
    let r = c.top(40.0);
    let me = id(("setup", name));
    let q = ui.row(me, r);
    let mut r = r.pad(12.0, 0.0);
    let at = r.tail(38.0).band(21.0);
    ui.draw_toggle(me, at, *on, q.hover);
    let text = ui.t.text;
    ui.text(name, Font::Body, r, text);
    if q.click {
        *on = !*on;
    }
}
