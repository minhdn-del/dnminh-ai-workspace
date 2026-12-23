//! Reads the small part of SVG path syntax the icons use.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Curve([f32; 6]),
    Close,
}

/// Approximates a circular or elliptical arc with cubic curves.
fn arc(from: (f32, f32), rx: f32, ry: f32, large: bool, sweep: bool, to: (f32, f32), out: &mut Vec<Seg>) {
    if rx == 0.0 || ry == 0.0 || from == to {
        out.push(Seg::Line(to.0, to.1));
        return;
    }
    // Work on a unit circle.
    let (x1, y1, x2, y2) = (from.0 / rx, from.1 / ry, to.0 / rx, to.1 / ry);
    let (dx, dy) = ((x2 - x1) / 2.0, (y2 - y1) / 2.0);
    let d2 = dx * dx + dy * dy;
    let k = if d2 >= 1.0 { 0.0 } else { ((1.0 - d2) / d2).sqrt() };
    let grow = d2.sqrt().max(1.0);
    let s = if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = ((x1 + x2) / 2.0 + s * k * -dy, (y1 + y2) / 2.0 + s * k * dx);
    let a0 = (y1 - cy).atan2(x1 - cx);
    let mut sweep_by = (y2 - cy).atan2(x2 - cx) - a0;
    let turn = std::f32::consts::TAU;
    if sweep && sweep_by < 0.0 {
        sweep_by += turn;
    } else if !sweep && sweep_by > 0.0 {
        sweep_by -= turn;
    }
    let n = (sweep_by.abs() / (turn / 4.0) - 0.001).ceil().max(1.0);
    let step = sweep_by / n;
    let h = 4.0 / 3.0 * (step / 4.0).tan();
    for i in 0..n as usize {
        let (a, b) = (a0 + step * i as f32, a0 + step * (i + 1) as f32);
        let p = |t: f32, along: f32| {
            ((cx + (t.cos() - along * t.sin()) * grow) * rx, (cy + (t.sin() + along * t.cos()) * grow) * ry)
        };
        let (c1, c2, e) = (p(a, h), p(b, -h), p(b, 0.0));
        out.push(Seg::Curve([c1.0, c1.1, c2.0, c2.1, e.0, e.1]));
    }
}

/// Points of an arc around a centre, clockwise. `from` and `share` are fractions of a turn from the top.
pub fn ring(cx: f32, cy: f32, r: f32, from: f32, share: f32) -> Vec<Seg> {
    let share = share.clamp(0.0, 1.0);
    let start = -std::f32::consts::FRAC_PI_2 + from * std::f32::consts::TAU;
    let total = share * std::f32::consts::TAU;
    let mut v = vec![Seg::Move(cx + r * start.cos(), cy + r * start.sin())];
    let n = (share * 8.0).ceil().max(1.0) as usize;
    let step = total / n as f32;
    let h = 4.0 / 3.0 * (step / 4.0).tan() * r;
    for i in 0..n {
        let (a, b) = (start + step * i as f32, start + step * (i + 1) as f32);
        v.push(Seg::Curve([
            cx + r * a.cos() - h * a.sin(),
            cy + r * a.sin() + h * a.cos(),
            cx + r * b.cos() + h * b.sin(),
            cy + r * b.sin() - h * b.cos(),
            cx + r * b.cos(),
            cy + r * b.sin(),
        ]));
    }
    v
}

pub fn parse(d: &str) -> Vec<Seg> {
    let b = d.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    let (mut at, mut start, mut cmd) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32), b' ');
    fn number(b: &[u8], i: &mut usize) -> f32 {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') {
            *i += 1;
        }
        let from = *i;
        if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
            *i += 1;
        }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'.' && !dot) {
            dot |= b[*i] == b'.';
            *i += 1;
        }
        std::str::from_utf8(&b[from..*i]).ok().and_then(|s| s.parse().ok()).unwrap_or(0.0)
    }
    while i < b.len() {
        match b[i] {
            b' ' | b',' => {
                i += 1;
                continue;
            }
            c if c.is_ascii_alphabetic() => {
                cmd = c;
                i += 1;
            }
            _ => {}
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { at } else { (0.0, 0.0) };
        let mut n = || number(b, &mut i);
        match cmd.to_ascii_uppercase() {
            b'M' => {
                at = (ox + n(), oy + n());
                start = at;
                out.push(Seg::Move(at.0, at.1));
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                at = (ox + n(), oy + n());
                out.push(Seg::Line(at.0, at.1));
            }
            b'H' => {
                at.0 = ox + n();
                out.push(Seg::Line(at.0, at.1));
            }
            b'V' => {
                at.1 = oy + n();
                out.push(Seg::Line(at.0, at.1));
            }
            b'C' => {
                let c = [ox + n(), oy + n(), ox + n(), oy + n(), ox + n(), oy + n()];
                at = (c[4], c[5]);
                out.push(Seg::Curve(c));
            }
            b'A' => {
                let (rx, ry) = (n(), n());
                n(); // rotation: the icons only use circles
                let (large, sweep) = (n() != 0.0, n() != 0.0);
                let to = (ox + n(), oy + n());
                arc(at, rx, ry, large, sweep, to, &mut out);
                at = to;
            }
            b'Z' => {
                out.push(Seg::Close);
                at = start;
            }
            _ => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::icons::Icon;
    use super::*;

    #[test]
    fn every_icon_stays_on_the_grid() {
        for i in Icon::ALL {
            let segs = parse(i.path());
            assert!(matches!(segs[0], Seg::Move(..)), "{i:?}");
            for s in segs {
                let pts: Vec<f32> = match s {
                    Seg::Move(x, y) | Seg::Line(x, y) => vec![x, y],
                    Seg::Curve(c) => c.to_vec(),
                    Seg::Close => vec![],
                };
                assert!(pts.iter().all(|v| v.is_finite() && (0.5..=23.5).contains(v)), "{i:?} {s:?}");
            }
        }
    }

    #[test]
    fn arcs_end_where_they_should() {
        let s = parse("M10 0A10 10 0 0 1 0 10");
        let Seg::Curve(c) = s[1] else { panic!() };
        assert!((c[4] - 0.0).abs() < 1e-4 && (c[5] - 10.0).abs() < 1e-4);
        // Clockwise quarter around the origin bulges outwards.
        assert!(c[0] > 9.9 && c[3] > 9.9);
        let r = ring(0.0, 0.0, 10.0, 0.0, 0.25);
        let Seg::Curve(c) = r[r.len() - 1] else { panic!() };
        assert!((c[4] - 10.0).abs() < 1e-3 && c[5].abs() < 1e-3);
    }

    #[test]
    fn numbers_may_touch() {
        assert_eq!(parse("M6 12.9A.9.9 0 1 0 6 11.1").len() > 1, true);
        assert_eq!(parse("M1.5.5-2")[0], Seg::Move(1.5, 0.5));
    }
}
