//! The drawings that move: the over as a ring, the chart of runs per over, and the scenes for a six, a wicket and so on.
//! A scene is a function of time, so it only costs something while it runs.

use crate::paint::{Painter, Point, curve, ease, part};
use crate::score::engine::OverSum;
use slint::{Color, Image};

const fn hex(c: u32) -> Color {
    Color::from_argb_encoded(0xff00_0000 | c)
}
const LEATHER: Color = hex(0xd8323c);
const WILLOW: Color = hex(0xe8c085);
const GRAIN: Color = hex(0xc79a5b);
const GRIP: Color = hex(0x4a5d96);
const STUMP: Color = hex(0xeac98d);
const WHITE: Color = hex(0xffffff);

#[derive(Clone, Copy)]
pub struct Tones {
    pub ink: Color,
    pub green: Color,
    pub gold: Color,
    pub red: Color,
    pub live: Color,
    pub accent: Color,
}

/// The over as a ring: six arcs, one per legal ball, coloured by what happened.
pub fn ring(balls: &str, state: i32, t: Tones, px: f32) -> Image {
    let mut p = Painter::new(22.0, 22.0, px);
    let mut kinds = balls.chars();
    p.place((0.0, 0.0), 0.0, 22.0 / 24.0, |p| {
        for i in 0..6 {
            let color = match kinds.next() {
                Some('0') => t.ink.with_alpha(0.5),
                Some('2') => t.green,
                Some('3') => t.gold,
                Some('4') => t.red,
                Some('5') => t.accent,
                Some(_) => t.ink,
                None => t.ink.with_alpha(0.2),
            };
            let from = i as f32 * 60.0 + 10.5;
            p.arc((12.0, 12.0), 9.4, from, from + 39.0, 2.6, color);
        }
        let core = match state {
            0 => t.live,
            1 => t.ink.with_alpha(0.5),
            _ => t.gold,
        };
        p.circle((12.0, 12.0), 3.4, core);
    });
    p.image()
}

/// What the chart shows. In a chase, the first innings stands behind it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skyline {
    pub now: Vec<OverSum>,
    pub before: Vec<OverSum>,
    /// Overs in an innings, or 0 without a limit.
    pub most: usize,
}

/// Runs per over, with a dot for each wicket.
pub fn skyline(s: &Skyline, team: Color, t: Tones, px: f32) -> Image {
    let (width, height) = (328.0, 37.0);
    let mut p = Painter::new(width, height, px);
    let cols = if s.most > 0 && s.most <= 50 { s.most } else { 30 };
    let from = if s.most > 0 { 0 } else { s.now.len().saturating_sub(cols) };
    let now = &s.now[from..];
    let top = now.iter().chain(&s.before).map(|o| o.runs).max().unwrap_or(0).max(12) as f32;
    let w = width / cols as f32;
    let tall = |o: &OverSum| (o.runs.max(0) as f32 / top * 26.0).max(1.5);
    let bar = |p: &mut Painter, i: usize, h: f32, color: Color| {
        p.rect(i as f32 * w + w * 0.14, 36.0 - h, w * 0.72, h, (w * 0.3).min(2.0), color);
    };
    for (i, o) in s.before.iter().take(cols).enumerate() {
        bar(&mut p, i, tall(o), t.ink.with_alpha(0.2));
    }
    for (i, o) in now.iter().take(cols).enumerate() {
        let h = tall(o);
        bar(&mut p, i, h, team);
        for k in 0..o.wickets.clamp(0, 3) {
            p.circle((i as f32 * w + w / 2.0, 36.0 - h - 4.0 - k as f32 * 5.0), 2.0, t.live);
        }
    }
    p.image()
}

/// The scenes, in the order that the interface numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Six,
    Four,
    Wicket,
    Over,
    Milestone,
    Innings,
    Result,
}
impl Scene {
    pub fn number(n: i32) -> Self {
        [Self::Six, Self::Four, Self::Wicket, Self::Over, Self::Milestone, Self::Innings, Self::Result]
            .into_iter()
            .find(|s| *s as i32 == n)
            .unwrap_or(Self::Over)
    }
    /// When its last piece stops moving, in milliseconds.
    pub fn long(self) -> i32 {
        match self {
            Self::Six | Self::Milestone | Self::Result => 2500,
            Self::Four | Self::Wicket => 1900,
            Self::Over | Self::Innings => 1500,
        }
    }
}

/// How far a piece is, from 0 to 1, that starts at `start` and takes `long` (both in seconds).
fn along(time: f32, start: f32, long: f32) -> f32 {
    ((time - start) / long).clamp(0.0, 1.0)
}

/// For pieces that pop up: 0 until `start`, then up to a little over 1 and back.
pub fn pop(time: f32, start: f32, long: f32) -> f32 {
    let t = along(time, start, long);
    if t <= 0.0 { 0.0 } else { ease(t, [0.2, 1.65, 0.4, 1.0]) }
}

const FLY: [f32; 4] = [0.25, 0.6, 0.5, 1.0];
const FALL: [f32; 4] = [0.2, 0.8, 0.4, 1.0];
const LINEAR: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const EASE_OUT: [f32; 4] = [0.0, 0.0, 0.58, 1.0];

/// The picture starts this far to the left of the event.
const BESIDE: f32 = 24.0;

/// Draws a scene `time` seconds after its start. The result covers the left part of the island.
pub fn scene(which: Scene, tone: Color, ink: Color, time: f32, px: f32) -> Image {
    let mut p = Painter::new(BESIDE + 236.0, 92.0, px);
    let wash = ease(along(time, 0.0, 1.1), EASE_OUT);
    p.alpha = if wash < 0.4 { wash / 0.4 } else { 1.0 - (wash - 0.4) / 0.6 * 0.45 };
    let spread = 0.3 + 0.7 * wash;
    p.glow((BESIDE + 70.0, 46.0), 160.0 * spread, 104.0, tone.with_alpha(0.46));
    p.alpha = 1.0;
    // The drawings are 120 x 78 units and shown a little larger.
    p.place((BESIDE + 14.0, 4.4), 0.0, 1.0667, |p| match which {
        Scene::Six => six(p, tone, time),
        Scene::Four => four(p, tone, ink, time),
        Scene::Wicket => wicket(p, tone, ink, time),
        Scene::Over => over(p, time),
        Scene::Milestone => {
            hoop(p, (64.0, 42.0), tone, time);
            confetti(p, (64.0, 41.0), time);
        }
        Scene::Innings => {
            let share = ease(along(time, 0.38, 1.0), FLY);
            for (shaft, head) in [
                ([(34.0, 30.0), (94.0, 30.0)], [(82.0, 18.0), (94.0, 30.0), (82.0, 42.0)]),
                ([(94.0, 58.0), (34.0, 58.0)], [(46.0, 46.0), (34.0, 58.0), (46.0, 70.0)]),
            ] {
                if share > 0.0 {
                    p.line(&part(&shaft, share * 1.6), 4.0, ink);
                }
                let tip = (share * 1.6 - 1.0).clamp(0.0, 1.0);
                if tip > 0.0 {
                    p.line(&part(&[head[1], head[0]], tip), 4.0, ink);
                    p.line(&part(&[head[1], head[2]], tip), 4.0, ink);
                }
            }
        }
        Scene::Result => {
            confetti(p, (64.0, 41.0), time);
            let up = pop(time, 0.35, 0.55);
            p.alpha = up.min(1.0);
            p.place((64.0, 42.0), 0.0, 0.4 + 0.6 * up, |p| p.place((-64.0, -42.0), 0.0, 1.0, |p| cup(p, tone)));
        }
    });
    p.image()
}

fn six(p: &mut Painter, tone: Color, time: f32) {
    let path = curve([(24.0, 58.0), (40.0, 0.0), (78.0, -12.0), (122.0, 10.0)]);
    let share = ease(along(time, 0.38, 1.0), FLY);
    let trail = part(&path, share);
    if share > 0.0 {
        p.line(&trail, 2.5, tone);
    }
    bat(p, time);
    ball(p, trail.last().copied().unwrap_or((24.0, 58.0)), 6.5, spin(time));
    hoop(p, (78.0, 52.0), tone, time);
    confetti(p, (78.0, 51.0), time);
}

fn four(p: &mut Painter, tone: Color, ink: Color, time: f32) {
    p.line(&[(4.0, 76.0), (112.0, 76.0)], 2.0, ink.with_alpha(0.35));
    let hit = along(time, 1.12, 0.5);
    let push = steps(hit, &[(0.0, 0.0), (0.3, 6.0), (0.65, -2.0), (1.0, 0.0)], [0.25, 0.1, 0.25, 1.0]);
    p.place((push, 0.0), 0.0, 1.0, |p| {
        p.line(&curve([(116.0, 46.0), (120.0, 56.0), (120.0, 66.7), (116.0, 77.0)]), 4.0, ink);
    });
    bat(p, time);
    let run = ease(along(time, 0.38, 1.0), [0.15, 0.65, 0.4, 1.0]);
    ball(p, (28.0 + 78.0 * run, 68.0), 6.5, spin(time));
    hoop(p, (76.0, 34.0), tone, time);
}

fn wicket(p: &mut Painter, tone: Color, ink: Color, time: f32) {
    p.line(&[(14.0, 78.0), (112.0, 78.0)], 2.0, ink.with_alpha(0.35));
    for (x, turn, start) in [(51.0, -34.0, 0.58), (64.0, 9.0, 0.6), (77.0, 38.0, 0.58)] {
        let turn = turn * ease(along(time, start, 0.5), FALL);
        p.place((x, 78.0), turn, 1.0, |p| p.rect(-3.0, -52.0, 6.0, 52.0, 2.5, STUMP));
    }
    let t = along(time, 0.58, 1.1);
    for (x, dx, up, turn, end_x, end) in
        [(56.5, -14.0, -15.0, -190.0, -34.0, -560.0), (71.5, 15.0, -17.0, 210.0, 38.0, 580.0)]
    {
        let go = |mid: f32, last: f32| steps(t, &[(0.0, 0.0), (0.35, mid), (1.0, last)], LINEAR);
        p.place((x + go(dx, end_x), 23.25 + go(up, 46.0)), go(turn, end), 1.0, |p| {
            p.rect(-7.5, -2.25, 15.0, 4.5, 2.2, tone);
        });
    }
    let come = 1.0 - along(time, 0.15, 0.45);
    ball(p, (46.0 - 56.0 * come, 50.0 - 10.0 * come), 6.5, spin(time));
}

fn over(p: &mut Painter, time: f32) {
    for i in 0..6 {
        let up = pop(time, 0.15 + i as f32 * 0.12, 0.4);
        if up > 0.0 {
            p.alpha = up.min(1.0);
            ball(p, (12.0 + i as f32 * 19.0, 42.0 - 14.0 * (1.0 - up)), 7.5, 0.0);
        }
    }
}

fn spin(time: f32) -> f32 {
    time.clamp(0.0, 1.5) * 720.0
}

fn ball(p: &mut Painter, at: Point, r: f32, turn: f32) {
    p.place(at, turn, r / 6.5, |p| {
        p.circle((0.0, 0.0), 6.5, LEATHER);
        p.circle((-2.0, -2.4), 2.0, WHITE.with_alpha(0.35));
        let seam = curve([(-3.4, -5.0), (-0.2, -1.67), (-0.2, 1.67), (-3.4, 5.0)]);
        for stitch in seam.chunks(12).take(4) {
            p.line(&stitch[..8.min(stitch.len())], 1.1, WHITE);
        }
    });
}

fn bat(p: &mut Painter, time: f32) {
    let swing = 38.0 - 103.0 * ease(along(time, 0.1, 0.55), [0.4, 0.0, 0.2, 1.0]);
    p.place((20.0, 28.0), swing, 1.0, |p| {
        p.rect(-2.0, 0.0, 4.0, 15.0, 2.0, GRIP);
        p.rect(-4.5, 12.0, 9.0, 26.0, 3.6, WILLOW);
        p.rect(-4.5, 12.0, 9.0, 9.0, 1.0, WILLOW);
        p.line(&[(0.0, 15.0), (0.0, 34.0)], 1.4, GRAIN);
    });
}

fn hoop(p: &mut Painter, at: Point, tone: Color, time: f32) {
    let t = ease(along(time, 1.0, 0.8), EASE_OUT);
    if t > 0.0 && t < 1.0 {
        p.place((0.0, 0.0), 0.0, 1.0, |p| {
            p.alpha = 0.9 * (1.0 - t);
            let size = 0.3 + 1.2 * t;
            p.hoop(at, 26.0 * size, 3.0 * size, tone);
        });
    }
}

fn confetti(p: &mut Painter, at: Point, time: f32) {
    const PAPER: [Color; 4] = [hex(0xffd45e), hex(0xff6b6b), hex(0x5cc8ff), hex(0x6fe39a)];
    let t = along(time, 0.75, 1.7);
    if t <= 0.0 || t >= 1.0 {
        return;
    }
    let curve = [0.1, 0.7, 0.4, 1.0];
    let size = ease((t / 0.12).min(1.0), curve);
    let away = ease(((t - 0.12) / 0.88).max(0.0), curve);
    for i in 0..22 {
        let (angle, far) = (i as f32 * 2.4, 30.0 + ((i * 11) % 34) as f32);
        let to = (at.0 + angle.cos() * far * away, at.1 + angle.sin() * far * 0.75 * away);
        p.place(to, 320.0 * away, size, |p| {
            p.alpha = 1.0 - away;
            p.rect(-2.0, -3.25, 4.0, 6.5, 1.2, PAPER[i % 4]);
        });
    }
}

fn cup(p: &mut Painter, tone: Color) {
    for s in [-1.0, 1.0] {
        let x = |v: f32| 64.0 + s * v;
        p.line(&curve([(x(17.0), 23.0), (x(30.0), 21.0), (x(28.0), 38.0), (x(15.0), 40.0)]), 3.4, tone);
    }
    p.rect(46.0, 16.0, 36.0, 38.0, 17.0, tone);
    p.rect(46.0, 16.0, 36.0, 20.0, 2.5, tone);
    p.rect(60.5, 50.0, 7.0, 14.0, 1.0, tone);
    p.rect(50.0, 62.0, 28.0, 6.0, 2.0, tone);
    p.rect(52.0, 21.0, 4.0, 17.0, 2.0, WHITE.with_alpha(0.35));
}

/// Moves through values at given moments, with the same timing curve between each two, like CSS keyframes.
fn steps(t: f32, keys: &[(f32, f32)], curve: [f32; 4]) -> f32 {
    for k in keys.windows(2) {
        if t <= k[1].0 {
            let share = ease((t - k[0].0) / (k[1].0 - k[0].0), curve);
            return k[0].1 + (k[1].1 - k[0].1) * share;
        }
    }
    keys.last().map_or(0.0, |k| k.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_pass_through_their_values() {
        let keys = [(0.0, 0.0), (0.35, 10.0), (1.0, 4.0)];
        assert_eq!(
            (steps(0.0, &keys, LINEAR), steps(0.35, &keys, LINEAR), steps(1.0, &keys, LINEAR)),
            (0.0, 10.0, 4.0)
        );
    }

    #[test]
    fn every_scene_paints_at_every_moment() {
        let t = Tones { ink: WHITE, green: WHITE, gold: WHITE, red: WHITE, live: WHITE, accent: WHITE };
        for n in 0..7 {
            let s = Scene::number(n);
            assert_eq!(s as i32, n);
            for ms in (0..3000).step_by(250) {
                scene(s, LEATHER, WHITE, ms as f32 / 1000.0, 1.0);
            }
        }
        ring("01234512", 0, t, 1.5);
        let odd = Skyline { now: vec![OverSum { runs: -5, wickets: 90 }; 80], before: vec![], most: 0 };
        skyline(&odd, WHITE, t, 1.0);
    }
}
