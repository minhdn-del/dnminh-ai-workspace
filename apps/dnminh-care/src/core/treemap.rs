//! Rectangles whose areas follow a list of values, each as close to a square as it can be.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tile {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Longest side divided by the shortest, for the worst tile of a row along `side`.
fn worst(row: &[f64], sum: f64, side: f64) -> f64 {
    let (lo, hi) = row.iter().fold((f64::MAX, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
    let (s2, side2) = (sum * sum, side * side);
    (side2 * hi / s2).max(s2 / (side2 * lo))
}

/// Fills `at` with one tile per value. Values come largest first and must not be negative.
pub fn tiles(values: &[u64], at: Tile) -> Vec<Tile> {
    let mut out = vec![Tile { x: at.x, y: at.y, ..Default::default() }; values.len()];
    let total: f64 = values.iter().map(|v| *v as f64).sum();
    if total <= 0.0 || at.w <= 0.0 || at.h <= 0.0 {
        return out;
    }
    let area: Vec<f64> = values.iter().map(|v| *v as f64 * at.w as f64 * at.h as f64 / total).collect();
    let (mut x, mut y, mut w, mut h) = (at.x as f64, at.y as f64, at.w as f64, at.h as f64);
    let mut i = 0;
    while i < area.len() && area[i] > 0.0 {
        let side = w.min(h).max(1e-6);
        // Take more tiles into this row for as long as that makes them squarer.
        let mut n = i + 1;
        let mut sum = area[i];
        while n < area.len() && area[n] > 0.0 && worst(&area[i..=n], sum + area[n], side) <= worst(&area[i..n], sum, side) {
            sum += area[n];
            n += 1;
        }
        let thick = sum / side;
        let mut along = 0.0;
        for k in i..n {
            let len = area[k] / thick;
            out[k] = if w <= h {
                Tile { x: (x + along) as f32, y: y as f32, w: len as f32, h: thick as f32 }
            } else {
                Tile { x: x as f32, y: (y + along) as f32, w: thick as f32, h: len as f32 }
            };
            along += len;
        }
        if w <= h {
            y += thick;
            h -= thick;
        } else {
            x += thick;
            w -= thick;
        }
        i = n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Tile = Tile { x: 10.0, y: 20.0, w: 600.0, h: 400.0 };

    #[test]
    fn areas_follow_values_and_nothing_overlaps() {
        let v = [600, 600, 400, 300, 200, 200, 100, 7, 1];
        let t = tiles(&v, AT);
        let unit = 600.0 * 400.0 / v.iter().sum::<u64>() as f32;
        for (v, t) in v.iter().zip(&t) {
            assert!((t.w * t.h - *v as f32 * unit).abs() < 1.0, "{v}: {t:?}");
            assert!(t.x >= 9.99 && t.y >= 19.99 && t.x + t.w <= 610.01 && t.y + t.h <= 420.01, "{t:?}");
        }
        for (i, a) in t.iter().enumerate() {
            for b in &t[i + 1..] {
                let apart = a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y + 0.01 || b.y + b.h <= a.y + 0.01;
                assert!(apart, "{a:?} {b:?}");
            }
        }
        // The large ones stay close to square.
        assert!(t[..5].iter().all(|t| t.w.max(t.h) / t.w.min(t.h) < 2.6), "{t:?}");
    }

    #[test]
    fn odd_input_is_harmless() {
        assert!(tiles(&[], AT).is_empty());
        assert_eq!(tiles(&[0, 0], AT).len(), 2);
        assert_eq!(tiles(&[5], AT), [AT]);
        assert_eq!(tiles(&[5, 0], AT)[0], AT);
        assert_eq!(tiles(&[1, 1], Tile { w: 0.0, ..AT }).len(), 2);
    }
}
