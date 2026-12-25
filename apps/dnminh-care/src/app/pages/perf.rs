//! Live figures of the machine: processor, graphics, memory, disk and network, with the
//! temperatures it reports.

use super::{figure, head, key, power, spark};
use crate::app::App;
use crate::core::fmt;
use crate::core::vitals::{self, Part};
use crate::ui::{Font, Icon, Rect, Tone, Ui};
use std::collections::VecDeque;

/// Seconds of history under each figure.
const SPAN: usize = 61;

struct Tile {
    icon: Icon,
    name: &'static str,
    detail: String,
    value: String,
    unit: String,
    facts: Vec<String>,
    /// Degrees, and whether that is hot for this part.
    heat: Option<(f32, bool)>,
    /// History, each point 0 to 1.
    line: Vec<f32>,
}

fn last(q: &VecDeque<f32>, scale: f32) -> Vec<f32> {
    q.iter().skip(q.len().saturating_sub(SPAN)).map(|v| v / scale).collect()
}

pub fn draw(a: &mut App, ui: &mut Ui, mut r: Rect) {
    let h = head(&mut r);
    let second = if a.live.battery.is_some() { "Pin và nguồn điện" } else { "Nguồn điện" };
    let names = ["Tức thời".to_owned(), second.to_owned()];
    let w = ui.segments_width(&names);
    if let Some(i) = ui.segments(key("perf tabs"), Rect { w, ..h }, &names, a.perf_tab) {
        a.show_perf(i);
    }
    if a.perf_tab == 1 {
        return power::draw(a, ui, r);
    }
    let known = a.vitals.is_some();
    let v = a.vitals.clone().unwrap_or_default();
    let whole = |x: f32| format!("{x:.0}");

    let mut facts = Vec::new();
    if let Some(mhz) = v.cpu_mhz {
        facts.push(format!("{} GHz", vitals::ghz(mhz)));
    }
    if let Ok(n) = std::thread::available_parallelism() {
        facts.push(format!("{n} luồng"));
    }
    let mut top = vec![Tile {
        icon: Icon::Cpu,
        name: "CPU",
        detail: a.chip.0.clone(),
        value: whole(a.live.cpu),
        unit: "%".into(),
        facts,
        heat: v.cpu_celsius.map(|c| (c, vitals::is_hot(c, Part::Processor))),
        line: last(&a.cpu, 100.0),
    }];
    for (i, g) in v.gpus.iter().take(2).enumerate() {
        let mut facts = Vec::new();
        if g.asleep {
            facts.push("đang ngủ".to_string());
        }
        if g.total >= 256 * fmt::MB {
            facts.push(fmt::part_of(g.used, g.total));
        } else if g.shared > 0 {
            facts.push(format!("{} dùng chung", fmt::bytes(g.shared)));
        }
        if g.fan > 0 {
            facts.push(format!("quạt {}", fmt::count(g.fan as usize)));
        }
        top.push(Tile {
            icon: Icon::Gpu,
            name: "GPU",
            detail: g.name.clone(),
            value: whole(g.load),
            unit: "%".into(),
            facts,
            heat: g.celsius.map(|c| (c, vitals::is_hot(c, Part::Graphics))),
            line: a.gpu.get(i).map(|q| last(q, 100.0)).unwrap_or_default(),
        });
    }

    let m = a.live.memory;
    let (n, u) = fmt::split_bytes(m.used());
    let ram = Tile {
        icon: Icon::Memory,
        name: "RAM",
        detail: String::new(),
        value: n,
        unit: u.into(),
        facts: vec![format!("trên {}", fmt::bytes(m.total)), format!("{}%", m.load)],
        heat: None,
        line: last(&a.ram, 100.0),
    };
    let (read, written, busy) = v.disk.unwrap_or_default();
    let ssd = a.power.as_ref().and_then(|p| p.ssd).filter(|s| s.celsius > 0).map(|s| s.celsius as f32);
    let disk = Tile {
        icon: Icon::Disk,
        name: "Ổ đĩa",
        detail: String::new(),
        value: whole(busy),
        unit: "%".into(),
        facts: vec![format!("Đọc {}", fmt::speed(read)), format!("Ghi {}", fmt::speed(written))],
        heat: ssd.map(|c| (c, vitals::is_hot(c, Part::Disk))),
        line: last(&a.disk, 100.0),
    };
    let (down, up) = v.net.unwrap_or_default();
    let (n, u) = fmt::split_speed(down);
    // The line fills its room at the fastest moment in view, but never blows up a trickle.
    let most = a.net.iter().skip(a.net.len().saturating_sub(SPAN)).fold(256.0 * 1024.0, |x: f32, y| x.max(*y));
    let net = Tile {
        icon: Icon::Net,
        name: "Mạng",
        detail: String::new(),
        value: n,
        unit: format!("{u}/s"),
        facts: vec![format!("Gửi {}", fmt::speed(up))],
        heat: None,
        line: last(&a.net, most),
    };
    // Without a graphics chip the memory moves up beside the processor.
    let low = if top.len() == 1 {
        top.push(ram);
        vec![disk, net]
    } else {
        vec![ram, disk, net]
    };

    // Said once, quietly, so a missing figure is not taken for a fault.
    if known && v.cpu_celsius.is_none() {
        let muted = ui.t.faint;
        ui.text_mid("Máy này không báo nhiệt độ CPU cho Windows", Font::Small, r.end(20.0), muted);
        r.end(6.0);
    }
    let first = r.top(((r.h - 14.0) * 0.54).round());
    r.skip(14.0);
    row(ui, first, &top);
    row(ui, r, &low);
}

fn row(ui: &mut Ui, r: Rect, tiles: &[Tile]) {
    let n = tiles.len().max(1) as f32;
    let w = (r.w - 14.0 * (n - 1.0)) / n;
    for (i, t) in tiles.iter().enumerate() {
        tile(ui, Rect::new(r.x + i as f32 * (w + 14.0), r.y, w, r.h), t);
    }
}

fn tile(ui: &mut Ui, r: Rect, t: &Tile) {
    ui.card(r);
    let (text, muted, accent, warn) = (ui.t.text, ui.t.muted, ui.t.accent, ui.t.warn);
    let hot = t.heat.is_some_and(|h| h.1);
    let mut c = r.pad(20.0, 16.0);
    let mut head = c.top(40.0);
    let at = head.left(36.0).band(36.0);
    ui.badge(t.icon, at, if hot { Tone::Warn } else { Tone::Accent });
    head.left(12.0);
    if t.detail.is_empty() {
        ui.text(t.name, Font::Head, head, text);
    } else {
        ui.text(t.name, Font::Head, head.top(21.0), text);
        ui.text(&t.detail, Font::Small, head, muted);
    }
    c.skip(12.0);
    let mut line = c.top(34.0);
    // The temperature stands beside the load, where the eye compares them.
    if let Some((degrees, _)) = t.heat {
        let s = format!("{degrees:.0}°C");
        let w = ui.g.width(&s, Font::Big) + 2.0;
        ui.text_right(&s, Font::Big, line.tail(w), if hot { warn } else { text });
    }
    figure(ui, line, &t.value, &t.unit, Font::Big);
    if !t.facts.is_empty() {
        ui.text(&t.facts.join("  ·  "), Font::Small, c.top(20.0), muted);
    }
    c.skip(8.0);
    if c.h >= 24.0 {
        spark(ui, c, &t.line, if hot { warn } else { accent }, 0.1);
    }
}
