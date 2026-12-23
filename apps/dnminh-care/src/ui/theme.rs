//! Colours and measures. One accent, one warm warning, one danger; everything else is quiet.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const NONE: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const WHITE: Color = Color::hex(0xFFFFFF);

    pub const fn hex(v: u32) -> Color {
        Color {
            r: ((v >> 16) & 0xFF) as f32 / 255.0,
            g: ((v >> 8) & 0xFF) as f32 / 255.0,
            b: (v & 0xFF) as f32 / 255.0,
            a: 1.0,
        }
    }
    pub const fn alpha(self, a: f32) -> Color {
        Color { a: self.a * a, ..self }
    }
    pub fn mix(self, to: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, to.r), g: m(self.g, to.g), b: m(self.b, to.b), a: m(self.a, to.a) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color,
    /// Cards.
    pub surface: Color,
    /// Wells and hovered rows on a card.
    pub sunken: Color,
    pub line: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    /// Text on a filled accent.
    pub on_accent: Color,
    pub warn: Color,
    pub warn_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub info: Color,
    pub info_soft: Color,
    /// Unfilled part of meters and rings.
    pub track: Color,
    pub scrim: Color,
}

pub const LIGHT: Theme = Theme {
    dark: false,
    bg: Color::hex(0xF3F6F5),
    surface: Color::hex(0xFFFFFF),
    sunken: Color::hex(0xF5F8F7),
    line: Color::hex(0xE3E9E6),
    text: Color::hex(0x16201D),
    muted: Color::hex(0x58665F),
    faint: Color::hex(0x7E8C86),
    accent: Color::hex(0x0F836B),
    accent_hover: Color::hex(0x0C735E),
    accent_soft: Color::hex(0xE1F2ED),
    on_accent: Color::hex(0xFFFFFF),
    warn: Color::hex(0xB96A1E),
    warn_soft: Color::hex(0xFBF0E3),
    danger: Color::hex(0xC24A41),
    danger_soft: Color::hex(0xFBEAE8),
    info: Color::hex(0x3F73C4),
    info_soft: Color::hex(0xE8EFFA),
    track: Color::hex(0xDCEBE6),
    scrim: Color::hex(0x16201D).alpha(0.32),
};

pub const DARK: Theme = Theme {
    dark: true,
    bg: Color::hex(0x111615),
    surface: Color::hex(0x1A2120),
    sunken: Color::hex(0x212A28),
    line: Color::hex(0x29322F),
    text: Color::hex(0xE9F0ED),
    muted: Color::hex(0xA3B1AB),
    faint: Color::hex(0x7C8B85),
    accent: Color::hex(0x36AE8F),
    accent_hover: Color::hex(0x43BD9D),
    accent_soft: Color::hex(0x1A342D),
    on_accent: Color::hex(0x04201A),
    warn: Color::hex(0xD9974A),
    warn_soft: Color::hex(0x362A1B),
    danger: Color::hex(0xE57C6E),
    danger_soft: Color::hex(0x3A2422),
    info: Color::hex(0x7BA3E6),
    info_soft: Color::hex(0x1F2A3B),
    track: Color::hex(0x24352F),
    scrim: Color::hex(0x000000).alpha(0.5),
};

/// Point and size in device-independent pixels.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Layout works by cutting pieces off a rectangle.
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.right() && p.1 >= self.y && p.1 < self.bottom()
    }
    pub fn inset(self, d: f32) -> Rect {
        self.pad(d, d)
    }
    pub fn pad(self, dx: f32, dy: f32) -> Rect {
        Rect { x: self.x + dx, y: self.y + dy, w: (self.w - 2.0 * dx).max(0.0), h: (self.h - 2.0 * dy).max(0.0) }
    }
    pub fn shift(self, dx: f32, dy: f32) -> Rect {
        Rect { x: self.x + dx, y: self.y + dy, ..self }
    }
    pub fn top(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        let r = Rect { h, ..*self };
        self.y += h;
        self.h -= h;
        r
    }
    pub fn end(&mut self, h: f32) -> Rect {
        let h = h.min(self.h);
        self.h -= h;
        Rect { y: self.y + self.h, h, ..*self }
    }
    pub fn left(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        let r = Rect { w, ..*self };
        self.x += w;
        self.w -= w;
        r
    }
    pub fn tail(&mut self, w: f32) -> Rect {
        let w = w.min(self.w);
        self.w -= w;
        Rect { x: self.x + self.w, w, ..*self }
    }
    pub fn skip(&mut self, h: f32) {
        self.top(h);
    }
    /// A box of the given size in the middle.
    pub fn middle(self, w: f32, h: f32) -> Rect {
        Rect::new(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h)
    }
    /// Vertically centred strip.
    pub fn band(self, h: f32) -> Rect {
        Rect { y: self.y + (self.h - h) / 2.0, h, ..self }
    }
    pub fn overlap(self, o: Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect { x, y, w: (self.right().min(o.right()) - x).max(0.0), h: (self.bottom().min(o.bottom()) - y).max(0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_add_up() {
        let mut r = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert_eq!(r.top(10.0), Rect::new(10.0, 20.0, 100.0, 10.0));
        assert_eq!(r.tail(30.0), Rect::new(80.0, 30.0, 30.0, 40.0));
        assert_eq!(r.left(20.0), Rect::new(10.0, 30.0, 20.0, 40.0));
        assert_eq!(r.end(5.0), Rect::new(30.0, 65.0, 50.0, 5.0));
        assert_eq!(r, Rect::new(30.0, 30.0, 50.0, 35.0));
        assert_eq!(r.top(999.0).h, 35.0);
        assert_eq!(r.h, 0.0);
    }

    /// WCAG contrast of text on its usual backgrounds.
    #[test]
    fn text_is_readable() {
        fn lum(c: Color) -> f32 {
            let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        }
        fn ratio(a: Color, b: Color) -> f32 {
            let (x, y) = (lum(a), lum(b));
            (x.max(y) + 0.05) / (x.min(y) + 0.05)
        }
        for t in [LIGHT, DARK] {
            for bg in [t.bg, t.surface, t.sunken] {
                assert!(ratio(t.text, bg) > 12.0);
                assert!(ratio(t.muted, bg) > 4.5, "muted {}", ratio(t.muted, bg));
                assert!(ratio(t.faint, bg) > 3.0, "faint {}", ratio(t.faint, bg));
            }
            assert!(ratio(t.on_accent, t.accent) > 4.5, "accent {}", ratio(t.on_accent, t.accent));
            for (fg, bg) in [(t.accent, t.accent_soft), (t.warn, t.warn_soft), (t.danger, t.danger_soft), (t.info, t.info_soft)] {
                assert!(ratio(fg, bg) > 3.6, "soft {}", ratio(fg, bg));
            }
        }
    }
}
