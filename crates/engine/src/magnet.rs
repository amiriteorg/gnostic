//! Magnets: what they pull, what they turn, and what brakes them.
//!
//! A magnet is magnetised evenly, which puts all its poles on its two end faces; from there its field is known exactly.
//! Iron near a magnet becomes one itself, box by box, each in the field of all others and none beyond its limit. In any
//! metal that a magnet moves past, the changing field drives currents, which push back. They are found in the same boxes
//! as heat, from Ohm's and Kirchhoff's laws. Their own field is left out: it only counts where a magnet passes thick
//! copper at several metres per second.
use crate::{heat::Grid, shape::Solid, vec::*, world::World};
use gnostic_matter::{Hard, MU, Material, ROOM, Soft};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The shapes whose field is known by formula, standing along z around their middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pole {
    /// Radius.
    Ball(f64),
    /// Radius, half its height, and radius of the hole.
    Round([f64; 3]),
    /// Half its sizes.
    Block(V),
}
/// How a body is magnetised.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub pole: Pole,
    /// Which of the body's axes its north pole looks along, and whether towards lower numbers.
    pub axis: usize,
    pub back: bool,
}

/// Bulirsch's integral of (a cos² + b sin²) / ((cos² + p sin²) √(cos² + k² sin²)) from 0 to 90 degrees.
fn cel(k: f64, p: f64, a: f64, b: f64) -> f64 {
    const NEAR: f64 = 1e-8;
    let k0 = k.abs().max(1e-12);
    let (mut k, mut p, mut a, mut b) = (k0, p, a, b);
    let mut em = 1.0;
    if p > 0.0 {
        p = p.sqrt();
        b /= p;
    } else {
        let f = k * k;
        let q = (1.0 - f) * (b - a * p);
        let g = 1.0 - p;
        let f = f - p;
        p = (f / g).sqrt();
        a = (a - b) / g;
        b = -q / (g * g * p) + a * p;
    }
    let mut f = a;
    a += b / p;
    let mut g = k / p;
    b = 2.0 * (b + f * g);
    p += g;
    g = em;
    em += k;
    let mut kk = k;
    while (g - k).abs() > g * NEAR {
        k = 2.0 * kk.sqrt();
        kk = k * em;
        f = a;
        a += b / p;
        g = kk / p;
        b = 2.0 * (b + f * g);
        p += g;
        g = em;
        em += k;
    }
    FRAC_PI_2 * (b + a * em) / (em * (em + p))
}

/// Field of a solid cylinder over its remanence, at a distance from its axis and a height over its middle. After Derby and
/// Olbert, Cylindrical magnets and ideal solenoids, Am. J. Phys. 78, 229 (2010).
fn cylinder(r: f64, half: f64, out: f64, z: f64) -> [f64; 2] {
    // On the very edge the field has no end.
    let out = if (out - r).abs() < 1e-6 * r { r * (1.0 + 1e-6) } else { out };
    let g = (r - out) / (r + out);
    let mut sum = [0.0; 2];
    for (sign, z) in [(1.0, z + half), (-1.0, z - half)] {
        let far = z.hypot(out + r);
        let k = z.hypot(r - out) / far;
        sum[0] += sign * r / far * cel(k, 1.0, 1.0, -1.0);
        sum[1] += sign * z / far * cel(k, g * g, 1.0, g);
    }
    [sum[0] / PI, sum[1] / PI * r / (r + out)]
}
/// H of a block magnetised evenly along z, over its magnetisation.
fn block(half: V, p: V) -> V {
    let mut h = [0.0; 3];
    for i in 0..8 {
        let at = [i & 1, i >> 1 & 1, i >> 2];
        // Distance from one of the corners, and the sign of its share.
        let [s, t, u] = [0, 1, 2].map(|k| p[k] + if at[k] == 0 { half[k] } else { -half[k] });
        let sign = if (at[0] + at[1] + at[2]) % 2 == 0 { -1.0 } else { 1.0 };
        let r = (s * s + t * t + u * u).sqrt();
        let log = |a: f64, b2: f64| if a > 0.0 { (a + r).ln() } else { (b2.max(1e-300) / (r - a)).ln() };
        h[0] -= sign * log(t, s * s + u * u);
        h[1] -= sign * log(s, t * t + u * u);
        h[2] += sign * if u == 0.0 { 0.0 } else { (s * t / (u * r)).atan() };
    }
    mul(h, 0.25 / PI)
}
/// The same for all three ways to be magnetised at once: xx, yy, zz, xy, xz and yz.
fn cube(half: V, p: V) -> [f64; 6] {
    let mut h = [0.0; 6];
    for c in 0..8 {
        let sign = [c & 1, c >> 1 & 1, c >> 2].map(|b| if b == 0 { 1.0 } else { -1.0 });
        let d: V = [0, 1, 2].map(|k| p[k] + sign[k] * half[k]);
        let all = sign[0] * sign[1] * sign[2];
        let q = d.map(|v| v * v);
        let r = (q[0] + q[1] + q[2]).sqrt();
        for a in 0..3 {
            let (s, t) = (d[(a + 1) % 3], d[(a + 2) % 3]);
            h[a] -= all * if d[a] == 0.0 { 0.0 } else { (s * t / (d[a] * r)).atan() };
            // Across the two other axes, xy for a = 2: the way along this one goes into the logarithm.
            let other = q[(a + 1) % 3] + q[(a + 2) % 3];
            let l = if d[a] > 0.0 { (d[a] + r).ln() } else { (other.max(1e-300) / (r - d[a])).ln() };
            h[5 - a] += all * l;
        }
    }
    h.map(|v| v * 0.25 / PI)
}

impl Pole {
    pub fn volume(&self) -> f64 {
        match self {
            Pole::Ball(r) => 4.0 / 3.0 * PI * r.powi(3),
            Pole::Round([r, half, hole]) => 2.0 * PI * (r * r - hole * hole) * half,
            Pole::Block(h) => 8.0 * h[0] * h[1] * h[2],
        }
    }
    /// How far its corners are from its middle.
    pub fn reach(&self) -> f64 {
        match self {
            Pole::Ball(r) => *r,
            Pole::Round([r, half, _]) => r.hypot(*half),
            Pole::Block(h) => len(*h),
        }
    }
    /// How far it is from a place to its surface; nothing inside.
    fn gap(&self, p: V) -> f64 {
        match self {
            Pole::Ball(r) => (len(p) - r).max(0.0),
            Pole::Round([r, half, _]) => (p[0].hypot(p[1]) - r).max(0.0).hypot((p[2].abs() - half).max(0.0)),
            Pole::Block(h) => len([0, 1, 2].map(|k| (p[k].abs() - h[k]).max(0.0))),
        }
    }
    /// The nearest place that is not inside: two things that touch overlap by a hair.
    fn outside(&self, p: V) -> V {
        let hair = 1e-6 * self.reach();
        match *self {
            Pole::Ball(r) => {
                let d = len(p);
                if d < r { mul(p, (r + hair) / d.max(1e-12)) } else { p }
            }
            Pole::Round([r, half, hole]) => {
                let out = p[0].hypot(p[1]);
                let deep = [half - p[2].abs(), r - out, if hole > 0.0 { out - hole } else { f64::MAX }];
                let least = deep.into_iter().fold(f64::MAX, f64::min);
                if least < 0.0 {
                    p
                } else if least == deep[0] {
                    [p[0], p[1], (half + hair).copysign(p[2])]
                } else {
                    let to = if least == deep[1] { r + hair } else { hole - hair };
                    [p[0] * to / out, p[1] * to / out, p[2]]
                }
            }
            Pole::Block(h) => {
                let deep = [0, 1, 2].map(|k| h[k] - p[k].abs());
                let k = (0..3).fold(0, |a, b| if deep[b] < deep[a] { b } else { a });
                let mut p = p;
                if deep[k] >= 0.0 {
                    p[k] = (h[k] + hair).copysign(p[k]);
                }
                p
            }
        }
    }
    /// H over its magnetisation, seen from its middle.
    pub fn field(&self, p: V) -> V {
        match *self {
            Pole::Ball(r) => {
                let d = len(p);
                if d < r {
                    return [0.0, 0.0, -1.0 / 3.0];
                }
                let n = mul(p, 1.0 / d);
                mul(sub(mul(n, 3.0 * n[2]), [0.0, 0.0, 1.0]), (r / d).powi(3) / 3.0)
            }
            Pole::Round([r, half, hole]) => {
                let out = p[0].hypot(p[1]);
                let mut b = cylinder(r, half, out, p[2]);
                let mut full = out < r && p[2].abs() < half;
                if hole > 0.0 {
                    let c = cylinder(hole, half, out, p[2]);
                    b = [b[0] - c[0], b[1] - c[1]];
                    full &= out > hole;
                }
                let way = if out > 0.0 { b[0] / out } else { 0.0 };
                [p[0] * way, p[1] * way, b[1] - f64::from(full)]
            }
            Pole::Block(h) => block(h, p),
        }
    }
    /// Places on its end faces, and how much pole there is at each: m² for a magnetisation of one.
    fn charges(&self, fine: usize) -> Vec<(V, f64)> {
        let mut all = vec![];
        let ends = |all: &mut Vec<(V, f64)>, x: f64, y: f64, half: f64, area: f64| {
            all.extend([([x, y, half], area), ([x, y, -half], -area)]);
        };
        match *self {
            Pole::Ball(r) => {
                // The pull of a field on it is the change of the field at its middle; two rings of poles inside feel that.
                let (n, z) = (4, 0.2 * r);
                let q = self.volume() / (2.0 * z * n as f64);
                for i in 0..n {
                    let (s, c) = (TAU * i as f64 / n as f64).sin_cos();
                    ends(&mut all, 2f64.sqrt() * z * c, 2f64.sqrt() * z * s, z, q);
                }
            }
            Pole::Round([r, half, hole]) => {
                let around = 3 * fine;
                for (x, w) in gauss(fine) {
                    // Closer together towards the edge, where the field changes most.
                    let f = 1.0 - (1.0 - x) * (1.0 - x);
                    let a = (hole * hole + (r * r - hole * hole) * f).sqrt();
                    let area = PI * (r * r - hole * hole) * w * 2.0 * (1.0 - x) / around as f64;
                    for i in 0..around {
                        let (s, c) = (TAU * (i as f64 + 0.5) / around as f64).sin_cos();
                        ends(&mut all, a * c, a * s, half, area);
                    }
                }
            }
            Pole::Block(h) => {
                let g = gauss(fine + 2);
                for (x, u) in &g {
                    for (y, v) in &g {
                        let area = 4.0 * h[0] * h[1] * u * v;
                        ends(&mut all, h[0] * (2.0 * x - 1.0), h[1] * (2.0 * y - 1.0), h[2], area);
                    }
                }
            }
        }
        all
    }
}
/// Places and weights between 0 and 1 for adding up something smooth (Gauss and Legendre).
fn gauss(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let mut x = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut slope = 1.0;
            for _ in 0..50 {
                let (mut a, mut b) = (1.0, x);
                for k in 2..=n {
                    (a, b) = (b, ((2 * k - 1) as f64 * x * b - (k - 1) as f64 * a) / k as f64);
                }
                slope = n as f64 * (x * b - a) / (x * x - 1.0);
                let step = b / slope;
                x -= step;
                if step.abs() < 1e-15 {
                    break;
                }
            }
            (0.5 * (1.0 - x), 1.0 / ((1.0 - x * x) * slope * slope))
        })
        .collect()
}

/// Seen from a frame that lies along the axis of the poles.
fn along(axis: usize, back: bool, v: V) -> V {
    let s = if back { -1.0 } else { 1.0 };
    // A turn, and half a turn on top if it looks backwards.
    [v[(axis + 1) % 3], s * v[(axis + 2) % 3], s * v[axis]]
}
fn across(axis: usize, back: bool, v: V) -> V {
    let s = if back { -1.0 } else { 1.0 };
    let mut out = [0.0; 3];
    out[(axis + 1) % 3] = v[0];
    out[(axis + 2) % 3] = s * v[1];
    out[axis] = s * v[2];
    out
}

/// A piece that is a magnet for good.
struct Magnet {
    body: usize,
    way: Way,
    middle: V,
    hard: &'static Hard,
    charges: Vec<(V, f64)>,
    /// How strongly its own poles work against it, as a share of its magnetisation.
    against: f64,
    /// Share of its strength that heat has left it for good, and A/m now.
    left: f64,
    strength: f64,
    kelvin: f64,
}
impl Magnet {
    /// H in A/m outside of it, at a place in its body's own directions.
    fn field(&self, p: V) -> V {
        let q = along(self.way.axis, self.way.back, sub(p, self.middle));
        mul(
            across(self.way.axis, self.way.back, self.way.pole.field(self.way.pole.outside(q))),
            self.strength,
        )
    }
    /// How far it is from a place to its surface.
    fn gap(&self, p: V) -> f64 {
        self.way.pole.gap(along(self.way.axis, self.way.back, sub(p, self.middle)))
    }
    /// Its strength and direction as a whole, in A m².
    fn moment(&self) -> V {
        let all = self.strength * self.way.pole.volume();
        across(self.way.axis, self.way.back, [0.0, 0.0, all])
    }
    fn warm(&mut self, kelvin: f64) {
        self.kelvin = kelvin;
        let full = self.hard.remanence(kelvin) / MU;
        if full > 0.0 {
            self.left = self.left.min(self.hard.holds(kelvin) / (self.against * full).max(1.0));
        } else {
            self.left = 0.0;
        }
        self.strength = full * self.left;
    }
}

/// One box of a piece of iron.
struct Lump {
    /// Where to look for the field that others make in it, in the body's own directions, and with what weight: the middle
    /// of all that is filled, and of each eighth of the box.
    whole: V,
    parts: Vec<(V, f64)>,
    fill: f64,
    /// Of a ball with as much in it.
    radius: f64,
    /// Bits of it, for what is close: where, what share of it, and the radius of a ball with as much.
    bits: Vec<(V, f64, f64)>,
}
/// The layers of a piece of iron across one axis. When its magnetisation along that axis changes, currents run round in each
/// layer and hold the change back: their field in it is conductivity x change of B per second x `round`. In a round disc that
/// is its radius² / 8, so that a ball loses conductivity x (change of B)² x radius² / 10 of every m³ to heat; in a plate it is
/// its thickness² / 12.
struct Layers {
    /// Which one a box is in.
    of: Vec<usize>,
    /// How much of the boxes it fills, and its size.
    full: Vec<f32>,
    round: Vec<f32>,
}
impl Layers {
    fn new(axis: usize, places: &[[usize; 3]], lumps: &[Lump], step: V) -> Self {
        let of: Vec<usize> = places.iter().map(|p| p[axis]).collect();
        let n = of.iter().max().map_or(0, |m| m + 1);
        let (mut full, mut round) = (vec![0.0; n], vec![0.0; n]);
        let across = [(axis + 1) % 3, (axis + 2) % 3];
        for l in 0..n {
            // How far from its middle it reaches along both other axes, squared, on average.
            let bits = || {
                let mine = lumps.iter().zip(&of).filter(move |b| *b.1 == l);
                mine.flat_map(|(b, _)| b.bits.iter().map(|(at, w, _)| (*at, w * b.fill)))
            };
            let all: f64 = bits().map(|b| b.1).sum();
            if all == 0.0 {
                continue;
            }
            let [a, b] = across.map(|k| {
                let middle = bits().map(|b| b.0[k] * b.1).sum::<f64>() / all;
                let own = (step[k] / BITS as f64).powi(2) / 12.0;
                bits().map(|b| (b.0[k] - middle).powi(2) * b.1).sum::<f64>() / all + own
            });
            (full[l], round[l]) = (all as f32, (a * b / (a + b)) as f32);
        }
        Self { of, full, round }
    }
    /// How much each layer has changed, on average over it.
    fn change(&self, way: &[f32], was: &[f32], lumps: &[Lump]) -> Vec<f32> {
        let mut all = vec![0.0; self.full.len()];
        for (i, l) in self.of.iter().enumerate() {
            all[*l] += (way[i] - was[i]) * lumps[i].fill as f32;
        }
        all.iter().zip(&self.full).map(|(a, f)| a / f.max(1e-9)).collect()
    }
}
/// A piece that becomes a magnet next to one.
struct Iron {
    body: usize,
    material: &'static Material,
    soft: &'static Soft,
    density: f64,
    step: V,
    lumps: Vec<Lump>,
    /// H in each box for a magnetisation of one in every other, on average over it: for each box one row each of xx, yy, zz,
    /// xy, xz and yz.
    ties: Vec<f32>,
    /// A/m in every box, all along x, then y, then z.
    way: Vec<f32>,
    /// The same boxes as others see them.
    told: Vec<Eight>,
    fine: Vec<Eight>,
    /// Where the bits of each box are, what share of it each holds, and their radii.
    places: Vec<Eight>,
    /// Of a box, at its widest.
    wide: f64,
    /// In N, on Earth.
    weight: f64,
    /// The layers of boxes across each axis, along which currents run round, and 1/(Ω m) now.
    layers: [Layers; 3],
    leads: f64,
    /// Seconds since it was worked out, and whether it was still changing then.
    since: f64,
    restless: bool,
    most: f64,
    /// Half its longest way through.
    reach: f64,
    /// Where magnets and other iron were when this was worked out, and what it gave to each, in its own directions: a pull on
    /// it and a turn around its middle.
    seen: Vec<Pose>,
    gives: Vec<(usize, V, V)>,
}
/// Bits of a box along each side: eight in all.
const BITS: usize = 2;
impl Iron {
    fn new(body: usize, w: &World, fine: usize) -> Option<Self> {
        let b = &w.bodies[body];
        let soft = b.part.material.soft()?;
        let g = Grid::new(b, fine);
        const EACH: usize = 6;
        // What hardly fills its box goes to others with room left. None may hold more than fits: iron denser than iron would
        // hold itself magnetised without any magnet near.
        const SLIVER: f64 = 0.12;
        let mut fills: Vec<f64> =
            g.boxes.iter().map(|b| if b.fill > SLIVER { b.fill.min(1.0) } else { 0.0 }).collect();
        let whole: f64 = g.boxes.iter().map(|b| b.fill).sum();
        for _ in 0..8 {
            let open: f64 = fills.iter().filter(|f| **f < 1.0).sum();
            let more = 1.0 + (whole - fills.iter().sum::<f64>()) / open.max(1e-9);
            fills.iter_mut().filter(|f| **f < 1.0).for_each(|f| *f = (*f * more).min(1.0));
        }
        let mut lumps = vec![];
        let mut places = vec![];
        for c in (0..g.boxes.len()).filter(|c| fills[*c] > 0.0) {
            let mut parts = vec![([0.0; 3], 0.0); 8];
            let mut bits = vec![([0.0; 3], 0.0, 0.0); BITS.pow(3)];
            let middle = g.middle(c);
            for i in 0..EACH * EACH * EACH {
                let at = [i % EACH, i / EACH % EACH, i / EACH / EACH];
                let p = [0, 1, 2].map(|k| middle[k] + ((at[k] as f64 + 0.5) / EACH as f64 - 0.5) * g.step[k]);
                if b.part.solid.holds(p) {
                    let half = EACH / 2;
                    let q = &mut parts[at[0] / half + 2 * (at[1] / half) + 4 * (at[2] / half)];
                    *q = (add(q.0, p), q.1 + 1.0);
                    let [x, y, z] = at.map(|v| v * BITS / EACH);
                    let q = &mut bits[x + BITS * (y + BITS * z)];
                    (q.0, q.1) = (add(q.0, p), q.1 + 1.0);
                }
            }
            parts.retain(|p| p.1 > 0.0);
            let all: f64 = parts.iter().map(|p| p.1).sum();
            if all == 0.0 {
                continue;
            }
            let whole = mul(parts.iter().fold([0.0; 3], |s, p| add(s, p.0)), 1.0 / all);
            parts.iter_mut().for_each(|p| *p = (mul(p.0, 1.0 / p.1), p.1 / all));
            let radius = (0.75 / PI * fills[c] * g.step.iter().product::<f64>()).cbrt();
            bits.retain(|b| b.1 > 0.0);
            bits.iter_mut().for_each(|b| *b = (mul(b.0, 1.0 / b.1), b.1 / all, radius * (b.1 / all).cbrt()));
            lumps.push(Lump { whole, parts, fill: fills[c], radius, bits });
            places.push(g.place(c));
        }
        let half = mul(g.step, 0.5);
        let spots = gauss(3);
        // By how far apart two boxes are.
        let mut near = vec![[0.0; 6]; g.boxes.len()];
        for (c, near) in near.iter_mut().enumerate() {
            let at = g.place(c);
            for (x, u) in &spots {
                for (y, v) in &spots {
                    for (z, w) in &spots {
                        let q = [x, y, z];
                        let d = [0, 1, 2].map(|k| (at[k] as f64 + q[k] - 0.5) * g.step[k]);
                        for (n, one) in near.iter_mut().zip(cube(half, d)) {
                            *n += u * v * w * one;
                        }
                    }
                }
            }
        }
        let n = lumps.len();
        let mut ties = vec![0.0; 6 * n * n];
        for (i, a) in places.iter().enumerate() {
            for (j, b) in places.iter().enumerate() {
                let far = [0, 1, 2].map(|k| a[k].abs_diff(b[k]));
                let sign = [0, 1, 2].map(|k| if a[k] < b[k] { -1.0 } else { 1.0 });
                let t = near[g.at(far)];
                let all = [
                    t[0],
                    t[1],
                    t[2],
                    t[3] * sign[0] * sign[1],
                    t[4] * sign[0] * sign[2],
                    t[5] * sign[1] * sign[2],
                ];
                // On itself what fills a box works as hard as a full one: that hangs on its form, not on its size.
                let fill = if i == j { 1.0 } else { lumps[j].fill };
                for (k, v) in all.into_iter().enumerate() {
                    ties[(6 * i + k) * n + j] = (v * fill) as f32;
                }
            }
        }
        let density = b.part.material.density;
        let layers = [0, 1, 2].map(|k| Layers::new(k, &places, &lumps, g.step));
        let mut iron = Self {
            body,
            material: b.part.material,
            soft,
            density,
            step: g.step,
            lumps,
            ties,
            way: vec![0.0; 3 * n],
            told: vec![],
            fine: vec![],
            places: vec![],
            weight: 9.81 * density * whole * g.step.iter().product::<f64>(),
            wide: g.step.iter().fold(0.0, |a, b| a.max(*b)),
            layers,
            leads: 0.0,
            since: f64::INFINITY,
            restless: false,
            most: 0.0,
            reach: 0.5 * len(sub(b.part.solid.hi, b.part.solid.lo)),
            seen: vec![],
            gives: vec![],
        };
        iron.warm(b.kelvin);
        iron.tell();
        Some(iron)
    }
    fn warm(&mut self, kelvin: f64) {
        self.most = self.soft.most(self.density, kelvin);
        self.leads = self.material.resistivity(kelvin).map_or(0.0, |r| 1.0 / r);
    }
    /// A/m in one box.
    fn of(&self, i: usize) -> V {
        let n = self.lumps.len();
        [0, 1, 2].map(|k| f64::from(self.way[k * n + i]))
    }
    /// H that all boxes together make in each of them, on top of what others make there, less what it takes to magnetise it.
    /// `drag` works against every change of a layer from what it `was`, times its size.
    fn slope(&self, way: &[f32], h: &[f32], was: &[f32], drag: f32, out: &mut [f32]) {
        let n = self.lumps.len();
        let (x, rest) = way.split_at(n);
        let (y, z) = rest.split_at(n);
        let less = 1.0 / self.soft.eases as f32;
        for i in 0..n {
            let row = |k: usize| &self.ties[(6 * i + k) * n..(6 * i + k + 1) * n];
            let (xy, xz, yz) = (row(3), row(4), row(5));
            out[i] = h[i] - less * x[i] + times(row(0), x) + times(xy, y) + times(xz, z);
            out[n + i] = h[n + i] - less * y[i] + times(xy, x) + times(row(1), y) + times(yz, z);
            out[2 * n + i] = h[2 * n + i] - less * z[i] + times(xz, x) + times(yz, y) + times(row(2), z);
        }
        if drag > 0.0 {
            for (k, layers) in self.layers.iter().enumerate() {
                let part = k * n..(k + 1) * n;
                let change = layers.change(&way[part.clone()], &was[part.clone()], &self.lumps);
                for (o, l) in out[part].iter_mut().zip(&layers.of) {
                    *o -= drag * layers.round[*l] * change[*l];
                }
            }
        }
    }
    /// Let it settle in the field that others make in its boxes. Of all ways to be magnetised within its limit it takes the
    /// one with the least energy; the steps are those of Barzilai and Borwein. `drag` holds back what differs from how it
    /// `was`.
    fn settle(&mut self, h: &[f32], was: &[f32], drag: f32) {
        let (near, turns) = (3e-4, 80);
        let (n, most) = (self.lumps.len(), self.most as f32);
        if most == 0.0 {
            self.way.iter_mut().for_each(|m| *m = 0.0);
            return;
        }
        let hold = |way: &mut [f32]| {
            for i in 0..n {
                let l = (way[i].powi(2) + way[n + i].powi(2) + way[2 * n + i].powi(2)).sqrt();
                if l > most {
                    [i, n + i, 2 * n + i].into_iter().for_each(|k| way[k] *= most / l);
                }
            }
        };
        let mut way = std::mem::take(&mut self.way);
        let most_round = self.layers.iter().flat_map(|l| &l.round).fold(0.0f32, |a, b| a.max(*b));
        let quick = 1.0 / (1.0 + drag * most_round);
        hold(&mut way);
        let (mut g, mut after) = (vec![0.0; 3 * n], vec![0.0; 3 * n]);
        self.slope(&way, h, was, drag, &mut g);
        // Nothing weaker than the field of the Earth counts, which is left out too.
        let scale = times(h, h).sqrt().max(40.0 * (n as f32).sqrt());
        let mut step = 2.0 * quick;
        for _ in 0..turns {
            let mut next: Vec<f32> = way.iter().zip(&g).map(|(m, g)| m + step * g).collect();
            hold(&mut next);
            self.slope(&next, h, was, drag, &mut after);
            let (mut gone, mut bent) = (0.0f64, 0.0f64);
            for i in 0..3 * n {
                let d = f64::from(next[i] - way[i]);
                let fill = self.lumps[i % n].fill;
                gone += fill * d * d;
                bent += fill * d * f64::from(g[i] - after[i]);
            }
            way = next;
            std::mem::swap(&mut g, &mut after);
            if gone.sqrt() as f32 <= near * scale * step.max(quick) || bent <= 0.0 {
                break;
            }
            step = ((gone / bent) as f32).clamp(quick, self.soft.eases as f32);
        }
        self.way = way;
    }
    /// By how much its magnetisation differs from another one, as a share of all of it, or of a hundredth of the most it can be
    /// if that is more: what is left when a magnet has gone need not be known as well.
    fn changed(&self, was: &[f32]) -> f32 {
        let d: f32 = self.way.iter().zip(was).map(|(a, b)| (a - b) * (a - b)).sum();
        let least = (0.01 * self.most as f32).powi(2) * self.lumps.len() as f32;
        (d / times(&self.way, &self.way).max(least).max(1e-20)).sqrt()
    }
    /// Write down the boxes as small magnets, now that they have settled.
    fn tell(&mut self) {
        let volume = self.step.iter().product::<f64>() / (4.0 * PI);
        // Rows that are not full end with nothing, far away.
        let none = [[1e3; 8], [1e3; 8], [1e3; 8], [0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]];
        self.told = vec![none; self.lumps.len().div_ceil(8)];
        for (i, b) in self.lumps.iter().enumerate() {
            let m = mul(self.of(i), b.fill * volume);
            for (k, (at, m)) in b.whole.iter().zip(m).enumerate() {
                self.told[i / 8][k][i % 8] = *at as f32;
                self.told[i / 8][3 + k][i % 8] = m as f32;
            }
            self.told[i / 8][6][i % 8] = b.radius as f32;
        }
        if self.places.is_empty() {
            self.places = vec![none; self.lumps.len()];
            for (t, b) in self.places.iter_mut().zip(&self.lumps) {
                for (j, (at, w, radius)) in b.bits.iter().enumerate() {
                    (0..3).for_each(|k| t[k][j] = at[k] as f32);
                    (t[3][j], t[6][j]) = (*w as f32, *radius as f32);
                }
            }
        }
        self.fine.clone_from(&self.places);
        for (i, b) in self.lumps.iter().enumerate() {
            let (m, t) = (mul(self.of(i), b.fill * volume), &mut self.fine[i]);
            let w = t[3];
            (0..3).for_each(|k| t[3 + k] = w.map(|w| m[k] as f32 * w));
        }
    }
    /// Boxes nearer than this, squared, count as blocks. At two widths a small magnet does for a block to about 1 %.
    fn near(&self) -> f32 {
        4.0 * self.step.iter().fold(0.0, |a: f64, b| a.max(b * b)) as f32
    }
    /// The field that the boxes near `p` make as blocks.
    fn close(&self, p: V) -> V {
        let (near, half, q) = (self.near(), mul(self.step, 0.5), p.map(|v| v as f32));
        let mut h = [0.0; 3];
        for (i, b) in self.lumps.iter().enumerate() {
            if ways(&self.told[i / 8], q).1.0[i % 8] >= near {
                continue;
            }
            let (t, m) = (cube(half, sub(p, b.whole)), mul(self.of(i), b.fill));
            h[0] += t[0] * m[0] + t[3] * m[1] + t[4] * m[2];
            h[1] += t[3] * m[0] + t[1] * m[1] + t[5] * m[2];
            h[2] += t[4] * m[0] + t[5] * m[1] + t[2] * m[2];
        }
        h
    }
    /// The field it makes at a place in its own directions: from every box as a small magnet, from those close by as a block.
    fn field(&self, p: V) -> V {
        let (h, close) = many(&self.told, p, self.near());
        if close { add(h, self.close(p)) } else { h }
    }
    /// The places to look at in a box when the nearest pole may be this far from its middle.
    fn spots<'a>(&self, b: &'a Lump, whole: &'a [(V, f64); 1], far: f64) -> &'a [(V, f64)] {
        if far > 2.0 * len(self.step) { whole } else { &b.parts }
    }
    /// The field that something else makes in every box, added to `h`, and at each of the places looked at, to `seen`. `far`
    /// tells how far it is from a place at least.
    fn soak(&self, h: &mut [f32], seen: &mut Vec<V>, field: impl Fn(V) -> V, far: impl Fn(V) -> f64) {
        let n = self.lumps.len();
        seen.clear();
        for (i, b) in self.lumps.iter().enumerate() {
            let sum = self.spots(b, &[(b.whole, 1.0)], far(b.whole)).iter().fold([0.0; 3], |s, (p, w)| {
                let one = field(*p);
                seen.push(one);
                mad(s, one, *w)
            });
            (0..3).for_each(|k| h[k * n + i] += sum[k] as f32);
        }
    }
    /// Pull and turn around `middle` that the same field gives it, all in its own directions: the change of the field along
    /// the way each box is magnetised.
    fn pull(&self, middle: V, seen: &[V], field: impl Fn(V) -> V, far: impl Fn(V) -> f64) -> (V, V) {
        let (mut f, mut t) = ([0.0; 3], [0.0; 3]);
        let (volume, hair) = (self.step.iter().product::<f64>(), 1e-5 * len(self.step));
        let mut seen = seen.iter();
        for (i, b) in self.lumps.iter().enumerate() {
            let m = self.of(i);
            let l = len(m);
            let ahead = mul(m, hair / l.max(1e-9));
            for (p, w) in self.spots(b, &[(b.whole, 1.0)], far(b.whole)) {
                let v = *seen.next().expect("as many places as before");
                let q = MU * volume * b.fill * w;
                let push = mul(sub(field(add(*p, ahead)), v), q * l / hair);
                f = add(f, push);
                t = add(t, add(cross(sub(*p, middle), push), mul(cross(m, v), q)));
            }
        }
        (f, t)
    }
    /// The field that another piece of iron makes in every box, added to `h`.
    fn hear(&self, h: &mut [f32], other: &Other) {
        let n = self.lumps.len();
        for (i, b) in self.lumps.iter().enumerate() {
            let one = other.on(b, None)[0];
            (0..3).for_each(|k| h[k * n + i] += one[k] as f32);
        }
    }
    /// Pull and turn around `middle` that another piece of iron gives it.
    fn drawn(&self, middle: V, other: &Other) -> (V, V) {
        let (mut f, mut t) = ([0.0; 3], [0.0; 3]);
        let volume = self.step.iter().product::<f64>();
        for (i, b) in self.lumps.iter().enumerate() {
            let m = mul(self.of(i), MU * volume * b.fill);
            let [h, push, turn] = other.on(b, Some(m));
            f = add(f, push);
            t = add(t, add(turn, cross(m, h)));
        }
        (f, sub(t, cross(middle, f)))
    }
    /// Its middle, and all of it as one small magnet, in A m².
    fn whole(&self) -> (V, V) {
        let volume = self.step.iter().product::<f64>();
        let (mut at, mut all, mut full) = ([0.0; 3], [0.0; 3], 0.0);
        for (i, b) in self.lumps.iter().enumerate() {
            (at, all, full) =
                (mad(at, b.whole, b.fill), mad(all, self.of(i), b.fill * volume), full + b.fill);
        }
        (mul(at, 1.0 / full), all)
    }
}
/// Another piece of iron as a piece of iron sees it. Some way off it is as good as one small magnet.
struct Other<'a> {
    iron: &'a Iron,
    pose: &'a Pose,
    one: Option<(V, V)>,
    /// The widest box of the two.
    wide: f64,
}
impl Other<'_> {
    /// Its field in a box, how it pulls that one if its moment is `m`, and how that pull turns it around the origin. Boxes
    /// act on each other as balls magnetised evenly, that is, as small magnets where they do not overlap: only so do two
    /// pieces do to each other exactly the same, and none gains from the other by going round it. Those close to each other
    /// do so bit by bit, each bit where the iron really is.
    fn on(&self, b: &Lump, m: Option<V>) -> [V; 3] {
        if let Some((at, all)) = self.one {
            let d = sub(b.whole, at);
            let push = m.map_or([0.0; 3], |m| bends(all, d, m));
            return [point(all, d), push, cross(b.whole, push)];
        }
        let o = self.iron;
        let m = m.map(|m| self.pose.inner_way(m));
        let near = (2.0 * self.wide).powi(2) as f32;
        let place = self.pose.inner(b.whole);
        let (mut h, mut push, close) = meet(&o.told, place, b.radius, m, near);
        let mut turn = cross(b.whole, self.pose.outer_way(push));
        if close {
            let q = place.map(|v| v as f32);
            let mut bits = vec![];
            for (i, t) in o.told.iter().enumerate() {
                let r2 = ways(t, q).1.0;
                if r2.iter().any(|r| *r < near) {
                    for k in (0..8).filter(|k| r2[*k] < near) {
                        bits.push(o.fine[8 * i + k]);
                    }
                }
            }
            for (p, w, radius) in &b.bits {
                let (one, f, _) = meet(&bits, self.pose.inner(*p), *radius, m, 0.0);
                h = mad(h, one, *w);
                if m.is_some() {
                    push = mad(push, f, *w);
                    turn = add(turn, cross(*p, mul(self.pose.outer_way(f), *w)));
                }
            }
        }
        [self.pose.outer_way(h), self.pose.outer_way(push), turn]
    }
}
/// How every box of one piece of iron acts on every box of another, as long as both stay where they are.
struct Pair {
    /// Which two, and how the second one stands, seen from the first.
    of: [usize; 2],
    pose: Pose,
    /// For each box of the first a row each of xx, yy, zz, xy, xz and yz, over the boxes of the second. Both ways it is the
    /// same.
    ties: Vec<f32>,
}
impl Pair {
    fn new(of: [usize; 2], other: &Other, a: &Iron) -> Self {
        let b = other.iron;
        let wide = b.told.len() * 8;
        let near = (2.0 * other.wide).powi(2) as f32;
        let mut ties = vec![0.0; 6 * wide * a.lumps.len()];
        // Of the second piece, all seen from the first.
        let seen = |t: &Eight| -> Eight {
            let mut out = *t;
            for k in 0..8 {
                let p = other.pose.outer([0, 1, 2].map(|i| f64::from(t[i][k])));
                (0..3).for_each(|i| out[i][k] = p[i] as f32);
            }
            out
        };
        let told: Vec<Eight> = b.told.iter().map(seen).collect();
        let bits: Vec<Eight> = b.places.iter().map(seen).collect();
        for (l, rows) in a.lumps.iter().zip(ties.chunks_exact_mut(6 * wide)) {
            let p = l.whole.map(|v| v as f32);
            for (i, t) in told.iter().enumerate() {
                let (d, r2, _) = ways(t, p);
                let [g, g1] = bent(r2, F8::all(l.radius as f32) + F8(t[6]));
                let far = r2.with(r2, |r, _| if r >= near { 1.0 } else { 0.0 });
                let all = tensor(d, g * far, g1 * far);
                for (k, v) in all.into_iter().enumerate() {
                    rows[k * wide + 8 * i..][..8].copy_from_slice(&v.0);
                }
                if r2.0.iter().all(|r| *r >= near) {
                    continue;
                }
                for k in (0..8).filter(|k| r2.0[*k] < near) {
                    let t = &bits[8 * i + k];
                    let mut all = [F8::all(0.0); 6];
                    for (p, w, radius) in &l.bits {
                        let (d, r2, _) = ways(t, p.map(|v| v as f32));
                        let [g, g1] = bent(r2, F8::all(*radius as f32) + F8(t[6]));
                        let w = F8::all(*w as f32) * F8(t[3]);
                        for (a, v) in all.iter_mut().zip(tensor(d, g * w, g1 * w)) {
                            *a = *a + v;
                        }
                    }
                    for (j, v) in all.into_iter().enumerate() {
                        rows[j * wide + 8 * i + k] = v.sum() as f32;
                    }
                }
            }
        }
        Self { of, pose: *other.pose, ties }
    }
    /// Add to `h` in the boxes of the first piece what the second one does there, or the other way round.
    fn hear(&self, h: &mut [f32], irons: &[Iron], back: bool) {
        let [a, b] = self.of.map(|i| &irons[i]);
        let (n, m) = (a.lumps.len(), b.lumps.len());
        let wide = b.told.len() * 8;
        let source = if back { a } else { b };
        // The moments of whoever acts, and the field in the other, both seen from the first piece.
        let count = source.lumps.len();
        let mut way = vec![0.0f32; 3 * wide.max(n)];
        let row = way.len() / 3;
        for i in 0..count {
            let v = [3, 4, 5].map(|k| f64::from(source.told[i / 8][k][i % 8]));
            let v = if back { v } else { self.pose.outer_way(v) };
            (0..3).for_each(|k| way[k * row + i] = v[k] as f32);
        }
        let (x, rest) = way.split_at(row);
        let (y, z) = rest.split_at(row);
        if !back {
            for i in 0..n {
                let row = |k: usize| &self.ties[(6 * i + k) * wide..(6 * i + k + 1) * wide];
                let (xy, xz, yz) = (row(3), row(4), row(5));
                let (x, y, z) = (&x[..wide], &y[..wide], &z[..wide]);
                h[i] += times(row(0), x) + times(xy, y) + times(xz, z);
                h[n + i] += times(xy, x) + times(row(1), y) + times(yz, z);
                h[2 * n + i] += times(xz, x) + times(yz, y) + times(row(2), z);
            }
            return;
        }
        let mut out = vec![0.0f32; 3 * wide];
        for i in 0..n {
            let row = |k: usize| &self.ties[(6 * i + k) * wide..(6 * i + k + 1) * wide];
            for (k, ways) in [[0, 3, 4], [3, 1, 5], [4, 5, 2]].into_iter().enumerate() {
                let out = &mut out[k * wide..(k + 1) * wide];
                let (r, s, t) = (row(ways[0]), row(ways[1]), row(ways[2]));
                for j in 0..wide {
                    out[j] += r[j] * x[i] + s[j] * y[i] + t[j] * z[i];
                }
            }
        }
        for j in 0..m {
            let v = self.pose.inner_way([0, 1, 2].map(|k| f64::from(out[k * wide + j])));
            (0..3).for_each(|k| h[k * m + j] += v[k] as f32);
        }
    }
}
/// What a small magnet does somewhere else, in A/m.
fn point(moment: V, d: V) -> V {
    let r2 = dot(d, d);
    mul(sub(mul(d, 3.0 * dot(d, moment) / r2), moment), 1.0 / (4.0 * PI * r2 * r2.sqrt()))
}
/// How that changes along `u`.
fn bends(moment: V, d: V, u: V) -> V {
    let r2 = dot(d, d);
    let (a, b) = (dot(d, moment), dot(d, u));
    let all = add(add(mul(u, a), mul(moment, b)), mul(d, dot(u, moment) - 5.0 * a * b / r2));
    mul(all, 3.0 / (4.0 * PI * r2 * r2 * r2.sqrt()))
}
/// Eight numbers that go through the same sums side by side.
#[derive(Clone, Copy)]
struct F8([f32; 8]);
impl F8 {
    #[inline(always)]
    fn all(v: f32) -> Self {
        Self([v; 8])
    }
    #[inline(always)]
    fn with(self, o: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self(std::array::from_fn(|k| f(self.0[k], o.0[k])))
    }
    #[inline(always)]
    fn dot(a: [Self; 3], b: [Self; 3]) -> Self {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    #[inline(always)]
    fn sum(self) -> f64 {
        f64::from(self.0.iter().sum::<f32>())
    }
}
impl std::ops::Add for F8 {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        self.with(o, |a, b| a + b)
    }
}
impl std::ops::Sub for F8 {
    type Output = Self;
    #[inline(always)]
    fn sub(self, o: Self) -> Self {
        self.with(o, |a, b| a - b)
    }
}
impl std::ops::Mul for F8 {
    type Output = Self;
    #[inline(always)]
    fn mul(self, o: Self) -> Self {
        self.with(o, |a, b| a * b)
    }
}
/// Eight small magnets: where they are, and their moments over 4 pi, all x first, then all y, all z; then their radii.
type Eight = [[f32; 8]; 7];
/// The way from each of them to a place, its length squared, and the moments.
#[inline(always)]
fn ways(t: &Eight, p: [f32; 3]) -> ([F8; 3], F8, [F8; 3]) {
    let d = [0, 1, 2].map(|k| F8::all(p[k]) - F8(t[k]));
    (d, F8::dot(d, d), [F8(t[3]), F8(t[4]), F8(t[5])])
}
/// The field of many small magnets at `p`, eight at a time. Those nearer than `near` (m²) are left out; are there any?
fn many(all: &[Eight], p: V, near: f32) -> (V, bool) {
    let (p, mut out) = (p.map(|v| v as f32), [F8::all(0.0); 3]);
    let (near, mut least) = (F8::all(near), F8::all(f32::MAX));
    for t in all {
        let (d, r2, m) = ways(t, p);
        least = least.with(r2, f32::min);
        let q = r2.with(near, |r, n| if r >= n { 1.0 / (r * r.sqrt()) } else { 0.0 });
        let s = F8::all(3.0) * F8::dot(d, m) * r2.with(near, |r, n| 1.0 / r.max(n));
        for i in 0..3 {
            out[i] = out[i] + q * (s * d[i] - m[i]);
        }
    }
    (out.map(F8::sum), least.0.iter().any(|l| *l < near.0[0]))
}
/// The potential of a small magnet is moment x way x g, with g one over the distance cubed. Closer than `wide`, where two
/// balls touch, g goes on as a parabola in the distance squared that meets it with the same slope and bend. For distances
/// squared: one over them or `wide`² if that is more, how far inside they are, and g without that part.
#[inline(always)]
fn kernel(r2: F8, wide: F8) -> (F8, F8, F8) {
    let q = r2.with(wide * wide, |r, w| 1.0 / r.max(w));
    let x = (r2 * q).with(q, |v, _| (1.0 - v).max(0.0));
    (q, x, q * q.with(q, |v, _| v.sqrt()))
}
/// g, and what goes with way x way.
#[inline(always)]
fn bent(r2: F8, wide: F8) -> [F8; 2] {
    let c = F8::all;
    let (q, x, one) = kernel(r2, wide);
    [one * (c(1.0) + x * (c(1.5) + x * c(1.875))), one * q * (c(3.0) + x * c(7.5))]
}
/// The field for a moment along each axis: xx, yy, zz, xy, xz and yz.
#[inline(always)]
fn tensor(d: [F8; 3], g: F8, g1: F8) -> [F8; 6] {
    let [x, y, z] = d.map(|v| v * g1);
    [x * d[0] - g, y * d[1] - g, z * d[2] - g, x * d[1], x * d[2], y * d[2]]
}
/// The field of many small magnets at the middle of a ball, and how it changes along `u`, both smooth where balls overlap.
/// Those nearer than `near` (m²) are left out; are there any?
fn meet(all: &[Eight], p: V, radius: f64, u: Option<V>, near: f32) -> (V, V, bool) {
    match u {
        None => meet_so::<false>(all, p, radius, [0.0; 3], near),
        Some(u) => meet_so::<true>(all, p, radius, u, near),
    }
}
fn meet_so<const SLOPE: bool>(all: &[Eight], p: V, radius: f64, u: V, near: f32) -> (V, V, bool) {
    let (p, radius, u) = (p.map(|v| v as f32), F8::all(radius as f32), u.map(|v| F8::all(v as f32)));
    let (mut out, mut bent) = ([F8::all(0.0); 3], [F8::all(0.0); 3]);
    let (near, mut least) = (F8::all(near), F8::all(f32::MAX));
    let c = F8::all;
    for t in all {
        let (d, r2, m) = ways(t, p);
        least = least.with(r2, f32::min);
        let (q, x, one) = kernel(r2, radius + F8(t[6]));
        let one = one * r2.with(near, |r, n| if r >= n { 1.0 } else { 0.0 });
        let g = one * (c(1.0) + x * (c(1.5) + x * c(1.875)));
        let g1 = one * q * (c(3.0) + x * c(7.5));
        let a = F8::dot(d, m);
        for i in 0..3 {
            out[i] = out[i] + g1 * a * d[i] - g * m[i];
        }
        if SLOPE {
            let b = F8::dot(d, u);
            let s = g1 * F8::dot(u, m) - one * q * q * c(15.0) * a * b;
            for i in 0..3 {
                bent[i] = bent[i] + g1 * (a * u[i] + b * m[i]) + s * d[i];
            }
        }
    }
    (out.map(F8::sum), bent.map(F8::sum), least.0.iter().any(|l| *l < near.0[0]))
}
/// Two rows of numbers multiplied and added up, eight at a time.
fn times(a: &[f32], b: &[f32]) -> f32 {
    let ((x, left), (y, right)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let rest: f32 = left.iter().zip(right).map(|(a, b)| a * b).sum();
    let mut sum = [0.0f32; 8];
    for (x, y) in x.iter().zip(y) {
        for k in 0..8 {
            sum[k] += x[k] * y[k];
        }
    }
    rest + sum.iter().sum::<f32>()
}

/// One number for each way to move: along x, y and z, and around them.
type Six = [f64; 6];
/// A face between two boxes of a metal through which current can flow.
struct Face {
    a: u32,
    b: u32,
    /// Its middle, and the way from one box to the other.
    at: V,
    way: V,
    /// How wide it is over how long the way is, in metres.
    ties: f64,
}
/// A piece of metal in which a passing magnet drives currents.
struct Metal {
    body: usize,
    material: &'static Material,
    /// A box around it.
    lo: V,
    hi: V,
    count: usize,
    faces: Vec<Face>,
    /// One over the sum of the ties of each box.
    calm: Vec<f64>,
    /// 1/(Ω m) now.
    leads: f64,
    /// Voltages for each way that each magnet can move, kept as a start for the next time.
    volts: Vec<Vec<Six>>,
    /// Where the magnets were when the brake was worked out, and the brake for a conductivity of one.
    seen: Vec<Pose>,
    /// Which of them were close enough to count.
    close: Vec<bool>,
    brake: Vec<f64>,
    /// How far a magnet may move, as a share of its size, before it is worked out again.
    loose: f64,
}
impl Metal {
    fn new(body: usize, w: &World, fine: usize) -> Option<Self> {
        let b = &w.bodies[body];
        let m = b.part.material;
        // In iron the currents and its own magnetism belong together; nobody works that out here. And what conducts eighty
        // times worse than copper, as magnets themselves do, brakes too little to be worth the time.
        if m.resistivity(ROOM).is_none_or(|r| r > 8e-7) || m.soft().is_some() {
            return None;
        }
        // Where little flows, little hangs on it.
        let poor = m.resistivity(ROOM)? / 1.7e-8;
        let fine = (fine as f64 / poor.sqrt()).clamp(400.0, fine as f64) as usize;
        let (count, faces) = rings(&b.part.solid, fine).unwrap_or_else(|| bricks(&Grid::new(b, fine)));
        let mut sum = vec![0.0; count];
        for f in &faces {
            sum[f.a as usize] += f.ties;
            sum[f.b as usize] += f.ties;
        }
        let s = &b.part.solid;
        let mut metal = Self {
            body,
            material: m,
            lo: s.lo,
            hi: s.hi,
            count,
            faces,
            calm: sum.iter().map(|s| if *s > 0.0 { 1.0 / s } else { 0.0 }).collect(),
            leads: 0.0,
            volts: vec![],
            seen: vec![],
            close: vec![],
            brake: vec![],
            loose: 0.05,
        };
        metal.warm(b.kelvin);
        Some(metal)
    }
    fn warm(&mut self, kelvin: f64) {
        self.leads = self.material.resistivity(kelvin).map_or(0.0, |r| 1.0 / r);
    }
    /// Voltages that let as much current into every box as out of it, for what a moving magnet drives through each face: six
    /// ways to move at once, each with steps of its own (conjugate gradients).
    fn even(&self, drive: &[Six], volts: &mut [Six], near: f64) {
        let (mut r, mut q) = (vec![[0.0; 6]; self.count], vec![[0.0; 6]; self.count]);
        let mut full = [0.0; 6];
        for (f, e) in self.faces.iter().zip(drive) {
            let (a, b) = (f.a as usize, f.b as usize);
            for k in 0..6 {
                let flow = f.ties * (e[k] - volts[b][k] + volts[a][k]);
                r[a][k] -= flow;
                r[b][k] += flow;
                q[a][k] -= f.ties * e[k];
                q[b][k] += f.ties * e[k];
                full[k] += f.ties * e[k] * e[k];
            }
        }
        // Against what flows at all: round a pipe nothing piles up, and then there is nothing to do.
        let mut piled = [0.0; 6];
        let mut p = vec![[0.0; 6]; self.count];
        let mut rz = [0.0; 6];
        for i in 0..self.count {
            for k in 0..6 {
                piled[k] += q[i][k] * q[i][k] * self.calm[i];
                p[i][k] = r[i][k] * self.calm[i];
                rz[k] += r[i][k] * p[i][k];
            }
        }
        let enough = [0, 1, 2, 3, 4, 5].map(|k| near * near * piled[k].max(1e-3 * full[k]));
        for _ in 0..400 {
            if (0..6).all(|k| rz[k] <= enough[k]) {
                break;
            }
            q.iter_mut().for_each(|v| *v = [0.0; 6]);
            for f in &self.faces {
                let (a, b) = (f.a as usize, f.b as usize);
                let (u, v) = (p[a], p[b]);
                for k in 0..6 {
                    let flow = f.ties * (u[k] - v[k]);
                    q[a][k] += flow;
                    q[b][k] -= flow;
                }
            }
            let mut bent = [0.0; 6];
            for (p, q) in p.iter().zip(&q) {
                for k in 0..6 {
                    bent[k] += p[k] * q[k];
                }
            }
            let step = [0, 1, 2, 3, 4, 5]
                .map(|k| if rz[k] > enough[k] && bent[k] > 0.0 { rz[k] / bent[k] } else { 0.0 });
            let mut next = [0.0; 6];
            for i in 0..self.count {
                for k in 0..6 {
                    volts[i][k] += step[k] * p[i][k];
                    r[i][k] -= step[k] * q[i][k];
                    next[k] += r[i][k] * r[i][k] * self.calm[i];
                }
            }
            let more = [0, 1, 2, 3, 4, 5].map(|k| if rz[k] > 0.0 { next[k] / rz[k] } else { 0.0 });
            rz = next;
            for i in 0..self.count {
                for k in 0..6 {
                    p[i][k] = r[i][k] * self.calm[i] + more[k] * p[i][k];
                }
            }
        }
    }
    /// Work out how hard the currents push back. Moving at speed `v` and turning at `w`, all in this body's directions, the
    /// magnets lose the power `x · brake · x` with `x` = (v, w) of each in a row; `poses` are theirs, seen from this body.
    fn work(&mut self, magnets: &[Magnet], poses: Vec<Pose>, close: Vec<bool>, near: f64) {
        let ways = 6 * magnets.len();
        let mut volts = std::mem::take(&mut self.volts);
        volts.resize_with(magnets.len(), || vec![[0.0; 6]; self.count]);
        let mut drives: Vec<Vec<Six>> = vec![vec![]; magnets.len()];
        for (m, (magnet, pose)) in magnets.iter().zip(&poses).enumerate().filter(|m| close[m.0]) {
            let middle = pose.outer(magnet.middle);
            let far = (3.0 * magnet.way.pole.reach()).powi(2);
            let moment = pose.outer_way(magnet.moment());
            let mut drive: Vec<Six> = self
                .faces
                .iter()
                .map(|f| {
                    let d = sub(f.at, middle);
                    let r2 = dot(d, d);
                    // From afar every magnet looks like a point.
                    let h = if r2 > far {
                        point(moment, d)
                    } else {
                        pose.outer_way(magnet.field(pose.inner(f.at)))
                    };
                    let b = mul(h, MU);
                    // −(e × b) · way = e · (way × b), and for turning −((e × arm) × b) · way = e · (arm × (way × b)).
                    let push = cross(f.way, b);
                    let turn = cross(sub(f.at, middle), push);
                    [push[0], push[1], push[2], turn[0], turn[1], turn[2]]
                })
                .collect();
            self.even(&drive, &mut volts[m], near);
            for (e, f) in drive.iter_mut().zip(&self.faces) {
                let (a, b) = (volts[m][f.a as usize], volts[m][f.b as usize]);
                (0..6).for_each(|k| e[k] += a[k] - b[k]);
            }
            drives[m] = drive;
        }
        let mut brake = vec![0.0; ways * ways];
        for (m, a) in drives.iter().enumerate() {
            for (n, b) in drives.iter().enumerate().skip(m) {
                let mut sum = [[0.0; 6]; 6];
                for ((f, x), y) in self.faces.iter().zip(a).zip(b) {
                    for i in 0..6 {
                        for k in 0..6 {
                            sum[i][k] += f.ties * x[i] * y[k];
                        }
                    }
                }
                for i in 0..6 {
                    for k in 0..6 {
                        brake[(6 * m + i) * ways + 6 * n + k] = sum[i][k];
                        brake[(6 * n + k) * ways + 6 * m + i] = sum[i][k];
                    }
                }
            }
        }
        if self.brake.len() == brake.len() {
            let size = |b: &[f64]| b.iter().step_by(ways + 1).sum::<f64>();
            let all = size(&brake).max(size(&self.brake));
            let change: f64 =
                brake.iter().zip(&self.brake).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / all;
            if change > 0.05 {
                self.loose = (0.6 * self.loose).max(0.01);
            } else if change < 0.02 {
                self.loose = (1.5 * self.loose).min(0.3);
            }
        }
        (self.volts, self.seen, self.close, self.brake) = (volts, poses, close, brake);
    }
}
/// The boxes of a grid, as many as hold anything, and the faces between them.
fn bricks(g: &Grid) -> (usize, Vec<Face>) {
    let mut number = vec![u32::MAX; g.boxes.len()];
    let mut count = 0;
    for (c, _) in g.boxes.iter().enumerate().filter(|b| b.1.fill > 0.0) {
        number[c] = count;
        count += 1;
    }
    let mut faces = vec![];
    for c in 0..g.boxes.len() {
        let place = g.place(c);
        for k in (0..3).filter(|k| place[*k] + 1 < g.n[*k] && g.boxes[c].open[*k] > 0.0) {
            let mut next = place;
            next[k] += 1;
            let (a, b) = (number[c], number[g.at(next)]);
            if a == u32::MAX || b == u32::MAX {
                continue;
            }
            let (mut at, mut way) = (g.middle(c), [0.0; 3]);
            at[k] += 0.5 * g.step[k];
            way[k] = g.step[k];
            let ties = g.boxes[c].open[k] * g.step[(k + 1) % 3] * g.step[(k + 2) % 3] / g.step[k];
            faces.push(Face { a, b, at, way, ties });
        }
    }
    (count as usize, faces)
}
/// What was turned on a lathe is cut into rings and wedges, so that currents run around it as smoothly as they do.
fn rings(s: &Solid, fine: usize) -> Option<(usize, Vec<Face>)> {
    let axis = match s.name.as_str() {
        "rod" | "tube" | "wire" => 0,
        "disc" | "ring" | "cup" | "ball" | "cone" => 2,
        _ => return None,
    };
    let (r, lo, hi) = (s.hi[(axis + 1) % 3], s.lo[axis], s.hi[axis]);
    // Its walls lie on borders of rings. For a cylinder around the axis, the last number is half its radius.
    let hollow = s.cut.iter().flatten().filter(|c| c.curved()).map(|c| -2.0 * c.c).fold(0.0, f64::max);
    let floor = if s.name == "cup" { hi - lo - (r - hollow) } else { 0.0 };
    let mut outs = vec![if s.name == "cup" { 0.0 } else { hollow }, r];
    let mut ups = vec![lo, hi];
    if s.name == "cup" {
        outs.insert(1, hollow);
        ups.insert(1, hi - floor);
    }
    let volume = PI * (r * r - if s.name == "cup" { 0.0 } else { hollow * hollow }) * (hi - lo);
    let step = (volume / fine as f64).cbrt();
    let cuts = |marks: &[f64]| -> Vec<f64> {
        let mut all = vec![marks[0]];
        for m in marks.windows(2).filter(|m| m[1] - m[0] > 1e-9) {
            let n = ((m[1] - m[0]) / step).ceil().max(3.0) as usize;
            all.extend((1..=n).map(|i| m[0] + (m[1] - m[0]) * i as f64 / n as f64));
        }
        all
    };
    let (outs, ups) = (cuts(&outs), cuts(&ups));
    let around = ((TAU * r / step).round() as usize).clamp(16, 64);
    let wedge = TAU / around as f64;
    let (nr, nz) = (outs.len() - 1, ups.len() - 1);
    let body = |out: f64, turn: f64, up: f64| {
        let mut p = [0.0; 3];
        (p[(axis + 1) % 3], p[(axis + 2) % 3], p[axis]) = (out * turn.cos(), out * turn.sin(), up);
        p
    };
    // How full each ring is, from looking at a few places in it.
    let share = |lo: [f64; 2], hi: [f64; 2]| {
        const EACH: usize = 6;
        let mut n = 0;
        for i in 0..EACH * EACH {
            let q = [i % EACH, i / EACH].map(|v| (v as f64 + 0.5) / EACH as f64);
            let p = [0, 1].map(|k| lo[k] + (hi[k] - lo[k]) * q[k]);
            n += usize::from(s.holds(body(p[0], 0.3, p[1])));
        }
        n as f64 / (EACH * EACH) as f64
    };
    let fill: Vec<f64> = (0..nr * nz)
        .map(|c| share([outs[c % nr], ups[c / nr]], [outs[c % nr + 1], ups[c / nr + 1]]))
        .collect();
    let mut number = vec![u32::MAX; nr * nz];
    let mut count = 0;
    for c in (0..nr * nz).filter(|c| fill[*c] > 0.0) {
        number[c] = count;
        count += around as u32;
    }
    let mut faces = vec![];
    for c in (0..nr * nz).filter(|c| fill[*c] > 0.0) {
        let (i, k) = (c % nr, c / nr);
        let ([a, b], [d, e]) = ([outs[i], outs[i + 1]], [ups[k], ups[k + 1]]);
        let (out, up) = (0.5 * (a + b), 0.5 * (d + e));
        for t in 0..around {
            let (mid, me) = (wedge * (t as f64 + 0.5), number[c] + t as u32);
            // Around, outwards and up.
            let edge = wedge * (t + 1) as f64;
            faces.push(Face {
                a: me,
                b: number[c] + ((t + 1) % around) as u32,
                at: body(out, edge, up),
                way: mul(body(1.0, edge + FRAC_PI_2, 0.0), wedge * out),
                ties: fill[c] * (b - a) * (e - d) / (wedge * out),
            });
            if i + 1 < nr && fill[c + 1] > 0.0 {
                let long = 0.5 * (outs[i + 2] - a);
                faces.push(Face {
                    a: me,
                    b: number[c + 1] + t as u32,
                    at: body(b, mid, up),
                    way: mul(body(1.0, mid, 0.0), long),
                    ties: fill[c].min(fill[c + 1]) * wedge * b * (e - d) / long,
                });
            }
            if k + 1 < nz && fill[c + nr] > 0.0 {
                let long = 0.5 * (ups[k + 2] - d);
                faces.push(Face {
                    a: me,
                    b: number[c + nr] + t as u32,
                    at: body(out, mid, e),
                    way: body(0.0, 0.0, long),
                    ties: fill[c].min(fill[c + nr]) * wedge * out * (b - a) / long,
                });
            }
        }
    }
    Some((count as usize, faces))
}
/// One body as another one sees it.
fn from(eye: &Pose, p: &Pose) -> Pose {
    Pose { at: eye.inner(p.at), axes: p.axes.map(|a| eye.inner_way(a)) }
}

/// What a body gets from the fields around it: a push in N, and a turn around its middle in Nm.
pub type Push = (V, V);
/// Where a body is, its middle by weight, how fast it goes and turns, one over its mass, and one over its moments of inertia.
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub pose: Pose,
    pub at: V,
    pub speed: V,
    pub whirl: V,
    pub light: f64,
    pub easy: V,
}

/// Everything magnetic in a world.
pub struct Field {
    magnets: Vec<Magnet>,
    irons: Vec<Iron>,
    metals: Vec<Metal>,
    /// How closely currents are worked out, and whether they are at all.
    pub near: f64,
    pub currents: bool,
    /// Where everything was the last time, and what it got then.
    known: Vec<Pose>,
    last: Vec<Push>,
    /// Joules that currents have left in each body.
    pub heat: Vec<f64>,
    /// How strong every body was when a change was last worth telling.
    told: Vec<f64>,
}
/// How finely iron and other metals are cut up.
const IRON: usize = 300;
/// How far something may move, as a share of its size or distance, before iron next to it is worked out again.
const STILL: f64 = 0.003;
const METAL: usize = 1_200;
/// How much of its speed a brake must take in a second to be worked out at all, by a rough guess that is some times too high.
const IDLE: f64 = 5.0;

impl Field {
    /// `None` if nothing in the world is a magnet.
    pub fn new(w: &World) -> Option<Self> {
        Self::fine(w, IRON, METAL)
    }
    pub fn fine(w: &World, iron: usize, metal: usize) -> Option<Self> {
        let magnets: Vec<Magnet> = w
            .bodies
            .iter()
            .enumerate()
            .filter_map(|(body, b)| {
                let (hard, way) = (b.part.material.hard()?, b.part.north?);
                let middle = mul(add(b.part.solid.lo, b.part.solid.hi), 0.5);
                let inside = match way.pole {
                    Pole::Round([r, _, hole]) if hole > 0.0 => [0.5 * (r + hole), 0.0, 0.0],
                    _ => [0.0; 3],
                };
                let against = -way.pole.field(inside)[2];
                let charges = way
                    .pole
                    .charges(6)
                    .into_iter()
                    .map(|(p, q)| (add(middle, across(way.axis, way.back, p)), q))
                    .collect();
                let mut m = Magnet {
                    body,
                    way,
                    middle,
                    hard,
                    charges,
                    against,
                    left: 1.0,
                    strength: 0.0,
                    kelvin: 0.0,
                };
                m.warm(b.kelvin);
                Some(m)
            })
            .collect();
        if magnets.is_empty() {
            return None;
        }
        let many = w.bodies.iter().filter(|b| b.part.material.soft().is_some()).count().max(1);
        let iron = (iron as f64 / (many as f64).sqrt()) as usize;
        let irons = (0..w.bodies.len()).filter_map(|i| Iron::new(i, w, iron)).collect();
        let metals = (0..w.bodies.len()).filter_map(|i| Metal::new(i, w, metal)).collect();
        Some(Self {
            magnets,
            irons,
            metals,
            near: 0.01,
            currents: true,
            known: vec![],
            last: vec![],
            heat: vec![0.0; w.bodies.len()],
            told: vec![0.0; w.bodies.len()],
        })
    }
    /// A body has another temperature now. Says whether it is noticeably stronger or weaker than when this last said so.
    pub fn warm(&mut self, body: usize, kelvin: f64) -> bool {
        self.known.clear();
        self.irons.iter_mut().for_each(|i| i.seen.clear());
        self.metals.iter_mut().filter(|m| m.body == body).for_each(|m| m.warm(kelvin));
        let mut now = None;
        if let Some(m) = self.magnets.iter_mut().find(|m| m.body == body) {
            m.warm(kelvin);
            now = Some(m.strength);
        }
        if let Some(m) = self.irons.iter_mut().find(|m| m.body == body) {
            m.warm(kelvin);
            now = Some(m.most);
        }
        let Some(now) = now else { return false };
        let told = &mut self.told[body];
        let new = (now - *told).abs() > 0.01 * told.max(now);
        if new {
            *told = now;
        }
        new
    }
    /// A body has begun to melt: whatever it was, it is no longer that.
    pub fn melt(&mut self, body: usize) {
        self.known.clear();
        self.irons.iter_mut().for_each(|i| i.seen.clear());
        self.magnets.retain(|m| m.body != body);
        self.irons.retain(|m| m.body != body);
        self.metals.retain(|m| m.body != body);
        self.metals
            .iter_mut()
            .for_each(|m| (m.volts, m.seen, m.close, m.brake) = (vec![], vec![], vec![], vec![]));
    }
    /// Whether a body feels magnets.
    pub fn feels(&self, body: usize) -> bool {
        self.magnets.iter().any(|m| m.body == body)
            || self.irons.iter().any(|m| m.body == body)
            || self.metals.iter().any(|m| m.body == body)
    }
    /// Tesla somewhere in the room, outside of everything magnetic.
    pub fn at(&self, p: V, poses: &[Pose]) -> V {
        let mut h = [0.0; 3];
        for m in &self.magnets {
            h = add(h, poses[m.body].outer_way(m.field(poses[m.body].inner(p))));
        }
        for m in &self.irons {
            h = add(h, poses[m.body].outer_way(m.field(poses[m.body].inner(p))));
        }
        mul(h, MU)
    }
    /// How strong a magnet is now, in tesla, and what share of its strength heat has left it.
    pub fn strength(&self, body: usize) -> Option<(f64, f64)> {
        self.magnets.iter().find(|m| m.body == body).map(|m| (m.strength * MU, m.left))
    }
    /// How far a piece of iron is magnetised as a whole, as a share of the most it can be.
    pub fn filled(&self, body: usize) -> Option<f64> {
        let i = self.irons.iter().find(|m| m.body == body)?;
        let full: f64 = i.lumps.iter().map(|b| b.fill).sum();
        let all = i.lumps.iter().enumerate().fold([0.0; 3], |s, (k, b)| mad(s, i.of(k), b.fill));
        Some(len(all) / (full * i.most).max(1e-9))
    }
    /// What magnets and iron do to each other where they stand now, `h` seconds after the last time; with no end to them iron
    /// has all the time it needs to follow.
    pub fn pushes(&mut self, all: &[Mover], h: f64) -> Vec<Push> {
        self.irons.iter_mut().for_each(|i| i.since += h);
        // Nothing changes as long as nothing moves.
        let same = |p: &Pose, q: &Pose| {
            len(sub(p.at, q.at)) < 1e-7 && (0..3).all(|k| len(sub(p.axes[k], q.axes[k])) < 1e-5)
        };
        let still = h < f64::INFINITY && !self.irons.iter().any(|i| i.restless);
        if still
            && self.known.len() == all.len()
            && all.iter().zip(&self.known).all(|(a, k)| same(&a.pose, k))
        {
            return self.last.clone();
        }
        let mut out = vec![([0.0; 3], [0.0; 3]); all.len()];
        // `f` and `t` act on body `i` around its middle; body `j` gets the opposite, around its own.
        let mut give = |i: usize, j: usize, f: V, t: V| {
            out[i] = (add(out[i].0, f), add(out[i].1, t));
            let back = add(t, cross(sub(all[i].at, all[j].at), f));
            out[j] = (sub(out[j].0, f), sub(out[j].1, back));
        };
        for (i, a) in self.magnets.iter().enumerate() {
            for b in &self.magnets[i + 1..] {
                let (p, q) = (&all[a.body], &all[b.body]);
                let (mut f, mut t) = ([0.0; 3], [0.0; 3]);
                for (at, area) in &a.charges {
                    let r = p.pose.outer(*at);
                    let push = mul(q.pose.outer_way(b.field(q.pose.inner(r))), MU * a.strength * area);
                    (f, t) = (add(f, push), add(t, cross(sub(r, p.at), push)));
                }
                give(a.body, b.body, f, t);
            }
        }
        // Magnets and all iron, from where each piece of iron stands.
        let seen: Vec<Vec<Pose>> = self
            .irons
            .iter()
            .map(|i| {
                let bodies = self.magnets.iter().map(|m| m.body).chain(self.irons.iter().map(|m| m.body));
                bodies.map(|b| from(&all[i.body].pose, &all[b].pose)).collect()
            })
            .collect();
        let stirred: Vec<bool> = self
            .irons
            .iter()
            .zip(&seen)
            .map(|(iron, seen)| {
                // Nothing changes much until something has moved by some hundredths of a millimetre, seen from it, or farther
                // if all pulls on it are weak: they go with up to the seventh power of the distance, and a thousandth of
                // its weight does not matter.
                let size = iron.reach;
                let felt = |of: &Iron, i: &Iron| -> f64 {
                    let mine = |g: &&(usize, V, V)| i.body == of.body || g.0 == of.body;
                    i.gives.iter().filter(mine).map(|g| len(g.1)).sum()
                };
                let pull: f64 = self.irons.iter().map(|i| felt(iron, i)).sum();
                let loose = (1.5e-4 * iron.weight / pull.max(1e-12)).clamp(STILL, 0.02);
                let moved = |(p, q): (&Pose, &Pose)| {
                    let turned: f64 = (0..3).map(|k| len(sub(p.axes[k], q.axes[k])).powi(2)).sum();
                    len(sub(p.at, q.at)) + size * turned.sqrt() > loose * size.max(len(p.at))
                };
                iron.restless
                    || h == f64::INFINITY
                    || iron.seen.len() != seen.len()
                    || seen.iter().zip(&iron.seen).any(moved)
            })
            .collect();
        // What is close to one that changes changes with it.
        let changes: Vec<bool> = (0..self.irons.len())
            .map(|i| {
                stirred[i]
                    || (0..self.irons.len()).any(|j| {
                        stirred[j] && self.other(i, j, &seen[i][self.magnets.len() + j]).one.is_none()
                    })
            })
            .collect();
        if changes.contains(&true) {
            self.lead(&changes, seen, all);
        }
        for iron in &self.irons {
            let pose = &all[iron.body].pose;
            for (body, f, t) in &iron.gives {
                give(iron.body, *body, pose.outer_way(*f), pose.outer_way(*t));
            }
        }
        (self.known, self.last) = (all.iter().map(|a| a.pose).collect(), out.clone());
        out
    }
    /// Piece `j` of iron, which stands at `p` seen from piece `i`.
    fn other<'a>(&'a self, i: usize, j: usize, p: &'a Pose) -> Other<'a> {
        let (iron, o) = (&self.irons[i], &self.irons[j]);
        let (at, all) = o.whole();
        let (at, all) = (p.outer(at), p.outer_way(all));
        let far = len(sub(at, iron.whole().0)) > 3.0 * (iron.reach + o.reach);
        Other { iron: o, pose: p, one: far.then_some((at, all)), wide: iron.wide.max(o.wide) }
    }
    /// Let some pieces of iron follow the field around them, all together, and work out what each then does to the magnets and
    /// to the iron that comes after it. `seen` are the magnets and all iron, from where each stands.
    fn lead(&mut self, which: &[bool], seen: Vec<Vec<Pose>>, all: &[Mover]) {
        let count = self.magnets.len();
        let which: Vec<usize> = (0..which.len()).filter(|i| which[*i]).collect();
        // What the magnets do does not change while the iron settles.
        let mut alone = vec![];
        for i in &which {
            let iron = &self.irons[*i];
            let (mut h, mut views) = (vec![0.0; 3 * iron.lumps.len()], vec![vec![]; count]);
            for ((m, p), v) in self.magnets.iter().zip(&seen[*i]).zip(&mut views) {
                iron.soak(&mut h, v, |at| p.outer_way(m.field(p.inner(at))), |at| m.gap(p.inner(at)));
            }
            alone.push((h, views, iron.way.clone()));
        }
        let mut pairs = vec![];
        for (i, seen) in seen.iter().enumerate() {
            for (j, p) in seen[count..].iter().enumerate().skip(i + 1) {
                let other = self.other(i, j, p);
                if other.one.is_none() && (which.contains(&i) || which.contains(&j)) {
                    pairs.push(Pair::new([i, j], &other, &self.irons[i]));
                }
            }
        }
        for _ in 0..8 {
            let mut most = 0.0f32;
            for (i, (h, _, was)) in which.iter().zip(&alone) {
                let (iron, mut h) = (&self.irons[*i], h.clone());
                for (j, p) in seen[*i][count..].iter().enumerate().filter(|o| o.0 != *i) {
                    match pairs.iter().find(|p| p.of == [*i, j] || p.of == [j, *i]) {
                        Some(pair) => pair.hear(&mut h, &self.irons, pair.of[0] == j),
                        None => iron.hear(&mut h, &self.other(*i, j, p)),
                    }
                }
                let drag = if self.currents { MU * iron.leads / iron.since.max(1e-9) } else { 0.0 };
                let iron = &mut self.irons[*i];
                let before = iron.way.clone();
                iron.settle(&h, was, drag as f32);
                iron.tell();
                most = most.max(iron.changed(&before));
            }
            if which.len() == 1 || most < 3e-3 {
                break;
            }
        }
        for (i, (_, views, was)) in which.into_iter().zip(alone) {
            let iron = &mut self.irons[i];
            let since = std::mem::take(&mut iron.since).max(1e-9);
            iron.restless = self.currents && since < f64::INFINITY && iron.changed(&was) > STILL as f32;
            if self.currents {
                let (n, mut lost) = (iron.lumps.len(), 0.0);
                for (k, l) in iron.layers.iter().enumerate() {
                    let part = k * n..(k + 1) * n;
                    let change = l.change(&iron.way[part.clone()], &was[part], &iron.lumps);
                    let each = change.iter().zip(&l.full).zip(&l.round);
                    lost += each.map(|((c, f), r)| f64::from(c * c) * f64::from(f * r)).sum::<f64>();
                }
                let volume = iron.step.iter().product::<f64>();
                self.heat[iron.body] += MU * MU * iron.leads * volume * lost / since;
            }
            let iron = &self.irons[i];
            let middle = all[iron.body].pose.inner(all[iron.body].at);
            let mut gives = vec![];
            for ((m, p), v) in self.magnets.iter().zip(&seen[i]).zip(&views) {
                let (f, t) =
                    iron.pull(middle, v, |at| p.outer_way(m.field(p.inner(at))), |at| m.gap(p.inner(at)));
                gives.push((m.body, f, t));
            }
            for (j, p) in seen[i][count..].iter().enumerate().skip(i + 1) {
                let (f, t) = iron.drawn(middle, &self.other(i, j, p));
                gives.push((self.irons[j].body, f, t));
            }
            self.irons[i].gives = gives;
            self.irons[i].seen = seen[i].clone();
        }
    }
    /// Joules that iron saves by being magnetised as it is now, next to the magnets and to other iron: less than nothing.
    pub fn stored(&self, poses: &[Pose]) -> f64 {
        let mut all = 0.0;
        for (i, iron) in self.irons.iter().enumerate() {
            let me = &poses[iron.body];
            let n = iron.lumps.len();
            let mut h = vec![0.0; 3 * n];
            for m in &self.magnets {
                let p = from(me, &poses[m.body]);
                iron.soak(
                    &mut h,
                    &mut vec![],
                    |at| p.outer_way(m.field(p.inner(at))),
                    |at| m.gap(p.inner(at)),
                );
            }
            for j in i + 1..self.irons.len() {
                let p = from(me, &poses[self.irons[j].body]);
                iron.hear(&mut h, &self.other(i, j, &p));
            }
            // Half of what it does to itself, all of what the others do.
            let mut own = vec![0.0; 3 * n];
            iron.slope(&iron.way, &vec![0.0; 3 * n], &iron.way, 0.0, &mut own);
            let volume = iron.step.iter().product::<f64>();
            for k in 0..3 * n {
                let b = f64::from(h[k]) + 0.5 * f64::from(own[k]);
                all -= MU * volume * iron.lumps[k % n].fill * f64::from(iron.way[k]) * b;
            }
        }
        all
    }
    /// What the currents in all metals do to the magnets, and the magnets to the metals, over the next `h` seconds. `given`
    /// is everything else that pushes and turns the bodies. Worked out for the speeds at the end of that time, so that even
    /// a strong brake only stops and never throws back.
    pub fn brakes(&mut self, all: &[Mover], given: &[Push], h: f64) -> Vec<Push> {
        let mut out = vec![([0.0; 3], [0.0; 3]); all.len()];
        let magnets = &self.magnets;
        let moves = |i: usize| len(all[i].speed) + len(all[i].whirl) > 0.0 || all[i].light > 0.0;
        let mut worked = vec![];
        for (k, c) in self.metals.iter_mut().enumerate() {
            let me = &all[c.body];
            if !moves(c.body) && !magnets.iter().any(|m| moves(m.body)) {
                continue;
            }
            let poses: Vec<Pose> = magnets.iter().map(|m| from(&me.pose, &all[m.body].pose)).collect();
            let close: Vec<bool> = magnets
                .iter()
                .zip(&poses)
                .map(|(m, p)| {
                    let at = p.outer(m.middle);
                    let d = [0, 1, 2].map(|k| (at[k] - at[k].clamp(c.lo[k], c.hi[k])).abs());
                    let d = len(d).max(m.way.pole.reach());
                    let light = all[m.body].light + me.light;
                    m.body != c.body
                        && c.leads * (MU * len(m.moment()) / (4.0 * PI)).powi(2) / d.powi(3) * light > IDLE
                })
                .collect();
            if !close.contains(&true) {
                continue;
            }
            let stale = c.close != close
                || poses.iter().zip(&c.seen).zip(magnets).zip(&close).filter(|p| *p.1).any(
                    |(((p, q), m), _)| {
                        let r = m.way.pole.reach();
                        let turned: f64 = (0..3).map(|k| len(sub(p.axes[k], q.axes[k])).powi(2)).sum();
                        len(sub(p.outer(m.middle), q.outer(m.middle))) + r * (0.5 * turned).sqrt()
                            > c.loose * r
                    },
                );
            if stale {
                c.work(magnets, poses, close, self.near);
            }
            worked.push(k);
        }
        if worked.is_empty() || !self.currents {
            return out;
        }
        // Free bodies that take part, and the numbers of their six speeds.
        let mut slot = vec![usize::MAX; all.len()];
        let mut n = 0;
        let part = worked.iter().map(|k| self.metals[*k].body).chain(magnets.iter().map(|m| m.body));
        for b in part {
            if all[b].light > 0.0 && slot[b] == usize::MAX {
                slot[b] = n;
                n += 6;
            }
        }
        if n == 0 {
            return out;
        }
        let mut a = vec![0.0; n * n];
        let mut x = vec![0.0; n];
        for (i, b) in all.iter().enumerate().filter(|(i, _)| slot[*i] != usize::MAX) {
            let s = slot[i];
            for k in 0..3 {
                a[(s + k) * n + s + k] = 1.0 / b.light;
                x[s + k] = b.speed[k] / b.light + h * given[i].0[k];
                let mut row = [0.0; 3];
                for c in 0..3 {
                    row = mad(row, b.pose.axes[c], b.pose.axes[c][k] / b.easy[c]);
                }
                for c in 0..3 {
                    a[(s + 3 + k) * n + s + 3 + c] = row[c];
                }
                x[s + 3 + k] = dot(row, b.whirl) + h * given[i].1[k];
            }
        }
        // For each metal: how the speeds of bodies become those of the magnets seen from it.
        let mut maps = vec![];
        for k in &worked {
            let c = &self.metals[*k];
            let (me, ways) = (&all[c.body], 6 * magnets.len());
            let mut map = vec![0.0; ways * n];
            for (m, magnet) in magnets.iter().enumerate().filter(|m| m.1.body != c.body) {
                let at = all[magnet.body].pose.outer(magnet.middle);
                for (body, sign) in [(magnet.body, 1.0), (c.body, -1.0)] {
                    let s = slot[body];
                    if s == usize::MAX {
                        continue;
                    }
                    let arm = sub(at, all[body].at);
                    for d in 0..3 {
                        let axis = me.pose.axes[d];
                        // axis · (v + w × arm) = axis · v + (arm × axis) · w
                        let turn = cross(arm, axis);
                        for e in 0..3 {
                            map[(6 * m + d) * n + s + e] += sign * axis[e];
                            map[(6 * m + d) * n + s + 3 + e] += sign * turn[e];
                            map[(6 * m + 3 + d) * n + s + 3 + e] += sign * axis[e];
                        }
                    }
                }
            }
            // brake · map, then mapᵀ · that.
            let mut half = vec![0.0; ways * n];
            for i in 0..ways {
                for j in 0..ways {
                    let v = c.brake[i * ways + j] * c.leads;
                    if v != 0.0 {
                        for e in 0..n {
                            half[i * n + e] += v * map[j * n + e];
                        }
                    }
                }
            }
            for i in 0..ways {
                for d in 0..n {
                    let v = h * map[i * n + d];
                    if v != 0.0 {
                        for e in 0..n {
                            a[d * n + e] += v * half[i * n + e];
                        }
                    }
                }
            }
            maps.push((*k, map, half));
        }
        if !solve(&mut a, &mut x, n) {
            return out;
        }
        for (k, map, half) in maps {
            let ways = 6 * magnets.len();
            let mut lost = 0.0;
            let mut push = vec![0.0; n];
            for i in 0..ways {
                let v: f64 = (0..n).map(|e| map[i * n + e] * x[e]).sum();
                let f: f64 = (0..n).map(|e| half[i * n + e] * x[e]).sum();
                lost += v * f;
                for e in 0..n {
                    push[e] -= map[i * n + e] * f;
                }
            }
            self.heat[self.metals[k].body] += h * lost;
            for (b, s) in slot.iter().enumerate().filter(|s| *s.1 != usize::MAX) {
                out[b].0 = add(out[b].0, [push[*s], push[s + 1], push[s + 2]]);
                out[b].1 = add(out[b].1, [push[s + 3], push[s + 4], push[s + 5]]);
            }
        }
        out
    }
}
/// Solve a system whose table is its own mirror image and never negative (Cholesky). The answer ends up in `x`.
fn solve(a: &mut [f64], x: &mut [f64], n: usize) -> bool {
    for i in 0..n {
        for j in 0..=i {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            if i == j {
                if s <= 0.0 {
                    return false;
                }
                a[i * n + i] = s.sqrt();
            } else {
                a[i * n + j] = s / a[j * n + j];
            }
        }
    }
    for i in 0..n {
        let s: f64 = (0..i).map(|k| a[i * n + k] * x[k]).sum();
        x[i] = (x[i] - s) / a[i * n + i];
    }
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| a[k * n + i] * x[k]).sum();
        x[i] = (x[i] - s) / a[i * n + i];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_cube_is_three_blocks() {
        let half = [0.5, 0.6, 0.8];
        for p in [[0.9, 0.7, -1.2], [-0.2, 0.9, 0.3], [1.5, 0.0, 0.0], [0.0, -2.0, 1.0]] {
            let t = cube(half, p);
            let whole = [[t[0], t[3], t[4]], [t[3], t[1], t[5]], [t[4], t[5], t[2]]];
            for (a, row) in whole.iter().enumerate() {
                let one = across(a, false, block(along(a, false, half), along(a, false, p)));
                assert!(len(sub(one, *row)) < 1e-9);
            }
        }
        // Two widths away it is as good as a small magnet.
        for way in [[1.0, 0.0, 0.0], [0.6, 0.8, 0.0], [0.57735; 3]] {
            let (t, d) = (cube([0.5; 3], mul(way, 2.0)), mul(way, 2.0));
            let (whole, one) = ([t[0], t[3], t[4]], point([1.0, 0.0, 0.0], d));
            assert!(len(sub(whole, one)) < 0.014 * len(whole));
        }
    }
    /// The quick sums over the boxes of a piece of iron against the plain ones.
    #[test]
    fn quick_sums_are_the_plain_ones() {
        let w = World::read("ball 12 mm iron at 0 0\ndisc 24 x 10 mm neodymium at 0 0 11").unwrap();
        let mut f = Field::new(&w).unwrap();
        let still = |i: usize| Mover {
            pose: w.bodies[i].pose,
            at: w.bodies[i].pose.at,
            speed: [0.0; 3],
            whirl: [0.0; 3],
            light: 1.0,
            easy: [1.0; 3],
        };
        f.pushes(&[still(0), still(1)], f64::INFINITY);
        let iron = &f.irons[0];
        let volume = iron.step.iter().product::<f64>();
        let half = mul(iron.step, 0.5);
        let near = f64::from(iron.near());
        let plain = |p: V| {
            iron.lumps.iter().enumerate().fold([0.0; 3], |h, (i, b)| {
                let (d, m) = (sub(p, b.whole), iron.of(i));
                if dot(d, d) < near {
                    return (0..3).fold(h, |h, a| {
                        let one = block(along(a, false, half), along(a, false, d));
                        mad(h, across(a, false, one), b.fill * m[a])
                    });
                }
                add(h, point(mul(m, b.fill * volume), d))
            })
        };
        for p in [[0.007, 0.001, 0.0], [0.0, 0.0062, 0.0011], [0.003, -0.002, -0.008], [0.02, 0.01, 0.03]] {
            let (a, b) = (plain(p), iron.field(p));
            assert!(len(sub(a, b)) < 1e-4 * len(a));
        }
    }
    /// What boxes do to each other changes smoothly, and both sides of it are the same.
    #[test]
    fn boxes_meet_smoothly() {
        let one = |at: V, m: V, radius: f64| {
            let mut t = [[1e3; 8], [1e3; 8], [1e3; 8], [0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]];
            for k in 0..3 {
                (t[k][3], t[3 + k][3]) = (at[k] as f32, m[k] as f32);
            }
            t[6][3] = radius as f32;
            [t]
        };
        let (m, n) = ([0.3, -0.5, 0.8], [0.6, 0.1, -0.4]);
        for far in [0.01, 0.4, 0.99, 1.01, 1.7] {
            let d = mul([0.48, 0.6, 0.64], far);
            let (h, _, _) = meet(&one([0.0; 3], m, 0.4), d, 0.6, None, 0.0);
            let (back, _, _) = meet(&one(d, n, 0.6), [0.0; 3], 0.4, None, 0.0);
            assert!((dot(h, n) - dot(back, m)).abs() < 1e-5 * len(h));
            if far > 1.0 {
                assert!(len(sub(h, mul(point(m, d), 4.0 * PI))) < 1e-5 * len(h));
            }
            let (_, slope, _) = meet(&one([0.0; 3], m, 0.4), d, 0.6, Some(n), 0.0);
            let hair = 1e-2;
            let [a, b] = [hair, -hair].map(|s| meet(&one([0.0; 3], m, 0.4), mad(d, n, s), 0.6, None, 0.0).0);
            let plain = mul(sub(a, b), 0.5 / hair);
            assert!(len(sub(slope, plain)) < 3e-3 * len(slope).max(1.0), "{far}: {slope:?} for {plain:?}");
        }
    }
}
