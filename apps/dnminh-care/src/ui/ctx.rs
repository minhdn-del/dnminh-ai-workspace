//! Input, animation and the controls every page is built from.

use super::gfx::{Align, Font, Gfx};
use super::icons::Icon;
use super::theme::{Color, Rect, Theme};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::time::Instant;

pub type Id = u64;

pub fn id(parts: impl Hash) -> Id {
    let mut h = xxhash_rust::xxh3::Xxh3::new();
    parts.hash(&mut h);
    h.finish()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Tab,
    BackTab,
    Enter,
    Space,
    Escape,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Refresh,
    /// Ctrl and a digit.
    Page(usize),
}

/// What happened since the last frame.
#[derive(Default, Clone, Debug)]
pub struct Input {
    pub mouse: Option<(f32, f32)>,
    pub pressed: bool,
    pub released: bool,
    /// Right button let go.
    pub right: bool,
    pub wheel: f32,
    pub keys: Vec<Key>,
    /// Typed characters in order, with U+0008 for a backspace: Vietnamese typing tools
    /// erase and retype within one keystroke.
    pub text: String,
}

impl Input {
    /// More than the pointer passing by.
    fn acts(&self) -> bool {
        self.pressed || self.released || self.right || self.wheel != 0.0 || !self.keys.is_empty() || !self.text.is_empty()
    }
}

#[derive(Clone, Copy, Default)]
struct Anim {
    now: f32,
    used: u32,
}

#[derive(Clone, Copy, Default)]
struct Scroll {
    now: f32,
    to: f32,
    /// Height of the content, measured while it was last drawn.
    size: f32,
    /// Where inside the thumb the mouse took hold.
    grab: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub icon: Option<Icon>,
    pub label: String,
    pub danger: bool,
}

struct Menu {
    owner: Id,
    at: Rect,
    items: Vec<MenuItem>,
    fresh: bool,
}

/// Everything that outlives a frame.
#[derive(Default)]
pub struct Memory {
    anims: HashMap<Id, Anim>,
    scrolls: HashMap<Id, Scroll>,
    active: Option<Id>,
    focus: Option<Id>,
    /// The focus outline only shows while the keyboard is in use.
    keyboard: bool,
    order: Vec<Id>,
    /// Layer that receives input; lower ones are blocked by something on top.
    top: u8,
    next_top: u8,
    hover_since: Option<(Id, Instant)>,
    menu: Option<Menu>,
    chosen: Option<(Id, usize)>,
    /// Clickable places of the last frame, so the title bar knows where not to drag.
    pub controls: Vec<Rect>,
    /// Icons wanted but not loaded yet.
    pub want: Vec<String>,
    pub asked: HashSet<String>,
    /// Windows' "show animations" is off.
    pub still: bool,
    last: Option<Instant>,
    born: Option<Instant>,
    frame: u32,
}

impl Memory {
    /// `still`: Windows was told not to animate.
    pub fn new(still: bool) -> Memory {
        Memory { still, ..Default::default() }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Touch {
    pub hover: bool,
    pub held: bool,
    pub click: bool,
    /// Right-clicked.
    pub alt: bool,
    pub focus: bool,
}

/// Room kept free for the scroll bar, so rows never sit under it.
pub const GUTTER: f32 = 12.0;

/// Strips handed out from top to bottom inside a scrolling view.
pub struct Flow {
    id: Id,
    pub view: Rect,
    top: f32,
    y: f32,
}

impl Flow {
    /// The next strip, or None when it is scrolled out of sight.
    pub fn take(&mut self, h: f32) -> Option<Rect> {
        let r = Rect::new(self.view.x, self.y, self.view.w - GUTTER, h);
        self.y += h;
        (r.bottom() > self.view.y && r.y < self.view.bottom()).then_some(r)
    }
    pub fn skip(&mut self, h: f32) {
        self.y += h;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Primary,
    Soft,
    Quiet,
    Danger,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Accent,
    Warn,
    Danger,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tick {
    Off,
    Some,
    On,
}

pub const LAYER_SHEET: u8 = 1;
const LAYER_MENU: u8 = 2;

pub struct Ui<'a> {
    pub g: &'a mut Gfx,
    pub m: &'a mut Memory,
    pub t: Theme,
    pub i: Input,
    pub area: Rect,
    pub layer: u8,
    pub enabled: bool,
    dt: f32,
    clips: Vec<Rect>,
    moving: bool,
    tip: Option<(Rect, String)>,
    /// Bubble above a point of a chart.
    note: Option<(f32, f32, String)>,
    /// Another frame is needed after this many milliseconds.
    wake: Option<u32>,
}

impl<'a> Ui<'a> {
    pub fn new(g: &'a mut Gfx, m: &'a mut Memory, t: Theme, i: Input, area: Rect) -> Ui<'a> {
        let now = Instant::now();
        // After a pause, start animations from their first step instead of skipping them.
        let dt = m.last.map_or(1.0 / 60.0, |l| (now - l).as_secs_f32()).clamp(0.001, 0.034);
        m.last = Some(now);
        m.frame = m.frame.wrapping_add(1);
        m.controls.clear();
        m.order.clear();
        m.top = m.next_top;
        m.next_top = 0;
        // What a click or key changes may already be drawn the old way in this frame: show it in the next.
        let moving = i.acts();
        Ui { g, m, t, i, area, layer: 0, enabled: true, dt, clips: vec![], moving, tip: None, note: None, wake: None }
    }

    /// Finishes the frame. Returns whether to draw again: at once, or after some milliseconds.
    pub fn finish(mut self) -> Option<u32> {
        self.draw_menu();
        self.draw_tip();
        self.walk_focus();
        if self.i.released {
            self.m.active = None;
        }
        if self.m.frame % 256 == 0 {
            let old = self.m.frame.wrapping_sub(600);
            self.m.anims.retain(|_, a| a.used > old);
        }
        // A layer opened or closed this frame changes who may react next time.
        if self.m.next_top != self.m.top {
            self.moving = true;
        }
        if self.moving {
            Some(0)
        } else {
            self.wake
        }
    }

    fn walk_focus(&mut self) {
        let step: i32 = self
            .i
            .keys
            .iter()
            .map(|k| match k {
                Key::Tab => 1,
                Key::BackTab => -1,
                _ => 0,
            })
            .sum();
        if step == 0 || self.m.order.is_empty() {
            return;
        }
        let n = self.m.order.len() as i32;
        let at = self.m.focus.and_then(|f| self.m.order.iter().position(|x| *x == f));
        let next = match at {
            Some(i) => (i as i32 + step).rem_euclid(n),
            None if step > 0 => 0,
            None => n - 1,
        };
        self.m.focus = Some(self.m.order[next as usize]);
        self.m.keyboard = true;
        self.moving = true;
    }

    /// Draw one more frame right away.
    pub fn again(&mut self) {
        self.moving = true;
    }
    pub fn wake_in(&mut self, ms: u32) {
        self.wake = Some(self.wake.map_or(ms, |w| w.min(ms)));
    }
    pub fn key(&self, k: Key) -> bool {
        self.i.keys.contains(&k)
    }
    /// Takes a key so nothing else reacts to it.
    pub fn take_key(&mut self, k: Key) -> bool {
        let n = self.i.keys.len();
        self.i.keys.retain(|x| *x != k);
        n != self.i.keys.len()
    }
    pub fn block_below(&mut self, layer: u8) {
        self.m.next_top = self.m.next_top.max(layer);
    }
    fn is_live(&self) -> bool {
        self.enabled && self.layer >= self.m.top
    }

    /// Moves a value towards its target; higher `speed` arrives sooner.
    pub fn anim(&mut self, id: Id, target: f32, speed: f32) -> f32 {
        self.anim_from(id, target, target, speed)
    }

    pub fn anim_from(&mut self, id: Id, start: f32, target: f32, speed: f32) -> f32 {
        let frame = self.m.frame;
        let still = self.m.still;
        let a = self.m.anims.entry(id).or_insert(Anim { now: start, used: frame });
        // Not shown lately: begin anew rather than finishing an old movement.
        if frame.wrapping_sub(a.used) > 1 {
            a.now = start;
        }
        a.used = frame;
        let gap = target - a.now;
        let small = 0.002 * target.abs().max(1.0);
        if gap.abs() <= small || still {
            a.now = target;
        } else {
            a.now += gap * (1.0 - (-self.dt * speed).exp());
            self.moving = true;
        }
        a.now
    }

    /// Is any part of a menu open right now?
    pub fn has_menu(&self) -> bool {
        self.m.menu.is_some()
    }

    /// Is the pointer over something that reacts to nothing but hovering?
    pub fn over(&self, r: Rect) -> bool {
        self.is_live() && self.mouse_in(r)
    }

    /// Seconds since the first frame, for things that keep moving.
    pub fn time(&mut self) -> f32 {
        self.m.born.get_or_insert_with(Instant::now).elapsed().as_secs_f32()
    }

    fn mouse_in(&self, r: Rect) -> bool {
        self.i.mouse.is_some_and(|p| r.contains(p) && self.clips.last().is_none_or(|c| c.contains(p)))
    }

    /// Makes a rectangle react to mouse and keyboard.
    pub fn touch(&mut self, id: Id, r: Rect) -> Touch {
        self.m.controls.push(r);
        if !self.is_live() {
            return Touch::default();
        }
        self.m.order.push(id);
        // A control inside another one is made after it, so at the moment of the press the later
        // one takes over: a button in a row gets the click, not the row around it.
        let free = self.m.active.is_none_or(|a| a == id) || self.i.pressed;
        let hover = self.mouse_in(r) && free;
        if hover && self.i.pressed {
            self.m.active = Some(id);
            self.m.focus = Some(id);
            self.m.keyboard = false;
        }
        let held = self.m.active == Some(id);
        let mut click = held && self.i.released && hover;
        let focus = self.m.focus == Some(id) && self.m.keyboard;
        if focus && (self.take_key(Key::Enter) || self.take_key(Key::Space)) {
            click = true;
        }
        Touch { hover, held: held && hover, click, alt: hover && self.i.right, focus }
    }

    fn focus_ring(&mut self, r: Rect, radius: f32, on: bool) {
        if on {
            let c = self.t.accent;
            self.g.stroke(r.inset(-3.0), radius + 3.0, c, 2.0);
        }
    }

    // ---- text and shapes -------------------------------------------------------------

    pub fn text(&mut self, s: &str, font: Font, r: Rect, color: Color) -> f32 {
        self.g.text(s, font, r, color, Align::Left)
    }
    pub fn text_right(&mut self, s: &str, font: Font, r: Rect, color: Color) -> f32 {
        self.g.text(s, font, r, color, Align::Right)
    }
    pub fn text_mid(&mut self, s: &str, font: Font, r: Rect, color: Color) -> f32 {
        self.g.text(s, font, r, color, Align::Center)
    }
    pub fn icon(&mut self, i: Icon, r: Rect, size: f32, color: Color) {
        let (x, y) = r.center();
        self.g.icon(i, x, y, size, color, size * 0.078);
    }

    pub fn card(&mut self, r: Rect) {
        let (s, l, h) = (self.t.surface, self.t.line, self.g.hair());
        self.g.fill(r, 16.0, s);
        self.g.stroke(r, 16.0, l, h);
    }

    pub fn tone(&self, t: Tone) -> (Color, Color) {
        match t {
            Tone::Plain => (self.t.muted, self.t.sunken),
            Tone::Accent => (self.t.accent, self.t.accent_soft),
            Tone::Warn => (self.t.warn, self.t.warn_soft),
            Tone::Danger => (self.t.danger, self.t.danger_soft),
            Tone::Info => (self.t.info, self.t.info_soft),
        }
    }

    /// Icon on a soft round tile.
    pub fn badge(&mut self, i: Icon, r: Rect, tone: Tone) {
        let (fg, bg) = self.tone(tone);
        self.g.fill(r, r.w * 0.3, bg);
        self.icon(i, r, r.w * 0.56, fg);
    }

    /// Small label on a tinted background. Returns its width.
    pub fn chip(&mut self, x: f32, mid: f32, s: &str, tone: Tone) -> f32 {
        let (fg, bg) = self.tone(tone);
        let w = self.g.width(s, Font::Tiny) + 16.0;
        let r = Rect::new(x, mid - 10.0, w, 20.0);
        self.g.fill(r, 10.0, bg);
        self.text_mid(s, Font::Tiny, r, fg);
        w
    }

    /// Horizontal gauge; turns warm as it fills when `alert` is set.
    pub fn meter(&mut self, id: Id, r: Rect, share: f32, alert: bool) {
        let v = self.anim_from(id, 0.0, share.clamp(0.0, 1.0), 9.0);
        let (fill, track) = if alert && share >= 0.92 {
            (self.t.danger, self.t.danger_soft)
        } else if alert && share >= 0.8 {
            (self.t.warn, self.t.warn_soft)
        } else {
            (self.t.accent, self.t.track)
        };
        self.g.fill(r, r.h / 2.0, track);
        if v > 0.0 {
            self.g.fill(Rect { w: (r.w * v).max(r.h), ..r }, r.h / 2.0, fill);
        }
    }

    // ---- controls --------------------------------------------------------------------

    pub fn button_width(&mut self, label: &str, icon: Option<Icon>) -> f32 {
        self.g.width(label, Font::Strong) + if icon.is_some() { 58.0 } else { 36.0 }
    }

    pub fn button(&mut self, id: Id, r: Rect, label: &str, icon: Option<Icon>, kind: Kind) -> bool {
        self.button_if(id, r, label, icon, kind, true)
    }

    pub fn button_if(&mut self, id: Id, r: Rect, label: &str, icon: Option<Icon>, kind: Kind, on: bool) -> bool {
        let q = if on { self.touch(id, r) } else { Touch::default() };
        let h = self.anim(id ^ 1, if q.hover { 1.0 } else { 0.0 }, 22.0);
        let p = self.anim(id ^ 2, if q.held { 1.0 } else { 0.0 }, 30.0);
        let t = self.t;
        let (bg, fg) = match kind {
            Kind::Primary => (t.accent.mix(t.accent_hover, h), t.on_accent),
            Kind::Soft => (t.accent_soft.mix(t.accent, h * 0.12), t.accent),
            Kind::Quiet => (t.sunken.mix(t.line, h * 0.8), t.text),
            Kind::Danger => (t.danger_soft.mix(t.danger, h * 0.14), t.danger),
        };
        let dim = if on { 1.0 } else { 0.45 };
        let b = r.inset(p * 1.0);
        let radius = (b.h * 0.3).min(12.0);
        self.g.fill(b, radius, bg.alpha(dim));
        let fg = fg.alpha(dim);
        let w = self.g.width(label, Font::Strong);
        match icon {
            Some(i) => {
                let mut c = b.middle(w + 24.0, b.h);
                let at = c.left(18.0);
                self.icon(i, at, 18.0, fg);
                c.left(6.0);
                self.text(label, Font::Strong, Rect { w: c.w + 4.0, ..c }, fg);
            }
            None => {
                self.text_mid(label, Font::Strong, b, fg);
            }
        }
        self.focus_ring(r, radius, q.focus);
        q.click
    }

    pub fn icon_button(&mut self, id: Id, r: Rect, icon: Icon, tip: &str, tone: Tone) -> bool {
        let q = self.touch(id, r);
        let h = self.anim(id ^ 1, if q.hover { 1.0 } else { 0.0 }, 22.0);
        let (fg, bg) = self.tone(tone);
        let bg = if tone == Tone::Plain { self.t.line } else { bg };
        self.g.fill(r, 9.0, bg.alpha(h));
        let c = if tone == Tone::Plain { self.t.muted.mix(self.t.text, h) } else { fg };
        self.icon(icon, r, 18.0, c);
        self.focus_ring(r, 9.0, q.focus);
        self.hint(id, r, q.hover, tip);
        q.click
    }

    pub fn toggle(&mut self, id: Id, r: Rect, on: bool) -> bool {
        let q = self.touch(id, r);
        self.draw_toggle(id, r, on, q.hover);
        self.focus_ring(r, r.h / 2.0, q.focus);
        q.click
    }

    pub fn draw_toggle(&mut self, id: Id, r: Rect, on: bool, hover: bool) {
        let v = self.anim(id ^ 3, if on { 1.0 } else { 0.0 }, 20.0);
        let h = self.anim(id ^ 1, if hover { 1.0 } else { 0.0 }, 22.0);
        let off = self.t.faint.alpha(0.55 + 0.2 * h);
        let bg = off.mix(self.t.accent, v);
        self.g.fill(r, r.h / 2.0, bg);
        let k = r.h - 6.0;
        let x = r.x + 3.0 + (r.w - 6.0 - k) * v;
        self.g.fill(Rect::new(x, r.y + 3.0, k, k), k / 2.0, Color::WHITE);
    }

    /// Track with a knob; `share` is 0 to 1. Returns the new place while it moves. `tint`
    /// colours the part that is passed.
    pub fn slider(&mut self, id: Id, r: Rect, share: f32, tint: Color) -> Option<f32> {
        const KNOB: f32 = 8.0;
        let q = self.touch(id, r);
        let line = r.pad(KNOB, 0.0).band(6.0);
        let held = self.is_live() && self.m.active == Some(id);
        let mut to = None;
        if let (true, Some((x, _))) = (held, self.i.mouse) {
            to = Some(((x - line.x) / line.w.max(1.0)).clamp(0.0, 1.0));
        } else if q.focus {
            let step = self.take_key(Key::Right) as i32 - self.take_key(Key::Left) as i32;
            to = (step != 0).then(|| (share + step as f32 * 0.05).clamp(0.0, 1.0));
        }
        let to = to.filter(|t| (t - share).abs() > 1e-4);
        let at = to.unwrap_or(share);
        let grown = self.anim(
            id ^ 1,
            if held {
                1.5
            } else if q.hover {
                1.0
            } else {
                0.0
            },
            22.0,
        );
        let (track, edge) = (self.t.track, self.t.line);
        self.g.fill(line, 3.0, track);
        self.g.fill(Rect { w: (line.w * at).max(6.0), ..line }, 3.0, tint);
        let (x, y) = (line.x + line.w * at, line.y + 3.0);
        self.g.dot(x, y, KNOB + grown + 0.8, edge);
        self.g.dot(x, y, KNOB + grown, Color::WHITE);
        self.g.dot(x, y, 3.0, tint);
        self.focus_ring(r.band(22.0), 11.0, q.focus);
        to
    }

    pub fn tick(&mut self, id: Id, r: Rect, state: Tick) -> bool {
        let q = self.touch(id, r.inset(-6.0));
        self.draw_tick(id, r, state, q.hover);
        self.focus_ring(r, 6.0, q.focus);
        q.click
    }

    pub fn draw_tick(&mut self, id: Id, r: Rect, state: Tick, hover: bool) {
        let v = self.anim(id ^ 3, if state == Tick::Off { 0.0 } else { 1.0 }, 26.0);
        let edge = self.t.faint.alpha(if hover { 1.0 } else { 0.6 }).mix(self.t.accent, v);
        let fill = self.t.accent.alpha(v);
        self.g.fill(r, 6.0, fill);
        self.g.stroke(r, 6.0, edge, 1.4);
        if v > 0.02 {
            let i = if state == Tick::Some { Icon::Dash } else { Icon::Check };
            let (x, y) = r.center();
            let c = self.t.on_accent.alpha(v);
            self.g.icon(i, x, y, r.w * 0.86, c, 2.0);
        }
    }

    /// Choice between a few labels. Returns the picked index when it changes.
    pub fn segments(&mut self, id: Id, r: Rect, labels: &[String], at: usize) -> Option<usize> {
        let mut widths: Vec<f32> = labels.iter().map(|l| self.g.width(l, Font::Strong) + 28.0).collect();
        let spare = (r.w - 6.0 - widths.iter().sum::<f32>()) / labels.len() as f32;
        widths.iter_mut().for_each(|w| *w += spare);
        let (sunken, surface, line, hair) = (self.t.sunken.mix(self.t.line, 0.45), self.t.surface, self.t.line, self.g.hair());
        self.g.fill(r, 11.0, sunken);
        let x0: f32 = widths[..at.min(labels.len())].iter().sum::<f32>();
        let x = self.anim(id ^ 5, x0, 20.0);
        let w = self.anim(id ^ 6, widths[at.min(labels.len() - 1)], 20.0);
        let pill = Rect::new(r.x + 3.0 + x, r.y + 3.0, w, r.h - 6.0);
        self.g.fill(pill, 8.5, if self.t.dark { self.t.line.mix(self.t.text, 0.08) } else { surface });
        if !self.t.dark {
            self.g.stroke(pill, 8.5, line, hair);
        }
        let mut picked = None;
        let mut x = r.x + 3.0;
        for (k, l) in labels.iter().enumerate() {
            let b = Rect::new(x, r.y + 3.0, widths[k], r.h - 6.0);
            x += widths[k];
            let q = self.touch(id ^ (100 + k as u64), b);
            let on = self.anim(
                id ^ (200 + k as u64),
                if k == at {
                    1.0
                } else if q.hover {
                    0.6
                } else {
                    0.0
                },
                22.0,
            );
            let c = self.t.muted.mix(self.t.text, on);
            self.text_mid(l, Font::Strong, b, c);
            self.focus_ring(b, 8.5, q.focus);
            if q.click && k != at {
                picked = Some(k);
            }
        }
        picked
    }

    /// Value that opens a list of choices. Returns its width and what was picked.
    pub fn select(&mut self, id: Id, x: f32, mid: f32, value: &str, names: &[String], at: Option<usize>) -> (f32, Option<usize>) {
        let w = self.g.width(value, Font::Strong) + 36.0;
        let r = Rect::new(x, mid - 15.0, w, 30.0);
        let q = self.touch(id, r);
        let h = self.anim(id ^ 1, if q.hover { 1.0 } else { 0.0 }, 22.0);
        let (bg, text, muted) = (self.t.sunken.mix(self.t.line, 0.45 + 0.4 * h), self.t.text, self.t.muted);
        self.g.fill(r, 9.0, bg);
        let mut c = r.pad(11.0, 0.0);
        let down = c.tail(12.0);
        self.text(value, Font::Strong, Rect { w: c.w + 4.0, ..c }, text);
        self.icon(Icon::Down, down, 13.0, muted);
        self.focus_ring(r, 9.0, q.focus);
        if q.click {
            let items = names
                .iter()
                .enumerate()
                .map(|(i, n)| MenuItem { icon: (Some(i) == at).then_some(Icon::Check), label: n.clone(), danger: false })
                .collect();
            self.open_menu(id, r, items);
        }
        (w, self.picked(id))
    }

    pub fn segments_width(&mut self, labels: &[String]) -> f32 {
        labels.iter().map(|l| self.g.width(l, Font::Strong) + 28.0).sum::<f32>() + 6.0
    }

    /// Hover wash behind a list row.
    pub fn row(&mut self, id: Id, r: Rect) -> Touch {
        let q = self.touch(id, r);
        self.row_wash(id, r, q);
        q
    }

    /// Same look for rows that hold controls but do nothing themselves.
    pub fn row_hover(&mut self, id: Id, r: Rect) -> bool {
        let hover = self.is_live() && self.mouse_in(r);
        self.row_wash(id, r, Touch { hover, ..Default::default() });
        hover
    }

    fn row_wash(&mut self, id: Id, r: Rect, q: Touch) {
        let h = self.anim(id ^ 1, if q.hover { 1.0 } else { 0.0 }, 26.0);
        if h > 0.0 {
            let c = self.t.sunken.mix(self.t.line, if q.held { 0.6 } else { 0.0 });
            self.g.fill(r, 10.0, c.alpha(h));
        }
        self.focus_ring(r.inset(3.0), 8.0, q.focus);
    }

    /// Search field that takes whatever is typed on the page.
    pub fn search(&mut self, id: Id, r: Rect, value: &mut String, hint: &str) {
        if self.is_live() {
            for c in std::mem::take(&mut self.i.text).chars() {
                if c == '\u{8}' {
                    value.pop();
                } else if !(value.is_empty() && c == ' ') && value.chars().count() < 60 {
                    value.push(c);
                }
            }
            if !value.is_empty() && self.take_key(Key::Escape) {
                value.clear();
            }
        }
        let (bg, line, hair) = (self.t.surface, self.t.line, self.g.hair());
        self.g.fill(r, 11.0, bg);
        let edge = if value.is_empty() { line } else { self.t.accent };
        self.g.stroke(r, 11.0, edge, hair);
        let mut c = r.pad(10.0, 0.0);
        let at = c.left(18.0);
        let quiet = self.t.faint;
        self.icon(Icon::Search, at, 17.0, quiet);
        c.left(8.0);
        if value.is_empty() {
            self.text(hint, Font::Body, c, quiet);
            return;
        }
        let x = c.tail(20.0);
        let color = self.t.text;
        let w = self.text(value, Font::Body, c, color).min(c.w);
        let accent = self.t.accent;
        self.g.fill(Rect::new(c.x + w + 1.0, r.y + 9.0, 1.4, r.h - 18.0), 0.0, accent);
        if self.icon_button(id ^ 9, x.middle(22.0, 22.0), Icon::Close, "", Tone::Plain) {
            value.clear();
        }
    }

    // ---- scrolling -------------------------------------------------------------------

    /// Starts a scrolling view. Take strips from the result, then hand it to `scroll_end`.
    pub fn scroll(&mut self, id: Id, view: Rect) -> Flow {
        let live = self.is_live();
        let over = live && self.mouse_in(view);
        let page = view.h * 0.85;
        let mut by = 0.0;
        if over && self.i.wheel != 0.0 {
            by -= self.i.wheel * 84.0;
            self.i.wheel = 0.0;
        }
        if live {
            for k in &self.i.keys {
                by += match k {
                    Key::Down => 56.0,
                    Key::Up => -56.0,
                    Key::PageDown => page,
                    Key::PageUp => -page,
                    Key::Home => -1e9,
                    Key::End => 1e9,
                    _ => 0.0,
                };
            }
        }
        let dt = self.dt;
        let still = self.m.still;
        let s = self.m.scrolls.entry(id).or_default();
        let most = (s.size - view.h).max(0.0);
        s.to = (s.to + by).clamp(0.0, most);
        let gap = s.to - s.now;
        if gap.abs() < 0.4 || still || s.grab.is_some() {
            s.now = s.to;
        } else {
            s.now += gap * (1.0 - (-dt * 22.0).exp());
            self.moving = true;
        }
        s.now = s.now.clamp(0.0, most);
        let y = view.y - self.g.snap(s.now);
        let r = self.clips.last().map_or(view, |c| c.overlap(view));
        self.clips.push(r);
        self.g.clip(view);
        Flow { id, view, top: y, y }
    }

    pub fn scroll_end(&mut self, f: Flow) {
        let (id, view) = (f.id, f.view);
        let content = f.y - f.top;
        self.g.unclip();
        self.clips.pop();
        let s = self.m.scrolls.entry(id).or_default();
        if (s.size - content).abs() > 0.5 {
            s.size = content;
            self.moving = true;
        }
        let s = *s;
        if content <= view.h + 1.0 {
            return;
        }
        let most = content - view.h;
        let track = Rect::new(view.right() - 10.0, view.y + 2.0, 10.0, view.h - 4.0);
        let len = (track.h * view.h / content).max(36.0);
        let top = track.y + (track.h - len) * (s.now / most).min(1.0);
        let thumb = Rect::new(track.x, top, track.w, len);
        let live = self.is_live();
        let mouse = self.i.mouse;
        let over = live && mouse.is_some_and(|p| track.contains(p));
        let near = live && mouse.is_some_and(|p| view.contains(p));
        self.m.controls.push(track);
        if over && self.i.pressed && self.m.active.is_none() {
            let y = mouse.unwrap().1;
            let grab = if thumb.contains(mouse.unwrap()) { y - top } else { len / 2.0 };
            self.m.active = Some(id);
            if let Some(s) = self.m.scrolls.get_mut(&id) {
                s.grab = Some(grab);
            }
        }
        let held = self.m.active == Some(id);
        if let (true, Some(p), Some(s)) = (held, mouse, self.m.scrolls.get_mut(&id)) {
            if let Some(g) = s.grab {
                s.to = ((p.1 - g - track.y) / (track.h - len).max(1.0) * most).clamp(0.0, most);
                s.now = s.to;
                self.moving |= !self.i.released;
            }
        }
        if self.i.released || !held {
            if let Some(s) = self.m.scrolls.get_mut(&id) {
                s.grab = None;
            }
        }
        let shown = self.anim(
            id ^ 7,
            if held {
                1.0
            } else if over {
                0.8
            } else if near {
                0.5
            } else {
                0.25
            },
            12.0,
        );
        let wide = self.anim(id ^ 8, if held || over { 6.0 } else { 3.0 }, 20.0);
        let c = self.t.faint.alpha(shown * 0.8);
        self.g.fill(Rect::new(track.right() - wide - 2.0, top, wide, len), wide / 2.0, c);
    }

    pub fn scroll_to_top(&mut self, id: Id) {
        self.m.scrolls.remove(&id);
    }

    // ---- hints and menus -------------------------------------------------------------

    /// Shows a short explanation once the mouse rests on something.
    pub fn hint(&mut self, id: Id, r: Rect, hover: bool, text: &str) {
        if text.is_empty() {
            return;
        }
        if hover {
            let since = match self.m.hover_since {
                Some((i, t)) if i == id => t,
                _ => {
                    let t = Instant::now();
                    self.m.hover_since = Some((id, t));
                    t
                }
            };
            let ms = since.elapsed().as_millis() as u32;
            if ms >= 420 {
                self.tip = Some((r, text.to_owned()));
            } else {
                self.wake_in(420 - ms);
            }
        } else if self.m.hover_since.is_some_and(|h| h.0 == id) {
            self.m.hover_since = None;
        }
    }

    /// Shows a reading above a point, on top of everything else.
    pub fn note(&mut self, x: f32, y: f32, text: &str) {
        self.note = Some((x, y, text.to_owned()));
    }

    fn draw_tip(&mut self) {
        if let Some((x, y, s)) = self.note.take() {
            let w = self.g.width(&s, Font::Small) + 20.0;
            let r = Rect::new((x - w / 2.0).clamp(8.0, self.area.w - w - 8.0), (y - 28.0).max(4.0), w, 28.0);
            self.bubble(r, &s);
        }
        let Some((at, s)) = self.tip.take() else { return };
        let w = (self.g.width(&s, Font::Small) + 20.0).min(self.area.w - 16.0);
        let x = (at.center().0 - w / 2.0).clamp(8.0, self.area.w - w - 8.0);
        let below = at.bottom() + 6.0;
        let y = if below + 28.0 > self.area.h - 4.0 { at.y - 34.0 } else { below };
        self.bubble(Rect::new(x, y, w, 28.0), &s);
    }

    fn bubble(&mut self, r: Rect, s: &str) {
        let (bg, fg) = if self.t.dark { (self.t.line.mix(self.t.text, 0.12), self.t.text) } else { (self.t.text, self.t.surface) };
        self.g.fill(r, 8.0, bg);
        self.text_mid(s, Font::Small, r.pad(6.0, 0.0), fg);
    }

    pub fn open_menu(&mut self, owner: Id, at: Rect, items: Vec<MenuItem>) {
        self.m.menu = Some(Menu { owner, at, items, fresh: true });
        self.moving = true;
    }

    /// The entry picked from a menu this owner opened.
    pub fn picked(&mut self, owner: Id) -> Option<usize> {
        match self.m.chosen {
            Some((o, i)) if o == owner => {
                self.m.chosen = None;
                Some(i)
            }
            _ => None,
        }
    }

    fn draw_menu(&mut self) {
        let Some(menu) = self.m.menu.take() else { return };
        self.layer = LAYER_MENU;
        self.enabled = true;
        self.clips.clear();
        self.block_below(LAYER_MENU);
        let row = 34.0;
        let mut w: f32 = 120.0;
        for i in &menu.items {
            w = w.max(self.g.width(&i.label, Font::Body) + 66.0);
        }
        let h = menu.items.len() as f32 * row + 12.0;
        // From a button it lines up with the button's right edge, above it when there is no room
        // below; from the pointer it opens rightwards and moves up no more than it has to.
        let (at, floor) = (menu.at, (self.area.h - h - 8.0).max(8.0));
        let (x, y) = if at.w == 0.0 {
            (at.x + 1.0, at.y)
        } else if at.bottom() + 4.0 > floor && at.y - h - 4.0 >= 8.0 {
            (at.right() - w, at.y - h - 4.0)
        } else {
            (at.right() - w, at.bottom() + 4.0)
        };
        let (x, y) = (x.min(self.area.w - w - 8.0).max(8.0), y.min(floor));
        let show = self.anim_from(menu.owner ^ 0x3E, 0.0, 1.0, 24.0);
        let r = Rect::new(x, y - 6.0 * (1.0 - show), w, h);
        let (bg, line, hair) = (self.t.surface.mix(self.t.text, if self.t.dark { 0.04 } else { 0.0 }), self.t.line, self.g.hair());
        for k in 1..=4 {
            // A few faint outlines read as a soft shadow without any blur.
            let k = k as f32;
            self.g.fill(r.inset(-k).shift(0.0, k * 0.8), 12.0 + k, Color::hex(0).alpha(0.022 * show));
        }
        let before = self.g.fade;
        self.g.fade = before * show;
        self.g.fill(r, 12.0, bg);
        self.g.stroke(r, 12.0, line, hair);
        let mut inner = r.inset(6.0);
        let mut done = false;
        for (k, i) in menu.items.iter().enumerate() {
            let b = inner.top(row);
            let me = menu.owner ^ (0x700 + k as u64);
            let q = self.row(me, b);
            let fg = if i.danger { self.t.danger } else { self.t.text };
            let mut c = b.pad(10.0, 0.0);
            let at = c.left(18.0);
            let ic = if i.danger { fg } else { self.t.muted };
            if let Some(k) = i.icon {
                self.icon(k, at, 17.0, ic);
            }
            c.left(10.0);
            self.text(&i.label, Font::Body, c, fg);
            if q.click {
                self.m.chosen = Some((menu.owner, k));
                done = true;
            }
        }
        self.g.fade = before;
        let outside = self.i.pressed && !self.i.mouse.is_some_and(|p| r.contains(p)) && !menu.fresh;
        if done || outside || self.take_key(Key::Escape) {
            self.m.next_top = 0;
            self.moving = true;
        } else {
            self.m.menu = Some(Menu { fresh: false, ..menu });
        }
    }

    pub fn close_menu(&mut self) {
        self.m.menu = None;
    }

    /// App or file picture; a letter stands in until it has loaded.
    pub fn picture(&mut self, key: &str, name: &str, r: Rect) {
        let px = (r.w * self.g.scale).round() as u32;
        let full = format!("{px}|{key}");
        if self.g.image(&full, r) {
            return;
        }
        if !key.is_empty() && !self.m.asked.contains(&full) {
            self.m.asked.insert(full.clone());
            self.m.want.push(full);
        }
        let (bg, fg) = (self.t.sunken.mix(self.t.line, 0.5), self.t.muted);
        self.g.fill(r, r.w * 0.26, bg);
        let first: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        self.text_mid(&first, Font::SmallStrong, r, fg);
    }
}
