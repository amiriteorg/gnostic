//! What reaches the ear. A surface that moves pushes the air in front of it; the air pushes back, a part of the shaking runs
//! away as sound, and how much arrives where follows from the wave equation in the air around the body. It is solved on the
//! body's own surface, cut into small panels, once for each of its tones.
use crate::{chime::Chime, chime::Tone, shape::Solid, vec::*};
use std::f64::consts::PI;

/// Air at a pressure of one atmosphere: speed of sound in m/s and kg/m³, as those of an ideal gas.
pub fn air(kelvin: f64) -> [f64; 2] {
    [(1.4 * 287.05 * kelvin).sqrt(), 101_325.0 / (287.05 * kelvin)]
}

/// A complex number.
pub type C = [f64; 2];
fn times(a: C, b: C) -> C {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}
fn plus(a: C, b: C) -> C {
    [a[0] + b[0], a[1] + b[1]]
}

/// A small piece of a surface between four corners; two of them may be one.
#[derive(Clone, Copy, Debug)]
struct Panel {
    at: V,
    n: V,
    area: f64,
    corners: [V; 4],
    size: f64,
}
impl Panel {
    fn new(corners: [V; 4]) -> Self {
        let at = mul(corners.iter().fold([0.0; 3], |s, c| add(s, *c)), 0.25);
        let twice = cross(sub(corners[2], corners[0]), sub(corners[3], corners[1]));
        let size = len(sub(corners[2], corners[0])).max(len(sub(corners[3], corners[1])));
        Self { at, n: unit(twice), area: 0.5 * len(twice), corners, size }
    }
    fn map(&self, f: impl Fn(V) -> V) -> [V; 4] {
        self.corners.map(f)
    }
    /// Its four quarters.
    fn quarters(&self) -> [Self; 4] {
        let c = &self.corners;
        let half = |a: V, b: V| mul(add(a, b), 0.5);
        let (e, m) = ([half(c[0], c[1]), half(c[1], c[2]), half(c[2], c[3]), half(c[3], c[0])], self.at);
        [[c[0], e[0], m, e[3]], [e[0], c[1], e[1], m], [m, e[1], c[2], e[2]], [e[3], m, e[2], c[3]]]
            .map(Self::new)
    }
    /// Sum of one over the distance from its own middle.
    fn own(&self) -> f64 {
        (0..4)
            .map(|i| {
                let (a, b) = (sub(self.corners[i], self.at), sub(self.corners[(i + 1) % 4], self.at));
                let side = sub(b, a);
                let long = len(side);
                if long < 1e-9 * self.size {
                    return 0.0;
                }
                let way = mul(side, 1.0 / long);
                let (s, t) = (dot(a, way), dot(b, way));
                let off = len(sub(a, mul(way, s)));
                if off < 1e-9 * self.size { 0.0 } else { off * ((t / off).asinh() - (s / off).asinh()) }
            })
            .sum()
    }
    /// What it does to the air at `x`, for a unit of movement and for a unit of pressure on it, and the latter for a sound
    /// without waves.
    fn onto(&self, x: V, k: f64, deep: u32) -> (C, C, f64) {
        let d = sub(self.at, x);
        let r = len(d);
        if deep > 0 && self.size > 0.7 * r {
            return self
                .quarters()
                .iter()
                .map(|q| q.onto(x, k, deep - 1))
                .fold(([0.0; 2], [0.0; 2], 0.0), |s, o| (plus(s.0, o.0), plus(s.1, o.1), s.2 + o.2));
        }
        let (sin, cos) = sway(k * r);
        let g = self.area / (4.0 * PI * r);
        let still = -g * dot(d, self.n) / (r * r);
        // e^ikr (1 - ikr).
        let slope = times([cos, sin], [1.0, -k * r]);
        ([g * cos, g * sin], [still * slope[0], still * slope[1]], still)
    }
}

/// Sine and cosine to eight digits. Nearly all the work of [`Skin::heard`] is this, and a browser's own takes five times as long.
fn sway(x: f64) -> (f64, f64) {
    let quarter = (x * std::f64::consts::FRAC_2_PI).round();
    let r = x - quarter * std::f64::consts::FRAC_PI_2;
    let q = r * r;
    let s = r * (1.0 + q * (-1.0 / 6.0 + q * (1.0 / 120.0 + q * (-1.0 / 5040.0 + q * (1.0 / 362_880.0)))));
    let c = 1.0
        + q * (-0.5 + q * (1.0 / 24.0 + q * (-1.0 / 720.0 + q * (1.0 / 40_320.0 - q * (1.0 / 3_628_800.0)))));
    match quarter as i64 & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}
/// How the whole surface follows from the panels that are kept.
enum Copies {
    /// Mirrors through the middle, across some of the three directions.
    Mirrors { middle: V, across: [bool; 3] },
    /// Turned around an axis, this many times.
    Turns { axis: usize, count: usize },
}
/// The surface of a body as the air meets it.
pub struct Skin {
    panels: Vec<Panel>,
    copies: Copies,
    /// The highest pitch in Hz for which the panels are small enough: six to a wave.
    pub good: f64,
}
/// Directions for which [`Heard::far`] is known: from the axis, and around it where the body is not round.
const RINGS: usize = 19;
const SPOKES: usize = 24;
/// One tone as it is heard.
#[derive(Clone, Debug)]
pub struct Heard {
    /// The body's axis, and how many waves lie around it.
    axis: Option<usize>,
    waves: usize,
    /// How fast it fades by what it gives to the air, per second, for something as light as 1 kg/m³.
    pub fades: f64,
    /// Pressure in Pa, 1 m away in air without anything else in it, for every direction, if the tone moves with 1 m/s in
    /// the units of [`Chime::at`]; it comes along with a delay that is not counted here.
    far: Vec<C>,
}
impl Heard {
    /// Pressure 1 m away in this direction of the body's own, as [`Heard::far`] counts it.
    pub fn towards(&self, d: V, turned: bool) -> C {
        let d = unit(d);
        let (axis, spokes) = (self.axis.unwrap_or(2), self.spokes());
        let (x, y, z) = (d[(axis + 1) % 3], d[(axis + 2) % 3], d[axis]);
        let ring = z.clamp(-1.0, 1.0).acos() / PI * (RINGS - 1) as f64;
        let i = (ring as usize).min(RINGS - 2);
        let (f, angle) = (ring - i as f64, y.atan2(x));
        let blend = |a: C, b: C, f: f64| [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        if self.axis.is_some() {
            let c = blend(self.far[i], self.far[i + 1], f);
            let (sin, cos) = (self.waves as f64 * angle).sin_cos();
            let w = if turned { sin } else { cos };
            return [c[0] * w, c[1] * w];
        }
        let spoke = angle.rem_euclid(2.0 * PI) / (2.0 * PI) * spokes as f64;
        let (j, g) = (spoke as usize % spokes, spoke.fract());
        let row = |i: usize| blend(self.far[i * spokes + j], self.far[i * spokes + (j + 1) % spokes], g);
        blend(row(i), row(i + 1), f)
    }
    fn spokes(&self) -> usize {
        if self.axis.is_some() { 1 } else { SPOKES }
    }
    /// The loudest direction, in Pa as [`Heard::far`] counts it.
    pub fn most(&self) -> f64 {
        self.far.iter().map(|c| c[0].hypot(c[1])).fold(0.0, f64::max)
    }
}

/// Rows of points along a line from the axis outwards, the outline of a round body.
fn outline(s: &Solid) -> Option<(usize, Vec<Vec<[f64; 2]>>)> {
    let hole = |i: usize| -2.0 * s.cut[i][0].c;
    let arc = |f: &dyn Fn(f64) -> [f64; 2]| (0..=48).map(|i| f(i as f64 / 48.0)).collect::<Vec<_>>();
    let ring = |q: f64, r: f64, h: f64| {
        let mut l = vec![vec![[q, -h], [r, -h]], vec![[r, -h], [r, h]], vec![[r, h], [q, h]]];
        if q > 0.0 {
            l.push(vec![[q, h], [q, -h]]);
        }
        l
    };
    Some(match s.name.as_str() {
        "rod" => (0, ring(0.0, s.hi[1], s.hi[0])),
        "tube" => (0, ring(hole(0), s.hi[1], s.hi[0])),
        "disc" => (2, ring(0.0, s.hi[0], s.hi[2])),
        "ring" => (2, ring(hole(0), s.hi[0], s.hi[2])),
        "cup" => {
            let (q, r, h) = (hole(0), s.hi[0], s.hi[2]);
            let floor = r - q - h;
            let line = [[0.0, -h], [r, -h], [r, h], [q, h], [q, floor], [0.0, floor]];
            (2, line.windows(2).map(<[_]>::to_vec).collect())
        }
        "cone" => {
            let (r, h) = (s.hi[0], s.hi[2]);
            (2, vec![vec![[0.0, -h], [r, -h]], vec![[r, -h], [0.0, h]]])
        }
        "lens" => {
            let (r, bend) = (s.hi[0], 0.5 / s.keep[0].a[0]);
            let c = (bend * bend - r * r).max(0.0).sqrt();
            let face = |t: f64, w: f64| [r * t, w * ((bend * bend - r * r * t * t).max(0.0).sqrt() - c)];
            (1, vec![arc(&|t| face(t, -1.0)), arc(&|t| face(1.0 - t, 1.0))])
        }
        "ball" => {
            let r = s.hi[0];
            (2, vec![arc(&|t| [r * (PI * t).sin().max(0.0), -r * (PI * t).cos()])])
        }
        _ => return None,
    })
}
/// The same line in `n` equal parts.
fn parts(line: &[[f64; 2]], n: usize) -> Vec<[f64; 2]> {
    let long = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let all: f64 = line.windows(2).map(|w| long(w[0], w[1])).sum();
    (0..=n)
        .map(|i| {
            let mut left = all * i as f64 / n as f64;
            for w in line.windows(2) {
                let l = long(w[0], w[1]);
                if left <= l * (1.0 + 1e-12) {
                    let f = left / l;
                    return [w[0][0] + (w[1][0] - w[0][0]) * f, w[0][1] + (w[1][1] - w[0][1]) * f];
                }
                left -= l;
            }
            line[line.len() - 1]
        })
        .collect()
}

impl Skin {
    /// Panels fine enough for `most` Hz where `speed` is that of sound in the air, but at most about `count` that differ.
    pub fn of(s: &Solid, most: f64, speed: f64, count: usize) -> Option<Self> {
        let mut grain = speed / most / 6.0;
        loop {
            let me = Self::with(s, grain)?;
            if me.panels.len() <= count {
                return Some(Self { good: speed / grain / 6.0, ..me });
            }
            grain *= 1.12;
        }
    }
    fn with(s: &Solid, grain: f64) -> Option<Self> {
        let size = 0.5 * len(sub(s.hi, s.lo));
        let cuts = |long: f64, least: usize| ((long / grain).ceil() as usize).max(least);
        // Turned outwards.
        let out = |p: Panel| {
            let probe = |f: f64| s.holds(mad(p.at, p.n, f * size));
            // Flat panels lie a little inside round surfaces: the first step that tells both sides apart decides.
            let inward = [1e-4, 3e-4, 1e-3, 3e-3, 1e-2, 3e-2].iter().find(|f| probe(**f) != probe(-**f));
            if inward.is_some_and(|f| probe(*f)) {
                Panel::new([p.corners[3], p.corners[2], p.corners[1], p.corners[0]])
            } else {
                p
            }
        };
        if let Some((axis, lines)) = outline(s) {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let wide = lines.iter().flatten().map(|p| p[0]).fold(0.0, f64::max);
            let turns = cuts(2.0 * PI * wide, 24).next_multiple_of(4);
            let step = PI / turns as f64;
            // A little wider, so that the flat panels together are as large as the round surface.
            let round = 1.0 / step.cos().sqrt();
            let place = |p: [f64; 2], side: f64| {
                let mut v = [0.0; 3];
                (v[a], v[b], v[axis]) = (p[0] * round * step.cos(), p[0] * round * step.sin() * side, p[1]);
                v
            };
            let mut panels = vec![];
            for l in &lines {
                let long: f64 = l.windows(2).map(|w| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1])).sum();
                let least = if l.len() > 2 {
                    14
                } else if long < 0.15 * wide {
                    1
                } else {
                    5
                };
                for w in parts(l, cuts(long, least)).windows(2) {
                    let p = Panel::new([
                        place(w[0], -1.0),
                        place(w[1], -1.0),
                        place(w[1], 1.0),
                        place(w[0], 1.0),
                    ]);
                    panels.push(out(p));
                }
            }
            return Some(Self { panels, copies: Copies::Turns { axis, count: turns }, good: 0.0 });
        }
        let (middle, half) = (mul(add(s.hi, s.lo), 0.5), mul(sub(s.hi, s.lo), 0.5));
        let mut all: Vec<Panel> = vec![];
        let mut sheet = |at: &dyn Fn(f64, f64) -> V, n: usize, m: usize| {
            for (i, j) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
                let p = |a: usize, b: usize| at(a as f64 / n as f64, b as f64 / m as f64);
                all.push(Panel::new([p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]));
            }
        };
        let even = |n: usize| n.next_multiple_of(2);
        let mut across = [true; 3];
        match s.name.as_str() {
            "block" => {
                let thin = half.iter().fold(f64::MAX, |a, h| a.min(*h));
                let n =
                    half.map(|h| even(cuts(2.0 * h, if h < 0.2 * size && h < 2.0 * thin { 2 } else { 6 })));
                for d in 0..3 {
                    let (a, b) = ((d + 1) % 3, (d + 2) % 3);
                    for side in [-1.0, 1.0] {
                        let at = |x: f64, y: f64| {
                            let mut v = middle;
                            v[a] += half[a] * (2.0 * x - 1.0);
                            v[b] += half[b] * (2.0 * y - 1.0);
                            v[d] += half[d] * side;
                            v
                        };
                        sheet(&at, n[a], n[b]);
                    }
                }
            }
            "prism" | "nut" => {
                let nut = s.name == "nut";
                let (along, u, v) = if nut { (2, 0, 1) } else { (0, 1, 2) };
                let hole = if nut { -2.0 * s.cut[0][0].c } else { 0.0 };
                let (w, z) = (half[u], half[v]);
                across[2] = nut;
                let corners: Vec<[f64; 2]> = if nut {
                    vec![[w, 0.0], [0.5 * w, z], [-0.5 * w, z], [-w, 0.0], [-0.5 * w, -z], [0.5 * w, -z]]
                } else {
                    vec![[w, -z], [0.0, z], [-w, -z]]
                };
                let deep = even(cuts(2.0 * half[along], 2));
                for i in 0..corners.len() {
                    let (p, q) = (corners[i], corners[(i + 1) % corners.len()]);
                    let n = even(cuts((p[0] - q[0]).hypot(p[1] - q[1]), 4));
                    let place = |t: f64, r: f64, h: f64| {
                        let e = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
                        let near = hole / e[0].hypot(e[1]);
                        let f = near + (1.0 - near) * r;
                        let mut at = middle;
                        at[u] += e[0] * f;
                        at[v] += e[1] * f;
                        at[along] += half[along] * h;
                        at
                    };
                    for h in [-1.0, 1.0] {
                        sheet(&|t, r| place(t, r, h), n, cuts(0.7 * w - hole, 3));
                    }
                    sheet(&|t, h| place(t, 1.0, 2.0 * h - 1.0), n, deep);
                    if hole > 0.0 {
                        sheet(&|t, h| place(t, 0.0, 2.0 * h - 1.0), n, deep);
                    }
                }
            }
            _ => return None,
        }
        // Only the corner of the body from which mirrors make the rest.
        let panels =
            all.into_iter().filter(|p| (0..3).all(|k| !across[k] || p.at[k] > middle[k])).map(out).collect();
        Some(Self { panels, copies: Copies::Mirrors { middle, across }, good: 0.0 })
    }
    pub fn len(&self) -> usize {
        self.panels.len()
    }
    pub fn is_empty(&self) -> bool {
        self.panels.is_empty()
    }
    /// All copies of one panel, itself first, and by what its movement counts there.
    fn copies(&self, p: &Panel, tone: &Tone) -> Vec<(Panel, f64)> {
        match self.copies {
            Copies::Mirrors { middle, across } => (0..8usize)
                .filter(|m| (0..3).all(|k| across[k] || m >> k & 1 == 0))
                .map(|m| {
                    let on = |k: usize| m >> k & 1 == 1;
                    let c = p.map(|c| [0, 1, 2].map(|k| if on(k) { 2.0 * middle[k] - c[k] } else { c[k] }));
                    // Every mirror turns the order of the corners around.
                    let odd = m.count_ones() % 2 == 1;
                    let sign = (0..3).filter(|k| on(*k) && tone.odd[*k]).count() % 2;
                    let c = if odd { [c[3], c[2], c[1], c[0]] } else { c };
                    (Panel::new(c), 1.0 - 2.0 * sign as f64)
                })
                .collect(),
            Copies::Turns { axis, count } => (0..count)
                .map(|i| {
                    let angle = 2.0 * PI * i as f64 / count as f64;
                    let (s, c) = angle.sin_cos();
                    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
                    let turned = p.map(|p| {
                        let mut v = p;
                        (v[a], v[b]) = (c * p[a] - s * p[b], s * p[a] + c * p[b]);
                        v
                    });
                    (Panel::new(turned), (tone.waves as f64 * angle).cos())
                })
                .collect(),
        }
    }
    /// Pressure on every panel that is kept, for its speeds outwards in m/s, at `turn` radians per second.
    fn press(&self, tone: &Tone, moves: &[f64], turn: f64, [speed, heavy]: [f64; 2]) -> Vec<C> {
        let n = self.panels.len();
        let k = turn / speed;
        let mut table = vec![[0.0; 2]; n * (n + 1)];
        let wide = n + 1;
        let copies: Vec<_> = self.panels.iter().map(|p| self.copies(p, tone)).collect();
        for (i, x) in self.panels.iter().enumerate() {
            let row = &mut table[i * wide..][..wide];
            let (mut still, mut right) = (0.0, [0.0; 2]);
            for (j, all) in copies.iter().enumerate() {
                for (m, (p, sign)) in all.iter().enumerate() {
                    if i == j && m == 0 {
                        let g = p.own() / (4.0 * PI);
                        right = plus(right, [moves[j] * g, moves[j] * k * p.area / (4.0 * PI)]);
                        continue;
                    }
                    let (g, d, s) = p.onto(x.at, k, 4);
                    still += s;
                    row[j] = plus(row[j], [-d[0] * sign, -d[1] * sign]);
                    right = plus(right, [g[0] * sign * moves[j], g[1] * sign * moves[j]]);
                }
            }
            // The whole surface seen from a place on it covers half of all directions; what the others leave is its own.
            row[i][0] += 1.0 + still;
            // Minus i ω ρ times the sum.
            row[n] = [turn * heavy * right[1], -turn * heavy * right[0]];
        }
        solve(&mut table, n);
        (0..n).map(|i| table[i * wide + n]).collect()
    }
    /// How a tone at `turn` radians per second is heard, in air with this speed of sound and density.
    pub fn heard(&self, chime: &Chime, tone: &Tone, turn: f64, air: [f64; 2]) -> Heard {
        let moves: Vec<f64> =
            self.panels.iter().map(|p| dot(chime.at(tone, &chime.spot(p.at), false), p.n)).collect();
        self.sent(tone, &moves, turn, air)
    }
    fn sent(&self, tone: &Tone, moves: &[f64], turn: f64, air: [f64; 2]) -> Heard {
        let press = self.press(tone, moves, turn, air);
        let k = turn / air[0];
        let axis = match self.copies {
            Copies::Turns { axis, .. } => Some(axis),
            Copies::Mirrors { .. } => None,
        };
        let spokes = if axis.is_some() { 1 } else { SPOKES };
        let ways: Vec<V> =
            (0..RINGS * spokes).map(|i| way(axis.unwrap_or(2), i / spokes, i % spokes)).collect();
        let (mut fades, mut far) = (0.0, vec![[0.0; 2]; ways.len()]);
        for (p, (press, moves)) in self.panels.iter().zip(press.iter().zip(moves)) {
            for (c, sign) in self.copies(p, tone) {
                fades += 0.5 * press[0] * moves * sign * sign * c.area;
                for (f, d) in far.iter_mut().zip(&ways) {
                    let d = *d;
                    let (s, cos) = sway(-k * dot(d, c.at));
                    // -i ω ρ v - i k (d·n) p.
                    let lean = k * dot(d, c.n);
                    let a = [lean * press[1], -turn * air[1] * moves - lean * press[0]];
                    let w = sign * c.area / (4.0 * PI);
                    *f = plus(*f, times([w * a[0], w * a[1]], [cos, s]));
                }
            }
        }
        Heard { axis, waves: tone.waves, fades, far }
    }
}
/// The direction with these two numbers, seen from an axis.
fn way(axis: usize, ring: usize, spoke: usize) -> V {
    let (s, c) = (PI * ring as f64 / (RINGS - 1) as f64).sin_cos();
    let (t, d) = (2.0 * PI * spoke as f64 / SPOKES as f64).sin_cos();
    let mut v = [0.0; 3];
    (v[(axis + 1) % 3], v[(axis + 2) % 3], v[axis]) = (s * d, s * t, c);
    v
}
/// `n` equations, each followed by its right side; the answers end up there.
fn solve(t: &mut [C], n: usize) {
    let w = n + 1;
    let size = |c: C| c[0] * c[0] + c[1] * c[1];
    for i in 0..n {
        let best = (i..n).max_by(|a, b| size(t[a * w + i]).total_cmp(&size(t[b * w + i]))).unwrap_or(i);
        if best != i {
            (i..w).for_each(|k| t.swap(i * w + k, best * w + k));
        }
        let d = t[i * w + i];
        let s = 1.0 / size(d);
        let inv = [d[0] * s, -d[1] * s];
        let (up, down) = t.split_at_mut((i + 1) * w);
        let row = &mut up[i * w..];
        row[i..].iter_mut().for_each(|x| *x = times(*x, inv));
        for o in down.chunks_exact_mut(w) {
            let f = o[i];
            if f != [0.0; 2] {
                o[i..].iter_mut().zip(&row[i..]).for_each(|(o, r)| {
                    let x = times(f, *r);
                    *o = [o[0] - x[0], o[1] - x[1]];
                });
            }
        }
    }
    for i in (0..n).rev() {
        let mut x = t[i * w + n];
        for j in i + 1..n {
            let y = times(t[i * w + j], t[j * w + n]);
            x = [x[0] - y[0], x[1] - y[1]];
        }
        t[i * w + n] = x;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every body is as large on its outside as its own formula says, and nowhere turned inside out.
    #[test]
    fn skins_are_whole() {
        for s in [
            Solid::ball(0.03),
            Solid::block([0.06, 0.05, 0.003]),
            Solid::block([0.02, 0.02, 0.02]),
            Solid::rod(0.01, 0.1),
            Solid::disc(0.05, 0.004),
            Solid::tube(0.022, 0.02, 0.1),
            Solid::ring(0.05, 0.04, 0.01),
            Solid::cup(0.07, 0.09, 0.002),
            Solid::cone(0.03, 0.04),
            Solid::prism(0.03, 0.06),
            Solid::nut(0.019, 0.0105, 0.01),
        ] {
            let skin = Skin::of(&s, 16e3, 343.0, 200).unwrap();
            let all: Vec<_> = skin.panels.iter().flat_map(|p| skin.copies(p, &Tone::plain())).collect();
            let area: f64 = all.iter().map(|(p, _)| p.area).sum();
            let volume: f64 = all.iter().map(|(p, _)| p.area * dot(p.n, p.at) / 3.0).sum();
            let [v, a] = s.size();
            println!(
                "{}: {} of {} panels, good to {:.0} Hz, area {:.4}, volume {:.4}",
                s.name,
                skin.len(),
                all.len(),
                skin.good,
                area / a,
                volume / v
            );
            assert!((area / a - 1.0).abs() < 0.03 && (volume / v - 1.0).abs() < 0.03, "{}", s.name);
        }
    }
    /// A ball that breathes and one that swings to and fro push the air as Rayleigh worked out.
    #[test]
    fn sway_is_sine_and_cosine() {
        for i in -4000..4000 {
            let x = 0.0137 * f64::from(i);
            let ((s, c), (t, d)) = (sway(x), x.sin_cos());
            assert!((s - t).abs() < 1e-8 && (c - d).abs() < 1e-8, "{x}");
        }
    }
    #[test]
    fn balls_push_the_air() {
        let (r, air) = (0.03, [343.0, 1.2]);
        let skin = Skin::of(&Solid::ball(2.0 * r), 12e3, air[0], 400).unwrap();
        println!("{} panels", skin.len());
        let tone = Tone::plain();
        for ka in [0.3, 1.0, 2.0, 4.0] {
            let turn = ka * air[0] / r;
            let whole = 4.0 * PI * r * r * 0.5 * air[0] * air[1];
            for (moves, known, name) in [
                (skin.panels.iter().map(|_| 1.0).collect::<Vec<_>>(), ka * ka / (1.0 + ka * ka), "breathes"),
                (
                    skin.panels.iter().map(|p| p.n[2]).collect(),
                    ka.powi(4) / (4.0 + ka.powi(4)) / 3.0,
                    "swings",
                ),
            ] {
                let h = skin.sent(&tone, &moves, turn, air);
                let near = h.fades / whole;
                // The same power once more, from what arrives far away.
                let far: f64 = (0..RINGS)
                    .map(|ring| {
                        let a = PI * ring as f64 / (RINGS - 1) as f64;
                        let simpson = if ring % 2 == 1 { 4.0 } else { 2.0 };
                        let w = a.sin() * simpson / 3.0 * PI / (RINGS - 1) as f64 * 2.0 * PI;
                        let p = h.towards([0.0, a.sin(), a.cos()], false);
                        w * (p[0].powi(2) + p[1].powi(2)) / (2.0 * air[0] * air[1])
                    })
                    .sum::<f64>()
                    / whole;
                println!("ka {ka} {name}: {near:.5} and {far:.5} for {known:.5}");
                assert!((near / known - 1.0).abs() < 0.04 && (far / known - 1.0).abs() < 0.04);
            }
        }
    }
}
