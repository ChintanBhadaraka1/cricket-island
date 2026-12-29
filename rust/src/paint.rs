//! A small painter for shapes that Slint's software renderer can't draw or turn: arcs, curves and rotated pieces.
//! Every shape is a distance function, which gives smooth edges at any size.

use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};

pub type Point = (f32, f32);

pub struct Painter {
    out: SharedPixelBuffer<Rgba8Pixel>,
    /// Real pixels per unit of the drawing.
    zoom: f32,
    at: Point,
    turn: f32,
    size: f32,
    pub alpha: f32,
}

impl Painter {
    /// A clear picture of this size in logical pixels.
    pub fn new(width: f32, height: f32, px: f32) -> Self {
        let real = |v: f32| (v * px).ceil().clamp(1.0, 4096.0) as u32;
        let out = SharedPixelBuffer::new(real(width), real(height));
        Self { out, zoom: px, at: (0.0, 0.0), turn: 0.0, size: 1.0, alpha: 1.0 }
    }

    pub fn image(self) -> Image {
        Image::from_rgba8_premultiplied(self.out)
    }

    /// Draws with its own origin, rotation in degrees and scale on top of the current ones.
    pub fn place(&mut self, at: Point, degrees: f32, size: f32, draw: impl FnOnce(&mut Self)) {
        let before = (self.at, self.turn, self.size, self.alpha);
        self.at = self.outer(at);
        self.turn += degrees.to_radians();
        self.size *= size;
        draw(self);
        (self.at, self.turn, self.size, self.alpha) = before;
    }

    fn outer(&self, p: Point) -> Point {
        let (s, c) = self.turn.sin_cos();
        let (x, y) = (p.0 * self.size, p.1 * self.size);
        (self.at.0 + x * c - y * s, self.at.1 + x * s + y * c)
    }

    /// Fills where `distance` is negative. The shape lies within `reach` of `middle`.
    fn fill(&mut self, middle: Point, reach: f32, color: Color, distance: impl Fn(f32, f32) -> f32) {
        let alpha = self.alpha.clamp(0.0, 1.0) * color.alpha() as f32 / 255.0;
        if alpha <= 0.0 || self.size.is_nan() || self.size <= 0.0 {
            return;
        }
        let (mx, my) = self.outer(middle);
        let (width, height) = (self.out.width() as usize, self.out.height() as usize);
        let r = reach * self.size + 1.5 / self.zoom;
        let range = |m: f32, most: usize| {
            let from = ((m - r) * self.zoom).floor().clamp(0.0, most as f32) as usize;
            from..(((m + r) * self.zoom).ceil().clamp(0.0, most as f32) as usize).max(from)
        };
        let (cols, rows) = (range(mx, width), range(my, height));
        let (sin, cos) = self.turn.sin_cos();
        let scale = self.size * self.zoom;
        let ink = [color.red() as f32, color.green() as f32, color.blue() as f32];
        let (at, zoom, size) = (self.at, self.zoom, self.size);
        let pixels = self.out.make_mut_slice();
        for row in rows {
            for col in cols.clone() {
                let (x, y) = ((col as f32 + 0.5) / zoom - at.0, (row as f32 + 0.5) / zoom - at.1);
                let (lx, ly) = ((x * cos + y * sin) / size, (y * cos - x * sin) / size);
                let cover = (0.5 - distance(lx, ly) * scale).clamp(0.0, 1.0) * alpha;
                if cover > 0.0 {
                    let p = &mut pixels[row * width + col];
                    let keep = 1.0 - cover;
                    let a = cover * 255.0 + p.a as f32 * keep;
                    let part = |c: f32, under: u8| (c * cover + under as f32 * keep + 0.5).min(a + 0.5) as u8;
                    *p = Rgba8Pixel {
                        r: part(ink[0], p.r),
                        g: part(ink[1], p.g),
                        b: part(ink[2], p.b),
                        a: (a + 0.5) as u8,
                    };
                }
            }
        }
    }

    pub fn circle(&mut self, c: Point, r: f32, color: Color) {
        self.fill(c, r, color, |x, y| (x - c.0).hypot(y - c.1) - r);
    }

    pub fn hoop(&mut self, c: Point, r: f32, width: f32, color: Color) {
        self.fill(c, r + width, color, |x, y| ((x - c.0).hypot(y - c.1) - r).abs() - width / 2.0);
    }

    /// A rectangle with round corners.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        let (hw, hh) = (w / 2.0, h / 2.0);
        let (r, c) = (radius.min(hw).min(hh), (x + hw, y + hh));
        self.fill(c, hw.hypot(hh), color, |px, py| {
            let (qx, qy) = ((px - c.0).abs() - hw + r, (py - c.1).abs() - hh + r);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        });
    }

    /// Part of a circle with round ends. Angles in degrees, clockwise from the top.
    pub fn arc(&mut self, c: Point, r: f32, from: f32, to: f32, width: f32, color: Color) {
        let points: Vec<Point> = (0..=12)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / 12.0).to_radians();
                (c.0 + r * a.sin(), c.1 - r * a.cos())
            })
            .collect();
        self.line(&points, width, color);
    }

    /// Connected lines with round ends and joins.
    pub fn line(&mut self, points: &[Point], width: f32, color: Color) {
        let Some(first) = points.first() else { return };
        let bounds = points.iter().fold((first.0, first.1, first.0, first.1), |b, p| {
            (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
        });
        let middle = ((bounds.0 + bounds.2) / 2.0, (bounds.1 + bounds.3) / 2.0);
        let reach = (bounds.2 - bounds.0).hypot(bounds.3 - bounds.1) / 2.0 + width;
        self.fill(middle, reach, color, |x, y| {
            let near = points.windows(2).map(|w| to_segment((x, y), w[0], w[1])).fold(f32::MAX, f32::min);
            near.min((x - first.0).hypot(y - first.1)) - width / 2.0
        });
    }

    /// A soft spot of colour that fades out towards its edge.
    pub fn glow(&mut self, c: Point, rx: f32, ry: f32, color: Color) {
        let (width, zoom) = (self.out.width() as usize, self.zoom);
        let strength = self.alpha.clamp(0.0, 1.0) * color.alpha() as f32 / 255.0;
        for (i, p) in self.out.make_mut_slice().iter_mut().enumerate() {
            let (x, y) = ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
            let far = ((x / zoom - c.0) / rx).hypot((y / zoom - c.1) / ry);
            let a = (1.0 - far).max(0.0) * strength;
            // A little noise hides the steps between the few shades of a faint glow.
            let grain = ((x * 12.989 + y * 78.233).sin() * 43_758.547).fract().abs() - 0.5;
            let a8 = (a * 255.0 + grain).clamp(0.0, 255.0);
            if a > 0.0 && a8 >= 0.5 {
                let part = |v: u8| (v as f32 * a8 / 255.0 + 0.5) as u8;
                let a = (a8 + 0.5) as u8;
                *p = Rgba8Pixel {
                    r: part(color.red()).min(a),
                    g: part(color.green()).min(a),
                    b: part(color.blue()).min(a),
                    a,
                };
            }
        }
    }
}

fn to_segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

/// Points along a Bézier curve, all the same distance apart.
pub fn curve(p: [Point; 4]) -> Vec<Point> {
    let at = |t: f32| {
        let k = 1.0 - t;
        let w = [k * k * k, 3.0 * k * k * t, 3.0 * k * t * t, t * t * t];
        (0..4).fold((0.0, 0.0), |s, i| (s.0 + w[i] * p[i].0, s.1 + w[i] * p[i].1))
    };
    let fine: Vec<Point> = (0..=160).map(|i| at(i as f32 / 160.0)).collect();
    let mut far = vec![0.0];
    for w in fine.windows(2) {
        far.push(far[far.len() - 1] + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1));
    }
    let total = far[far.len() - 1];
    (0..=48)
        .map(|i| {
            let want = total * i as f32 / 48.0;
            fine[far.partition_point(|d| *d < want).min(fine.len() - 1)]
        })
        .collect()
}

/// The first part of a line, `share` of its length, for lines that draw themselves.
pub fn part(points: &[Point], share: f32) -> Vec<Point> {
    let long: f32 = points.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    let mut left = long * share.clamp(0.0, 1.0);
    let mut out: Vec<Point> = points.first().copied().into_iter().collect();
    for w in points.windows(2) {
        let step = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if step > left {
            let t = left / step;
            out.push((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t));
            break;
        }
        left -= step;
        out.push(w[1]);
    }
    out
}

/// The timing curve that CSS calls cubic-bezier. `t` runs from 0 to 1; the result can go a little past 1.
pub fn ease(t: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t.clamp(0.0, 1.0);
    }
    let along = |a: f32, b: f32, s: f32| {
        let k = 1.0 - s;
        3.0 * k * k * s * a + 3.0 * k * s * s * b + s * s * s
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..18 {
        let mid = (low + high) / 2.0;
        if along(x1, x2, mid) < t { low = mid } else { high = mid }
    }
    along(y1, y2, (low + high) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_starts_ends_and_overshoots() {
        let spring = [0.3, 1.25, 0.45, 1.0];
        assert_eq!((ease(0.0, spring), ease(1.0, spring)), (0.0, 1.0));
        assert!((ease(0.5, [0.0, 0.0, 1.0, 1.0]) - 0.5).abs() < 0.01);
        assert!((1..100).any(|i| ease(i as f32 / 100.0, spring) > 1.0));
        assert!((0..100).all(|i| ease(i as f32 / 100.0, spring) < 1.08), "the window has room for this much");
    }

    #[test]
    fn half_a_line_is_half_as_long() {
        let p = part(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], 0.75);
        assert_eq!(p, [(0.0, 0.0), (10.0, 0.0), (10.0, 5.0)]);
        assert_eq!(part(&[], 0.5), []);
        assert_eq!(curve([(0.0, 0.0), (0.0, 0.0), (9.0, 9.0), (9.0, 9.0)]).len(), 49);
    }

    #[test]
    fn colours_stay_premultiplied_and_nothing_is_drawn_outside() {
        let mut p = Painter::new(20.0, 20.0, 1.5);
        let red = Color::from_argb_u8(128, 255, 30, 30);
        p.place((10.0, 10.0), 30.0, 1.0, |p| {
            p.rect(-50.0, -2.0, 100.0, 4.0, 1.0, red);
            p.circle((0.0, 0.0), 4.0, red);
            p.arc((0.0, 0.0), 8.0, 0.0, 90.0, 2.0, red);
        });
        assert!(p.out.as_slice().iter().all(|c| c.r <= c.a && c.g <= c.a && c.b <= c.a));
        assert!(p.out.as_slice().iter().any(|c| c.a > 0));
        p.place((0.0, 0.0), 0.0, 0.0, |p| p.circle((0.0, 0.0), 4.0, red)); // size 0 draws nothing
    }
}
