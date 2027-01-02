//! Heat inside things: it flows from hot to cold, enters and leaves through the surface, and melts what gets hot enough.
//!
//! Every body carries its own grid of small boxes. A box that the surface cuts keeps its true share of the volume, of
//! the openings to its neighbours and of the surface, so a ball loses heat like a ball and not like a pile of bricks.
//! What a box stores is its heat content, not its temperature; at a melting point heat goes in without warming it.
//! Each step is made of many small ones (Runge-Kutta-Legendre, Meyer et al. 2014), which stays stable at a step that
//! grows with the square of their number. The same scheme runs on the graphics card; this one, in double precision, is
//! what that is checked against.
use crate::{
    shape::{Side, Solid},
    share::{Shared, conductance},
    vec::*,
    world::{Body, Drive, World},
};
use gnostic_matter::{ATMOSPHERE, Material, Oxide, STEFAN, planck};
use std::{
    collections::{BTreeMap, HashMap},
    f64::consts::PI,
    sync::{Arc, Mutex},
};

/// Grid of one body, in the body's own directions.
#[derive(Clone, Debug)]
pub struct Grid {
    pub lo: V,
    pub step: V,
    pub n: [usize; 3],
    pub boxes: Vec<Cell>,
    /// The bare surface, piece by piece, in the order of the boxes.
    pub skin: Vec<Patch>,
}
/// What one side of a body shows inside one box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub cell: usize,
    /// Number of the side as [`Solid::side`] counts.
    pub side: usize,
    /// Middle, and the direction out of the body.
    pub at: V,
    pub out: V,
    pub area: f64,
}
impl Patch {
    /// Another piece of the same side in the same box.
    fn join(&mut self, p: &Self) {
        let w = self.area + p.area;
        if w > 0.0 {
            self.at = add(mul(self.at, self.area / w), mul(p.at, p.area / w));
            self.out = add(mul(self.out, self.area / w), mul(p.out, p.area / w));
            self.area = w;
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    /// Open share of the faces towards higher x, y and z.
    pub open: V,
    /// Share of the box that is filled.
    pub fill: f64,
    /// Bare surface in m².
    pub bare: f64,
    /// Surface that a [`Drive`] acts on, in m², and which one.
    pub driven: f64,
    pub drive: u8,
}
/// Heat that is brought to one spot of a surface from outside, as by a torch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torch {
    pub body: usize,
    /// In the body's own directions.
    pub at: V,
    /// Metres until it is down to 37 %.
    pub wide: f64,
    /// What it brings to a cold surface.
    pub watts: f64,
    /// Kelvin of the flame: a surface as hot as that takes nothing more. Without an end for a beam of light.
    pub flame: f64,
}
/// W/m² from which on it makes a surface hotter than what is under it.
pub const LIT: f64 = 1.0;
/// Acetylene in oxygen.
pub const FLAME: f64 = 3373.0;
impl Torch {
    /// One over the warmth of the flame above the room.
    pub fn fades(&self) -> f64 {
        1.0 / (self.flame - 293.0)
    }
    /// Share of that which a surface still takes when it is this warm.
    pub fn fading(&self, kelvin: f64) -> f64 {
        (1.0 - (kelvin - 293.0) * self.fades()).clamp(0.0, 1.0)
    }
    fn share(&self, p: V) -> f64 {
        let d = sub(p, self.at);
        (-dot(d, d) / (self.wide * self.wide)).exp()
    }
}
impl Grid {
    /// About this many boxes, fewer across thin directions.
    pub fn new(b: &Body, boxes: usize) -> Self {
        let s = &b.part.solid;
        let size = sub(s.hi, s.lo);
        // Thin directions get a few boxes, the others share what is left evenly.
        const LEAST: f64 = 6.0;
        let mut n = [0.0; 3];
        for _ in 0..3 {
            let free: Vec<usize> = (0..3).filter(|k| n[*k] == 0.0).collect();
            let taken: f64 = n.iter().filter(|v| **v > 0.0).product();
            let room: f64 = free.iter().map(|k| size[*k]).product();
            let h = (room * taken / boxes as f64).powf(1.0 / free.len().max(1) as f64);
            let thin: Vec<usize> = free.iter().copied().filter(|k| size[*k] / h < LEAST).collect();
            if thin.is_empty() || thin.len() == free.len() {
                for k in free {
                    n[k] = (size[k] / h).max(LEAST);
                }
                break;
            }
            for k in thin {
                n[k] = LEAST;
            }
        }
        // Longer than wide is fine for a box, shorter than the thin directions need is only work.
        let least = [0, 1, 2]
            .map(|k| size[k] / n[k])
            .into_iter()
            .fold(0.0, f64::max)
            .min([0, 1, 2].map(|k| size[k] / LEAST).into_iter().fold(f64::MAX, f64::min));
        let n = [0, 1, 2].map(|k| n[k].min((size[k] / least).max(LEAST)).round().max(2.0) as usize);
        let step = [0, 1, 2].map(|k| size[k] / n[k] as f64);
        let mut g =
            Self { lo: s.lo, step, n, boxes: vec![Cell::default(); n[0] * n[1] * n[2]], skin: vec![] };
        g.cut(b);
        g
    }
    /// For the same body after it has lost some of its surface: the same boxes, cut anew. Also for every box that held some of
    /// it until now the one that has to answer for that from now on.
    pub fn again(&self, b: &Body) -> (Self, Vec<usize>) {
        let mut g = Self { boxes: vec![Cell::default(); self.boxes.len()], skin: vec![], ..*self };
        let mut to = g.cut(b);
        for c in (0..to.len()).filter(|c| self.boxes[*c].fill > 0.0) {
            if g.boxes[to[c]].fill > 0.0 {
                continue;
            }
            let m = self.middle(c);
            let far = |o: &usize| len(sub(self.middle(*o), m));
            let full = || (0..g.boxes.len()).filter(|o| g.boxes[*o].fill > 0.0);
            to[c] = g.near(m).or_else(|| full().min_by(|a, b| far(a).total_cmp(&far(b)))).unwrap_or(c);
        }
        (g, to)
    }
    /// The same for many, `boxes` for each. What was asked for before is not worked out again: worlds are set up anew
    /// whenever somebody changes a word in them.
    pub fn all(bodies: &[Body], boxes: &[usize]) -> Vec<Self> {
        type Known = (Solid, Vec<Drive>, usize, Arc<Grid>);
        static KNOWN: Mutex<Vec<Known>> = Mutex::new(vec![]);
        // Together no more than this many boxes, each of which takes some sixty bytes.
        const MOST: usize = 400_000;
        let known = |b: &Body, n: usize| {
            let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
            let at = all.iter().position(|k| k.2 == n && k.0 == b.part.solid && k.1 == b.drives);
            let one = at.map_or_else(
                || (b.part.solid.clone(), b.drives.clone(), n, Arc::new(Self::new(b, n))),
                |i| all.remove(i),
            );
            // Last comes what was asked for last.
            let grid = one.3.clone();
            all.push(one);
            let mut room = MOST;
            let fits = |k: &&Known| room.checked_sub(k.3.boxes.len()).inspect(|r| room = *r).is_some();
            let old = all.len() - all.iter().rev().take_while(fits).count();
            all.drain(..old);
            grid
        };
        bodies.iter().zip(boxes).map(|(b, n)| (*known(b, *n)).clone()).collect()
    }
    pub fn at(&self, [i, j, k]: [usize; 3]) -> usize {
        i + self.n[0] * (j + self.n[1] * k)
    }
    pub fn place(&self, c: usize) -> [usize; 3] {
        [c % self.n[0], c / self.n[0] % self.n[1], c / (self.n[0] * self.n[1])]
    }
    /// Middle of a box.
    pub fn middle(&self, c: usize) -> V {
        let p = self.place(c);
        [0, 1, 2].map(|k| self.lo[k] + (p[k] as f64 + 0.5) * self.step[k])
    }
    pub fn volume(&self) -> f64 {
        self.step.iter().product()
    }
    /// W/m² in the middle of a spot of heat, so that all of it together brings its watts.
    pub fn brightest(&self, t: &Torch) -> f64 {
        let sum: f64 = self
            .boxes
            .iter()
            .enumerate()
            .filter(|b| b.1.bare > 0.0)
            .map(|(c, b)| b.bare * t.share(self.middle(c)))
            .sum();
        if sum > 0.0 { t.watts / sum } else { 0.0 }
    }
    /// W/m² that it brings to the bare surface of every box while that is cold.
    pub fn lit(&self, t: &Torch) -> Vec<f64> {
        let most = self.brightest(t);
        (0..self.boxes.len()).map(|c| most * t.share(self.middle(c))).collect()
    }
    fn faces(&self) -> V {
        [self.step[1] * self.step[2], self.step[2] * self.step[0], self.step[0] * self.step[1]]
    }
    fn stride(&self) -> [usize; 3] {
        [1, self.n[0], self.n[0] * self.n[1]]
    }
    // Places count through several lists at once here and below.
    #[allow(clippy::needless_range_loop)]
    fn cut(&mut self, b: &Body) -> Vec<usize> {
        const FINE: usize = 8;
        let s = &b.part.solid;
        let round = 0.5 * len(self.step);
        let share = |lo: V, hi: V| {
            // How much of a flat or full piece is inside, by a fine raster.
            let edge = mul(sub(hi, lo), 0.5 / FINE as f64);
            if let Some(all) = s.whole(add(lo, edge), sub(hi, edge)) {
                return f64::from(all);
            }
            // A straight way meets what bulges outwards once, and the one hollow in it once more.
            if s.cut.len() < 2 {
                let fine = FINE / 2;
                let along = if hi[0] > lo[0] { 0 } else { 1 };
                let (i, j) = if along == 0 { (1, 2) } else { (0, 2) };
                let count = [i, j].map(|k| if hi[k] > lo[k] { fine } else { 1 });
                let at = |k: usize, i: usize, n: usize| lo[k] + (hi[k] - lo[k]) * (i as f64 + 0.5) / n as f64;
                let mut d = [0.0; 3];
                d[along] = hi[along] - lo[along];
                let mut sum = 0.0;
                for a in 0..count[0] {
                    for b in 0..count[1] {
                        let mut o = lo;
                        (o[i], o[j]) = (at(i, a, count[0]), at(j, b, count[1]));
                        let within = |sides: &[Side], ends: [f64; 2]| {
                            sides.iter().try_fold(ends, |e, q| {
                                let t = q.span(o, d)?;
                                Some([e[0].max(t[0]), e[1].min(t[1])]).filter(|e| e[1] > e[0])
                            })
                        };
                        let Some(ends) = within(&s.keep, [0.0, 1.0]) else { continue };
                        let hole = s.cut.first().and_then(|c| within(c, ends)).map_or(0.0, |e| e[1] - e[0]);
                        sum += ends[1] - ends[0] - hole;
                    }
                }
                return sum / (count[0] * count[1]) as f64;
            }
            let count = [0, 1, 2].map(|k| if hi[k] > lo[k] { FINE } else { 1 });
            let at = |k: usize, i: usize| lo[k] + (hi[k] - lo[k]) * (i as f64 + 0.5) / count[k] as f64;
            let mut hits = 0;
            for i in 0..count[0] {
                for j in 0..count[1] {
                    for k in 0..count[2] {
                        hits += usize::from(s.holds([at(0, i), at(1, j), at(2, k)]));
                    }
                }
            }
            hits as f64 / (count[0] * count[1] * count[2]) as f64
        };
        let clear: Vec<Option<bool>> =
            (0..self.boxes.len()).map(|c| s.clear(self.middle(c), round)).collect();
        for c in 0..self.boxes.len() {
            let (p, m) = (self.place(c), self.middle(c));
            let h = mul(self.step, 0.5);
            self.boxes[c].fill = match clear[c] {
                Some(v) => f64::from(v),
                None => share(sub(m, h), add(m, h)),
            };
            for k in 0..3 {
                if p[k] + 1 == self.n[k] {
                    continue;
                }
                let next = c + self.stride()[k];
                self.boxes[c].open[k] = match (clear[c], clear[next]) {
                    (Some(v), _) | (_, Some(v)) => f64::from(v),
                    _ => {
                        // The face between the two: no thickness in this direction.
                        let (mut lo, hi) = (sub(m, h), add(m, h));
                        lo[k] = hi[k];
                        share(lo, hi)
                    }
                };
            }
        }
        // An opening into nothing, which a coarse raster may see at a sharp corner, would let heat vanish.
        for c in 0..self.boxes.len() {
            for (k, s) in self.stride().into_iter().enumerate() {
                if self.boxes[c].open[k] > 0.0 && (self.boxes[c].fill == 0.0 || self.boxes[c + s].fill == 0.0)
                {
                    self.boxes[c].open[k] = 0.0;
                }
            }
        }
        let to = self.join();
        let ends: Vec<_> = b
            .drives
            .iter()
            .map(|d| match d {
                Drive::Hold { end, .. } | Drive::Feed { end, .. } => *end,
            })
            .collect();
        for mut p in self.surface(s) {
            let Some(c) = Some(to[p.cell]).filter(|c| self.boxes[*c].fill > 0.0).or(self.near(p.at)) else {
                continue;
            };
            p.cell = c;
            let at = self.place(c);
            let held = ends.iter().position(|e| {
                at[e.axis] == if e.far { self.n[e.axis] - 1 } else { 0 }
                    && p.out[e.axis] * if e.far { 1.0 } else { -1.0 } > 0.7
            });
            if let Some(i) = held {
                self.boxes[c].driven += p.area;
                self.boxes[c].drive = i as u8 + 1;
            } else {
                self.boxes[c].bare += p.area;
                self.skin.push(p);
            }
        }
        self.skin.sort_by_key(|p| p.cell);
        // Volume and surface as the formula has them, not as the raster counted.
        let [volume, area] = s.size();
        let whole = self.volume();
        let (v, a) =
            self.boxes.iter().fold((0.0, 0.0), |t, c| (t.0 + c.fill * whole, t.1 + c.bare + c.driven));
        for c in &mut self.boxes {
            c.fill *= volume / v;
            c.bare *= area / a;
            c.driven *= area / a;
        }
        self.skin.iter_mut().for_each(|p| p.area *= area / a);
        to
    }
    /// All pieces of the surface. Sticks along the three directions pierce it; a crossing counts by how squarely it meets
    /// the surface, and over all three directions every piece then counts by its area.
    fn surface(&self, s: &Solid) -> Vec<Patch> {
        const FINE: usize = 4;
        let mut all: Vec<Patch> = vec![];
        for k in 0..3 {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let fine = [i, j].map(|a| self.step[a] / FINE as f64);
            let mut d = [0.0; 3];
            d[k] = 1.0;
            for q in 0..self.n[i] * self.n[j] {
                // What sticks through the same column of boxes meet is mostly the same.
                let first = all.len();
                for r in 0..FINE * FINE {
                    let a = q % self.n[i] * FINE + r % FINE;
                    let b = q / self.n[i] * FINE + r / FINE;
                    let mut o = self.lo;
                    o[i] += (a as f64 + 0.5) * fine[0];
                    o[j] += (b as f64 + 0.5) * fine[1];
                    o[k] -= self.step[k];
                    let mut inside = false;
                    s.meets(o, d, |m| {
                        let at = mad(o, d, m.t);
                        // A side that runs along between two boxes belongs to the one that it closes.
                        let within = mad(at, d, 1e-6 * self.step[k] * if inside { -1.0 } else { 1.0 });
                        let p = [0, 1, 2].map(|a| {
                            (((within[a] - self.lo[a]) / self.step[a]).max(0.0) as usize).min(self.n[a] - 1)
                        });
                        let area = m.normal[k].abs() * fine[0] * fine[1];
                        let p = Patch { cell: self.at(p), side: m.side, at, out: m.normal, area };
                        match all[first..].iter_mut().find(|o| (o.cell, o.side) == (p.cell, p.side)) {
                            Some(o) => o.join(&p),
                            None => all.push(p),
                        }
                        inside = !inside;
                    });
                }
            }
        }
        all.sort_unstable_by_key(|p| (p.cell, p.side));
        let mut out: Vec<Patch> = vec![];
        for p in all {
            match out.last_mut().filter(|o| (o.cell, o.side) == (p.cell, p.side)) {
                Some(o) => o.join(&p),
                None => out.push(p),
            }
        }
        out.retain(|p| p.area > 0.0 && len(p.out) > 0.1);
        for p in &mut out {
            p.out = unit(p.out);
            // Back onto the side, from the middle of its bend.
            let q = s.side(p.side);
            for _ in 0..3 {
                let g = q.gradient(p.at);
                p.at = mad(p.at, g, -q.value(p.at) / dot(g, g).max(1e-30));
            }
        }
        out
    }
    /// The filled box at a place, or else the closest one around it.
    pub fn near(&self, at: V) -> Option<usize> {
        let x = [0, 1, 2].map(|k| (at[k] - self.lo[k]) / self.step[k]);
        let p = [0, 1, 2].map(|k| (x[k].max(0.0) as usize).min(self.n[k] - 1));
        let c = self.at(p);
        if self.boxes[c].fill > 0.0 {
            return Some(c);
        }
        let range = |k: usize| p[k].saturating_sub(1)..(p[k] + 2).min(self.n[k]);
        let mut best = (f64::MAX, None);
        for k in range(2) {
            for j in range(1) {
                for i in range(0) {
                    let c = self.at([i, j, k]);
                    let far: f64 = [i, j, k]
                        .iter()
                        .zip(x)
                        .zip(self.step)
                        .map(|((p, x), h)| ((*p as f64 + 0.5 - x) * h).powi(2))
                        .sum();
                    if self.boxes[c].fill > 0.0 && far < best.0 {
                        best = (far, Some(c));
                    }
                }
            }
        }
        best.1
    }
    /// The stone of the bench under a level rectangle: thin layers above and thicker ones below. Its boxes count from the
    /// top down, and those below hold more than one of [`Self::volume`].
    pub fn stone(lo: [f64; 2], hi: [f64; 2], most: usize) -> Self {
        const THIN: f64 = 0.3e-3;
        const MORE: f64 = 1.36;
        const LAYERS: usize = 12;
        let size = [hi[0] - lo[0], hi[1] - lo[1]];
        let wide = (size[0] * size[1] * LAYERS as f64 / most as f64).sqrt().max(0.8e-3);
        let n =
            [(size[0] / wide).ceil().max(4.0) as usize, (size[1] / wide).ceil().max(4.0) as usize, LAYERS];
        let step = [size[0] / n[0] as f64, size[1] / n[1] as f64, THIN];
        let thick = |k: usize| MORE.powi(k as i32);
        let mut g = Self {
            lo: [lo[0], lo[1], 0.0],
            step,
            n,
            boxes: vec![Cell::default(); n[0] * n[1] * n[2]],
            skin: vec![],
        };
        for c in 0..g.boxes.len() {
            let p = g.place(c);
            let side = |k: usize| if p[k] + 1 < n[k] { thick(p[2]) } else { 0.0 };
            let down = if p[2] + 1 < LAYERS { 2.0 / (thick(p[2]) + thick(p[2] + 1)) } else { 0.0 };
            let bare = if p[2] == 0 { step[0] * step[1] } else { 0.0 };
            g.boxes[c] =
                Cell { open: [side(0), side(1), down], fill: thick(p[2]), bare, driven: 0.0, drive: 0 };
            if p[2] == 0 {
                let m = g.middle(c);
                g.skin.push(Patch {
                    cell: c,
                    side: 0,
                    at: [m[0], m[1], 0.0],
                    out: [0.0, 0.0, 1.0],
                    area: bare,
                });
            }
        }
        g
    }
    /// A sliver would force tiny steps on everything. It becomes part of the neighbour it is most open to. Says where every
    /// box went.
    #[allow(clippy::needless_range_loop)]
    fn join(&mut self) -> Vec<usize> {
        let mut to: Vec<usize> = (0..self.boxes.len()).collect();
        let face = self.faces();
        for c in 0..self.boxes.len() {
            if self.boxes[c].fill == 0.0 || self.boxes[c].fill >= 0.3 {
                continue;
            }
            let p = self.place(c);
            let mut best = (0.0, c);
            for k in 0..3 {
                let s = self.stride()[k];
                if p[k] + 1 < self.n[k] && self.boxes[c].open[k] * face[k] > best.0 {
                    best = (self.boxes[c].open[k] * face[k], c + s);
                }
                if p[k] > 0 && self.boxes[c - s].open[k] * face[k] > best.0 && self.boxes[c - s].fill > 0.0 {
                    best = (self.boxes[c - s].open[k] * face[k], c - s);
                }
            }
            if best.1 != c {
                self.boxes[best.1].fill += self.boxes[c].fill;
                to[c] = best.1;
            }
            self.boxes[c] = Cell::default();
            for k in 0..3 {
                if p[k] > 0 {
                    let s = self.stride()[k];
                    self.boxes[c - s].open[k] = 0.0;
                }
            }
        }
        // What it became part of may have gone on itself.
        for c in 0..to.len() {
            while to[to[c]] != to[c] {
                to[c] = to[to[c]];
            }
        }
        to
    }
}

/// How air carries heat away from a surface at `kelvin` when only warmth stirs it: W/m²/K.
pub fn still_air(b: &Body, kelvin: f64, room: f64) -> f64 {
    let film = 0.5 * (kelvin + room);
    let (k, nu) = air(film);
    const PR: f64 = 0.71;
    let ra = |l: f64| 9.80665 / film * (kelvin - room).abs() * l.powi(3) * PR / (nu * nu);
    let (l, lies) = breadth(b);
    if lies {
        // A lying cylinder: Churchill and Chu, Int. J. Heat Mass Transfer 18, 1049 (1975).
        let f = (1.0 + (0.559f64 / PR).powf(9.0 / 16.0)).powf(8.0 / 27.0);
        return (0.60 + 0.387 * ra(l).powf(1.0 / 6.0) / f).powi(2) * k / l;
    }
    // Any compact body, by the root of its surface: Yovanovich, AIAA 87-1643 (1987).
    let f = 0.670 / (1.0 + (0.5f64 / PR).powf(9.0 / 16.0)).powf(4.0 / 9.0);
    (3.5 + f * ra(l).powf(0.25)) * k / l
}
/// How wide a body counts in the laws for air, in metres, and whether it is something long that lies across.
pub fn breadth(b: &Body) -> (f64, bool) {
    if let Some([long, cross]) = b.part.solid.wire {
        let d = (4.0 * cross / PI).sqrt();
        if long > 5.0 * d && b.pose.axes[0][2].abs() < 0.5 {
            return (d, true);
        }
    }
    (b.part.solid.size()[1].sqrt(), false)
}
/// How thick a layer of a liquid that stands still would let as much heat through as the skin of one that only warmth stirs,
/// around a body at `kelvin` in it, in metres: the same laws, with the numbers of the liquid. `None` if it has none.
pub fn still_skin(s: &Solid, lies: bool, kelvin: f64, m: &Material, bath: f64, gravity: f64) -> Option<f64> {
    let film = 0.5 * (kelvin + bath);
    let l = m.liquid(film)?;
    let (k, nu) = (m.conductivity(film)?, l.viscosity / l.density);
    let spreads = k / (l.density * m.heat_capacity(film)?);
    // Water is heaviest at 4 °C, which may lie between the two.
    let rho = |i: usize| m.liquid(kelvin + (bath - kelvin) * i as f64 / 8.0).map_or(l.density, |l| l.density);
    let off = (0..8).map(|i| (rho(i) - rho(8)).abs()).fold(0.0, f64::max) / l.density;
    let ra = |wide: f64| gravity * off * wide.powi(3) / (nu * spreads);
    let pr = nu / spreads;
    let [_, area] = s.size();
    if let Some([long, cross]) = s.wire.filter(|_| lies) {
        let d = (4.0 * cross / PI).sqrt();
        if long > 5.0 * d {
            let f = (1.0 + (0.559 / pr).powf(9.0 / 16.0)).powf(8.0 / 27.0);
            return Some(d / (0.60 + 0.387 * ra(d).powf(1.0 / 6.0) / f).powi(2));
        }
    }
    let wide = area.sqrt();
    let f = 0.670 / (1.0 + (0.5 / pr).powf(9.0 / 16.0)).powf(4.0 / 9.0);
    Some(wide / (3.5 + f * ra(wide).powf(0.25)))
}
/// The same for a level plate that is this wide and warmer than the air above it: Lloyd and Moran,
/// J. Heat Transfer 96, 443 (1974).
pub fn over_plate(wide: f64, kelvin: f64, room: f64) -> f64 {
    let film = 0.5 * (kelvin + room);
    let (k, nu) = air(film);
    // Its area over its edge.
    let l = 0.25 * wide;
    let ra = 9.80665 / film * (kelvin - room).abs() * l.powi(3) * 0.71 / (nu * nu);
    (0.54 * ra.powf(0.25)).max(1.0) * k / l
}
/// Share of the vapour in the air of the room that it could hold at most.
pub const MOIST: f64 = 0.5;
/// W/m² that leave with what evaporates. A vacuum takes everything that comes off. In air the vapour has to find its way
/// through the same thin layer as the heat, until it is strong enough to push the air away: then it boils.
pub fn steam(b: &Body, kelvin: f64, w: &World) -> f64 {
    let m = b.part.material;
    let Some([p, free, heat]) = m.vapour(kelvin).filter(|_| m.dries().is_some_and(|t| kelvin > t)) else {
        return 0.0;
    };
    if !w.air {
        return free * heat;
    }
    // The mass of its molecules, in kg/mol, from how fast they leave.
    let mol = (free / p).powi(2) * 2.0 * PI * 8.314_462_618 * kelvin;
    let share = (p / ATMOSPHERE).min(0.999);
    let part = share * mol / (share * mol + (1.0 - share) * 0.028_96);
    // Heat and vapour cross warm air about equally well (Lewis number 1); 1150 J/kg/K is the heat capacity of hot air. Water
    // is lighter and somewhat quicker (Lewis number 0.86), and there is some in the air already: on what is colder than
    // the dew point it settles.
    let (cp, there) =
        match m.vapour(w.room).filter(|_| w.room < 320.0 && m.dries().is_some_and(|t| t < 300.0)) {
            Some([p, ..]) => {
                let share = MOIST * p / ATMOSPHERE;
                (1007.0 * 0.86f64.powf(2.0 / 3.0), share * mol / (share * mol + (1.0 - share) * 0.028_96))
            }
            None => (1150.0, 0.0),
        };
    let slow = still_air(b, kelvin, w.room) / cp * ((1.0 - there) / (1.0 - part)).ln();
    // Of the molecules above a boiling surface about a fifth fall back.
    let boil = 0.82 * free * (1.0 - ATMOSPHERE / p).max(0.0);
    (slow.min(free) + boil) * heat
}
/// Heat conduction in W/m/K and kinematic viscosity in m²/s of dry air at one atmosphere, after Sutherland.
pub fn air(kelvin: f64) -> (f64, f64) {
    let t = kelvin / 273.15;
    let k = 0.02414 * t.powf(1.5) * (273.15 + 194.0) / (kelvin + 194.0);
    let mu = 1.716e-5 * t.powf(1.5) * (273.15 + 110.4) / (kelvin + 110.4);
    (k, mu * 287.05 * kelvin / 101_325.0)
}

/// What one body does at every temperature: tables with even steps, which are quick to read here and on the card.
#[derive(Clone, Debug)]
pub struct Law {
    /// Kelvin at even steps of the heat content, J/kg.
    pub kelvin: Vec<f64>,
    pub least: f64,
    pub most: f64,
    /// Conduction added up from absolute zero, W/m; heat lost by the surface, W/m²; heat made inside, W/m³. All at even
    /// steps from [`COLD`] to [`HOT`].
    pub flow: Vec<f64>,
    pub loss: Vec<f64>,
    pub gain: Vec<f64>,
    /// The parts of the loss that go off into the open air, as warmth and as vapour, and that is radiation, both less what the
    /// room gives back. Under something close by the air stands still and is full of vapour: neither goes off there.
    pub air: Vec<f64>,
    pub glow: Vec<f64>,
    /// Only the warmth that the air carries away.
    pub warmth: Vec<f64>,
    /// Share of a black body's heat that the surface takes, for [`SURFACES`] temperatures of its own times [`SOURCES`] of the
    /// body that sends it, both in even steps of their logarithm from [`COLD`] to [`HOT`].
    pub take: Vec<f64>,
    pub density: f64,
    /// What changes with a film of oxide, for metals that get one.
    pub film: Option<Film>,
}
/// A film of oxide, at the even steps of [`Law`], and for each of [`FILMS`] thicknesses.
#[derive(Clone, Debug)]
pub struct Film {
    /// The logarithm of the seconds until it is 100 nm thick, and the power of its thickness that the time goes by.
    pub wait: Vec<f64>,
    pub power: Vec<f64>,
    /// W/m² that the surface radiates more than when it is bare.
    pub more: Vec<Vec<f64>>,
    /// As [`Law::take`].
    pub take: Vec<Vec<f64>>,
}
/// Thicknesses of 40 nm and more, each twice the last. In between, a straight line.
pub const FILMS: usize = 10;
const THIN: f64 = 40.0;
pub fn film_level(nm: f64) -> f64 {
    let x = (nm / THIN).clamp(0.0, (1 << (FILMS - 1)) as f64);
    if x < 1.0 {
        return x;
    }
    let twice = (x as usize).ilog2();
    f64::from(twice) + x / f64::from(1 << twice)
}
/// Between a bare surface and the levels of a film.
fn by_film(nm: f64, bare: f64, level: impl Fn(usize) -> f64) -> f64 {
    let x = film_level(nm);
    let i = (x as usize).min(FILMS - 1);
    let low = if i == 0 { bare } else { level(i - 1) };
    low + (level(i) - low) * (x - i as f64)
}
pub const SURFACES: usize = 12;
pub const SOURCES: usize = 24;
pub const COLD: f64 = 200.0;
pub const HOT: f64 = 4248.0;
/// Two kelvin each.
pub const STEPS: usize = 2025;
pub const CONTENTS: usize = 16384;
fn even(t: &[f64], x: f64) -> f64 {
    let x = x.min(t.len() as f64 - 1.0);
    let i = (x.max(0.0) as usize).min(t.len() - 2);
    t[i] + (t[i + 1] - t[i]) * (x - i as f64)
}
fn by_kelvin(t: &[f64], k: f64) -> f64 {
    even(t, (k - COLD) * (STEPS - 1) as f64 / (HOT - COLD))
}
/// How much of a black body's heat a surface takes and sends out.
struct Black {
    /// By wavelength for every temperature of the surface, and the weight of the wavelengths for every one of the source.
    part: Vec<Vec<f64>>,
    um: Vec<f64>,
}
impl Black {
    const COARSE: usize = 60;
    /// At so many temperatures, from how much of a wavelength a surface sends out.
    fn new(many: usize, share: impl Fn(f64, f64) -> f64) -> Self {
        // Even steps of the logarithm, from where the hottest has hardly begun to shine to where the coldest has ended.
        let (lo, hi) = (300.0 / HOT, 60_000.0 / COLD);
        const N: usize = 256;
        let um: Vec<f64> = (0..N).map(|i| lo * (hi / lo).powf((i as f64 + 0.5) / N as f64)).collect();
        let spot = |i: usize| COLD * (HOT / COLD).powf(i as f64 / (many - 1) as f64);
        let part = (0..many).map(|i| um.iter().map(|um| share(*um, spot(i))).collect()).collect();
        Self { part, um }
    }
    /// For a body whose ways through are this long on average, in metres.
    fn of(m: &'static Material, chord: f64) -> Arc<Self> {
        // Slow to work out, and the same for every piece that lets nothing through.
        type Known = (&'static str, f64, bool, Arc<Black>);
        static KNOWN: Mutex<Vec<Known>> = Mutex::new(vec![]);
        const MOST: usize = 48;
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = known.iter().find(|k| k.0 == m.id && (k.1 == chord || k.2 && chord >= k.1)) {
            return k.3.clone();
        }
        let all = Arc::new(Self::new(Self::COARSE, |um, k| m.emittance(um, k, chord)));
        let passes = |um: f64| {
            !m.opaque() && [COLD, 300.0, 1000.0, HOT].iter().any(|k| m.absorption(um, *k) * chord < 40.0)
        };
        let thick = !all.um.iter().any(|um| passes(*um));
        if known.len() == MOST {
            known.remove(0);
        }
        known.push((&m.id, chord, thick, all.clone()));
        all
    }
    fn weights(&self, source: f64) -> Vec<f64> {
        let w: Vec<f64> = self.um.iter().map(|um| planck(um * 1e-6, source) * um).collect();
        let all: f64 = w.iter().sum();
        w.iter().map(|w| w / all).collect()
    }
    fn take(&self, kelvin: f64, weights: &[f64]) -> f64 {
        let last = (self.part.len() - 1) as f64;
        let x = ((kelvin / COLD).ln() / (HOT / COLD).ln() * last).clamp(0.0, last - 0.001);
        let (i, f) = (x as usize, x.fract());
        let (a, b) = (&self.part[i], &self.part[i + 1]);
        a.iter().zip(b).zip(weights).map(|((a, b), w)| w * (a + (b - a) * f)).sum()
    }
}
impl Law {
    pub fn new(b: &Body, w: &World) -> Self {
        let m = b.part.material;
        let [volume, area] = b.part.solid.size();
        let chord = if b.part.skin.is_some() { 1.0 } else { 4.0 * volume / area };
        let face = b.part.face();
        let black = Black::of(face, chord);
        let cross = b.part.solid.wire.map_or(1.0, |w| w[1]);
        let mut law = Self::of(
            m,
            w,
            |own, source| black.take(own, source),
            |t| black.weights(t),
            |k| if w.air { still_air(b, k, w.room) } else { 0.0 },
            |k| {
                // Where measurements end, so does warming.
                steam(b, k, w) + 1e7 * (k - m.hottest().unwrap_or(HOT)).max(0.0)
            },
            |k| m.resistivity(k).unwrap_or(0.0) * (b.current / cross).powi(2),
        );
        if w.air {
            for (i, a) in law.air.iter_mut().enumerate() {
                *a += steam(b, COLD + (HOT - COLD) * i as f64 / (STEPS - 1) as f64, w);
            }
        }
        if let Some(o) = b.part.grows() {
            law.film = Some(Film::new(m, o, &law, w));
        }
        law
    }
    /// The bench: black to heat, and warm spots on it stir the air as warm plates of 50 mm do.
    pub fn stone(w: &World) -> Self {
        let m = Material::stone();
        let end = m.hottest().unwrap_or(HOT);
        Self::of(
            m,
            w,
            |_, _| 1.0,
            |_| vec![],
            |k| if w.air { over_plate(0.05, k, w.room) } else { 0.0 },
            |k| 1e7 * (k - end).max(0.0),
            |_| 0.0,
        )
    }
    fn of(
        m: &'static Material,
        w: &World,
        take: impl Fn(f64, &[f64]) -> f64,
        source: impl Fn(f64) -> Vec<f64>,
        air: impl Fn(f64) -> f64,
        more: impl Fn(f64) -> f64,
        gain: impl Fn(f64) -> f64,
    ) -> Self {
        let at = |i: usize| COLD + (HOT - COLD) * i as f64 / (STEPS - 1) as f64;
        let table = |f: &dyn Fn(f64) -> f64| (0..STEPS).map(|i| f(at(i))).collect::<Vec<f64>>();
        // The share of a black body's heat that it sends out changes slowly: a few points are enough.
        let (glow, take) = radiates(&take, &source, w.room);
        let mut law = Self {
            kelvin: vec![],
            least: m.enthalpy(COLD).unwrap_or(0.0),
            most: m.enthalpy(HOT).unwrap_or(1.0),
            flow: table(&|k| m.conduction(k).unwrap_or(0.0)),
            loss: vec![],
            gain: table(&gain),
            air: table(&|k| air(k) * (k - w.room)),
            warmth: vec![],
            glow,
            take,
            density: m.density,
            film: None,
        };
        law.warmth.clone_from(&law.air);
        law.loss = (0..STEPS).map(|i| law.air[i] + law.glow[i] + more(at(i))).collect();
        law.kelvin = (0..CONTENTS)
            .map(|i| {
                let j = law.least + (law.most - law.least) * i as f64 / (CONTENTS - 1) as f64;
                m.temperature(j).map_or(w.room, |t| t.0)
            })
            .collect();
        law
    }
    pub fn air(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.air, kelvin)
    }
    pub fn warmth(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.warmth, kelvin)
    }
    /// A surface is a little cooler than the middle of its box, by what heat needs to get there over so many metres. So it
    /// loses this part of what it would lose otherwise.
    pub fn cooler(&self, loss: impl Fn(f64) -> f64, kelvin: f64, way: f64) -> f64 {
        let slope =
            (loss(kelvin + 1.0) - loss(kelvin - 1.0)) / (self.flow(kelvin + 1.0) - self.flow(kelvin - 1.0));
        1.0 / (1.0 + (slope * way).max(0.0))
    }
    /// How hot a surface gets where a torch brings it `lit` W/m²: hotter than the middle of its box, until what it does not
    /// lose goes on to there. Water would otherwise get as hot as the flame inside before it boils away outside.
    pub fn under(&self, loss: impl Fn(f64) -> f64, lit: impl Fn(f64) -> f64, kelvin: f64, way: f64) -> f64 {
        let past = |t: f64| (loss(t) - lit(t)) * way + self.flow(t) - self.flow(kelvin);
        let (mut low, mut high) = if past(kelvin) > 0.0 { (COLD, kelvin) } else { (kelvin, HOT) };
        for _ in 0..50 {
            let t = 0.5 * (low + high);
            if past(t) > 0.0 { high = t } else { low = t }
        }
        0.5 * (low + high)
    }
    pub fn glow(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.glow, kelvin)
    }
    /// The same under so many nanometres of oxide.
    pub fn glow_under(&self, nm: f64, kelvin: f64) -> f64 {
        self.glow(kelvin) + self.more(nm, kelvin)
    }
    fn more(&self, nm: f64, kelvin: f64) -> f64 {
        self.film.as_ref().map_or(0.0, |f| by_film(nm, 0.0, |i| by_kelvin(&f.more[i], kelvin)))
    }
    /// Heat conduction at a temperature, as the slope of its sum.
    pub fn conducts(&self, kelvin: f64) -> f64 {
        0.25 * (self.flow(kelvin + 2.0) - self.flow(kelvin - 2.0))
    }
    /// Share of the heat from a black body at `source` that a surface takes, under so many nanometres of oxide.
    pub fn takes_under(&self, nm: f64, kelvin: f64, source: f64) -> f64 {
        let bare = taken(&self.take, kelvin, source);
        self.film.as_ref().map_or(bare, |f| by_film(nm, bare, |i| taken(&f.take[i], kelvin, source)))
    }
    pub fn takes(&self, kelvin: f64, source: f64) -> f64 {
        self.takes_under(0.0, kelvin, source)
    }
    pub fn loss(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.loss, kelvin)
    }
    /// The same under so many nanometres of oxide.
    pub fn loss_under(&self, nm: f64, kelvin: f64) -> f64 {
        self.loss(kelvin) + self.more(nm, kelvin)
    }
    pub fn flow(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.flow, kelvin)
    }
    pub fn gain(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.gain, kelvin)
    }
}
impl Film {
    fn new(m: &'static Material, o: &Oxide, law: &Law, w: &World) -> Self {
        // The same for every piece of this metal, and slow to work out.
        type All = BTreeMap<&'static str, Arc<Vec<Black>>>;
        static KNOWN: Mutex<All> = Mutex::new(BTreeMap::new());
        let blacks = KNOWN
            .lock()
            .expect("nothing panics in here")
            .entry(&m.id)
            .or_insert_with(|| {
                let nm = |i: usize| THIN * (1 << i) as f64;
                Arc::new(
                    (0..FILMS).map(|i| Black::new(16, |um, k| m.emittance_under(nm(i), um, k))).collect(),
                )
            })
            .clone();
        let at = |i: usize| COLD + (HOT - COLD) * i as f64 / (STEPS - 1) as f64;
        let (more, take) = blacks
            .iter()
            .map(|b| {
                let (mut glow, take) = radiates(&|own, w| b.take(own, w), &|t| b.weights(t), w.room);
                glow.iter_mut().zip(&law.glow).for_each(|(a, b)| *a -= b);
                (glow, take)
            })
            .unzip();
        let pace = (0..STEPS).map(|i| o.pace(at(i)));
        Self { wait: pace.clone().map(|p| p[0]).collect(), power: pace.map(|p| p[1]).collect(), more, take }
    }
}
/// What a surface radiates at every temperature, less what the room sends it, and which share it takes of what others send.
fn radiates(
    take: &dyn Fn(f64, &[f64]) -> f64,
    source: &dyn Fn(f64) -> Vec<f64>,
    room: f64,
) -> (Vec<f64>, Vec<f64>) {
    // The share of a black body's heat that it sends out changes slowly: a few points are enough.
    let spot = |i: usize, n: usize| COLD * (HOT / COLD).powf(i as f64 / (n - 1) as f64);
    let read = |t: &[f64], k: f64| even(t, (k / COLD).ln() / (HOT / COLD).ln() * (t.len() - 1) as f64);
    const COARSE: usize = Black::COARSE;
    let walls = source(room);
    let out: Vec<f64> = (0..COARSE).map(|i| spot(i, COARSE)).map(|t| take(t, &source(t))).collect();
    let into: Vec<f64> = (0..COARSE).map(|i| take(spot(i, COARSE), &walls)).collect();
    let from: Vec<Vec<f64>> = (0..SOURCES).map(|i| source(spot(i, SOURCES))).collect();
    let glow = (0..STEPS).map(|i| COLD + (HOT - COLD) * i as f64 / (STEPS - 1) as f64);
    (
        glow.map(|k| STEFAN * (read(&out, k) * k.powi(4) - read(&into, k) * room.powi(4))).collect(),
        (0..SURFACES)
            .flat_map(|i| from.iter().map(move |f| (i, f)))
            .map(|(i, f)| take(spot(i, SURFACES), f))
            .collect(),
    )
}
/// From [`Law::take`].
fn taken(take: &[f64], kelvin: f64, source: f64) -> f64 {
    let x = |k: f64, n: usize| {
        ((k / COLD).ln() / (HOT / COLD).ln() * (n - 1) as f64).clamp(0.0, n as f64 - 1.001)
    };
    let (a, b) = (x(kelvin, SURFACES), x(source, SOURCES));
    let at = |i: usize| {
        let r = &take[i * SOURCES + b as usize..];
        r[0] + (r[1] - r[0]) * b.fract()
    };
    at(a as usize) + (at(a as usize + 1) - at(a as usize)) * a.fract()
}

/// The numbers of one step in `s` parts: factors of the last state, the one before, and the two flows.
pub fn stages(s: usize) -> Vec<[f64; 4]> {
    let b = |j: usize| {
        if j < 3 {
            1.0 / 3.0
        } else {
            let j = j as f64;
            (j * j + j - 2.0) / (2.0 * j * (j + 1.0))
        }
    };
    let sf = s as f64;
    let w = 4.0 / (sf * sf + sf - 2.0);
    let mut out = vec![[0.0, 0.0, b(1) * w, 0.0]];
    for j in 2..=s {
        let q = j as f64;
        let mu = (2.0 * q - 1.0) / q * b(j) / b(j - 1);
        let nu = -(q - 1.0) / q * b(j) / b(j - 2);
        out.push([mu, nu, mu * w, -(1.0 - b(j - 1)) * mu * w]);
    }
    out
}
/// How many parts a step needs that is this many times the longest simple one. Always odd, which damps better.
pub fn parts(ratio: f64) -> usize {
    let s = (0.5 * ((9.0 + 16.0 * ratio).sqrt() - 1.0)).ceil().max(3.0) as usize;
    s | 1
}

/// Heat of one body, step by step, in double precision.
pub struct Heat {
    pub grid: Grid,
    pub law: Law,
    /// The exact tables, where the law only has even steps.
    material: &'static Material,
    /// K, W/m/K and the sum of conduction up to there.
    sums: Vec<[f64; 3]>,
    /// J/kg in every box.
    pub content: Vec<f64>,
    /// Nanometres of oxide on what is bare of every box, and what lets it grow: none in a vacuum.
    pub film: Vec<f64>,
    grows: Option<&'static Oxide>,
    /// Temperature or watts per m² of each drive.
    drives: Vec<Drive>,
    /// J that came in through driven ends and from currents, and that left through the bare surface.
    pub taken: f64,
    pub lost: f64,
    /// Overrides the loss of the bare surface, for checks.
    pub instead: Option<fn(f64) -> f64>,
    /// W/m² that a torch brings to the bare surface of every box.
    torch: Option<(Vec<f64>, f64)>,
}
impl Heat {
    /// The bench under a rectangle, at the temperature of the room.
    pub fn stone(grid: Grid, w: &World) -> Self {
        let m = Material::stone();
        Self {
            content: vec![m.enthalpy(w.room).unwrap_or(0.0); grid.boxes.len()],
            film: vec![0.0; grid.boxes.len()],
            grows: None,
            law: Law::stone(w),
            material: m,
            sums: sums(m),
            drives: vec![],
            grid,
            taken: 0.0,
            lost: 0.0,
            instead: None,
            torch: None,
        }
    }
    pub fn new(b: &Body, w: &World, boxes: usize) -> Self {
        let grid = Grid::new(b, boxes);
        let start = b.part.material.enthalpy(b.kelvin).expect("a material with a known heat content");
        Self {
            content: vec![start; grid.boxes.len()],
            film: vec![b.part.film(); grid.boxes.len()],
            grows: b.part.grows().filter(|_| w.air),
            law: Law::new(b, w),
            material: b.part.material,
            sums: sums(b.part.material),
            drives: b.drives.clone(),
            grid,
            taken: 0.0,
            lost: 0.0,
            instead: None,
            torch: None,
        }
    }
    pub fn point(&mut self, t: Option<Torch>) {
        self.torch = t.map(|t| (self.grid.lit(&t), t.fades()));
    }
    /// Longest step that a simple scheme survives, in seconds.
    pub fn simple_step(&self) -> f64 {
        simple_step(&self.grid, self.material)
    }
    pub fn kelvin(&self, c: usize) -> f64 {
        self.material.temperature(self.content[c]).expect("known heat").0
    }
    /// J above room temperature.
    pub fn total(&self) -> f64 {
        let m = self.law.density * self.grid.volume();
        self.grid.boxes.iter().zip(&self.content).map(|(c, j)| c.fill * j).sum::<f64>() * m
    }
    /// Watts that every box gains, watts taken in and watts lost, and all temperatures.
    fn change(&self, content: &[f64]) -> (Vec<f64>, [f64; 2], Vec<f64>) {
        let g = &self.grid;
        let k: Vec<f64> =
            content.iter().map(|j| self.material.temperature(*j).expect("known heat").0).collect();
        let flow: Vec<f64> = k.iter().map(|t| sum_at(&self.sums, *t)).collect();
        let mut watts = vec![0.0; k.len()];
        let (face, stride) = (g.faces(), g.stride());
        let (mut taken, mut lost) = (0.0, 0.0);
        for (c, b) in g.boxes.iter().enumerate() {
            if b.fill == 0.0 {
                continue;
            }
            for d in 0..3 {
                if b.open[d] > 0.0 {
                    let e = c + stride[d];
                    let w = b.open[d] * face[d] * (flow[c] - flow[e]) / g.step[d];
                    watts[c] -= w;
                    watts[e] += w;
                }
            }
            let [torch, out] = if b.bare > 0.0 {
                let lit = |t: f64| {
                    self.torch
                        .as_ref()
                        .map_or(0.0, |(lit, f)| lit[c] * (1.0 - (t - 293.0) * f).clamp(0.0, 1.0))
                };
                let all = if lit(0.0) > LIT {
                    let t = self.law.under(|t| self.loss_at(c, t), lit, k[c], self.way(c));
                    [lit(t), lit(t) - (self.law.flow(t) - self.law.flow(k[c])) / self.way(c)]
                } else {
                    [lit(k[c]), self.loss_at(c, k[c]) * self.cooler(c, k[c])]
                };
                all.map(|w| b.bare * w)
            } else {
                [0.0; 2]
            };
            let mut into = b.fill * g.volume() * self.law.gain(k[c]) + torch;
            if b.drive > 0 {
                into += match self.drives[b.drive as usize - 1] {
                    Drive::Hold { end, kelvin } => {
                        let there = sum_at(&self.sums, kelvin);
                        b.driven * 2.0 * (there - flow[c]) / g.step[end.axis]
                    }
                    Drive::Feed { watts, .. } => watts * b.driven / self.driven(b.drive),
                };
            }
            watts[c] += into - out;
            taken += into;
            lost += out;
        }
        (watts, [taken, lost], k)
    }
    fn loss_at(&self, c: usize, kelvin: f64) -> f64 {
        self.instead.map_or_else(|| self.law.loss_under(self.film[c], kelvin), |f| f(kelvin))
    }
    fn cooler(&self, c: usize, kelvin: f64) -> f64 {
        self.law.cooler(|t| self.loss_at(c, t), kelvin, self.way(c))
    }
    /// Metres from the middle of a box to its bare surface.
    fn way(&self, c: usize) -> f64 {
        let b = &self.grid.boxes[c];
        0.5 * b.fill * self.grid.volume() / b.bare.max(1e-30)
    }
    /// The film after a step: as thick as if it had been this warm all along. What melts sheds it.
    fn grow(&mut self, seconds: f64) {
        let Some(o) = self.grows else { return };
        let melts = self.material.melts().unwrap_or(f64::MAX);
        for c in 0..self.film.len() {
            let t = self.kelvin(c);
            self.film[c] = if t >= melts { 0.0 } else { o.grown(self.film[c].max(o.first), t, seconds) };
        }
    }
    fn driven(&self, drive: u8) -> f64 {
        self.grid.boxes.iter().filter(|b| b.drive == drive).map(|b| b.driven).sum()
    }
    pub fn step(&mut self, seconds: f64) {
        together(std::slice::from_mut(self), &Shared::default(), seconds);
    }
}
/// One step of several bodies that share heat. Boxes count through all of them in this order.
pub fn together(all: &mut [Heat], shared: &Shared, seconds: f64) {
    let firsts: Vec<usize> = all
        .iter()
        .scan(0, |n, h| {
            *n += h.grid.boxes.len();
            Some(*n - h.grid.boxes.len())
        })
        .collect();
    let find = |c: u32| {
        let i = firsts.partition_point(|f| *f <= c as usize) - 1;
        (i, c as usize - firsts[i])
    };
    let kg = |h: &Heat, c: usize| h.law.density * h.grid.volume() * h.grid.boxes[c].fill;
    // How fast the most closely tied box follows the other bodies.
    let mut quick: HashMap<u32, f64> = HashMap::new();
    for t in &shared.ties {
        let at = t.boxes.map(find);
        let k = at.map(|(i, c)| (all[i].kelvin(c), all[i].law.conducts(all[i].kelvin(c))));
        let g = conductance(t, k.map(|k| k.0), k.map(|k| k.1));
        for (b, (i, c)) in t.boxes.iter().zip(at) {
            *quick.entry(*b).or_default() +=
                g / (kg(&all[i], c) * all[i].material.heat_capacity(300.0).unwrap_or(1e3));
        }
    }
    let simple = all.iter().map(Heat::simple_step).fold(f64::MAX, f64::min);
    let simple = 1.0 / (1.0 / simple + quick.values().copied().fold(0.0, f64::max));
    let list = stages(parts(seconds / simple));
    let change = |contents: &[Vec<f64>]| {
        let mut out: Vec<_> = all.iter().zip(contents).map(|(h, c)| h.change(c)).collect();
        for t in &shared.ties {
            let [(i, a), (j, b)] = t.boxes.map(find);
            let [u, v] = [out[i].2[a], out[j].2[b]];
            let q = (u - v) * conductance(t, [u, v], [all[i].law.conducts(u), all[j].law.conducts(v)]);
            out[i].0[a] -= q;
            out[j].0[b] += q;
        }
        for c in &shared.covers {
            let (i, b) = find(c.cell);
            let (h, t) = (&all[i], out[i].2[b]);
            let bare = h.grid.boxes[b].bare;
            let sealed = c.all.min(bare);
            // What was counted as lost there is not.
            let open = if h.instead.is_some() { 0.0 } else { h.law.air(t) };
            let back = (c.air.min(bare - sealed) * open + sealed * h.loss_at(b, t)) * h.cooler(b, t);
            out[i].0[b] += back;
            out[i].1[1] -= back;
        }
        for (h, o) in all.iter().zip(&mut out) {
            for (c, w) in o.0.iter_mut().enumerate() {
                *w = if h.grid.boxes[c].fill > 0.0 { *w / kg(h, c) } else { 0.0 };
            }
        }
        out
    };
    let start: Vec<Vec<f64>> = all.iter().map(|h| h.content.clone()).collect();
    let first = change(&start);
    let mut last: Vec<Vec<f64>> = start.iter().map(|c| vec![0.0; c.len()]).collect();
    let mut before = last.clone();
    let mut sums = vec![[[0.0; 2]; 2]; all.len()];
    for (i, [mu, nu, f, f0]) in list.iter().enumerate() {
        let now = (i > 0).then(|| {
            let at: Vec<Vec<f64>> =
                start.iter().zip(&last).map(|(a, b)| a.iter().zip(b).map(|(a, b)| a + b).collect()).collect();
            change(&at)
        });
        for (k, (now, first)) in now.as_ref().unwrap_or(&first).iter().zip(&first).enumerate() {
            for c in 0..last[k].len() {
                let next = mu * last[k][c] + nu * before[k][c] + seconds * (f * now.0[c] + f0 * first.0[c]);
                (before[k][c], last[k][c]) = (last[k][c], next);
            }
            for (sum, (a, a0)) in sums[k].iter_mut().zip(now.1.iter().zip(first.1)) {
                *sum = [mu * sum[0] + nu * sum[1] + seconds * (f * a + f0 * a0), sum[0]];
            }
        }
    }
    for ((h, d), s) in all.iter_mut().zip(&last).zip(&sums) {
        h.content.iter_mut().zip(d).for_each(|(a, b)| *a += b);
        h.taken += s[0][0];
        h.lost += s[1][0];
        h.grow(seconds);
    }
}
fn sums(m: &Material) -> Vec<[f64; 3]> {
    m.conductivity_table()
        .unwrap_or(&[])
        .iter()
        .map(|[t, k]| [*t, *k, m.conduction(*t).unwrap_or(0.0)])
        .collect()
}
/// [`Material::conduction`] without adding up from the start each time.
fn sum_at(t: &[[f64; 3]], kelvin: f64) -> f64 {
    let i = t.partition_point(|r| r[0] <= kelvin);
    if i == 0 {
        return t[0][2] + t[0][1] * (kelvin - t[0][0]);
    }
    let [a, u, sum] = t[i - 1];
    let slope = t.get(i).map_or(0.0, |b| (b[1] - u) / (b[0] - a));
    sum + (kelvin - a) * (u + 0.5 * slope * (kelvin - a))
}
/// The same for a grid and what fills it, at the most conducting and least storing temperature.
pub fn simple_step(g: &Grid, m: &Material) -> f64 {
    let quick = (0..200)
        .map(|i| COLD + (m.hottest().unwrap_or(HOT) - COLD) * i as f64 / 199.0)
        .map(|t| m.conductivity(t).unwrap_or(0.0) / (m.density * m.heat_capacity(t).unwrap_or(1.0)))
        .fold(0.0, f64::max);
    let mut worst = 0.0f64;
    let stride = g.stride();
    for (c, b) in g.boxes.iter().enumerate() {
        if b.fill == 0.0 {
            continue;
        }
        let p = g.place(c);
        let mut sum = 0.0;
        for k in 0..3 {
            let below = if p[k] > 0 { g.boxes[c - stride[k]].open[k] } else { 0.0 };
            sum += (b.open[k] + below) / (g.step[k] * g.step[k]);
        }
        worst = worst.max(sum / b.fill);
    }
    1.0 / (worst * quick)
}
