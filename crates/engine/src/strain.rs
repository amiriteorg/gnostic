//! Stress inside solid things: what their weight, whatever pushes at them and uneven heat do to them.
//!
//! Each body is cut into boxes. Every face between two boxes knows how far matter has moved there, along the way the face
//! looks; the middles of the boxes know how they are stretched, and their edges how they are skewed (a staggered grid, as
//! Virieux uses it for waves in the ground). That gives a large set of linear equations, which conjugate gradients solve.
//! Everything here is small: what moves by micrometres stays where it is for everybody else.
use crate::heat::Grid;
use crate::vec::*;

/// The boxes of one body with a layer of empty ones around them.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Corner of the first box, which is empty.
    pub lo: V,
    pub step: V,
    pub n: [usize; 3],
    /// Share of each box that is filled.
    pub fill: Vec<f64>,
}
impl Frame {
    pub fn new(g: &Grid) -> Self {
        let n = g.n.map(|n| n + 2);
        let mut f = Self { lo: sub(g.lo, g.step), step: g.step, n, fill: vec![0.0; n[0] * n[1] * n[2]] };
        for (c, b) in g.boxes.iter().enumerate() {
            let at = f.at(g.place(c).map(|i| i + 1));
            // Splinters carry nothing.
            f.fill[at] = if b.fill < 0.02 { 0.0 } else { b.fill };
        }
        f
    }
    pub fn at(&self, [i, j, k]: [usize; 3]) -> usize {
        i + self.n[0] * (j + self.n[1] * k)
    }
    pub fn place(&self, c: usize) -> [usize; 3] {
        [c % self.n[0], c / self.n[0] % self.n[1], c / (self.n[0] * self.n[1])]
    }
    pub fn stride(&self) -> [usize; 3] {
        [1, self.n[0], self.n[0] * self.n[1]]
    }
    pub fn middle(&self, c: usize) -> V {
        let p = self.place(c);
        [0, 1, 2].map(|k| self.lo[k] + (p[k] as f64 + 0.5) * self.step[k])
    }
    /// Middle of the face towards lower numbers along an axis.
    pub fn face(&self, c: usize, axis: usize) -> V {
        let mut m = self.middle(c);
        m[axis] -= 0.5 * self.step[axis];
        m
    }
    pub fn volume(&self) -> f64 {
        self.step.iter().product()
    }
    /// The middle of all boxes.
    pub fn heart(&self) -> V {
        [0, 1, 2].map(|k| self.lo[k] + 0.5 * self.n[k] as f64 * self.step[k])
    }
    /// Share of a box that goes with the face of a box towards lower numbers.
    fn held(&self, c: usize, axis: usize) -> f64 {
        0.5 * (self.fill[c] + self.fill[c - self.stride()[axis]])
    }
    /// The boxes that can hold something: all but the outermost layer on the far sides. The faces and edges of any box lie
    /// towards lower numbers.
    fn inner(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.fill.len()).filter(|c| self.place(*c).iter().all(|i| *i > 0))
    }
}

/// How a body as a whole answers to forces that do not balance.
#[derive(Clone, Debug)]
pub struct Balance([[f64; 6]; 6]);
impl Balance {
    pub fn new(f: &Frame, density: f64) -> Self {
        // Six ways to move without any strain: along three axes and around them.
        let mut table = [[0.0; 6]; 6];
        for c in f.inner() {
            for a in 0..3 {
                let m = f.held(c, a) * f.volume() * density;
                if m > 0.0 {
                    let w = ways(sub(f.face(c, a), f.heart()), a);
                    for (row, p) in table.iter_mut().zip(w) {
                        row.iter_mut().zip(w).for_each(|(t, q)| *t += m * p * q);
                    }
                }
            }
        }
        Self(table)
    }
    /// How fast it gets along and around its axes, in m/s² and 1/s², under N on some boxes. Each half of a force lies on one
    /// of the two faces across it.
    pub fn speeds(&self, f: &Frame, forces: &[(usize, V)]) -> [V; 2] {
        let mut t: [[f64; 7]; 6] = [[0.0; 7]; 6];
        for (to, from) in t.iter_mut().zip(&self.0) {
            to[..6].copy_from_slice(from);
        }
        for (c, v) in forces {
            let m = sub(f.middle(*c), f.heart());
            for (a, v) in v.iter().enumerate() {
                t.iter_mut().zip(ways(m, a)).for_each(|(t, w)| t[6] += w * v);
            }
        }
        let [a, b, c, d, e, f] = solve(t);
        [[a, b, c], [d, e, f]]
    }
}
/// How much each of the six ways moves a point along one axis.
fn ways(p: V, axis: usize) -> [f64; 6] {
    let mut w = [0.0; 6];
    w[axis] = 1.0;
    for k in 0..3 {
        let mut e = [0.0; 3];
        e[k] = 1.0;
        w[3 + k] = cross(e, p)[axis];
    }
    w
}

/// Boxes across which a force at a point or along a line is spread, at least.
const WIDE: f64 = 1.5;
/// Forces at some places of a surface, as they lie on the boxes there. Bodies are rigid for whoever works out how they move,
/// and touch at corners. In truth they touch along a line where those lie in a row, and all over the surface between them
/// where there are more; there the push grows evenly from one side to the other, and nowhere is it a pull.
pub fn spread(f: &Frame, at: &[(V, V)], wide: f64) -> Vec<(usize, V)> {
    let whole = at.iter().fold([0.0; 3], |a, p| add(a, p.1));
    let size = len(whole);
    if size <= 0.0 {
        return vec![];
    }
    let r = wide.max(WIDE * f.step.into_iter().fold(0.0, f64::max));
    // The two that lie farthest apart, and the one farthest from the line between them.
    let far = |p: V| move |a: &&(V, V), b: &&(V, V)| len(sub(a.0, p)).total_cmp(&len(sub(b.0, p)));
    let a = at.iter().max_by(far(at[0].0)).map_or(at[0].0, |p| p.0);
    let b = at.iter().max_by(far(a)).map_or(a, |p| p.0);
    let long = len(sub(b, a)) > 0.5 * r;
    let u = if long { unit(sub(b, a)) } else { frame(unit(whole)).0 };
    let off = |p: V| mad(sub(p, a), u, -dot(sub(p, a), u));
    let c = at.iter().map(|p| off(p.0)).max_by(|a, b| len(*a).total_cmp(&len(*b))).unwrap_or_default();
    let broad = long && len(c) > 0.5 * r;
    let v = if broad { unit(c) } else { [0.0; 3] };
    let n = if broad { cross(u, v) } else { unit(whole) };
    let flat = |p: V| [dot(sub(p, a), u), dot(sub(p, a), v)];
    let rim = if broad { around(at.iter().map(|p| flat(p.0)).collect()) } else { vec![] };
    // How far a place is from all that touches.
    let away = |p: V| {
        if !broad {
            let t = if long { dot(sub(p, a), u).clamp(0.0, len(sub(b, a))) } else { 0.0 };
            return len(sub(p, mad(a, u, t)));
        }
        let (q, deep) = (flat(p), dot(sub(p, a), n));
        let mut side = 0.0f64;
        let mut inside = true;
        let mut near = f64::MAX;
        for (i, e) in rim.iter().enumerate() {
            let g = rim[(i + 1) % rim.len()];
            let (d, w) = ([g[0] - e[0], g[1] - e[1]], [q[0] - e[0], q[1] - e[1]]);
            inside &= d[0] * w[1] - d[1] * w[0] >= 0.0;
            let t = ((d[0] * w[0] + d[1] * w[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-30)).clamp(0.0, 1.0);
            near = near.min((w[0] - t * d[0]).hypot(w[1] - t * d[1]));
        }
        if !inside {
            side = near;
        }
        side.hypot(deep)
    };
    let (mut lo, mut hi) = (at[0].0, at[0].0);
    for (p, _) in at {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
        }
    }
    let cell = |p: V, more: f64| {
        [0, 1, 2].map(|k| (((p[k] + more - f.lo[k]) / f.step[k]).floor().max(1.0) as usize).min(f.n[k] - 2))
    };
    let (lo, hi) = (cell(lo, -r), cell(hi, r));
    let mut near = vec![];
    for k in lo[2]..=hi[2] {
        for j in lo[1]..=hi[1] {
            for i in lo[0]..=hi[0] {
                let c = f.at([i, j, k]);
                if f.fill[c] > 0.0 {
                    let m = f.middle(c);
                    let w = f.fill[c] * (1.0 - away(m) / r);
                    if w > 0.0 {
                        near.push((c, flat(m), w));
                    }
                }
            }
        }
    }
    // An even push that grows along both ways just so that it turns the body as the forces do.
    let push = |p: &(V, V)| if broad { dot(p.1, n) } else { dot(p.1, whole) / size };
    let (mut want, all) = ([0.0; 3], at.iter().map(push).sum::<f64>());
    for p in at {
        let q = flat(p.0);
        let f = if all.abs() > 1e-9 * size { push(p) / all } else { 1.0 / at.len() as f64 };
        want = add(want, [f, f * q[0], f * q[1]]);
    }
    let mut share = vec![0.0; near.len()];
    for _ in 0..4 {
        let mut t = [[0.0; 7]; 6];
        for (_, q, w) in &near {
            let one = [1.0, q[0] / r, q[1] / r];
            for i in 0..3 {
                (0..3).for_each(|j| t[i][j] += w * one[i] * one[j]);
            }
        }
        for (i, used) in [true, long, broad].into_iter().enumerate() {
            t[i][6] = want[i] / if i == 0 { 1.0 } else { r };
            if !used {
                t[i] = [0.0; 7];
                t.iter_mut().for_each(|row| row[i] = 0.0);
            }
        }
        let p = solve(t);
        let mut pulls = false;
        for ((_, q, w), s) in near.iter_mut().zip(&mut share) {
            *s = *w * (p[0] + p[1] * q[0] / r + p[2] * q[1] / r);
            if *s < 0.0 {
                (*s, *w, pulls) = (0.0, 0.0, true);
            }
        }
        if !pulls {
            break;
        }
    }
    let all: f64 = share.iter().sum();
    if all <= 0.0 {
        return vec![];
    }
    near.iter().zip(&share).filter(|s| *s.1 > 0.0).map(|(c, s)| (c.0, mul(whole, s / all))).collect()
}
/// The corners of what encloses all points, counted against the clock.
fn around(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let turns =
        |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let half = |p: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut out: Vec<[f64; 2]> = vec![];
        for q in p {
            while out.len() > 1 && turns(out[out.len() - 2], out[out.len() - 1], q) <= 0.0 {
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

/// The hardest pull and the hardest push of all directions, for stress given as [`Stress`] is.
pub fn pulled(t: &Stress) -> [f64; 2] {
    let mean = (t[0] + t[1] + t[2]) / 3.0;
    let [a, b, c] = [t[0] - mean, t[1] - mean, t[2] - mean];
    let [u, v, w] = [t[3], t[4], t[5]];
    let p = ((a * a + b * b + c * c + 2.0 * (u * u + v * v + w * w)) / 6.0).sqrt();
    if p <= 1e-12 * mean.abs() || p == 0.0 {
        return [mean; 2];
    }
    let r = a * (b * c - u * u) - w * (w * c - u * v) + v * (w * u - b * v);
    let turn = (0.5 * r / p.powi(3)).clamp(-1.0, 1.0).acos() / 3.0;
    [0.0, 2.0].map(|k| mean + 2.0 * p * (turn + k * std::f64::consts::PI / 3.0).cos())
}

/// How matter answers, in every direction alike.
#[derive(Clone, Copy, Debug)]
pub struct Stiff {
    /// Lamé's two numbers in Pa.
    pub swell: f64,
    pub shear: f64,
    /// Pa for one kelvin of warmth that cannot stretch it.
    pub heat: f64,
    pub density: f64,
}
impl Stiff {
    /// From Young's modulus in Pa, Poisson's ratio, and how much it grows per kelvin.
    pub fn new(young: f64, poisson: f64, grows: f64, density: f64) -> Self {
        Self {
            swell: young * poisson / ((1.0 + poisson) * (1.0 - 2.0 * poisson)),
            shear: young / (2.0 * (1.0 + poisson)),
            heat: young * grows / (1.0 - 2.0 * poisson),
            density,
        }
    }
}

/// Along x, y and z, then across yz, xz and xy, in Pa. Pulling counts as positive.
pub type Stress = [f64; 6];

#[derive(Clone, Debug)]
pub struct Strain {
    pub frame: Frame,
    pub stiff: Stiff,
    /// What holds the skewed edges: along x (skewed in yz), y and z.
    edge: Vec<V>,
    /// Metres that matter has moved through the lower faces of each box.
    pub moved: Vec<V>,
    /// What lies on each face in N, and what of it is not held yet.
    pub load: Vec<V>,
    pub rest: Vec<V>,
    way: Vec<V>,
    hold: Vec<V>,
    /// Kelvin above the warmth at which nothing was strained.
    pub warm: Vec<f64>,
    /// Steps it has taken.
    pub steps: usize,
}
fn dots(a: &[V], b: &[V]) -> f64 {
    a.iter().zip(b).map(|(a, b)| dot(*a, *b)).sum()
}
impl Strain {
    pub fn new(frame: Frame, stiff: Stiff) -> Self {
        let all = frame.fill.len();
        let s = frame.stride();
        let mut edge = vec![[0.0; 3]; all];
        for c in frame.inner() {
            for a in 0..3 {
                let (u, v) = (s[(a + 1) % 3], s[(a + 2) % 3]);
                let four = [c, c - u, c - v, c - u - v].map(|c| frame.fill[c]);
                edge[c][a] = 0.25 * four.iter().sum::<f64>();
            }
        }
        let none = vec![[0.0; 3]; all];
        let mut s = Self {
            stiff,
            edge,
            moved: none.clone(),
            load: none.clone(),
            rest: none.clone(),
            way: none.clone(),
            hold: none,
            warm: vec![0.0; all],
            steps: 0,
            frame,
        };
        s.hold = s.diagonal();
        s
    }
    /// What pulls each face back when matter moves like this, N.
    fn pull(&self, u: &[V], warm: Option<&[f64]>) -> Vec<V> {
        let f = &self.frame;
        let (s, v) = (f.stride(), f.volume());
        let mut out = vec![[0.0; 3]; u.len()];
        let Stiff { swell, shear, heat, .. } = self.stiff;
        for c in 0..u.len() {
            if f.fill[c] > 0.0 {
                let e = [0, 1, 2].map(|a| (u[c + s[a]][a] - u[c][a]) / f.step[a]);
                let all = swell * (e[0] + e[1] + e[2]) - warm.map_or(0.0, |w| heat * w[c]);
                for a in 0..3 {
                    let t = f.fill[c] * v * (2.0 * shear * e[a] + all) / f.step[a];
                    out[c][a] -= t;
                    out[c + s[a]][a] += t;
                }
            }
            for a in 0..3 {
                let w = self.edge[c][a];
                if w > 0.0 {
                    let (p, q) = ((a + 1) % 3, (a + 2) % 3);
                    let g = (u[c][p] - u[c - s[q]][p]) / f.step[q] + (u[c][q] - u[c - s[p]][q]) / f.step[p];
                    let t = w * v * shear * g;
                    out[c][p] += t / f.step[q];
                    out[c - s[q]][p] -= t / f.step[q];
                    out[c][q] += t / f.step[p];
                    out[c - s[p]][q] -= t / f.step[p];
                }
            }
        }
        out
    }
    /// How stiff each face is held by what is next to it, N/m.
    fn diagonal(&self) -> Vec<V> {
        let f = &self.frame;
        let (s, v) = (f.stride(), f.volume());
        let mut out = vec![[0.0; 3]; f.fill.len()];
        for c in 0..out.len() {
            for a in 0..3 {
                let t = f.fill[c] * v * (2.0 * self.stiff.shear + self.stiff.swell) / f.step[a].powi(2);
                if t > 0.0 {
                    out[c][a] += t;
                    out[c + s[a]][a] += t;
                }
                let w = self.edge[c][a] * v * self.stiff.shear;
                if w > 0.0 {
                    let (p, q) = ((a + 1) % 3, (a + 2) % 3);
                    out[c][p] += w / f.step[q].powi(2);
                    out[c - s[q]][p] += w / f.step[q].powi(2);
                    out[c][q] += w / f.step[p].powi(2);
                    out[c - s[p]][q] += w / f.step[p].powi(2);
                }
            }
        }
        out
    }
    /// Takes new forces, N on each box. What they do not balance makes the body faster as a whole, which costs them nothing:
    /// what falls freely feels no weight.
    pub fn bear(&mut self, forces: &[(usize, V)]) {
        let (f, s) = (&self.frame, self.frame.stride());
        let mut load = vec![[0.0; 3]; f.fill.len()];
        for (c, v) in forces {
            for a in 0..3 {
                load[*c][a] += 0.5 * v[a];
                load[c + s[a]][a] += 0.5 * v[a];
            }
        }
        let [speed, turn] = Balance::new(f, self.stiff.density).speeds(f, forces);
        for c in f.inner() {
            for (a, l) in load[c].iter_mut().enumerate() {
                let m = f.held(c, a) * f.volume() * self.stiff.density;
                if m > 0.0 {
                    *l -= m * (speed[a] + cross(turn, sub(f.face(c, a), f.heart()))[a]);
                }
            }
        }
        self.load = load;
        self.renew();
    }
    /// What is not held yet, from the start.
    pub fn renew(&mut self) {
        let back = self.pull(&self.moved, Some(&self.warm));
        self.rest = self.load.iter().zip(&back).map(|(l, b)| sub(*l, *b)).collect();
        // A face that nothing holds has nothing to bear.
        for (r, h) in self.rest.iter_mut().zip(&self.hold) {
            for a in 0..3 {
                if h[a] == 0.0 {
                    r[a] = 0.0;
                }
            }
        }
    }
    fn eased(&self) -> Vec<V> {
        let share = |r: &V, h: &V| [0, 1, 2].map(|a| if h[a] > 0.0 { r[a] / h[a] } else { 0.0 });
        self.rest.iter().zip(&self.hold).map(|(r, h)| share(r, h)).collect()
    }
    /// Steps towards balance. Each one is the best along its way, and keeps what the one before has won.
    pub fn step(&mut self, steps: usize) {
        let mut q = self.pull(&self.way, None);
        for _ in 0..steps {
            let z = self.eased();
            let old = dots(&self.way, &q);
            let keep = if old > 0.0 { -dots(&z, &q) / old } else { 0.0 };
            for (w, z) in self.way.iter_mut().zip(&z) {
                *w = add(*z, mul(*w, keep));
            }
            q = self.pull(&self.way, None);
            let stiff = dots(&self.way, &q);
            if stiff <= 0.0 {
                return;
            }
            let far = dots(&self.way, &self.rest) / stiff;
            for (moved, way) in self.moved.iter_mut().zip(&self.way) {
                *moved = add(*moved, mul(*way, far));
            }
            for (rest, q) in self.rest.iter_mut().zip(&q) {
                *rest = sub(*rest, mul(*q, far));
            }
            self.steps += 1;
        }
    }
    /// What is still to be held, as a share of all that lies on the body or swells in it.
    pub fn open(&self) -> f64 {
        let weigh = |v: &[V]| {
            v.iter()
                .zip(&self.hold)
                .map(|(v, h)| (0..3).filter(|a| h[*a] > 0.0).map(|a| v[a] * v[a] / h[a]).sum::<f64>())
                .sum::<f64>()
        };
        let swells = self.pull(&vec![[0.0; 3]; self.moved.len()], Some(&self.warm));
        let all: Vec<V> = self.load.iter().zip(&swells).map(|(l, s)| sub(*l, *s)).collect();
        (weigh(&self.rest) / weigh(&all).max(1e-300)).sqrt()
    }
    /// Until no more than this share is left, or the steps are used up.
    pub fn settle(&mut self, share: f64, steps: usize) -> usize {
        let start = self.steps;
        while self.open() > share && self.steps - start < steps {
            self.step(10);
        }
        self.steps - start
    }
    /// In the middle of a box.
    pub fn stress(&self, c: usize) -> Stress {
        let f = &self.frame;
        let (s, u) = (f.stride(), &self.moved);
        let Stiff { swell, shear, heat, .. } = self.stiff;
        let e = [0, 1, 2].map(|a| (u[c + s[a]][a] - u[c][a]) / f.step[a]);
        let all = swell * (e[0] + e[1] + e[2]) - heat * self.warm[c];
        let mut out = [0.0; 6];
        for a in 0..3 {
            out[a] = 2.0 * shear * e[a] + all;
            // The four edges around it. At those of a bare surface nothing is skewed: what is outside gives way.
            let (p, q) = ((a + 1) % 3, (a + 2) % 3);
            for c in [c, c + s[p], c + s[q], c + s[p] + s[q]] {
                let g = (u[c][p] - u[c - s[q]][p]) / f.step[q] + (u[c][q] - u[c - s[p]][q]) / f.step[p];
                out[3 + a] += 0.25 * shear * g;
            }
        }
        out
    }
    /// In the middle of every box, as it is seen. Boxes that the surface cuts say little about the stress in them: there it
    /// is what the whole ones around them say, as a plane laid through them.
    pub fn stresses(&self) -> Vec<Stress> {
        let f = &self.frame;
        let all: Vec<Stress> =
            (0..f.fill.len()).map(|c| if f.fill[c] > 0.0 { self.stress(c) } else { [0.0; 6] }).collect();
        let near = |c: usize, r: i32| {
            let (p, side) = (f.place(c).map(|p| p as i32), 2 * r + 1);
            (0..side.pow(3))
                .map(move |i| [i % side - r, i / side % side - r, i / (side * side) - r])
                .filter_map(move |d| {
                    let q = [0, 1, 2].map(|a| p[a] + d[a]);
                    let inside = (0..3).all(|a| q[a] >= 0 && q[a] < f.n[a] as i32);
                    inside.then(|| (d, f.at(q.map(|q| q as usize))))
                })
        };
        // How much each box has to say: nothing if it is cut, little beside one that is.
        let cut = |c: usize| f.fill[c] > 0.0 && f.fill[c] < WHOLE;
        let says: Vec<f64> = (0..all.len())
            .map(|c| match f.fill[c] < WHOLE {
                true => 0.0,
                false if near(c, 1).any(|(d, q)| d.contains(&0) && cut(q)) => 0.25,
                false => 1.0,
            })
            .collect();
        let seen = |c: usize| {
            let mut t = [[0.0; 7]; 6];
            let mut sums = [[0.0; 6]; 4];
            for (d, q) in near(c, 2).filter(|q| says[q.1] > 0.0) {
                let one = [1.0, d[0] as f64, d[1] as f64, d[2] as f64];
                let w = says[q] / one.iter().map(|d| d * d).sum::<f64>();
                for i in 0..4 {
                    (0..4).for_each(|j| t[i][j] += w * one[i] * one[j]);
                    (0..6).for_each(|k| sums[i][k] += w * one[i] * all[q][k]);
                }
            }
            if t[0][0] <= 0.5 {
                return all[c];
            }
            // No plane where there is too little to lay it on.
            (1..4).for_each(|i| t[i][i] += 0.02 * t[0][0]);
            std::array::from_fn(|k| {
                let mut t = t;
                (0..4).for_each(|i| t[i][6] = sums[i][k]);
                solve(t)[0]
            })
        };
        (0..all.len()).map(|c| if f.fill[c] > 0.0 && says[c] < 1.0 { seen(c) } else { all[c] }).collect()
    }
}
/// A box that is filled to this share counts as whole.
const WHOLE: f64 = 0.98;

/// Six equations with the right side last, by elimination.
fn solve(mut t: [[f64; 7]; 6]) -> [f64; 6] {
    for i in 0..6 {
        let best = (i..6).max_by(|a, b| t[*a][i].abs().total_cmp(&t[*b][i].abs())).unwrap_or(i);
        t.swap(i, best);
        if t[i][i].abs() < 1e-300 {
            continue;
        }
        for j in 0..6 {
            if j != i {
                let k = t[j][i] / t[i][i];
                let row = t[i];
                t[j].iter_mut().zip(row).for_each(|(a, b)| *a -= k * b);
            }
        }
    }
    std::array::from_fn(|i| if t[i][i].abs() < 1e-300 { 0.0 } else { t[i][6] / t[i][i] })
}
