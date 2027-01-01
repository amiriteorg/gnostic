//! Something solid that melts away in its own liquid, as ice does in water.
//!
//! It stays one piece with a formula, so that it floats, tumbles and shines as before. What melts on its surface leaves it:
//! every side goes back as far as the heat on it has melted, and because edges melt from two sides at once, flat sides bend
//! little by little until the piece is an egg. Which shape that is follows from how much has melted in each box of its
//! [`Grid`]: the one that comes closest to it, and holds exactly what is still solid.
use crate::{
    heat::Grid,
    shape::{Side, Solid},
    vec::*,
    world::Body,
};
use gnostic_matter::Material;
use std::f64::consts::PI;

/// Whether a body can melt away in this liquid: it has to be its own, and nothing in the body may be hollow or pointed.
pub fn thaws(b: &Body, into: &Material) -> bool {
    let s = &b.part.solid;
    !std::ptr::eq(b.part.material, into)
        && std::ptr::eq(b.part.material.melted(), into)
        && s.cut.is_empty()
        && s.keep.iter().all(|q| q.tip.is_none())
}
/// From this roundness on it is an egg.
const EGG: f64 = 0.8;
/// Ways from its middle outwards by which its volume is counted.
const WAYS: usize = 1500;

#[derive(Clone, Debug)]
pub struct Thaw {
    /// Its sides if they had only gone back. None for an egg.
    sides: Vec<Side>,
    /// How far they are bent: not at all at 0, at 1 all of them together are the egg that fits between them.
    round: f64,
    /// A box around the sides, or around the egg.
    lo: V,
    hi: V,
    /// m³ at the start and now.
    pub first: f64,
    pub left: f64,
    name: String,
}
/// A shape on its way to another: how far each side goes back in metres and by how much all become rounder; or, for an
/// egg, how far its six ends move inwards.
type Step = Vec<f64>;

impl Thaw {
    /// Of something that [`thaws`].
    pub fn new(s: &Solid) -> Self {
        let egg = s.keep.len() == 1;
        let first = s.size()[0];
        Self {
            sides: if egg { vec![] } else { s.keep.clone() },
            round: 0.0,
            lo: s.lo,
            hi: s.hi,
            first,
            left: first,
            name: s.name.clone(),
        }
    }
    fn middle(&self) -> [V; 2] {
        [mul(add(self.lo, self.hi), 0.5), mul(sub(self.hi, self.lo), 0.5)]
    }
    /// How many numbers a [`Step`] has.
    fn ways(&self) -> usize {
        if self.sides.is_empty() { 6 } else { self.sides.len() + 1 }
    }
    /// The same after a step.
    fn gone(&self, step: &[f64]) -> Self {
        let mut me = self.clone();
        if self.sides.is_empty() {
            for k in 0..3 {
                me.lo[k] += step[2 * k];
                me.hi[k] -= step[2 * k + 1];
                // Something is left until all of it is gone.
                let least = 0.02 * (self.hi[k] - self.lo[k]);
                if me.hi[k] - me.lo[k] < least {
                    let mid = 0.5 * (me.lo[k] + me.hi[k]);
                    (me.lo[k], me.hi[k]) = (mid - 0.5 * least, mid + 0.5 * least);
                }
            }
            return me;
        }
        let [mid, half] = self.middle();
        for (s, by) in me.sides.iter_mut().zip(step) {
            let n = points(s, mid, half);
            let far = s.span(mid, n).map_or(0.0, |t| t[1]);
            *s = back(s, mad(mid, n, far - by));
        }
        [me.lo, me.hi] = around(&me.sides, mid, self.lo, self.hi);
        me.round = (self.round + step[self.sides.len()]).clamp(0.0, 1.0);
        me
    }
    /// Its surfaces.
    fn faces(&self) -> Vec<Side> {
        let [mid, half] = self.middle();
        if self.sides.is_empty() {
            return vec![egg(mid, half)];
        }
        self.sides
            .iter()
            .map(|s| if self.round > 0.0 { bent(s, mid, half, self.round) } else { *s })
            .collect()
    }
    /// What it looks like now.
    pub fn solid(&self) -> Solid {
        let keep = self.faces();
        let all = count(&keep, self.middle());
        Solid::left(&self.name, keep, [self.lo, self.hi], [self.left, all.area], all.weight)
    }
    /// Radius that its edges seem to have, in metres, if they had this one at the start: where two sides meet they melt away
    /// first.
    pub fn edge(&self, first: f64) -> f64 {
        let [_, half] = self.middle();
        let least = half.into_iter().fold(f64::MAX, f64::min);
        let gone = (self.first.cbrt() - self.left.cbrt()) / self.first.cbrt();
        first + (3.0 * gone * least).min(0.35 * least)
    }
    /// Some of it has melted: `molten` is the share of every box of `g` that has, and this much is left. `g` has to be the
    /// grid of what [`Self::solid`] said before.
    pub fn melt(&mut self, g: &Grid, molten: &[f64], left: f64) {
        let before = self.faces();
        let volume = count(&before, self.middle()).volume;
        let want = volume * (left / self.left).clamp(0.0, 1.0);
        // How far the surface has gone back at every piece of it.
        let mut area = vec![0.0; g.boxes.len()];
        g.skin.iter().for_each(|p| area[p.cell] += p.area);
        let far = |c: usize| molten[c] * g.boxes[c].fill * g.volume() / area[c].max(1e-30);
        let all: f64 = g.skin.iter().map(|p| p.area).sum();
        let mean = g.skin.iter().map(|p| p.area * far(p.cell)).sum::<f64>() / all.max(1e-30);
        // What a little of every step would do there.
        let n = self.ways();
        let little = 1e-4 * self.middle()[1].into_iter().fold(0.0, f64::max);
        let small = |i: usize| if i + 1 == n && !self.sides.is_empty() { 1e-4 } else { little };
        let moved: Vec<Vec<Side>> = (0..n)
            .map(|i| {
                let mut step = vec![0.0; n];
                step[i] = small(i);
                self.gone(&step).faces()
            })
            .collect();
        // The steps that come closest to it, by least squares. Where little is known all sides go back alike.
        let usual: Step = (0..n).map(|i| if small(i) == little { mean } else { 0.0 }).collect();
        let mut m = vec![vec![0.0; n + 1]; n];
        for p in &g.skin {
            let s = &before[p.side];
            let steep = len(s.gradient(p.at)).max(0.2);
            let goes: Vec<f64> = moved
                .iter()
                .enumerate()
                .map(|(i, q)| (q[p.side].value(p.at) - s.value(p.at)) / (steep * small(i)))
                .collect();
            let off = far(p.cell) - goes.iter().zip(&usual).map(|(a, b)| a * b).sum::<f64>();
            for i in 0..n {
                for j in 0..n {
                    m[i][j] += p.area * goes[i] * goes[j];
                }
                m[i][n] += p.area * goes[i] * off;
            }
        }
        for (i, row) in m.iter_mut().enumerate() {
            row[i] += 0.03 * row[i] + 1e-9 * all * (mean / small(i)).powi(2).max(1e-12);
        }
        let more = solve(&mut m).unwrap_or(vec![0.0; n]);
        let step: Step = usual
            .iter()
            .zip(&more)
            .enumerate()
            .map(
                |(i, (a, b))| {
                    if small(i) == little { (a + b).clamp(0.0, 4.0 * mean) } else { (a + b).max(0.0) }
                },
            )
            .collect();
        // As far along that step as the volume says.
        let after = |k: f64| {
            let me = self.gone(&step.iter().map(|v| v * k).collect::<Vec<_>>());
            (count(&me.faces(), me.middle()).volume, me)
        };
        let (mut low, mut high) = (0.0, 1.0);
        while after(high).0 > want && high < 1e4 {
            (low, high) = (high, 2.0 * high);
        }
        for _ in 0..14 {
            let k = 0.5 * (low + high);
            *if after(k).0 > want { &mut low } else { &mut high } = k;
        }
        *self = Self { left, ..after(0.5 * (low + high)).1 };
        if !self.sides.is_empty() && self.round > EGG {
            // The egg between its sides is a little smaller, and grows until it holds as much.
            let volume = count(&self.faces(), self.middle()).volume;
            self.sides.clear();
            let [mid, half] = self.middle();
            let is_ = 4.0 / 3.0 * PI * half.into_iter().product::<f64>();
            let k = (volume / is_).cbrt();
            (self.lo, self.hi) = (mad(mid, half, -k), mad(mid, half, k));
        }
    }
}
/// The way from the middle straight out to a side.
fn points(s: &Side, mid: V, half: V) -> V {
    let g = s.gradient(mid);
    if len(g) > 0.5 * s.a.iter().map(|v| v.abs()).fold(0.0, f64::max) * len(half) && len(g) > 1e-9 {
        return unit(g);
    }
    // Round about the middle itself: any way will do on which it bends, and the longest step tells best.
    let ways = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    ways.into_iter().max_by(|a, b| dot(s.bend(*a), *a).total_cmp(&dot(s.bend(*b), *b))).unwrap_or(ways[0])
}
/// A side that goes through this place instead, and again counts metres there.
fn back(s: &Side, through: V) -> Side {
    let c = s.c - s.value(through);
    let k = 1.0 / len(s.gradient(through)).max(1e-9);
    Side { a: s.a.map(|v| v * k), b: mul(s.b, k), c: c * k, tip: s.tip }
}
/// The ball that is as wide as this each way.
fn egg(mid: V, half: V) -> Side {
    let least = half.into_iter().fold(f64::MAX, f64::min);
    let a = half.map(|h| 0.5 * least / (h * h));
    Side {
        a: [a[0], a[1], a[2], 0.0, 0.0, 0.0],
        b: [0, 1, 2].map(|k| -2.0 * a[k] * mid[k]),
        c: (0..3).map(|k| a[k] * mid[k] * mid[k]).sum::<f64>() - 0.5 * least,
        tip: None,
    }
}
/// A side on its way to the egg that touches it from inside.
fn bent(s: &Side, mid: V, half: V, round: f64) -> Side {
    let n = points(s, mid, half);
    let far = s.span(mid, n).map_or(0.0, |t| t[1]);
    // How far the egg reaches that way, and how much larger the one is that touches.
    let reach = len([0, 1, 2].map(|k| n[k] * half[k])).max(1e-12);
    let e = egg(mid, mul(half, far / reach));
    let touch = [0, 1, 2].map(|k| mid[k] + n[k] * half[k] * half[k] * far / (reach * reach));
    let e = back(&e, touch);
    let mix = |a: f64, b: f64| (1.0 - round) * a + round * b;
    Side {
        a: std::array::from_fn(|i| mix(s.a[i], e.a[i])),
        b: std::array::from_fn(|k| mix(s.b[k], e.b[k])),
        c: mix(s.c, e.c),
        tip: None,
    }
}
/// From where to where a way runs inside all sides, and which it enters and leaves by.
fn through(sides: &[Side], o: V, d: V) -> Option<([f64; 2], [usize; 2])> {
    let (mut t, mut who) = ([f64::NEG_INFINITY, f64::INFINITY], [0; 2]);
    for (i, s) in sides.iter().enumerate() {
        let [a, b] = s.span(o, d)?;
        if a > t[0] {
            (t[0], who[0]) = (a, i);
        }
        if b < t[1] {
            (t[1], who[1]) = (b, i);
        }
    }
    (t[0] < t[1]).then_some((t, who))
}
/// What a shape holds and weighs.
struct Sums {
    volume: f64,
    area: f64,
    /// As in [`Solid::weight`].
    weight: [V; 2],
}
/// By ways from its middle to all sides, as even as they can be in a shape that is as wide everywhere. A surface that bends
/// away from a level grid by less than its spacing would not be noticed there; the length of these ways notices it.
fn count(sides: &[Side], [mid, half]: [V; 2]) -> Sums {
    let (mut volume, mut area, mut first, mut second) = (0.0, 0.0, [0.0; 3], [0.0; 3]);
    let each = 4.0 * PI / WAYS as f64;
    for i in 0..WAYS {
        let z = 1.0 - (2.0 * i as f64 + 1.0) / WAYS as f64;
        let (s, c) = (i as f64 * 2.399_963_229_728_653).sin_cos();
        let u = [(1.0 - z * z).sqrt() * c, (1.0 - z * z).sqrt() * s, z];
        let d = [0, 1, 2].map(|k| u[k] * half[k]);
        let Some((t, who)) = through(sides, mid, d) else { continue };
        let (r, n) = (t[1], unit(sides[who[1]].gradient(mad(mid, d, t[1]))));
        volume += each * r.powi(3) / 3.0;
        area += each * r * r / dot(n, d).max(1e-9);
        for k in 0..3 {
            first[k] += each * r.powi(4) / 4.0 * d[k];
            second[k] += each * r.powi(5) / 5.0 * d[k] * d[k];
        }
    }
    let off = mul(first, 1.0 / volume);
    let s = [0, 1, 2].map(|k| second[k] / volume - off[k] * off[k]);
    let all: f64 = half.into_iter().product();
    Sums {
        volume: volume * all,
        area: area * all,
        weight: [add(mid, off), [s[1] + s[2], s[2] + s[0], s[0] + s[1]]],
    }
}
/// A box around what these sides hold, within the one that it had.
fn around(sides: &[Side], mid: V, lo: V, hi: V) -> [V; 2] {
    const N: usize = 16;
    let (mut low, mut high) = (lo, hi);
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let mut d = [0.0; 3];
        d[k] = 1.0;
        let straight = through(sides, mid, d).map_or([0.0; 2], |t| t.0);
        let mut ends = straight;
        for q in 0..N * N {
            let mut o = mid;
            o[i] = lo[i] + (hi[i] - lo[i]) * ((q % N) as f64 + 0.5) / N as f64;
            o[j] = lo[j] + (hi[j] - lo[j]) * ((q / N) as f64 + 0.5) / N as f64;
            if let Some((t, _)) = through(sides, o, d) {
                ends = [ends[0].min(t[0]), ends[1].max(t[1])];
            }
        }
        // Widest somewhere beside the middle, it may be a little wider still between two of these ways.
        let size = hi[k] - lo[k];
        let more = |i: usize| if (ends[i] - straight[i]).abs() > 1e-6 * size { size / N as f64 } else { 0.0 };
        low[k] = (mid[k] + ends[0] - more(0)).max(lo[k]);
        high[k] = (mid[k] + ends[1] + more(1)).min(hi[k]);
    }
    [low, high]
}
/// Equations with their right sides in the last column.
fn solve(m: &mut [Vec<f64>]) -> Option<Vec<f64>> {
    let n = m.len();
    for i in 0..n {
        let k = (i..n).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        if m[k][i].abs() < 1e-300 {
            return None;
        }
        m.swap(i, k);
        let own = m[i].clone();
        for (_, row) in m.iter_mut().enumerate().filter(|r| r.0 != i) {
            let f = row[i] / own[i];
            row.iter_mut().zip(&own).skip(i).for_each(|(v, o)| *v -= f * o);
        }
    }
    Some((0..n).map(|i| m[i][n] / m[i][i]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{World, heat::Grid};

    /// Lets a piece of ice melt with this many metres per second at each place of its surface, and says how it goes on.
    fn melts(text: &str, speed: impl Fn(V, V) -> f64, until: f64) -> (Thaw, Solid) {
        let w = World::read(text).unwrap();
        let mut b = w.bodies[0].clone();
        let mut t = Thaw::new(&b.part.solid);
        while t.left > until * t.first {
            let g = Grid::new(&b, 6000);
            let mut area = vec![0.0; g.boxes.len()];
            g.skin.iter().for_each(|p| area[p.cell] += p.area);
            let all: f64 = g.boxes.iter().map(|c| c.fill).sum::<f64>() * g.volume();
            let mut molten = vec![0.0; g.boxes.len()];
            let total: f64 = g.skin.iter().map(|p| p.area * speed(p.at, p.out)).sum();
            let time = 0.03 * all / total;
            for p in &g.skin {
                molten[p.cell] += p.area * speed(p.at, p.out) * time / (g.boxes[p.cell].fill * g.volume());
            }
            t.melt(&g, &molten, t.left * 0.97);
            b.part.solid = t.solid();
        }
        let [is_, area] = b.part.solid.measure(150);
        let [_, known] = b.part.solid.size();
        println!("{is_:.4e} m³ for {:.4e}, {area:.4e} m² for {known:.4e}", t.left);
        assert!((is_ / t.left - 1.0).abs() < 0.01 && (area / known - 1.0).abs() < 0.02);
        (t, b.part.solid)
    }
    #[test]
    fn a_ball_that_melts_evenly_stays_a_ball() {
        let (_, s) = melts("ball 20 mm ice", |_, _| 1e-5, 0.3);
        let size = sub(s.hi, s.lo);
        let want = 0.02 * 0.3f64.cbrt();
        println!("{size:?}, should be {want}");
        assert!(size.iter().all(|l| (l / want - 1.0).abs() < 0.01));
    }
    #[test]
    fn a_ball_that_melts_from_below_goes_up() {
        // Everywhere as fast along z as a level surface that comes up.
        let (_, s) = melts("ball 20 mm ice", |_, n| 1e-5 * (-n[2]).max(0.0), 0.7);
        println!("{:?} to {:?}", s.lo, s.hi);
        assert!(s.lo[2] > -0.0085 && s.hi[2] > 0.0092, "{:?} to {:?}", s.lo, s.hi);
    }
    #[test]
    fn a_cube_becomes_round() {
        // Twice as fast at its corners as in the middle of a side.
        let fast = |p: V, _: V| 1e-5 * (1.0 + 0.5 * (dot(p, p) / 1e-4 - 1.0).max(0.0));
        for (left, most) in [(0.8, 1.0), (0.3, 1.0)] {
            let (t, s) = melts("cube 20 mm ice", fast, left);
            let d = unit([1.0; 3]);
            let corner = s.meet([0.0; 3], d, 0.0, true).unwrap().t / (0.5 * (s.hi[0] - s.lo[0]));
            println!(
                "{left}: {} sides, round {:.2}, corner at {corner:.3} half widths, {:?}",
                s.keep.len(),
                t.round,
                s.hi
            );
            assert!(corner < 1.7 && corner >= most - 1e-6);
            let size = sub(s.hi, s.lo);
            assert!(size.iter().all(|l| (l / size[0] - 1.0).abs() < 0.01));
        }
    }
    #[test]
    fn whatever_it_is_it_melts_away() {
        for what in
            ["rod 10 x 40 mm ice", "disc 30 x 8 mm ice", "block 30 x 20 x 10 mm ice", "prism 20 x 30 mm ice"]
        {
            let t0 = std::time::Instant::now();
            let (t, s) = melts(what, |_, _| 1e-5, 0.02);
            println!(
                "{what}: {} sides, {:?} to {:?}, round {:.2}, {:?}",
                s.keep.len(),
                s.lo,
                s.hi,
                t.round,
                t0.elapsed()
            );
        }
    }
}
