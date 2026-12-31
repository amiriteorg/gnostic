//! How things ring. A body that is struck shakes in patterns of its own, each at its own pitch: they follow from its form,
//! its stiffness and its weight alone, by the full equations of an elastic body in three dimensions and not by those of
//! thin beams or plates.
//!
//! Round bodies are worked out as a slice from the axis outwards, made of a few large cells with polynomials in them, once
//! for every number of waves around the axis. Bodies with flat sides are worked out as a whole, with polynomials over the
//! box around them, after W. M. Visscher et al., On the normal modes of free vibration of inhomogeneous and anisotropic
//! elastic objects, J. Acoust. Soc. Am. 90, 2154 (1991).
use crate::{shape::Solid, vec::*};
use std::{collections::HashMap, f64::consts::PI};

/// Places and weights for adding up a polynomial between -1 and 1 exactly, up to the order 2n - 1.
fn gauss(n: usize) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let mut x = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut slope = 0.0;
            for _ in 0..60 {
                let l = legendre(n, x);
                slope = l[n][1];
                let d = l[n][0] / slope;
                x -= d;
                if d.abs() < 1e-15 {
                    break;
                }
            }
            [-x, 2.0 / ((1.0 - x * x) * slope * slope)]
        })
        .collect()
}
/// Legendre polynomials up to the order `n` at `x`, with their slopes.
fn legendre(n: usize, x: f64) -> Vec<[f64; 2]> {
    let mut l = vec![[1.0, 0.0], [x, 1.0]];
    for k in 2..=n {
        let k1 = k as f64;
        let v = ((2.0 * k1 - 1.0) * x * l[k - 1][0] - (k1 - 1.0) * l[k - 2][0]) / k1;
        l.push([v, l[k - 2][1] + (2.0 * k1 - 1.0) * l[k - 1][0]]);
    }
    l.truncate(n + 1);
    l
}
/// Places in a cell that carry a value: both ends and the `p` - 1 places between them where the polynomial of the order `p`
/// is steepest.
fn knots(p: usize) -> Vec<f64> {
    (0..=p)
        .map(|i| {
            let mut x = -(PI * i as f64 / p as f64).cos();
            if i > 0 && i < p {
                for _ in 0..60 {
                    let l = legendre(p, x)[p];
                    // The slope of (1 - x²) times the slope is -p (p + 1) times the polynomial itself.
                    let d = l[1] * (1.0 - x * x) / (-((p * (p + 1)) as f64) * l[0]);
                    x -= d;
                    if d.abs() < 1e-15 {
                        break;
                    }
                }
            }
            x
        })
        .collect()
}
/// What the values at the knots weigh at `x`, and in the slope there.
fn weights(at: &[f64], x: f64) -> Vec<[f64; 2]> {
    (0..at.len())
        .map(|i| {
            let (mut v, mut d) = (1.0, 0.0);
            for j in (0..at.len()).filter(|j| *j != i) {
                let s = 1.0 / (at[i] - at[j]);
                d = d * (x - at[j]) * s + v * s;
                v *= (x - at[j]) * s;
            }
            [v, d]
        })
        .collect()
}

/// All numbers `w` up to `most` with `k x = w m x`, smallest first, and what belongs to each of them, scaled to `x m x = 1`.
/// Both tables are symmetric and as wide as `n`; `m` may contain rows that say nearly the same.
fn swings(k: &[f64], m: &[f64], n: usize, most: f64) -> Vec<(f64, Vec<f64>)> {
    let size: Vec<f64> = (0..n).map(|i| m[i * n + i].max(1e-300).sqrt()).collect();
    // Take one row after the other, always the one that says most beyond what the others say.
    let (mut left, mut picks) = (vec![1.0f64; n], Vec::with_capacity(n));
    let mut low: Vec<Vec<f64>> = Vec::with_capacity(n);
    while let Some(p) = (0..n).filter(|i| left[*i] > 1e-11).max_by(|a, b| left[*a].total_cmp(&left[*b])) {
        let root = left[p].sqrt();
        let mut row: Vec<f64> = (0..n).map(|i| m[p * n + i] / (size[p] * size[i])).collect();
        for l in &low {
            let f = l[p];
            row.iter_mut().zip(l).for_each(|(r, l)| *r -= f * l);
        }
        for i in 0..n {
            row[i] /= root;
            left[i] -= row[i] * row[i];
        }
        left[p] = 0.0;
        picks.push(p);
        low.push(row);
    }
    let r = picks.len();
    // `low[j][picks[i]]` for j <= i is the lower half of the root of `m`.
    let l = |i: usize, j: usize| low[j][picks[i]];
    let half = |a: Vec<f64>| -> Vec<f64> {
        let mut a = a;
        for i in 0..r {
            let (done, rest) = a.split_at_mut(i * r);
            let row = &mut rest[..r];
            for j in 0..i {
                let f = l(i, j);
                row.iter_mut().zip(&done[j * r..][..r]).for_each(|(x, y)| *x -= f * y);
            }
            let d = 1.0 / l(i, i);
            row.iter_mut().for_each(|x| *x *= d);
        }
        // Turned over, for the other side.
        (0..r * r).map(|q| a[(q % r) * r + q / r]).collect()
    };
    let small: Vec<f64> = picks
        .iter()
        .flat_map(|i| picks.iter().map(|j| k[*i * n + *j] / (size[*i] * size[*j])).collect::<Vec<_>>())
        .collect();
    spectrum(half(half(small)), r, most)
        .into_iter()
        .map(|(value, mut x)| {
            for a in (0..r).rev() {
                let s: f64 = (a + 1..r).map(|b| l(b, a) * x[b]).sum();
                x[a] = (x[a] - s) / l(a, a);
            }
            let mut full = vec![0.0; n];
            picks.iter().zip(&x).for_each(|(p, x)| full[*p] = x / size[*p]);
            (value, full)
        })
        .collect()
}
/// Eigenvalues of a symmetric table up to `most`, smallest first, each with its eigenvector. The table is first made slim by
/// reflections; turning it until nothing is left beside the diagonal then gives all values, and only the vectors that are
/// wanted are worked out from the slim one.
fn spectrum(mut v: Vec<f64>, n: usize, most: f64) -> Vec<(f64, Vec<f64>)> {
    if n == 0 {
        return vec![];
    }
    // Reflections, kept as rows of `v` so that the work runs along the memory.
    let (mut d, mut e) = (vec![0.0; n], vec![0.0; n]);
    let mut mirrors: Vec<Option<Vec<f64>>> = vec![None; n];
    for k in (1..n).rev() {
        // Clear row k left of its neighbour k - 1.
        let row = v[k * n..k * n + k].to_vec();
        d[k] = v[k * n + k];
        let size = row.iter().map(|x| x * x).sum::<f64>().sqrt();
        let rest = row[..k - 1].iter().map(|x| x * x).sum::<f64>();
        if rest <= 1e-300 {
            e[k] = row[k - 1];
            continue;
        }
        let a = if row[k - 1] > 0.0 { -size } else { size };
        e[k] = a;
        let mut u = row;
        u[k - 1] -= a;
        let f = 2.0 / u.iter().map(|x| x * x).sum::<f64>();
        // w = f A u - (f/2 u·p) u, A -= u w + w u.
        let mut p = vec![0.0; k];
        for i in 0..k {
            let a = &v[i * n..i * n + i + 1];
            let (mut s, ui) = (a[i] * u[i], u[i]);
            for j in 0..i {
                s += a[j] * u[j];
                p[j] += a[j] * ui;
            }
            p[i] += s;
        }
        let h = 0.5 * f * f * p.iter().zip(&u).map(|(p, u)| p * u).sum::<f64>();
        p.iter_mut().zip(&u).for_each(|(p, u)| *p = f * *p - h * u);
        for i in 0..k {
            let (ui, pi) = (u[i], p[i]);
            let a = &mut v[i * n..i * n + i + 1];
            for j in 0..=i {
                a[j] -= ui * p[j] + pi * u[j];
            }
        }
        let s = f.sqrt();
        u.iter_mut().for_each(|x| *x *= s);
        mirrors[k] = Some(u);
    }
    d[0] = v[0];
    let scale = d.iter().chain(&e).fold(0.0f64, |a, x| a.max(x.abs()));
    for i in 1..n {
        e[i - 1] = e[i];
    }
    e[n - 1] = 0.0;
    let slim = (d.clone(), e.clone());
    for l in 0..n {
        for _ in 0..60 {
            let m =
                (l..n - 1).find(|m| e[*m].abs() <= 1e-16 * (d[*m].abs() + d[m + 1].abs()).max(1e-4 * scale));
            let m = m.unwrap_or(n - 1);
            if m == l {
                break;
            }
            let g = (d[l + 1] - d[l]) / (2.0 * e[l]);
            let r = g.hypot(1.0);
            let mut g = d[m] - d[l] + e[l] / (g + if g >= 0.0 { r } else { -r });
            let (mut s, mut c, mut p) = (1.0, 1.0, 0.0);
            let mut early = false;
            for i in (l..m).rev() {
                let (f, b) = (s * e[i], c * e[i]);
                let r = f.hypot(g);
                e[i + 1] = r;
                if r == 0.0 {
                    d[i + 1] -= p;
                    e[m] = 0.0;
                    early = true;
                    break;
                }
                s = f / r;
                c = g / r;
                g = d[i + 1] - p;
                let r = (d[i] - g) * s + 2.0 * c * b;
                p = s * r;
                d[i + 1] = g + p;
                g = c * r - b;
            }
            if early {
                continue;
            }
            d[l] -= p;
            e[l] = g;
            e[m] = 0.0;
        }
    }
    d.retain(|x| *x <= most);
    d.sort_by(f64::total_cmp);
    let mut all: Vec<(f64, Vec<f64>)> = Vec::with_capacity(d.len());
    for (i, w) in d.into_iter().enumerate() {
        // Values that are the same would all give the same vector: shift them by a hair, and keep the vectors apart.
        let solve = Slim::new(&slim.0, &slim.1, w + (i % 8) as f64 * 1e-16 * scale, scale);
        let mut x: Vec<f64> = (0..n).map(|k| 1.0 + 0.5 * ((k * (2 * i + 3) + i) as f64).sin()).collect();
        for _ in 0..4 {
            solve.run(&mut x);
            for _ in 0..2 {
                for (_, y) in &all {
                    let s: f64 = x.iter().zip(y).map(|(x, y)| x * y).sum();
                    x.iter_mut().zip(y).for_each(|(x, y)| *x -= s * y);
                }
                let size = x.iter().map(|x| x * x).sum::<f64>().sqrt();
                x.iter_mut().for_each(|x| *x /= size);
            }
        }
        all.push((w, x));
    }
    // Back through the reflections.
    for (_, x) in &mut all {
        for (k, u) in mirrors.iter().enumerate() {
            let Some(u) = u else { continue };
            let s: f64 = x[..k].iter().zip(u).map(|(x, u)| x * u).sum();
            x[..k].iter_mut().zip(u).for_each(|(x, u)| *x -= s * u);
        }
    }
    all
}
/// A table with nothing but its diagonal and one row on each side of it, less a number on the diagonal, ready to be solved.
struct Slim {
    /// One over the diagonal, and two rows above it.
    up: Vec<[f64; 3]>,
    /// Whether the row below was taken first, and how much of one to take from the other.
    down: Vec<(bool, f64)>,
}
impl Slim {
    fn new(d: &[f64], e: &[f64], w: f64, scale: f64) -> Self {
        let n = d.len();
        let (mut up, mut down) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let mut row = [d[0] - w, e[0], 0.0];
        for i in 0..n {
            if i + 1 < n {
                let next = [e[i], d[i + 1] - w, e[i + 1]];
                let swap = next[0].abs() > row[0].abs();
                let (a, b) = if swap { (next, row) } else { (row, next) };
                let f = if a[0] == 0.0 { 0.0 } else { b[0] / a[0] };
                up.push(a);
                down.push((swap, f));
                row = [b[1] - f * a[1], b[2] - f * a[2], 0.0];
            } else {
                up.push([row[0], 0.0, 0.0]);
            }
        }
        for u in &mut up {
            let least = 1e-17 * scale;
            u[0] = 1.0 / if u[0].abs() < least { least } else { u[0] };
        }
        Self { up, down }
    }
    fn run(&self, x: &mut [f64]) {
        let n = x.len();
        for (i, (swap, f)) in self.down.iter().enumerate() {
            if *swap {
                x.swap(i, i + 1);
            }
            x[i + 1] -= f * x[i];
        }
        for i in (0..n).rev() {
            let [a, b, c] = self.up[i];
            let one = if i + 1 < n { b * x[i + 1] } else { 0.0 };
            let two = if i + 2 < n { c * x[i + 2] } else { 0.0 };
            x[i] = (x[i] - one - two) * a;
        }
        // Against numbers that grow beyond all bounds.
        let top = x.iter().fold(1e-300f64, |a, x| a.max(x.abs()));
        x.iter_mut().for_each(|x| *x /= top);
    }
}

/// One cell of a slice: polynomials of the orders `p` and `q`, and which knots carry them.
struct Cell {
    p: Vec<f64>,
    q: Vec<f64>,
    node: Vec<usize>,
    /// A box around it, a little larger than its knots say.
    lo: [f64; 2],
    hi: [f64; 2],
}
/// Slice from the axis outwards.
struct Slice {
    axis: usize,
    /// Distance from the axis and place along it.
    nodes: Vec<[f64; 2]>,
    cells: Vec<Cell>,
}
/// Polynomials over the box around a body.
struct Whole {
    middle: V,
    half: V,
    /// Orders along the three directions, for each term.
    terms: Vec<[usize; 3]>,
    top: usize,
}
enum Base {
    Slice(Slice),
    Whole(Whole),
}
/// One way to shake.
#[derive(Clone, Debug)]
pub struct Tone {
    /// Its pitch, for a sound that runs along a thin rod of the same stuff at 1 m/s.
    pub pitch: f64,
    /// Waves around the axis, for round things.
    pub waves: usize,
    /// Which of the body's three mirrors turn the movement around, for all others.
    pub odd: [bool; 3],
    /// Three numbers for each knot or term.
    shape: Vec<f64>,
}
impl Tone {
    /// Nothing in particular, for trying things out.
    #[cfg(test)]
    pub(crate) fn plain() -> Self {
        Self { pitch: 0.0, waves: 0, odd: [false; 3], shape: vec![] }
    }
}
/// What a body's own shaking looks like, whatever it is made of, as long as that is as stiff in all directions.
pub struct Chime {
    base: Base,
    pub tones: Vec<Tone>,
}
/// How much each knot or term counts at one place.
pub struct Spot {
    parts: Vec<(usize, f64)>,
    /// Directions outwards and around, for round things.
    out: V,
    around: V,
    angle: f64,
    axis: V,
}

type Way = Box<dyn Fn(f64, f64) -> [f64; 2]>;
/// One cell of a slice before it is filled: how its square maps to the slice, and how long it is both ways.
struct Patch {
    way: Way,
    long: [f64; 2],
}
fn flat(r: [f64; 2], z: [f64; 2]) -> Patch {
    let way = move |a: f64, b: f64| {
        [r[0] + (r[1] - r[0]) * 0.5 * (1.0 + a), z[0] + (z[1] - z[0]) * 0.5 * (1.0 + b)]
    };
    Patch { way: Box::new(way), long: [r[1] - r[0], z[1] - z[0]] }
}

impl Chime {
    /// Something that does not ring.
    pub fn silent() -> Self {
        Self { base: Base::Slice(Slice { axis: 2, nodes: vec![], cells: vec![] }), tones: vec![] }
    }
    /// All ways to shake of a solid with this Poisson's ratio, up to `most` as [`Tone::pitch`] counts. Nothing for a form
    /// that has no such description.
    pub fn of(s: &Solid, poisson: f64, most: f64) -> Option<Self> {
        let hole = |i: usize| -2.0 * s.cut[i][0].c;
        let (axis, patches): (usize, Vec<Patch>) = match s.name.as_str() {
            "rod" => (0, vec![flat([0.0, s.hi[1]], [-s.hi[0], s.hi[0]])]),
            "tube" => (0, vec![flat([hole(0), s.hi[1]], [-s.hi[0], s.hi[0]])]),
            "disc" => (2, vec![flat([0.0, s.hi[0]], [-s.hi[2], s.hi[2]])]),
            "ring" => (2, vec![flat([hole(0), s.hi[0]], [-s.hi[2], s.hi[2]])]),
            "cup" => {
                let (q, r, h) = (hole(0), s.hi[0], s.hi[2]);
                let floor = r - q - h;
                (2, vec![flat([0.0, q], [-h, floor]), flat([q, r], [-h, floor]), flat([q, r], [floor, h])])
            }
            "cone" => {
                let (r, h) = (s.hi[0], s.hi[2]);
                let way = move |a: f64, b: f64| [0.25 * r * (1.0 + a) * (1.0 - b), h * b];
                (2, vec![Patch { way: Box::new(way), long: [r, 2.0 * h] }])
            }
            "lens" => {
                let (r, bend) = (s.hi[0], 0.5 / s.keep[0].a[0]);
                let c = (bend * bend - r * r).max(0.0).sqrt();
                let way = move |a: f64, b: f64| {
                    let x = 0.5 * r * (1.0 + a);
                    [x, b * ((bend * bend - x * x).max(0.0).sqrt() - c)]
                };
                (1, vec![Patch { way: Box::new(way), long: [r, 2.0 * s.hi[1]] }])
            }
            "ball" => {
                let r = s.hi[0];
                let way = move |a: f64, b: f64| {
                    let (s, c) = (0.5 * PI * (1.0 + b)).sin_cos();
                    [0.5 * r * (1.0 + a) * s, -0.5 * r * (1.0 + a) * c]
                };
                (2, vec![Patch { way: Box::new(way), long: [r, 3.0 * r] }])
            }
            "block" | "prism" | "nut" => return Self::whole(s, poisson, most),
            _ => return None,
        };
        let thin = patches.iter().flat_map(|p| p.long).fold(f64::MAX, f64::min);
        let wave = shortest(thin, poisson, most);
        Some(Self::slice(Slice::new(axis, &patches, wave), poisson, most))
    }
    fn slice(base: Slice, poisson: f64, most: f64) -> Self {
        let (limit, mut tones, mut above) = ((2.0 * PI * most).powi(2), vec![], 0);
        for waves in 0.. {
            let mut some = false;
            for (w, shape) in base.swings(waves, poisson, limit) {
                // Moving and turning as a whole is no shaking.
                if w < 1e-7 * limit.max(1e-6 / base.size().powi(2)) {
                    continue;
                }
                some = true;
                tones.push(Tone { pitch: w.sqrt() / (2.0 * PI), waves, odd: [false; 3], shape });
            }
            above = if some { 0 } else { above + 1 };
            if waves >= 3 && above >= 2 || waves > 60 {
                break;
            }
        }
        tones.sort_by(|a, b| a.pitch.total_cmp(&b.pitch));
        Self { base: Base::Slice(base), tones }
    }
    fn whole(s: &Solid, poisson: f64, most: f64) -> Option<Self> {
        let half = mul(sub(s.hi, s.lo), 0.5);
        let middle = mul(add(s.hi, s.lo), 0.5);
        let thin = half.iter().fold(f64::MAX, |a, h| a.min(2.0 * h));
        let wave = shortest(thin, poisson, most);
        // The outline across the direction in which nothing changes, from the middle of the box, and which mirrors hold.
        let (along, outline, hole, mirrors): (usize, Vec<[f64; 2]>, f64, [bool; 3]) = match s.name.as_str() {
            "block" => {
                let [a, b, _] = half;
                (2, vec![[a, b], [-a, b], [-a, -b], [a, -b]], 0.0, [true; 3])
            }
            "prism" => {
                // Its second and third direction are the outline's two.
                let (w, z) = (half[1], half[2]);
                (0, vec![[w, -z], [0.0, z], [-w, -z]], 0.0, [true, true, false])
            }
            _ => {
                let [r, w, _] = half;
                let corners =
                    vec![[r, 0.0], [0.5 * r, w], [-0.5 * r, w], [-r, 0.0], [-0.5 * r, -w], [0.5 * r, -w]];
                (2, corners, -2.0 * s.cut[0][0].c, [true; 3])
            }
        };
        let order: [usize; 3] = [0, 1, 2].map(|i| {
            let waves = 2.0 * half[i] / wave;
            // A thin direction needs little more than a straight line through it.
            if half[i] < 0.12 * wave { 5 } else { (7.0 + 3.6 * waves).ceil() as usize }
        });
        let top = *order.iter().max()?;
        let mut terms = vec![];
        for a in 0..=order[0] {
            for b in 0..=order[1] {
                for c in 0..=order[2] {
                    let sum: f64 = [a, b, c].iter().zip(&order).map(|(n, o)| *n as f64 / *o as f64).sum();
                    if sum <= 1.0 + 1e-9 {
                        terms.push([a, b, c]);
                    }
                }
            }
        }
        let (u, v) = ([(1, 2), (2, 0), (0, 1)])[along];
        // Sums over the outline: every pair of products of polynomials and their slopes.
        let flat: Vec<[usize; 2]> = {
            let mut f: Vec<_> = terms.iter().map(|t| [t[u], t[v]]).collect();
            f.sort_unstable();
            f.dedup();
            f
        };
        let place: HashMap<[usize; 2], usize> = flat.iter().enumerate().map(|(i, f)| (*f, i)).collect();
        let count = flat.len();
        let grain = gauss(top + 3);
        let mut sums = vec![vec![0.0; count * count]; 9];
        let mut rows: Vec<Vec<f64>> = vec![vec![]; 3];
        let mut heavy: Vec<f64> = vec![];
        for (i, p) in outline.iter().enumerate() {
            let q = outline[(i + 1) % outline.len()];
            for [t, wt] in &grain {
                let e = [0, 1].map(|k| 0.5 * (p[k] * (1.0 - t) + q[k] * (1.0 + t)));
                let long = e[0].hypot(e[1]);
                let near = hole / long;
                // Area that the ray to this place sweeps when it moves along the side.
                let sweep = 0.5 * ((q[1] - p[1]) * e[0] - (q[0] - p[0]) * e[1]).abs();
                for [r, wr] in &grain {
                    let f = near + (1.0 - near) * 0.5 * (1.0 + r);
                    let (x, y) = (legendre(top, f * e[0] / half[u]), legendre(top, f * e[1] / half[v]));
                    heavy.push(wt * wr * 0.5 * (1.0 - near) * f * sweep);
                    for [a, b] in &flat {
                        rows[0].push(x[*a][0] * y[*b][0]);
                        rows[1].push(x[*a][1] * y[*b][0] / half[u]);
                        rows[2].push(x[*a][0] * y[*b][1] / half[v]);
                    }
                }
            }
        }
        for (w, k) in heavy.iter().zip(0..) {
            for a in 0..3 {
                for b in 0..=a {
                    let (ra, rb) = (&rows[a][k * count..][..count], &rows[b][k * count..][..count]);
                    let sum = &mut sums[a * 3 + b];
                    for (i, x) in ra.iter().enumerate() {
                        let f = w * x;
                        sum[i * count..][..count].iter_mut().zip(rb).for_each(|(s, y)| *s += f * y);
                    }
                }
            }
        }
        for a in 0..3 {
            for b in a + 1..3 {
                sums[a * 3 + b] =
                    (0..count * count).map(|q| sums[b * 3 + a][(q % count) * count + q / count]).collect();
            }
        }
        // The same along the third direction, where nothing changes.
        let wide = top + 1;
        let mut line = vec![vec![0.0; wide * wide]; 4];
        for [x, w] in &grain {
            let l = legendre(top, *x);
            for (i, j) in (0..wide).flat_map(|i| (0..wide).map(move |j| (i, j))) {
                for (a, b) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let f = half[along].powi(1 - (a + b) as i32);
                    line[a * 2 + b][i * wide + j] += w * f * l[i][a] * l[j][b];
                }
            }
        }
        // Sum over the body of one term's slope along `a` times another's along `b`; 3 stands for the term itself.
        let pair = |s: &[usize; 3], a: usize, t: &[usize; 3], b: usize| -> f64 {
            let flat = |d: usize| {
                if d == u {
                    1
                } else if d == v {
                    2
                } else {
                    0
                }
            };
            let (i, j) = (place[&[s[u], s[v]]], place[&[t[u], t[v]]]);
            sums[flat(a) * 3 + flat(b)][i * count + j]
                * line[usize::from(a == along) * 2 + usize::from(b == along)][s[along] * wide + t[along]]
        };
        let (shear, press) = (0.5 / (1.0 + poisson), poisson / ((1.0 + poisson) * (1.0 - 2.0 * poisson)));
        let limit = (2.0 * PI * most).powi(2);
        let mut tones = vec![];
        for class in 0..8usize {
            let odd = [0, 1, 2].map(|i| class >> i & 1);
            if (0..3).any(|i| !mirrors[i] && odd[i] == 1) {
                continue;
            }
            // Movement along a direction changes its sign across the mirror where the others do not.
            let mut free: Vec<(usize, usize)> = vec![];
            for way in 0..3 {
                for (i, t) in terms.iter().enumerate() {
                    if (0..3).all(|k| !mirrors[k] || t[k] % 2 == (odd[k] + usize::from(k == way)) % 2) {
                        free.push((i, way));
                    }
                }
            }
            let n = free.len();
            let (mut k, mut m) = (vec![0.0; n * n], vec![0.0; n * n]);
            for (i, (s, a)) in free.iter().enumerate() {
                for (j, (t, b)) in free.iter().enumerate().take(i + 1) {
                    let (s, t) = (&terms[*s], &terms[*t]);
                    let mut stiff = press * pair(s, *a, t, *b) + shear * pair(s, *b, t, *a);
                    if a == b {
                        stiff += shear * (0..3).map(|d| pair(s, d, t, d)).sum::<f64>();
                        m[i * n + j] = pair(s, 3, t, 3);
                        m[j * n + i] = m[i * n + j];
                    }
                    k[i * n + j] = stiff;
                    k[j * n + i] = stiff;
                }
            }
            for (w, x) in swings(&k, &m, n, limit) {
                if w < 1e-7 * limit.max(1e-6 / dot(half, half)) {
                    continue;
                }
                let mut shape = vec![0.0; 3 * terms.len()];
                free.iter().zip(&x).for_each(|((i, way), x)| shape[3 * i + way] = *x);
                let pitch = w.sqrt() / (2.0 * PI);
                tones.push(Tone { pitch, waves: 0, odd: odd.map(|o| o == 1), shape });
            }
        }
        tones.sort_by(|a, b| a.pitch.total_cmp(&b.pitch));
        Some(Self { base: Base::Whole(Whole { middle, half, terms, top }), tones })
    }
    /// How much what is known counts at a place of the body.
    pub fn spot(&self, p: V) -> Spot {
        match &self.base {
            Base::Whole(w) => {
                let l =
                    [0, 1, 2].map(|i| legendre(w.top, ((p[i] - w.middle[i]) / w.half[i]).clamp(-1.0, 1.0)));
                let parts =
                    w.terms.iter().map(|t| (0..3).map(|k| l[k][t[k]][0]).product()).enumerate().collect();
                Spot { parts, out: [0.0; 3], around: [0.0; 3], angle: 0.0, axis: [0.0; 3] }
            }
            Base::Slice(s) => {
                let (a, b) = ((s.axis + 1) % 3, (s.axis + 2) % 3);
                let angle = p[b].atan2(p[a]);
                let (sin, cos) = angle.sin_cos();
                let (mut out, mut around, mut axis) = ([0.0; 3], [0.0; 3], [0.0; 3]);
                (out[a], out[b], around[a], around[b], axis[s.axis]) = (cos, sin, -sin, cos, 1.0);
                Spot { parts: s.find([p[a].hypot(p[b]), p[s.axis]]), out, around, angle, axis }
            }
        }
    }
    /// How far a place moves in one of the body's own ways, for a cubic metre of it that weighs a kilogram. A tone with
    /// waves around the axis comes twice: `turned` is the one that lies a quarter of a wave further on.
    pub fn at(&self, tone: &Tone, spot: &Spot, turned: bool) -> V {
        let u = spot.parts.iter().fold([0.0; 3], |u, (i, w)| {
            let s = &tone.shape[3 * i..];
            mad(u, [s[0], s[1], s[2]], *w)
        });
        if let Base::Whole(_) = self.base {
            return u;
        }
        let (mut s, mut c) = (tone.waves as f64 * spot.angle).sin_cos();
        if tone.waves == 0 {
            s = 1.0;
        } else if turned {
            (s, c) = (-c, s);
        }
        add(add(mul(spot.out, u[0] * c), mul(spot.around, u[1] * s)), mul(spot.axis, u[2] * c))
    }
    /// The most that any place moves in this way, as [`Self::at`] counts.
    pub fn far(&self, s: &Solid, tone: &Tone) -> f64 {
        const N: i32 = 16;
        let mut most = 0.0f64;
        for i in 0..=N {
            for j in 0..=N {
                for k in 0..=N {
                    // From border to border, but not beyond it.
                    let f = |n: i32, a: usize| {
                        s.lo[a] + (s.hi[a] - s.lo[a]) * (0.5 + 0.4999 * (2 * n - N) as f64 / N as f64)
                    };
                    let p = [f(i, 0), f(j, 1), f(k, 2)];
                    if s.holds(p) {
                        most = most.max(len(self.at(tone, &self.spot(p), false)));
                    }
                }
            }
        }
        // What is thinner than that grid: the slice knows its own knots.
        if let Base::Slice(_) = self.base {
            for u in tone.shape.as_chunks::<3>().0 {
                let around = if tone.waves == 0 { 0.0 } else { u[1].abs() };
                most = most.max(u[0].hypot(u[2]).max(around));
            }
        }
        most
    }
    /// This way to shake for the card, which works with centimetres: three rows that say what follows, then either the
    /// numbers of its polynomials or a table of its slice. What it says is how far a place moves, as [`Self::at`] counts.
    pub fn pattern(&self, s: &Solid, tone: &Tone) -> Vec<[f32; 4]> {
        match &self.base {
            Base::Whole(w) => {
                let largest = tone.shape.iter().fold(0.0f64, |a, x| a.max(x.abs()));
                let rows = w.terms.iter().zip(tone.shape.as_chunks::<3>().0);
                let rows = rows.filter(|(_, u)| u.iter().any(|x| x.abs() > 1e-6 * largest));
                let mut all = vec![[0.0; 4]; 3];
                all.extend(rows.map(|([a, b, c], u)| {
                    [u[0] as f32, u[1] as f32, u[2] as f32, (a + 64 * b + 4096 * c) as f32]
                }));
                let m = mul(w.middle, 100.0);
                all[0] = [0.0, (all.len() - 3) as f32, w.top as f32, 0.0];
                all[1] = [m[0] as f32, m[1] as f32, m[2] as f32, 0.0];
                all[2] =
                    [(0.01 / w.half[0]) as f32, (0.01 / w.half[1]) as f32, (0.01 / w.half[2]) as f32, 0.0];
                all
            }
            Base::Slice(slice) => {
                const WIDE: usize = 96;
                let (lo, hi) = (s.lo[slice.axis], s.hi[slice.axis]);
                let out = slice.nodes.iter().map(|n| n[0]).fold(1e-9, f64::max);
                let step = [out / (WIDE - 1) as f64, (hi - lo) / (WIDE - 1) as f64];
                let mut all = vec![
                    [1.0, (WIDE * WIDE) as f32, tone.waves as f32, WIDE as f32],
                    [
                        slice.axis as f32,
                        (100.0 * lo) as f32,
                        (0.01 / step[0]) as f32,
                        (0.01 / step[1]) as f32,
                    ],
                    [0.0; 4],
                ];
                for i in 0..WIDE {
                    for j in 0..WIDE {
                        // Beside the body, what the nearest place of it does.
                        let parts = slice.find([i as f64 * step[0], lo + j as f64 * step[1]]);
                        let u = parts.iter().fold([0.0; 3], |u, (n, w)| {
                            let s = &tone.shape[3 * n..];
                            mad(u, [s[0], s[1], s[2]], *w)
                        });
                        all.push([u[0] as f32, u[1] as f32, u[2] as f32, 0.0]);
                    }
                }
                all
            }
        }
    }
}

/// The shortest wave that matters: one that bends a sheet of this thickness, or shears a body where that is shorter.
fn shortest(thin: f64, poisson: f64, most: f64) -> f64 {
    let turn = 2.0 * PI * most.max(1e-9);
    let bend = 2.0 * PI / (12.0 * (1.0 - poisson * poisson) * turn * turn / (thin * thin)).powf(0.25);
    let shear = (0.5 / (1.0 + poisson)).sqrt() / most.max(1e-9);
    // Close to where both meet, waves are shorter than either says alone.
    1.0 / (bend.powi(-2) + shear.powi(-2)).sqrt()
}

impl Slice {
    fn new(axis: usize, patches: &[Patch], wave: f64) -> Self {
        let mut me = Self { axis, nodes: vec![], cells: vec![] };
        let size = patches.iter().flat_map(|p| p.long).fold(0.0, f64::max);
        for p in patches {
            let order = p.long.map(|l| {
                let waves = l / wave;
                if l < 0.12 * wave { 3 } else { (5.0 + 3.6 * waves).ceil() as usize }
            });
            // Long pieces are cut into several cells.
            let cells = order.map(|o| o.div_ceil(10).max(1));
            let each = [0, 1].map(|i| if cells[i] > 1 { 8 } else { order[i] });
            for (i, j) in (0..cells[0]).flat_map(|i| (0..cells[1]).map(move |j| (i, j))) {
                let (kp, kq) = (knots(each[0]), knots(each[1]));
                let part = |k: usize, n: usize, x: f64| (2.0 * k as f64 + 1.0 + x) / n as f64 - 1.0;
                let mut node = vec![];
                for a in &kp {
                    for b in &kq {
                        let at = (p.way)(part(i, cells[0], *a), part(j, cells[1], *b));
                        let same =
                            me.nodes.iter().position(|o| (o[0] - at[0]).hypot(o[1] - at[1]) < 1e-9 * size);
                        node.push(same.unwrap_or_else(|| {
                            me.nodes.push(at);
                            me.nodes.len() - 1
                        }));
                    }
                }
                let ends = |i: usize| {
                    let all = node.iter().map(|n| me.nodes[*n][i]);
                    let (a, b) = all.fold((f64::MAX, f64::MIN), |e, x| (e.0.min(x), e.1.max(x)));
                    (a - 0.05 * (b - a), b + 0.05 * (b - a))
                };
                let (r, z) = (ends(0), ends(1));
                me.cells.push(Cell { p: kp, q: kq, node, lo: [r.0, z.0], hi: [r.1, z.1] });
            }
        }
        me
    }
    fn size(&self) -> f64 {
        self.nodes.iter().map(|n| n[0].hypot(n[1])).fold(0.0, f64::max)
    }
    /// The ways to shake with this many waves around the axis: squared angular speed, and three numbers for each knot.
    fn swings(&self, waves: usize, poisson: f64, most: f64) -> Vec<(f64, Vec<f64>)> {
        let n = waves as f64;
        // On the axis a place has only one movement, whatever the angle.
        let mut free = vec![[None; 3]; self.nodes.len()];
        let mut count = 0;
        let edge = 1e-9 * self.size();
        for (f, at) in free.iter_mut().zip(&self.nodes) {
            let mut new = || {
                count += 1;
                Some((count - 1, 1.0))
            };
            *f = match (at[0] > edge, waves) {
                (true, _) => [new(), new(), new()],
                (_, 0) => [None, None, new()],
                (_, 1) => {
                    let a = new();
                    [a, a.map(|(i, _)| (i, -1.0)), None]
                }
                _ => [None; 3],
            };
        }
        let (mut k, mut m) = (vec![0.0; count * count], vec![0.0; count * count]);
        let (shear, press) = (0.5 / (1.0 + poisson), poisson / ((1.0 + poisson) * (1.0 - 2.0 * poisson)));
        let turn = if waves == 0 { 2.0 * PI } else { PI };
        for c in &self.cells {
            let (kp, kq) = (c.p.len(), c.q.len());
            let all = 3 * c.node.len();
            // Where each of the cell's own numbers goes.
            let to: Vec<Option<(usize, f64)>> = c.node.iter().flat_map(|i| free[*i]).collect();
            let (mut stiff, mut mass) = (vec![0.0; all * all], vec![0.0; c.node.len() * c.node.len()]);
            for [x, wx] in gauss(kp + 1) {
                let a = weights(&c.p, x);
                for [y, wy] in gauss(kq + 1) {
                    let b = weights(&c.q, y);
                    let mut lean = [[0.0f64; 2]; 2];
                    let mut r = 0.0;
                    let parts: Vec<[f64; 3]> = (0..kp * kq)
                        .map(|i| {
                            let ([v, d], [w, e]) = (a[i / kq], b[i % kq]);
                            [v * w, d * w, v * e]
                        })
                        .collect();
                    for (part, i) in parts.iter().zip(&c.node) {
                        let at = self.nodes[*i];
                        r += part[0] * at[0];
                        for k in 0..2 {
                            lean[k][0] += part[1] * at[k];
                            lean[k][1] += part[2] * at[k];
                        }
                    }
                    let det = lean[0][0] * lean[1][1] - lean[0][1] * lean[1][0];
                    let w = wx * wy * det.abs() * r * turn;
                    // Six strains for each number: outwards, around, along, and the three shears between them.
                    let mut strain = vec![[0.0; 6]; all];
                    for (i, part) in parts.iter().enumerate() {
                        let v = part[0] / r;
                        let dr = (part[1] * lean[1][1] - part[2] * lean[1][0]) / det;
                        let dz = (part[2] * lean[0][0] - part[1] * lean[0][1]) / det;
                        strain[3 * i] = [dr, v, 0.0, -n * v, 0.0, dz];
                        strain[3 * i + 1] = [0.0, n * v, 0.0, dr - v, dz, 0.0];
                        strain[3 * i + 2] = [0.0, 0.0, dz, 0.0, -n * v, dr];
                    }
                    for i in 0..all {
                        let s = &strain[i];
                        let sum = press * (s[0] + s[1] + s[2]);
                        let t = [
                            w * (sum + 2.0 * shear * s[0]),
                            w * (sum + 2.0 * shear * s[1]),
                            w * (sum + 2.0 * shear * s[2]),
                            w * shear * s[3],
                            w * shear * s[4],
                            w * shear * s[5],
                        ];
                        for (o, s) in stiff[i * all..][..=i].iter_mut().zip(&strain) {
                            *o += (0..6).map(|k| t[k] * s[k]).sum::<f64>();
                        }
                    }
                    for (i, a) in parts.iter().enumerate() {
                        let f = w * a[0];
                        mass[i * parts.len()..][..parts.len()]
                            .iter_mut()
                            .zip(&parts)
                            .for_each(|(o, b)| *o += f * b[0]);
                    }
                }
            }
            for i in 0..all {
                let Some((a, fa)) = to[i] else { continue };
                for j in 0..all {
                    let Some((b, fb)) = to[j] else { continue };
                    let s = if j <= i { stiff[i * all + j] } else { stiff[j * all + i] };
                    k[a * count + b] += fa * fb * s;
                    if i % 3 == j % 3 {
                        m[a * count + b] += fa * fb * mass[i / 3 * c.node.len() + j / 3];
                    }
                }
            }
        }
        swings(&k, &m, count, most)
            .into_iter()
            .map(|(w, x)| {
                let shape = free.iter().flatten().map(|f| f.map_or(0.0, |(i, s)| s * x[i])).collect();
                (w, shape)
            })
            .collect()
    }
    /// How much each knot counts at a place of the slice.
    fn find(&self, p: [f64; 2]) -> Vec<(usize, f64)> {
        let mut best = (f64::MAX, vec![]);
        let away = |c: &Cell| {
            let d = [0, 1].map(|i| (c.lo[i] - p[i]).max(p[i] - c.hi[i]).max(0.0));
            d[0].hypot(d[1])
        };
        // The closest cells first; what lies farther off than the best place so far cannot hold a better one.
        let mut near: Vec<(f64, &Cell)> = self.cells.iter().map(|c| (away(c), c)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let size = self.size();
        for (d, c) in near {
            if d >= best.0 || best.0 < 1e-9 * size {
                break;
            }
            let (mut x, mut y) = (0.0f64, 0.0f64);
            let mut parts = vec![];
            for _ in 0..14 {
                let (a, b) = (weights(&c.p, x), weights(&c.q, y));
                let (mut at, mut lean) = ([0.0; 2], [[0.0; 2]; 2]);
                parts.clear();
                for (i, node) in c.node.iter().enumerate() {
                    let ([v, d], [w, e]) = (a[i / c.q.len()], b[i % c.q.len()]);
                    parts.push((*node, v * w));
                    for k in 0..2 {
                        let o = self.nodes[*node][k];
                        at[k] += v * w * o;
                        lean[k][0] += d * w * o;
                        lean[k][1] += v * e * o;
                    }
                }
                let miss = [p[0] - at[0], p[1] - at[1]];
                let det = lean[0][0] * lean[1][1] - lean[0][1] * lean[1][0];
                if det.abs() < 1e-300 || miss[0].hypot(miss[1]) < 1e-12 * size {
                    break;
                }
                let (dx, dy) = (
                    (miss[0] * lean[1][1] - miss[1] * lean[0][1]) / det,
                    (miss[1] * lean[0][0] - miss[0] * lean[1][0]) / det,
                );
                let was = (x, y);
                (x, y) = ((x + dx).clamp(-1.0, 1.0), (y + dy).clamp(-1.0, 1.0));
                if (x - was.0).abs().max((y - was.1).abs()) < 1e-10 {
                    break;
                }
            }
            let at = parts
                .iter()
                .fold([0.0; 2], |s, (i, w)| [s[0] + w * self.nodes[*i][0], s[1] + w * self.nodes[*i][1]]);
            let miss = (p[0] - at[0]).hypot(p[1] - at[1]);
            if miss < best.0 {
                best = (miss, parts);
            }
        }
        best.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_tables_have_known_spectra() {
        // Masses on springs in a row: 4 sin²(πk / 2(n + 1)).
        let n = 12;
        let mut k = vec![0.0; n * n];
        let mut m = vec![0.0; n * n];
        for i in 0..n {
            (k[i * n + i], m[i * n + i]) = (2.0, 1.0);
            if i > 0 {
                (k[i * n + i - 1], k[(i - 1) * n + i]) = (-1.0, -1.0);
            }
        }
        for (i, (w, x)) in swings(&k, &m, n, 9.0).iter().enumerate() {
            let known = 4.0 * (PI * (i + 1) as f64 / (2.0 * (n + 1) as f64)).sin().powi(2);
            assert!((w - known).abs() < 1e-12, "{w} for {known}");
            let miss: f64 = (0..n)
                .map(|a| ((0..n).map(|b| k[a * n + b] * x[b]).sum::<f64>() - w * x[a]).abs())
                .fold(0.0, f64::max);
            assert!(miss < 1e-12, "{miss}");
        }
    }
}
