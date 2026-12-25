//! Draws the coloured folder of an area and packs it as a Windows icon file.
//!
//! Colour is what the eye finds first in a list of folders, so the shape is kept plain: a darker
//! back with a tab, a body in the area's colour and, on the area's own folder only, a small
//! white picture. Edges are put on whole pixels at every size, so the smallest ones stay sharp.

/// Sizes Explorer asks for, from a detail list to the largest tiles.
pub const SIZES: [u32; 6] = [16, 20, 24, 32, 48, 256];

/// Where the folder's edges lie at one size, in pixels.
struct Shape {
    left: f32,
    tab_top: f32,
    /// Where the tab's flat top ends and its slope begins.
    tab_end: f32,
    back_top: f32,
    body_top: f32,
    bottom: f32,
    radius: f32,
}

fn shape(size: u32) -> Shape {
    if size == 16 {
        // Tuned by hand: one pixel of margin, so as much colour as sixteen pixels allow.
        return Shape { left: 1.0, tab_top: 2.0, tab_end: 6.0, back_top: 4.0, body_top: 5.0, bottom: 14.0, radius: 1.5 };
    }
    // The drawing is 32 units wide; every edge goes to the nearest whole pixel.
    let s = size as f32 / 32.0;
    let px = |v: f32| (v * s).round();
    Shape {
        left: px(3.0),
        tab_top: px(6.0),
        tab_end: px(12.5),
        back_top: px(9.0),
        body_top: px(11.0),
        bottom: px(27.0),
        radius: (3.0 * s).max(1.5),
    }
}

/// A filled region, asked point by point.
enum Fill {
    /// x0, y0, x1, y1 and the radius of each corner: top left, top right, bottom right, bottom left.
    Round([f32; 4], [f32; 4]),
    Polygon(Vec<(f32, f32)>),
    /// A line through the points with round ends and this width.
    Stroke(Vec<(f32, f32)>, f32),
    Disc((f32, f32), f32),
}

impl Fill {
    fn holds(&self, x: f32, y: f32) -> bool {
        match self {
            Fill::Round([x0, y0, x1, y1], r) => {
                if x < *x0 || x >= *x1 || y < *y0 || y >= *y1 {
                    return false;
                }
                let corner = |cx: f32, cy: f32, r: f32| (x - cx).powi(2) + (y - cy).powi(2) <= r * r;
                if x < x0 + r[0] && y < y0 + r[0] {
                    corner(x0 + r[0], y0 + r[0], r[0])
                } else if x > x1 - r[1] && y < y0 + r[1] {
                    corner(x1 - r[1], y0 + r[1], r[1])
                } else if x > x1 - r[2] && y > y1 - r[2] {
                    corner(x1 - r[2], y1 - r[2], r[2])
                } else if x < x0 + r[3] && y > y1 - r[3] {
                    corner(x0 + r[3], y1 - r[3], r[3])
                } else {
                    true
                }
            }
            Fill::Polygon(p) => {
                let mut inside = false;
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                }
                inside
            }
            Fill::Stroke(p, w) => {
                let near = |a: (f32, f32), b: (f32, f32)| {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let len = dx * dx + dy * dy;
                    let t = if len > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
                    (x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2) <= w * w / 4.0
                };
                p.windows(2).any(|s| near(s[0], s[1])) || p.len() == 1 && near(p[0], p[0])
            }
            Fill::Disc(c, r) => (x - c.0).powi(2) + (y - c.1).powi(2) <= r * r,
        }
    }
}

/// Points along a curve drawn with two control points, as in the original drawing.
fn curve(a: (f32, f32), c1: (f32, f32), c2: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    (0..=10)
        .map(|k| {
            let t = k as f32 / 10.0;
            let u = 1.0 - t;
            let at = |p0: f32, p1: f32, p2: f32, p3: f32| u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3;
            (at(a.0, c1.0, c2.0, b.0), at(a.1, c1.1, c2.1, b.1))
        })
        .collect()
}

/// The small white picture of an area, on the 32-unit drawing. Below 32 pixels lines turn into
/// solid shapes and details are dropped: a thin outline does not survive at that size.
fn glyph(name: &str, small: bool) -> Vec<Fill> {
    let line = |p: &[(f32, f32)]| Fill::Stroke(p.to_vec(), 1.7);
    let closed = |p: &[(f32, f32)]| {
        let mut v = p.to_vec();
        v.push(p[0]);
        Fill::Stroke(v, 1.7)
    };
    match name {
        // A shipping container: a box with ribs.
        "cont" => {
            let ribs: &[f32] = if small { &[14.0, 18.0] } else { &[13.0, 16.0, 19.0] };
            let mut v = vec![closed(&[(9.5, 14.5), (22.5, 14.5), (22.5, 23.5), (9.5, 23.5)])];
            v.extend(ribs.iter().map(|&x| line(&[(x, 14.5), (x, 23.5)])));
            v
        }
        "leaf" => {
            let mut edge = curve((11.0, 24.0), (11.0, 18.0), (15.0, 14.5), (21.0, 14.5));
            edge.extend(curve((21.0, 14.5), (21.0, 20.5), (17.5, 24.0), (11.0, 24.0)));
            if small {
                vec![Fill::Polygon(edge)]
            } else {
                vec![Fill::Stroke(edge, 1.7), line(&[(11.0, 24.0), (16.0, 19.0)])]
            }
        }
        "code" => vec![line(&[(13.5, 15.5), (10.0, 19.0), (13.5, 22.5)]), line(&[(18.5, 15.5), (22.0, 19.0), (18.5, 22.5)])],
        "ai" => vec![Fill::Polygon(vec![
            (16.0, 13.5),
            (17.5, 17.5),
            (21.5, 19.0),
            (17.5, 20.5),
            (16.0, 24.5),
            (14.5, 20.5),
            (10.5, 19.0),
            (14.5, 17.5),
        ])],
        "doc" => {
            let page = [(12.0, 14.0), (17.5, 14.0), (20.0, 16.5), (20.0, 24.0), (12.0, 24.0)];
            if small {
                vec![Fill::Polygon(page.to_vec())]
            } else {
                vec![closed(&page), line(&[(14.0, 19.0), (18.0, 19.0)]), line(&[(14.0, 21.5), (18.0, 21.5)])]
            }
        }
        "down" => vec![
            line(&[(16.0, 14.0), (16.0, 20.5)]),
            line(&[(13.0, 17.8), (16.0, 20.8), (19.0, 17.8)]),
            line(&[(11.5, 24.0), (20.5, 24.0)]),
        ],
        "play" => vec![Fill::Polygon(vec![(13.5, 15.0), (20.5, 19.0), (13.5, 23.0)])],
        "me" => {
            let mut shoulders = curve((11.5, 24.0), (12.1, 21.0), (13.9, 19.8), (16.0, 19.8));
            shoulders.extend(curve((16.0, 19.8), (18.1, 19.8), (19.9, 21.0), (20.5, 24.0)));
            if small {
                vec![Fill::Disc((16.0, 16.4), 2.6), Fill::Polygon(shoulders)]
            } else {
                let head: Vec<(f32, f32)> = (0..=24)
                    .map(|k| (k as f32 * std::f32::consts::TAU / 24.0).sin_cos())
                    .map(|(s, c)| (16.0 + 2.3 * c, 16.6 + 2.3 * s))
                    .collect();
                vec![Fill::Stroke(head, 1.7), Fill::Stroke(shoulders, 1.7)]
            }
        }
        "wait" => [11.0, 16.0, 21.0].iter().map(|&x| Fill::Disc((x, 19.0), 1.7)).collect(),
        _ => Vec::new(),
    }
}

/// Moves a picture from the 32-unit drawing into the folder's body and onto the pixel grid.
fn place(fills: Vec<Fill>, size: u32, s: &Shape) -> Vec<Fill> {
    let g = (s.bottom - s.body_top) / 16.0;
    let (cx, cy) = (size as f32 / 2.0, (s.body_top + s.bottom) / 2.0);
    let sharp = size <= 48;
    // Whole pixels for the width of a line; its points then sit on pixel centres or pixel
    // edges, whichever keeps both of its sides on the grid.
    let width = if sharp { (1.7 * g).round().max(1.0) } else { 1.7 * g };
    let centre = sharp && width as u32 % 2 == 1;
    let snap = |v: f32, line: bool| {
        if !sharp {
            v
        } else if line && centre {
            v.floor() + 0.5
        } else {
            v.round()
        }
    };
    let at = |p: (f32, f32), line: bool| (snap(cx + (p.0 - 16.0) * g, line), snap(cy + (p.1 - 19.0) * g, line));
    fills
        .into_iter()
        .map(|f| match f {
            Fill::Stroke(p, _) => {
                let p: Vec<(f32, f32)> = p.into_iter().map(|q| at(q, true)).collect();
                // A slanted line one pixel wide covers no pixel fully and looks grey: give it more.
                let slanted = p.windows(2).any(|s| s[0].0 != s[1].0 && s[0].1 != s[1].1);
                Fill::Stroke(p, if sharp && slanted { width.max(1.7) } else { width })
            }
            // Curved outlines keep their true shape; only straight-edged ones gain from the grid.
            Fill::Polygon(p) if p.len() > 12 => {
                Fill::Polygon(p.into_iter().map(|q| (cx + (q.0 - 16.0) * g, cy + (q.1 - 19.0) * g)).collect())
            }
            Fill::Polygon(p) => Fill::Polygon(p.into_iter().map(|q| at(q, false)).collect()),
            Fill::Disc(c, r) => Fill::Disc(at(c, false), (r * g).max(if sharp { 1.0 } else { 0.0 })),
            other => other,
        })
        .collect()
}

/// One size of the folder as RGBA, row by row from the top. `glyph` is empty for a plain folder.
pub fn draw(size: u32, color: u32, dark: u32, glyph_name: &str) -> Vec<u8> {
    let s = shape(size);
    let right = size as f32 - s.left;
    let slope = s.back_top - s.tab_top;
    let layers: Vec<(u32, Vec<Fill>)> = vec![
        (
            dark,
            vec![
                Fill::Round([s.left, s.tab_top, s.tab_end, s.body_top + s.radius], [s.radius, 0.0, 0.0, 0.0]),
                Fill::Polygon(vec![(s.tab_end, s.tab_top), (s.tab_end + slope, s.back_top), (s.tab_end, s.back_top)]),
                Fill::Round([s.left, s.back_top, right, s.body_top + s.radius], [0.0, s.radius, 0.0, 0.0]),
            ],
        ),
        (color, vec![Fill::Round([s.left, s.body_top, right, s.bottom], [s.radius; 4])]),
        (0xff_ffff, place(glyph(glyph_name, size < 32), size, &s)),
    ];
    // Each pixel is asked at a grid of points; the share that falls inside is how much it is covered.
    let n: u32 = if size <= 48 { 8 } else { 4 };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (mut r, mut g, mut b, mut a) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for (rgb, fills) in &layers {
                if fills.is_empty() {
                    continue;
                }
                let mut hits = 0;
                for sy in 0..n {
                    for sx in 0..n {
                        let (px, py) = (x as f32 + (sx as f32 + 0.5) / n as f32, y as f32 + (sy as f32 + 0.5) / n as f32);
                        hits += fills.iter().any(|f| f.holds(px, py)) as u32;
                    }
                }
                let cover = hits as f32 / (n * n) as f32;
                let (lr, lg, lb) = ((rgb >> 16 & 255) as f32, (rgb >> 8 & 255) as f32, (rgb & 255) as f32);
                // Lay this colour over what is there, keeping colour weighted by how solid it is.
                r = lr * cover + r * (1.0 - cover);
                g = lg * cover + g * (1.0 - cover);
                b = lb * cover + b * (1.0 - cover);
                a = cover + a * (1.0 - cover);
            }
            if a > 0.0 {
                out.extend([(r / a).round() as u8, (g / a).round() as u8, (b / a).round() as u8, (a * 255.0).round() as u8]);
            } else {
                out.extend([0, 0, 0, 0]);
            }
        }
    }
    out
}

/// The whole icon file: every size, small ones as bitmaps and the largest compressed.
pub fn ico(color: u32, dark: u32, glyph_name: &str) -> Vec<u8> {
    let images: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&size| {
            let rgba = draw(size, color, dark, glyph_name);
            if size >= 64 {
                png(size, &rgba)
            } else {
                bitmap(size, &rgba)
            }
        })
        .collect();
    let mut out = Vec::new();
    out.extend([0u8, 0, 1, 0]);
    out.extend((SIZES.len() as u16).to_le_bytes());
    let mut at = 6 + 16 * SIZES.len();
    for (size, image) in SIZES.iter().zip(&images) {
        // 0 stands for 256 in the directory.
        let side = if *size >= 256 { 0 } else { *size as u8 };
        out.extend([side, side, 0, 0, 1, 0, 32, 0]);
        out.extend((image.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += image.len();
    }
    for image in images {
        out.extend(image);
    }
    out
}

/// A size as an uncompressed bitmap the way icon files hold it: colour rows from the bottom up,
/// then a one-bit mask of what is see-through.
fn bitmap(size: u32, rgba: &[u8]) -> Vec<u8> {
    let n = size as usize;
    let mut out = Vec::with_capacity(40 + n * n * 4 + n * n.div_ceil(32) * 4);
    out.extend(40u32.to_le_bytes());
    out.extend((size as i32).to_le_bytes());
    out.extend((size as i32 * 2).to_le_bytes());
    out.extend([1, 0, 32, 0]);
    out.extend([0u8; 24]);
    for y in (0..n).rev() {
        for p in rgba[y * n * 4..(y + 1) * n * 4].chunks_exact(4) {
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    let row = n.div_ceil(32) * 4;
    for y in (0..n).rev() {
        let mut bits = vec![0u8; row];
        for x in 0..n {
            if rgba[(y * n + x) * 4 + 3] == 0 {
                bits[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend(bits);
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// A PNG picture. Flat colour compresses to almost nothing, which is all this needs.
fn png(size: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = size as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * size as usize);
    for row in rgba.chunks_exact(stride) {
        raw.push(0);
        raw.extend(row);
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut chunk = |name: &[u8; 4], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = name.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc32(&body).to_be_bytes());
    };
    let mut head = Vec::new();
    head.extend(size.to_be_bytes());
    head.extend(size.to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &deflate(&raw, &[4, stride + 1]));
    chunk(b"IEND", &[]);
    out
}

/// Bits go out lowest first, as deflate wants them.
struct Bits {
    out: Vec<u8>,
    hold: u32,
    held: u32,
}

impl Bits {
    fn put(&mut self, value: u32, count: u32) {
        self.hold |= value << self.held;
        self.held += count;
        while self.held >= 8 {
            self.out.push(self.hold as u8);
            self.hold >>= 8;
            self.held -= 8;
        }
    }
    /// Codes of the fixed table are written from their highest bit.
    fn code(&mut self, value: u32, count: u32) {
        for k in (0..count).rev() {
            self.put(value >> k & 1, 1);
        }
    }
}

const LENGTHS: [(u32, u32); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
const DISTANCES: [(u32, u32); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];

/// Zlib data with the fixed code table. Repeats are only looked for at the distances given:
/// the pixel before and the row above, where a flat drawing repeats itself.
fn deflate(data: &[u8], distances: &[usize]) -> Vec<u8> {
    let mut w = Bits { out: vec![0x78, 0x01], hold: 0, held: 0 };
    w.put(1, 1);
    w.put(1, 2);
    let symbol = |w: &mut Bits, s: u32| match s {
        0..=143 => w.code(0x30 + s, 8),
        144..=255 => w.code(0x190 + s - 144, 9),
        256..=279 => w.code(s - 256, 7),
        _ => w.code(0xc0 + s - 280, 8),
    };
    let mut i = 0;
    while i < data.len() {
        let best = distances
            .iter()
            .filter(|&&d| d <= i && d <= 32_768)
            .map(|&d| (data[i..].iter().zip(&data[i - d..]).take(258).take_while(|(a, b)| a == b).count(), d))
            .max_by_key(|&(len, d)| (len, std::cmp::Reverse(d)));
        match best {
            Some((len, dist)) if len >= 3 => {
                let l = LENGTHS.iter().rposition(|&(base, _)| base as usize <= len).unwrap_or(0);
                symbol(&mut w, 257 + l as u32);
                w.put(len as u32 - LENGTHS[l].0, LENGTHS[l].1);
                let d = DISTANCES.iter().rposition(|&(base, _)| base as usize <= dist).unwrap_or(0);
                w.code(d as u32, 5);
                w.put(dist as u32 - DISTANCES[d].0, DISTANCES[d].1);
                i += len;
            }
            _ => {
                symbol(&mut w, data[i] as u32);
                i += 1;
            }
        }
    }
    symbol(&mut w, 256);
    if w.held > 0 {
        w.put(0, 8 - w.held);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    w.out.extend((b << 16 | a).to_be_bytes());
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLUE: u32 = 0x2f6fed;
    const NAVY: u32 = 0x1f4fb8;

    fn pixel(rgba: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * size + x) * 4) as usize;
        rgba[at..at + 4].try_into().unwrap()
    }

    /// Reads zlib data written with the fixed table back, to check the writer against the format.
    fn inflate(z: &[u8]) -> Vec<u8> {
        assert_eq!(&z[..2], [0x78, 0x01]);
        let data = &z[2..];
        let mut at = 0usize;
        let mut bit = |n: u32| {
            let mut v = 0;
            for k in 0..n {
                v |= ((data[at / 8] >> (at % 8) & 1) as u32) << k;
                at += 1;
            }
            v
        };
        assert_eq!((bit(1), bit(2)), (1, 1), "one final block with the fixed table");
        let mut out: Vec<u8> = Vec::new();
        loop {
            // Codes come highest bit first: 7 bits, then 8, then 9.
            let mut code = 0;
            for _ in 0..7 {
                code = code << 1 | bit(1);
            }
            let s = if code <= 0x17 {
                256 + code
            } else {
                code = code << 1 | bit(1);
                match code {
                    0x30..=0xbf => code - 0x30,
                    0xc0..=0xc7 => 280 + code - 0xc0,
                    _ => {
                        code = code << 1 | bit(1);
                        144 + code - 0x190
                    }
                }
            };
            match s {
                0..=255 => out.push(s as u8),
                256 => break,
                _ => {
                    let (base, extra) = LENGTHS[(s - 257) as usize];
                    let len = base + bit(extra);
                    let mut d = 0;
                    for _ in 0..5 {
                        d = d << 1 | bit(1);
                    }
                    let (base, extra) = DISTANCES[d as usize];
                    let dist = (base + bit(extra)) as usize;
                    for _ in 0..len {
                        out.push(out[out.len() - dist]);
                    }
                }
            }
        }
        let tail = at.div_ceil(8);
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &out {
            a = (a + x as u32) % 65_521;
            b = (b + a) % 65_521;
        }
        assert_eq!(data[tail..], (b << 16 | a).to_be_bytes(), "checksum");
        out
    }

    #[test]
    fn the_smallest_sizes_have_sharp_edges() {
        for size in [16u32, 20, 24, 32, 48] {
            let s = shape(size);
            let p = draw(size, BLUE, NAVY, "");
            let body = [0x2f, 0x6f, 0xed, 255];
            let back = [0x1f, 0x4f, 0xb8, 255];
            let mid = size / 2;
            // Left and right edges of the body: fully solid on the inside, fully clear outside.
            let row = (s.body_top + s.bottom) as u32 / 2;
            assert_eq!(pixel(&p, size, s.left as u32, row), body, "{size}: left edge");
            assert_eq!(pixel(&p, size, size - s.left as u32 - 1, row), body, "{size}: right edge");
            if s.left >= 1.0 {
                assert_eq!(pixel(&p, size, s.left as u32 - 1, row)[3], 0, "{size}: outside left");
                assert_eq!(pixel(&p, size, size - s.left as u32, row)[3], 0, "{size}: outside right");
            }
            // Top and bottom of the body, the band of the back above it, and the tab.
            assert_eq!(pixel(&p, size, mid, s.body_top as u32), body, "{size}: body top");
            assert_eq!(pixel(&p, size, mid, s.bottom as u32 - 1), body, "{size}: body bottom");
            assert_eq!(pixel(&p, size, mid, s.bottom as u32)[3], 0, "{size}: below");
            assert_eq!(pixel(&p, size, mid, s.back_top as u32), back, "{size}: back");
            assert_eq!(pixel(&p, size, mid, s.back_top as u32 - 1)[3], 0, "{size}: above the back, right of the tab");
            let tab = (s.left + s.radius).ceil() as u32;
            assert_eq!(pixel(&p, size, tab, s.tab_top as u32), back, "{size}: tab");
            assert_eq!(pixel(&p, size, tab, s.tab_top as u32 - 1)[3], 0, "{size}: above the tab");
            // The same picture left to right, below the tab and the corners it shows through.
            for y in (s.body_top + s.radius).ceil() as u32..size {
                for x in 0..mid {
                    assert_eq!(pixel(&p, size, x, y), pixel(&p, size, size - 1 - x, y), "{size}: mirrored at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn every_area_has_its_own_picture_and_sections_have_none() {
        let names = ["cont", "leaf", "code", "ai", "doc", "down", "play", "me", "wait"];
        for size in SIZES {
            let plain = draw(size, BLUE, NAVY, "");
            assert!(
                !plain.chunks(4).any(|p| p[0] > 0xf0 && p[1] > 0xf0 && p[2] > 0xf0 && p[3] > 0),
                "{size}: nothing white on a plain folder"
            );
            let mut seen: Vec<Vec<u8>> = Vec::new();
            for name in names {
                let p = draw(size, BLUE, NAVY, name);
                // How white each pixel is, from the body's own blue (0) to pure white (1).
                let white = |px: &[u8]| if px[3] == 255 { (px[0] as f32 - 0x2f as f32).max(0.0) / (255.0 - 0x2f as f32) } else { 0.0 };
                let amount: f32 = p.chunks(4).map(white).sum();
                // Enough white to be seen, not so much that the colour is lost.
                let all = (size * size) as f32;
                assert!(amount >= all * 0.02 && amount <= all * 0.22, "{size} {name}: {amount} white of {all}");
                // The picture stays inside the body.
                let s = shape(size);
                for (i, px) in p.chunks(4).enumerate() {
                    let (x, y) = ((i as u32 % size) as f32, (i as u32 / size) as f32);
                    if white(px) > 0.5 {
                        assert!(
                            x > s.left && x < size as f32 - s.left - 1.0 && y > s.body_top && y < s.bottom - 1.0,
                            "{size} {name}: white at {x},{y}"
                        );
                    }
                }
                assert!(!seen.contains(&p), "{size}: {name} looks like another");
                seen.push(p);
            }
        }
        assert_eq!(draw(16, BLUE, NAVY, "khong-co"), draw(16, BLUE, NAVY, ""));
    }

    #[test]
    fn the_icon_file_holds_every_size() {
        let f = ico(BLUE, NAVY, "cont");
        assert_eq!(&f[..6], [0, 0, 1, 0, 6, 0]);
        let mut end = 6 + 16 * SIZES.len();
        for (k, size) in SIZES.iter().enumerate() {
            let e = &f[6 + k * 16..22 + k * 16];
            let (len, at) =
                (u32::from_le_bytes(e[8..12].try_into().unwrap()) as usize, u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize);
            assert_eq!((e[0] as u32, e[1] as u32, e[4], e[6]), (size % 256, size % 256, 1, 32), "{size}");
            assert_eq!(at, end, "{size}: images follow one another");
            end += len;
            let image = &f[at..at + len];
            if *size < 64 {
                let n = *size as usize;
                assert_eq!(len, 40 + n * n * 4 + n * n.div_ceil(32) * 4, "{size}");
                assert_eq!(
                    (
                        u32::from_le_bytes(image[..4].try_into().unwrap()),
                        i32::from_le_bytes(image[4..8].try_into().unwrap()),
                        i32::from_le_bytes(image[8..12].try_into().unwrap())
                    ),
                    (40, n as i32, 2 * n as i32)
                );
                // Rows run from the bottom up, as blue, green, red: the first one is empty, the body is not.
                assert_eq!(image[40..44], [0, 0, 0, 0]);
                let row = n - 1 - shape(*size).bottom as usize + 1;
                let mid = 40 + (row * n + n / 2) * 4;
                assert_eq!(image[mid..mid + 4], [0xed, 0x6f, 0x2f, 255], "{size}");
                // The mask marks the empty corner and not the body.
                let mask = &image[40 + n * n * 4..];
                assert_eq!(mask[0] & 0x80, 0x80, "{size}");
                assert_eq!(mask[row * n.div_ceil(32) * 4 + n / 16] & (0x80 >> (n / 2 % 8)), 0, "{size}");
            } else {
                assert_eq!(&image[..8], [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
                assert_eq!(&image[12..16], b"IHDR");
                assert_eq!((u32::from_be_bytes(image[16..20].try_into().unwrap()), image[24], image[25]), (256, 8, 6));
                assert_eq!(u32::from_be_bytes(image[29..33].try_into().unwrap()), crc32(&image[12..29]));
                assert_eq!(&image[len - 8..len - 4], b"IEND");
                // What was packed comes out again, pixel for pixel.
                let idat = &image[41..len - 16];
                assert_eq!(&image[37..41], b"IDAT");
                let raw = inflate(idat);
                let rgba = draw(256, BLUE, NAVY, "cont");
                assert_eq!(raw.len(), 256 * (256 * 4 + 1));
                for (y, row) in raw.chunks(256 * 4 + 1).enumerate() {
                    assert_eq!(row[0], 0);
                    assert_eq!(row[1..], rgba[y * 1024..(y + 1) * 1024], "row {y}");
                }
            }
        }
        assert_eq!(end, f.len());
        // Small enough to put one in every folder.
        assert!(f.len() < 28_000, "{}", f.len());
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    /// Writes every picture at every size side by side, small ones enlarged, to look at.
    #[test]
    #[ignore = "writes a picture to the path in DNMINH_CARE_ICON_SHEET"]
    fn sheet() {
        let Ok(to) = std::env::var("DNMINH_CARE_ICON_SHEET") else { return };
        let areas: [(u32, u32, &str); 10] = [
            (0x2f6fed, 0x1f4fb8, "cont"),
            (0x2e9e5b, 0x1f7742, "leaf"),
            (0x7a4fe0, 0x5935b3, "code"),
            (0xe0489b, 0xb62f79, "ai"),
            (0xc98a1b, 0x9c6a10, "doc"),
            (0x5f6b7a, 0x444e5b, "down"),
            (0xe8622c, 0xb9481a, "play"),
            (0x14a3a8, 0x0c7c80, "me"),
            (0x8d8799, 0x6d6779, "wait"),
            (0x2f6fed, 0x1f4fb8, ""),
        ];
        // Each size twice: enlarged to see the pixels, and as it is.
        let cells: [(u32, u32); 7] = [(16, 6), (20, 5), (24, 4), (32, 3), (48, 2), (16, 1), (32, 1)];
        let (w, h) = (cells.iter().map(|c| c.0 * c.1 + 12).sum::<u32>() + 12, areas.len() as u32 * 108 + 12);
        let side = w.max(h);
        let mut sheet = vec![255u8; (side * side * 4) as usize];
        for (row, (color, dark, glyph)) in areas.iter().enumerate() {
            let mut x0 = 12;
            for (size, zoom) in cells {
                let p = draw(size, *color, *dark, glyph);
                for y in 0..size * zoom {
                    for x in 0..size * zoom {
                        let px = pixel(&p, size, x / zoom, y / zoom);
                        let at = (((row as u32 * 108 + 12 + y) * side + x0 + x) * 4) as usize;
                        let a = px[3] as u32;
                        for k in 0..3 {
                            sheet[at + k] = ((px[k] as u32 * a + 255 * (255 - a)) / 255) as u8;
                        }
                    }
                }
                x0 += size * zoom + 12;
            }
        }
        std::fs::write(to, png(side, &sheet)).unwrap();
    }

    #[test]
    fn packing_survives_awkward_data() {
        let mut data: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 251) as u8).collect();
        data.extend([9u8; 3000]);
        data.extend((0..300u32).map(|i| (i % 3) as u8));
        for distances in [&[4usize, 1025][..], &[1], &[]] {
            assert_eq!(inflate(&deflate(&data, distances)), data);
        }
        assert_eq!(inflate(&deflate(&[], &[1])), Vec::<u8>::new());
        assert!(deflate(&[9u8; 100_000], &[1]).len() < 1_200);
    }
}
