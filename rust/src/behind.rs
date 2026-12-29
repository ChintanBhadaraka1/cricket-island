//! What is behind the island, small and heavily blurred, for the see-through glass. The system hands over a tiny picture
//! of that part of the screen; nothing of it is saved or sent. The numbers follow `--lift` and `#glass` in src/style.css.

use crate::glass::Shape;
use crate::platform::{Area, Bgra};

/// Size of one cell of the small picture, in logical pixels. The blur is far wider, so nobody sees the cells.
pub const CELL: f32 = 8.0;

/// A blurred picture of a part of the screen, for the dark and for the light theme.
pub struct Behind {
    /// The part of the screen it shows, in real pixels.
    at: Area,
    columns: usize,
    rows: usize,
    dark: Vec<[f32; 3]>,
    light: Vec<[f32; 3]>,
}

impl Behind {
    /// `cells` are the average colours of that part of the screen, line by line.
    pub fn new(at: Area, columns: usize, rows: usize, cells: &[Bgra]) -> Option<Self> {
        if columns == 0 || rows == 0 || cells.len() != columns * rows || at.width < 1 || at.height < 1 {
            return None;
        }
        let mut soft: Vec<[f32; 3]> = cells
            .iter()
            .map(|c| {
                let [b, g, r, _] = c.0.to_le_bytes();
                [r as f32, g as f32, b as f32]
            })
            .collect();
        // Three passes of a box five cells wide are close to blur(20px).
        for _ in 0..3 {
            soft = smooth(&soft, columns, rows, true);
            soft = smooth(&soft, columns, rows, false);
        }
        let look = |saturate, bright| soft.iter().map(|&c| lift(c, saturate, bright)).collect();
        Some(Self { at, columns, rows, dark: look(1.9, 0.72), light: look(1.8, 1.12) })
    }

    /// Puts the blurred picture under the painted island. `window` is where the window is on the screen, and `shape`
    /// is the island in it.
    pub fn compose(&self, painted: &[Bgra], out: &mut [Bgra], window: Area, shape: Shape, dark: bool) {
        out.copy_from_slice(painted);
        let width = window.width.max(0) as usize;
        if width == 0 {
            return;
        }
        let cells = if dark { &self.dark } else { &self.light };
        // For every column and row: the two cells it lies between, and how far it is from the first one.
        let between = |i: usize, start: i32, from: i32, size: i32, count: usize| {
            let p = ((start + i as i32 - from) as f32 + 0.5) / size as f32 * count as f32 - 0.5;
            let p = p.clamp(0.0, (count - 1) as f32);
            (p as usize, (p as usize + 1).min(count - 1), p.fract())
        };
        let across: Vec<_> = (0..width).map(|x| between(x, window.x, self.at.x, self.at.width, self.columns)).collect();
        let mut line = vec![[0.0f32; 3]; self.columns];
        for (y, row) in out.chunks_exact_mut(width).enumerate() {
            let py = y as f32 + 0.5;
            if py < shape.y - 1.0 || py > shape.y + shape.h + 1.0 {
                continue;
            }
            let (top, below, t) = between(y, window.y, self.at.y, self.at.height, self.rows);
            for (c, to) in line.iter_mut().enumerate() {
                *to = mix(cells[top * self.columns + c], cells[below * self.columns + c], t);
            }
            for (x, p) in row.iter_mut().enumerate() {
                let [b, g, r, a] = p.0.to_le_bytes();
                if a == 255 {
                    continue;
                }
                let inside = shape.cover(x as f32 + 0.5, py);
                if inside <= 0.0 {
                    continue;
                }
                let (left, right, s) = across[x];
                let back = mix(line[left], line[right], s);
                let room = inside * (255 - a) as f32 / 255.0;
                let alpha = (a as f32 + room * 255.0 + 0.5) as u8;
                let part = |over: u8, under: f32| (over as f32 + under * room + 0.5).min(alpha as f32) as u8;
                p.0 = u32::from_le_bytes([part(b, back[2]), part(g, back[1]), part(r, back[0]), alpha]);
            }
        }
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// One pass of the blur, along the lines or along the columns.
fn smooth(from: &[[f32; 3]], columns: usize, rows: usize, along: bool) -> Vec<[f32; 3]> {
    let reach = |i: usize, count: usize| (-2i32..=2).map(move |d| (i as i32 + d).clamp(0, count as i32 - 1) as usize);
    let mut out = Vec::with_capacity(from.len());
    for y in 0..rows {
        for x in 0..columns {
            let mut sum = [0.0; 3];
            let mut add = |c: [f32; 3]| (0..3).for_each(|i| sum[i] += c[i] / 5.0);
            if along {
                reach(x, columns).for_each(|x| add(from[y * columns + x]));
            } else {
                reach(y, rows).for_each(|y| add(from[y * columns + x]));
            }
            out.push(sum);
        }
    }
    out
}

/// `saturate()` and `brightness()` as CSS defines them.
fn lift(c: [f32; 3], saturate: f32, bright: f32) -> [f32; 3] {
    let grey = 0.213 * c[0] + 0.715 * c[1] + 0.072 * c[2];
    c.map(|v| ((grey + (v - grey) * saturate).clamp(0.0, 255.0) * bright).clamp(0.0, 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colour(r: u8, g: u8, b: u8, a: u8) -> Bgra {
        Bgra(u32::from_le_bytes([b, g, r, a]))
    }

    #[test]
    fn the_glass_takes_the_colour_behind_it() {
        // Red on the left half of the screen, blue on the right one
        let cells: Vec<_> =
            (0..20 * 10).map(|i| if i % 20 < 10 { colour(200, 0, 0, 255) } else { colour(0, 0, 200, 255) }).collect();
        let behind = Behind::new(Area { x: 100, y: 0, width: 160, height: 80 }, 20, 10, &cells).unwrap();
        let window = Area { x: 100, y: 0, width: 160, height: 80 };
        let shape = Shape { x: 10.0, y: 10.0, w: 140.0, h: 60.0, radius: 20.0 };
        let painted = vec![colour(0, 0, 0, 100); 160 * 80];
        let mut out = painted.clone();
        for dark in [true, false] {
            behind.compose(&painted, &mut out, window, shape, dark);
            let at = |x: usize, y: usize| out[y * 160 + x].0.to_le_bytes();
            let (left, right) = (at(25, 40), at(135, 40));
            assert!(left[2] > 60 && left[0] < 10 && left[3] == 255, "{left:?}");
            assert!(right[0] > 60 && right[2] < 10 && right[3] == 255, "{right:?}");
            assert_eq!(at(1, 1), [0, 0, 0, 100], "outside the island nothing changes");
            assert!(out.iter().all(|p| p.0.to_le_bytes()[..3].iter().all(|c| *c <= p.0.to_le_bytes()[3])));
        }
    }

    #[test]
    fn text_on_the_glass_stays_as_it_is() {
        let cells = vec![colour(255, 255, 255, 255); 4];
        let behind = Behind::new(Area { x: 0, y: 0, width: 16, height: 16 }, 2, 2, &cells).unwrap();
        let painted = vec![colour(250, 240, 230, 255); 16 * 16];
        let mut out = painted.clone();
        // Also when the window reaches far beyond the picture
        let window = Area { x: -500, y: 900, width: 16, height: 16 };
        behind.compose(&painted, &mut out, window, Shape { x: 0.0, y: 0.0, w: 16.0, h: 16.0, radius: 2.0 }, true);
        assert!(out.iter().zip(&painted).all(|(a, b)| a.0 == b.0));
    }

    #[test]
    fn odd_pictures_are_refused() {
        let at = Area { x: 0, y: 0, width: 8, height: 8 };
        assert!(Behind::new(at, 0, 3, &[]).is_none());
        assert!(Behind::new(at, 2, 2, &[Bgra(0)]).is_none());
        assert!(Behind::new(Area::default(), 1, 1, &[Bgra(0)]).is_none());
    }
}
