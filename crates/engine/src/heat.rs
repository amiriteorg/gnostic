//! Heat inside things: it flows from hot to cold, enters and leaves through the surface, and melts what gets hot enough.
//!
//! Every body carries its own grid of small boxes. A box that the surface cuts keeps its true share of the volume, of
//! the openings to its neighbours and of the surface, so a ball loses heat like a ball and not like a pile of bricks.
//! What a box stores is its heat content, not its temperature; at a melting point heat goes in without warming it.
//! Each step is made of many small ones (Runge-Kutta-Legendre, Meyer et al. 2014), which stays stable at a step that
//! grows with the square of their number. The same scheme runs on the graphics card; this one, in double precision, is
//! what that is checked against.
use crate::{
    vec::*,
    world::{Body, Drive, World},
};
use gnostic_matter::{ATMOSPHERE, Material, STEFAN};
use std::f64::consts::PI;

/// Grid of one body, in the body's own directions.
#[derive(Clone, Debug)]
pub struct Grid {
    pub lo: V,
    pub step: V,
    pub n: [usize; 3],
    pub boxes: Vec<Cell>,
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
/// Acetylene in oxygen.
pub const FLAME: f64 = 3373.0;
impl Torch {
    /// One over the warmth of the flame above the room.
    pub fn fades(&self) -> f64 {
        1.0 / (self.flame - 293.0)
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
        let mut g = Self { lo: s.lo, step, n, boxes: vec![Cell::default(); n[0] * n[1] * n[2]] };
        g.cut(b);
        g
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
    fn faces(&self) -> V {
        [self.step[1] * self.step[2], self.step[2] * self.step[0], self.step[0] * self.step[1]]
    }
    fn stride(&self) -> [usize; 3] {
        [1, self.n[0], self.n[0] * self.n[1]]
    }
    // Places count through several lists at once here and below.
    #[allow(clippy::needless_range_loop)]
    fn cut(&mut self, b: &Body) {
        const FINE: usize = 8;
        let s = &b.part.solid;
        let round = 0.5 * len(self.step);
        let share = |lo: V, hi: V| {
            // How much of a flat or full piece is inside, by a fine raster.
            let count = [0, 1, 2].map(|k| if hi[k] > lo[k] { FINE } else { 1 });
            let mut hits = 0;
            for i in 0..count[0] {
                for j in 0..count[1] {
                    for k in 0..count[2] {
                        let f = [i, j, k];
                        let p = [0, 1, 2]
                            .map(|q| lo[q] + (hi[q] - lo[q]) * (f[q] as f64 + 0.5) / count[q] as f64);
                        hits += usize::from(s.holds(p));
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
        // The bare surface closes what the openings leave open: over a closed box all faces cancel as arrows.
        let face = self.faces();
        let mut arrow = vec![[0.0; 3]; self.boxes.len()];
        for c in 0..self.boxes.len() {
            for k in 0..3 {
                let a = self.boxes[c].open[k] * face[k];
                if a > 0.0 {
                    arrow[c][k] -= a;
                    arrow[c + self.stride()[k]][k] += a;
                }
            }
        }
        let ends: Vec<_> = b
            .drives
            .iter()
            .map(|d| match d {
                Drive::Hold { end, .. } | Drive::Feed { end, .. } => *end,
            })
            .collect();
        for c in 0..self.boxes.len() {
            if self.boxes[c].fill == 0.0 {
                continue;
            }
            let p = self.place(c);
            let mut a = arrow[c];
            for (i, e) in ends.iter().enumerate() {
                if p[e.axis] == if e.far { self.n[e.axis] - 1 } else { 0 } {
                    self.boxes[c].driven = a[e.axis].abs();
                    self.boxes[c].drive = i as u8 + 1;
                    a[e.axis] = 0.0;
                }
            }
            self.boxes[c].bare = len(a);
        }
        self.join();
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
    }
    /// A sliver would force tiny steps on everything. It becomes part of the neighbour it is most open to.
    #[allow(clippy::needless_range_loop)]
    fn join(&mut self) {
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
            let gone = self.boxes[c];
            let to = &mut self.boxes[best.1];
            if best.1 != c {
                to.fill += gone.fill;
                to.bare += gone.bare;
                to.driven += gone.driven;
                to.drive = to.drive.max(gone.drive);
            }
            self.boxes[c] = Cell::default();
            for k in 0..3 {
                if p[k] > 0 {
                    let s = self.stride()[k];
                    self.boxes[c - s].open[k] = 0.0;
                }
            }
        }
    }
}

/// How air carries heat away from a surface at `kelvin` when only warmth stirs it: W/m²/K.
pub fn still_air(b: &Body, kelvin: f64, room: f64) -> f64 {
    let film = 0.5 * (kelvin + room);
    let (k, nu) = air(film);
    const PR: f64 = 0.71;
    let ra = |l: f64| 9.80665 / film * (kelvin - room).abs() * l.powi(3) * PR / (nu * nu);
    let [_, area] = b.part.solid.size();
    if let Some([long, cross]) = b.part.solid.wire {
        let d = (4.0 * cross / PI).sqrt();
        if long > 5.0 * d && b.pose.axes[0][2].abs() < 0.5 {
            // A lying cylinder: Churchill and Chu, Int. J. Heat Mass Transfer 18, 1049 (1975).
            let f = (1.0 + (0.559f64 / PR).powf(9.0 / 16.0)).powf(8.0 / 27.0);
            return (0.60 + 0.387 * ra(d).powf(1.0 / 6.0) / f).powi(2) * k / d;
        }
    }
    // Any compact body, by the root of its surface: Yovanovich, AIAA 87-1643 (1987).
    let l = area.sqrt();
    let f = 0.670 / (1.0 + (0.5f64 / PR).powf(9.0 / 16.0)).powf(4.0 / 9.0);
    (3.5 + f * ra(l).powf(0.25)) * k / l
}
/// W/m² that leave with what evaporates. A vacuum takes everything that comes off. In air the vapour has to find its way
/// through the same thin layer as the heat, until it is strong enough to push the air away: then it boils.
pub fn steam(b: &Body, kelvin: f64, w: &World) -> f64 {
    let m = b.part.material;
    let Some([p, free, heat]) = m.vapour(kelvin).filter(|_| kelvin > 700.0) else { return 0.0 };
    if !w.air {
        return free * heat;
    }
    // The mass of its molecules, in kg/mol, from how fast they leave.
    let mol = (free / p).powi(2) * 2.0 * PI * 8.314_462_618 * kelvin;
    let share = (p / ATMOSPHERE).min(0.999);
    let part = share * mol / (share * mol + (1.0 - share) * 0.028_96);
    // Heat and vapour cross warm air about equally well (Lewis number 1); 1150 J/kg/K is the heat capacity of hot air.
    let slow = still_air(b, kelvin, w.room) / 1150.0 * -(1.0 - part).ln();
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
    pub density: f64,
}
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
impl Law {
    pub fn new(b: &Body, w: &World) -> Self {
        let m = b.part.material;
        let at = |i: usize| COLD + (HOT - COLD) * i as f64 / (STEPS - 1) as f64;
        // The share of a black body's heat that it sends out changes slowly: a few points are enough.
        let [volume, area] = b.part.solid.size();
        let chord = if b.part.skin.is_some() { 1.0 } else { 4.0 * volume / area };
        let face = b.part.face();
        const COARSE: usize = 60;
        let spot = |i: usize| COLD * (HOT / COLD).powf(i as f64 / (COARSE - 1) as f64);
        let out: Vec<f64> = (0..COARSE).map(|i| face.total_emittance(spot(i), spot(i), chord)).collect();
        let into: Vec<f64> = (0..COARSE).map(|i| face.total_emittance(spot(i), w.room, chord)).collect();
        let read = |t: &[f64], k: f64| even(t, (k / COLD).ln() / (HOT / COLD).ln() * (COARSE - 1) as f64);
        let cross = b.part.solid.wire.map_or(1.0, |w| w[1]);
        let mut law = Self {
            kelvin: vec![],
            least: m.enthalpy(COLD).unwrap_or(0.0),
            most: m.enthalpy(HOT).unwrap_or(1.0),
            flow: (0..STEPS).map(|i| m.conduction(at(i)).unwrap_or(0.0)).collect(),
            loss: (0..STEPS)
                .map(|i| {
                    let k = at(i);
                    let glow = STEFAN * (read(&out, k) * k.powi(4) - read(&into, k) * w.room.powi(4));
                    let air = if w.air { still_air(b, k, w.room) * (k - w.room) } else { 0.0 };
                    // Where measurements end, so does warming.
                    let beyond = 1e7 * (k - m.hottest().unwrap_or(HOT)).max(0.0);
                    glow + air + steam(b, k, w) + beyond
                })
                .collect(),
            gain: (0..STEPS)
                .map(|i| m.resistivity(at(i)).unwrap_or(0.0) * (b.current / cross).powi(2))
                .collect(),
            density: m.density,
        };
        law.kelvin = (0..CONTENTS)
            .map(|i| {
                let j = law.least + (law.most - law.least) * i as f64 / (CONTENTS - 1) as f64;
                m.temperature(j).map_or(b.kelvin, |t| t.0)
            })
            .collect();
        law
    }
    pub fn loss(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.loss, kelvin)
    }
    pub fn flow(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.flow, kelvin)
    }
    pub fn gain(&self, kelvin: f64) -> f64 {
        by_kelvin(&self.gain, kelvin)
    }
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
    pub fn new(b: &Body, w: &World, boxes: usize) -> Self {
        let grid = Grid::new(b, boxes);
        let start = b.part.material.enthalpy(b.kelvin).expect("a material with a known heat content");
        Self {
            content: vec![start; grid.boxes.len()],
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
        self.torch = t.map(|t| {
            let most = self.grid.brightest(&t);
            ((0..self.grid.boxes.len()).map(|c| most * t.share(self.grid.middle(c))).collect(), t.fades())
        });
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
    /// J/kg/s in every box, watts taken in and watts lost.
    fn change(&self, content: &[f64]) -> (Vec<f64>, f64, f64) {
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
            let mut out = 0.0;
            if b.bare > 0.0 {
                // The surface is a little cooler than the middle of its box, by what heat needs to get there.
                let loss = |t: f64| self.instead.map_or_else(|| self.law.loss(t), |f| f(t));
                let way = 0.5 * b.fill * g.volume() / b.bare;
                let slope = (loss(k[c] + 1.0) - loss(k[c] - 1.0))
                    / (self.law.flow(k[c] + 1.0) - self.law.flow(k[c] - 1.0));
                out = b.bare * loss(k[c]) / (1.0 + (slope * way).max(0.0));
            }
            let mut into = b.fill * g.volume() * self.law.gain(k[c])
                + b.bare
                    * self
                        .torch
                        .as_ref()
                        .map_or(0.0, |t| t.0[c] * (1.0 - (k[c] - 293.0) * t.1).clamp(0.0, 1.0));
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
        let m = self.law.density * g.volume();
        for (w, b) in watts.iter_mut().zip(&g.boxes) {
            *w = if b.fill > 0.0 { *w / (m * b.fill) } else { 0.0 };
        }
        (watts, taken, lost)
    }
    fn driven(&self, drive: u8) -> f64 {
        self.grid.boxes.iter().filter(|b| b.drive == drive).map(|b| b.driven).sum()
    }
    pub fn step(&mut self, seconds: f64) {
        let list = stages(parts(seconds / self.simple_step()));
        let first = self.change(&self.content);
        let n = self.content.len();
        let (mut last, mut before) = (vec![0.0; n], vec![0.0; n]);
        let (mut taken, mut lost) = ([0.0; 2], [0.0; 2]);
        for (i, [mu, nu, f, f0]) in list.iter().enumerate() {
            let now = if i == 0 {
                None
            } else {
                Some(self.change(&self.content.iter().zip(&last).map(|(a, b)| a + b).collect::<Vec<_>>()))
            };
            let (rate, t, l) = now.as_ref().unwrap_or(&first);
            for c in 0..n {
                let next = mu * last[c] + nu * before[c] + seconds * (f * rate[c] + f0 * first.0[c]);
                before[c] = last[c];
                last[c] = next;
            }
            let sum = |old: &mut [f64; 2], a: f64, a0: f64| {
                *old = [mu * old[0] + nu * old[1] + seconds * (f * a + f0 * a0), old[0]];
            };
            sum(&mut taken, *t, first.1);
            sum(&mut lost, *l, first.2);
        }
        for (a, b) in self.content.iter_mut().zip(&last) {
            *a += b;
        }
        self.taken += taken[0];
        self.lost += lost[0];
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
