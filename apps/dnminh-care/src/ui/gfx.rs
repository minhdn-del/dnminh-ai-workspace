//! Drawing with Direct2D and DirectWrite. Everything takes device-independent pixels.

use super::icons::Icon;
use super::path::{self, Seg};
use super::theme::{Color, Rect};
use crate::sys::{icons::Pixels, wide, W};
use std::collections::HashMap;
use windows::core::{w, Result, BOOL};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Font {
    /// The one large figure of a page.
    Hero,
    /// Figures on tiles.
    Big,
    Title,
    Head,
    Body,
    Strong,
    Small,
    SmallStrong,
    Tiny,
}

impl Font {
    /// (size, weight, is display cut)
    fn spec(self) -> (f32, i32, bool) {
        match self {
            Font::Hero => (50.0, 600, true),
            Font::Big => (26.0, 600, true),
            Font::Title => (22.0, 600, true),
            Font::Head => (15.0, 600, false),
            Font::Body => (14.0, 400, false),
            Font::Strong => (14.0, 600, false),
            Font::Small => (12.5, 400, false),
            Font::SmallStrong => (12.5, 600, false),
            Font::Tiny => (11.0, 600, false),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct Layout {
    it: IDWriteTextLayout,
    w: f32,
    h: f32,
    /// From the top of the line to the baseline.
    base: f32,
    used: u32,
}

struct Target {
    rt: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    images: HashMap<String, (ID2D1Bitmap, u32)>,
}

pub struct Gfx {
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    round: ID2D1StrokeStyle,
    target: Option<Target>,
    formats: HashMap<(Font, Align), IDWriteTextFormat>,
    layouts: HashMap<(u64, Font, Align, i32), Layout>,
    shapes: HashMap<Icon, ID2D1PathGeometry>,
    families: [&'static str; 2],
    frame: u32,
    pub scale: f32,
    /// Multiplies the opacity of everything drawn; used for page transitions.
    pub fade: f32,
}

fn c(v: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: v.r, g: v.g, b: v.b, a: v.a }
}
fn f(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}
fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

pub fn hash(s: &str) -> u64 {
    xxhash_rust::xxh3::xxh3_64(s.as_bytes())
}

impl Gfx {
    pub fn new() -> Result<Gfx> {
        // SAFETY: factories are created on, and only used from, the interface thread.
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let round = d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;
            let mut fonts = None;
            dw.GetSystemFontCollection(&mut fonts, false)?;
            let has = |name: &str| {
                let (mut i, mut yes) = (0, BOOL(0));
                fonts.as_ref().is_some_and(|f| f.FindFamilyName(W::new(name).p(), &mut i, &mut yes).is_ok()) && yes.as_bool()
            };
            let pick = |names: &[&'static str]| names.iter().copied().find(|n| has(n)).unwrap_or("Segoe UI");
            Ok(Gfx {
                families: [
                    pick(&["Segoe UI Variable Text", "Segoe UI", "Inter"]),
                    pick(&["Segoe UI Variable Display", "Segoe UI", "Inter"]),
                ],
                d2d,
                dw,
                round,
                target: None,
                formats: HashMap::new(),
                layouts: HashMap::new(),
                shapes: HashMap::new(),
                frame: 0,
                scale: 1.0,
                fade: 1.0,
            })
        }
    }

    /// Prepares the window surface. Software rendering keeps the graphics driver, and its
    /// tens of megabytes, out of this process.
    pub fn begin(&mut self, hwnd: HWND, width: u32, height: u32, clear: Color) -> Result<()> {
        let size = D2D_SIZE_U { width: width.max(1), height: height.max(1) };
        // SAFETY: plain Direct2D calls with valid structs.
        unsafe {
            if self.target.is_none() {
                let rt = self.d2d.CreateHwndRenderTarget(
                    &D2D1_RENDER_TARGET_PROPERTIES {
                        r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        usage: D2D1_RENDER_TARGET_USAGE_NONE,
                        minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
                    },
                    &D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd, pixelSize: size, presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY },
                )?;
                let brush = rt.CreateSolidColorBrush(&c(Color::WHITE), None)?;
                self.target = Some(Target { rt, brush, images: HashMap::new() });
            }
            let t = self.target.as_ref().unwrap();
            let now = t.rt.GetPixelSize();
            if (now.width, now.height) != (size.width, size.height) {
                t.rt.Resize(&size)?;
            }
            t.rt.SetDpi(96.0 * self.scale, 96.0 * self.scale);
            t.rt.BeginDraw();
            t.rt.SetTransform(&Matrix3x2::identity());
            t.rt.Clear(Some(&c(clear)));
        }
        self.frame = self.frame.wrapping_add(1);
        self.fade = 1.0;
        Ok(())
    }

    /// Shows the frame. Returns false when the surface was lost and must be drawn again.
    pub fn end(&mut self) -> bool {
        // SAFETY: matches BeginDraw.
        let ok = self.target.as_ref().is_none_or(|t| unsafe { t.rt.EndDraw(None, None) }.is_ok());
        if !ok {
            self.target = None;
        }
        // Text and icons not shown for a while are dropped.
        let old = self.frame.wrapping_sub(90);
        if self.layouts.len() > 400 {
            self.layouts.retain(|_, l| l.used > old);
        }
        if let Some(t) = self.target.as_mut().filter(|t| t.images.len() > 220) {
            t.images.retain(|_, i| i.1 > old);
        }
        ok
    }

    /// Gives everything back while the window is hidden.
    pub fn release(&mut self) {
        self.target = None;
        self.layouts.clear();
        self.formats.clear();
        self.shapes.clear();
    }

    /// Rounds to whole physical pixels.
    pub fn snap(&self, x: f32) -> f32 {
        (x * self.scale).round() / self.scale
    }
    pub fn hair(&self) -> f32 {
        self.scale.floor().max(1.0) / self.scale
    }

    fn paint(&self, color: Color) -> Option<&Target> {
        let t = self.target.as_ref()?;
        // SAFETY: brush belongs to this target.
        unsafe { t.brush.SetColor(&c(color.alpha(self.fade))) };
        Some(t)
    }

    pub fn fill(&self, r: Rect, radius: f32, color: Color) {
        if color.a <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let Some(t) = self.paint(color) else { return };
        let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
        // SAFETY: called between BeginDraw and EndDraw.
        unsafe {
            if radius <= 0.0 {
                t.rt.FillRectangle(&f(r), &t.brush);
            } else {
                t.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: f(r), radiusX: radius, radiusY: radius }, &t.brush);
            }
        }
    }

    pub fn stroke(&self, r: Rect, radius: f32, color: Color, width: f32) {
        let Some(t) = self.paint(color) else { return };
        let r = r.inset(width / 2.0);
        let k = (radius - width / 2.0).max(0.0);
        // SAFETY: as above.
        unsafe { t.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: f(r), radiusX: k, radiusY: k }, &t.brush, width, None) }
    }

    pub fn dot(&self, x: f32, y: f32, radius: f32, color: Color) {
        let Some(t) = self.paint(color) else { return };
        // SAFETY: as above.
        unsafe { t.rt.FillEllipse(&D2D1_ELLIPSE { point: v(x, y), radiusX: radius, radiusY: radius }, &t.brush) }
    }

    /// Thin horizontal rule on the pixel grid.
    pub fn rule(&self, x: f32, y: f32, w: f32, color: Color) {
        self.fill(Rect::new(x, self.snap(y), w, self.hair()), 0.0, color);
    }

    fn geometry(&self, segs: &[Seg], closed_fill: bool) -> Result<ID2D1PathGeometry> {
        // SAFETY: the sink is closed before the geometry is used.
        unsafe {
            let g = self.d2d.CreatePathGeometry()?;
            let s = g.Open()?;
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            let begin = if closed_fill { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
            let mut open = false;
            for p in segs {
                match *p {
                    Seg::Move(x, y) => {
                        if open {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        s.BeginFigure(v(x, y), begin);
                        open = true;
                    }
                    Seg::Line(x, y) => s.AddLine(v(x, y)),
                    Seg::Curve(k) => {
                        s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(k[0], k[1]), point2: v(k[2], k[3]), point3: v(k[4], k[5]) })
                    }
                    Seg::Close => {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
            if open {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            s.Close()?;
            Ok(g)
        }
    }

    /// Draws an icon in lines of the given weight, or filled when the weight is 0.
    pub fn icon(&mut self, i: Icon, cx: f32, cy: f32, size: f32, color: Color, weight: f32) {
        if !self.shapes.contains_key(&i) {
            let Ok(g) = self.geometry(&path::parse(i.path()), true) else { return };
            self.shapes.insert(i, g);
        }
        let g = &self.shapes[&i];
        let k = size / 24.0;
        let Some(t) = self.paint(color) else { return };
        // SAFETY: as above; the transform is put back.
        unsafe {
            t.rt.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx - size / 2.0, M32: cy - size / 2.0 });
            if weight > 0.0 {
                t.rt.DrawGeometry(g, &t.brush, weight / k, &self.round);
            } else {
                t.rt.FillGeometry(g, &t.brush, None);
            }
            t.rt.SetTransform(&Matrix3x2::identity());
        }
    }

    pub fn ring(&self, cx: f32, cy: f32, r: f32, share: f32, width: f32, color: Color) {
        self.arc(cx, cy, r, 0.0, share, width, color);
    }

    /// Part of a circle; `from` and `share` are fractions of a full turn, starting at the top.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, cx: f32, cy: f32, r: f32, from: f32, share: f32, width: f32, color: Color) {
        if share <= 0.0 {
            return;
        }
        let Ok(g) = self.geometry(&path::ring(cx, cy, r, from, share), false) else { return };
        let Some(t) = self.paint(color) else { return };
        // SAFETY: as above.
        unsafe { t.rt.DrawGeometry(&g, &t.brush, width, &self.round) }
    }

    /// A line through the points, with an optional wash below it down to `base`.
    pub fn curve(&self, pts: &[(f32, f32)], width: f32, color: Color, wash: Option<(f32, f32)>) {
        if pts.len() < 2 {
            return;
        }
        // Monotone cubic: smooth, but never above or below the measured values.
        let n = pts.len();
        let slope = |i: usize| (pts[i + 1].1 - pts[i].1) / (pts[i + 1].0 - pts[i].0).max(0.01);
        let tangent = |i: usize| {
            if i == 0 {
                slope(0)
            } else if i == n - 1 {
                slope(n - 2)
            } else {
                let (a, b) = (slope(i - 1), slope(i));
                if a * b <= 0.0 {
                    0.0
                } else {
                    2.0 * a * b / (a + b)
                }
            }
        };
        let mut segs = vec![Seg::Move(pts[0].0, pts[0].1)];
        for i in 0..n - 1 {
            let d = (pts[i + 1].0 - pts[i].0) / 3.0;
            segs.push(Seg::Curve([
                pts[i].0 + d,
                pts[i].1 + d * tangent(i),
                pts[i + 1].0 - d,
                pts[i + 1].1 - d * tangent(i + 1),
                pts[i + 1].0,
                pts[i + 1].1,
            ]));
        }
        if let Some((base, strength)) = wash {
            let mut area = segs.clone();
            area.extend([Seg::Line(pts[n - 1].0, base), Seg::Line(pts[0].0, base), Seg::Close]);
            if let (Ok(g), Some(t)) = (self.geometry(&area, true), self.paint(color.alpha(strength))) {
                // SAFETY: as above.
                unsafe { t.rt.FillGeometry(&g, &t.brush, None) }
            }
        }
        if let (Ok(g), Some(t)) = (self.geometry(&segs, false), self.paint(color)) {
            // SAFETY: as above.
            unsafe { t.rt.DrawGeometry(&g, &t.brush, width, &self.round) }
        }
    }

    fn format(&mut self, font: Font, align: Align) -> Result<IDWriteTextFormat> {
        if let Some(x) = self.formats.get(&(font, align)) {
            return Ok(x.clone());
        }
        let (size, weight, display) = font.spec();
        // SAFETY: plain DirectWrite calls.
        let t = unsafe {
            let t = self.dw.CreateTextFormat(
                W::new(self.families[display as usize]).p(),
                None,
                DWRITE_FONT_WEIGHT(weight),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("vi-VN"),
            )?;
            t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            t.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            if let Ok(dots) = self.dw.CreateEllipsisTrimmingSign(&t) {
                let _ = t.SetTrimming(
                    &DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 },
                    &dots,
                );
            }
            t
        };
        self.formats.insert((font, align), t.clone());
        Ok(t)
    }

    fn layout(&mut self, s: &str, font: Font, align: Align, width: f32) -> Option<&Layout> {
        let key = (hash(s), font, align, (width * 4.0) as i32);
        if !self.layouts.contains_key(&key) {
            let t = self.format(font, align).ok()?;
            let w = wide(s);
            // SAFETY: the string excludes its terminator.
            let l = unsafe {
                let it = self.dw.CreateTextLayout(&w[..w.len() - 1], &t, width.max(1.0), 1000.0).ok()?;
                let mut m = DWRITE_TEXT_METRICS::default();
                it.GetMetrics(&mut m).ok()?;
                let mut lines = [DWRITE_LINE_METRICS::default(); 1];
                let mut n = 0;
                let base = if it.GetLineMetrics(Some(&mut lines), &mut n).is_ok() { lines[0].baseline } else { m.height * 0.8 };
                Layout { it, w: m.width, h: m.height, base, used: 0 }
            };
            self.layouts.insert(key, l);
        }
        let l = self.layouts.get_mut(&key)?;
        l.used = self.frame;
        Some(l)
    }

    pub fn width(&mut self, s: &str, font: Font) -> f32 {
        self.layout(s, font, Align::Left, 4000.0).map_or(0.0, |l| l.w)
    }

    /// How far the baseline sits below the middle of the line; aligns text of different sizes.
    pub fn drop(&mut self, font: Font) -> f32 {
        self.layout("0", font, Align::Left, 4000.0).map_or(0.0, |l| l.base - l.h / 2.0)
    }

    /// One line, centred vertically and shortened with an ellipsis when it does not fit.
    pub fn text(&mut self, s: &str, font: Font, r: Rect, color: Color, align: Align) -> f32 {
        if s.is_empty() || r.w < 2.0 {
            return 0.0;
        }
        let Some((it, w, h)) = self.layout(s, font, align, r.w).map(|l| (l.it.clone(), l.w, l.h)) else { return 0.0 };
        let y = self.snap(r.y + (r.h - h) / 2.0);
        let Some(t) = self.paint(color) else { return 0.0 };
        // SAFETY: as above.
        unsafe { t.rt.DrawTextLayout(v(r.x, y), &it, &t.brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) }
        w
    }

    pub fn has_image(&self, key: &str) -> bool {
        self.target.as_ref().is_some_and(|t| t.images.contains_key(key))
    }

    pub fn add_image(&mut self, key: &str, p: &Pixels) {
        let frame = self.frame;
        let Some(t) = self.target.as_mut() else { return };
        if p.data.len() != (p.width * p.height * 4) as usize {
            return;
        }
        // SAFETY: the pixel buffer matches the size and pitch passed.
        let b = unsafe {
            t.rt.CreateBitmap(
                D2D_SIZE_U { width: p.width, height: p.height },
                Some(p.data.as_ptr() as *const _),
                p.width * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                },
            )
        };
        if let Ok(b) = b {
            t.images.insert(key.to_owned(), (b, frame));
        }
    }

    pub fn image(&mut self, key: &str, r: Rect) -> bool {
        let r = Rect::new(self.snap(r.x), self.snap(r.y), r.w, r.h);
        let (fade, frame) = (self.fade, self.frame);
        let Some(t) = self.target.as_mut() else { return false };
        let Some((b, used)) = t.images.get_mut(key) else { return false };
        *used = frame;
        // SAFETY: as above.
        unsafe { t.rt.DrawBitmap(&*b, Some(&f(r)), fade, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) }
        true
    }

    pub fn clip(&self, r: Rect) {
        if let Some(t) = &self.target {
            let r = Rect::new(self.snap(r.x), self.snap(r.y), r.w, r.h);
            // SAFETY: paired with `unclip`.
            unsafe { t.rt.PushAxisAlignedClip(&f(r), D2D1_ANTIALIAS_MODE_ALIASED) }
        }
    }
    pub fn unclip(&self) {
        if let Some(t) = &self.target {
            // SAFETY: paired with `clip`.
            unsafe { t.rt.PopAxisAlignedClip() }
        }
    }
}
