//! Flat copper outlines, in metres.
pub type P = [f64; 2];

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Disc {
        at: P,
        r: f64,
    },
    Rect {
        at: P,
        half: P,
        angle: f64,
    },
    /// A track with round ends.
    Track {
        a: P,
        b: P,
        r: f64,
    },
    /// One closed outline. Openings are joined to it by slits of no width, as KiCad stores them.
    Area(Vec<P>),
}
const TAU: f64 = std::f64::consts::TAU;
const ROUND: usize = 64;

impl Shape {
    pub fn outline(&self) -> Vec<P> {
        match self {
            Self::Disc { at, r } => (0..ROUND)
                .map(|k| {
                    let (s, c) = (TAU * k as f64 / ROUND as f64).sin_cos();
                    [at[0] + r * c, at[1] + r * s]
                })
                .collect(),
            Self::Rect { at, half, angle } => {
                let (s, c) = angle.sin_cos();
                [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                    .map(|[u, v]| {
                        let (x, y) = (u * half[0], v * half[1]);
                        [at[0] + c * x - s * y, at[1] + s * x + c * y]
                    })
                    .to_vec()
            }
            Self::Track { a, b, r } => {
                let turn = (b[1] - a[1]).atan2(b[0] - a[0]);
                let cap = |p: P, from: f64| {
                    (0..=ROUND / 2).map(move |k| {
                        let (s, c) = (from + TAU * k as f64 / ROUND as f64).sin_cos();
                        [p[0] + r * c, p[1] + r * s]
                    })
                };
                cap(*b, turn - TAU / 4.0).chain(cap(*a, turn + TAU / 4.0)).collect()
            }
            Self::Area(p) => p.clone(),
        }
    }
    /// Exact where the outline is round, so that areas can be compared with another program's.
    pub fn area(&self) -> f64 {
        match self {
            Self::Disc { r, .. } => TAU / 2.0 * r * r,
            Self::Rect { half, .. } => 4.0 * half[0] * half[1],
            Self::Track { a, b, r } => TAU / 2.0 * r * r + 2.0 * r * apart(*a, *b),
            Self::Area(p) => signed_area(p).abs(),
        }
    }
    /// An area whose sides run level, upright or at 45 degrees, as rectangles that together cover exactly it. Some
    /// overlap: a corner cut at 45 degrees is filled by a turned one that reaches into its neighbours. `None` for
    /// an area with any other side.
    pub fn blocks(&self) -> Option<Vec<Self>> {
        const NEAR: f64 = 1e-9;
        let Self::Area(o) = self else { return None };
        let sides: Vec<(P, P)> = (0..o.len()).map(|k| (o[k], o[(k + 1) % o.len()])).collect();
        let mut rows: Vec<f64> = o.iter().map(|p| p[1]).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup_by(|a, b| (*a - *b).abs() < NEAR);
        let (mut level, mut turned) = (vec![], vec![]);
        for y in rows.windows(2) {
            // Where the sides cross this strip, at its lower and at its upper end.
            let mut cuts = vec![];
            for &(a, b) in &sides {
                let (a, b) = if a[1] < b[1] { (a, b) } else { (b, a) };
                if a[1] > y[0] + NEAR || b[1] < y[1] - NEAR {
                    continue;
                }
                let lean = (b[0] - a[0]) / (b[1] - a[1]);
                if lean.abs() > 1e-6 && (lean.abs() - 1.0).abs() > 1e-6 {
                    return None;
                }
                cuts.push([a[0] + lean * (y[0] - a[1]), a[0] + lean * (y[1] - a[1])]);
            }
            cuts.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
            // What lies between a slit's two sides is nothing.
            let mut k = 0;
            while k + 1 < cuts.len() {
                if k % 2 == 1 && (0..2).all(|e| (cuts[k][e] - cuts[k + 1][e]).abs() < NEAR) {
                    cuts.drain(k..k + 2);
                    k -= 1;
                } else {
                    k += 1;
                }
            }
            for [l, r] in cuts.as_chunks::<2>().0.iter().copied() {
                let span = [l[0].max(l[1]), r[0].min(r[1])];
                if span[1] - span[0] < NEAR {
                    return None;
                }
                level.push([[span[0], y[0]], [span[1], y[1]]]);
                for (side, inner) in [(l, span[0]), (r, span[1])] {
                    if (side[0] - side[1]).abs() > NEAR {
                        // The upright corner lies where the strip is wider.
                        let wide = usize::from((side[0] - inner).abs() < NEAR);
                        self.wedge(
                            [inner, y[wide]],
                            [side[wide], y[wide]],
                            [inner, y[1 - wide]],
                            &mut turned,
                        );
                    }
                }
            }
        }
        // Strips of the same width that lie on each other are one.
        let mut all: Vec<[P; 2]> = vec![];
        for b in level {
            let same = |a: &&mut [P; 2]| {
                (a[1][1] - b[0][1]).abs() < NEAR && (0..2).all(|e| (a[e][0] - b[e][0]).abs() < NEAR)
            };
            match all.iter_mut().find(same) {
                Some(a) => a[1][1] = b[1][1],
                None => all.push(b),
            }
        }
        let upright = |[a, b]: [P; 2]| Self::Rect {
            at: [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])],
            half: [0.5 * (b[0] - a[0]), 0.5 * (b[1] - a[1])],
            angle: 0.0,
        };
        Some(all.into_iter().map(upright).chain(turned).collect())
    }
    /// Fill the triangle with its right angle at `c`: by a rectangle on its long side if that stays inside the area,
    /// otherwise by a square and two triangles half as large.
    fn wedge(&self, c: P, a: P, b: P, out: &mut Vec<Self>) {
        let Self::Area(o) = self else { return };
        let mid = |p: P, q: P| [0.5 * (p[0] + q[0]), 0.5 * (p[1] + q[1])];
        let long = apart(a, b);
        let m = mid(a, b);
        let block = Self::Rect {
            at: mid(m, c),
            half: [0.5 * long, 0.25 * long],
            angle: (b[1] - a[1]).atan2(b[0] - a[0]),
        };
        // Its two far corners, a hair inside, and no corner of the area within it.
        let deep = [c[0] - m[0], c[1] - m[1]];
        let far = [a, b].map(|p| [0, 1].map(|k| m[k] + 0.999 * (p[k] + deep[k] - m[k])));
        let clear = far.iter().all(|p| inside(o, *p)) && o.iter().all(|p| block.outside(*p) > -1e-9);
        if clear || long < 1e-6 {
            out.push(block);
            return;
        }
        let (p, q) = (mid(a, c), mid(b, c));
        let half = [0, 1].map(|k| 0.5 * (m[k] - c[k]).abs());
        out.push(Self::Rect { at: mid(m, c), half, angle: 0.0 });
        self.wedge(p, a, m, out);
        self.wedge(q, m, b, out);
    }
    pub fn holds(&self, p: P) -> bool {
        match self {
            Self::Disc { at, r } => apart(*at, p) <= *r,
            Self::Track { a, b, r } => to_segment(p, *a, *b) <= *r,
            Self::Rect { at, half, angle } => {
                let (s, c) = angle.sin_cos();
                let (x, y) = (p[0] - at[0], p[1] - at[1]);
                (c * x + s * y).abs() <= half[0] && (c * y - s * x).abs() <= half[1]
            }
            Self::Area(o) => inside(o, p),
        }
    }
    /// Lower and upper corner of the upright box around it.
    pub fn bounds(&self) -> [P; 2] {
        around(&self.outline())
    }
    /// Distance from a place to the shape's rim, below zero inside. Areas are not supported and count as far away.
    pub fn outside(&self, p: P) -> f64 {
        match self {
            Self::Disc { at, r } => apart(p, *at) - r,
            Self::Rect { at, half, angle } => {
                let (s, c) = angle.sin_cos();
                let d = [p[0] - at[0], p[1] - at[1]];
                let e = [(c * d[0] + s * d[1]).abs() - half[0], (c * d[1] - s * d[0]).abs() - half[1]];
                e[0].max(0.0).hypot(e[1].max(0.0)) + e[0].max(e[1]).min(0.0)
            }
            Self::Track { a, b, r } => {
                let (u, d) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
                let l = u[0] * u[0] + u[1] * u[1];
                let t = if l > 0.0 { ((d[0] * u[0] + d[1] * u[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
                (d[0] - t * u[0]).hypot(d[1] - t * u[1]) - r
            }
            Self::Area(_) => f64::MAX,
        }
    }
    /// Smallest distance between two outlines, 0 where they overlap or touch.
    pub fn gap(&self, o: &Self) -> f64 {
        if let (Self::Disc { at, r }, Self::Disc { at: b, r: s }) = (self, o) {
            return (apart(*at, *b) - r - s).max(0.0);
        }
        let (p, q) = (self.outline(), o.outline());
        if inside(&q, p[0]) || inside(&p, q[0]) || self.holds(q[0]) || o.holds(p[0]) {
            return 0.0;
        }
        let (p, q) = if p.len() < q.len() { (p, q) } else { (q, p) };
        let edges = |p: &[P]| (0..p.len()).map(|k| (p[k], p[(k + 1) % p.len()])).collect::<Vec<_>>();
        // The sides of the longer outline, nearest first by the boxes around them. Once the next box is farther away
        // than what was found, nothing can come closer.
        let whole = around(&p);
        let mut far: Vec<_> =
            edges(&q).into_iter().map(|(c, d)| (between(whole, around(&[c, d])), c, d)).collect();
        far.sort_by(|a, b| a.0.total_cmp(&b.0));
        let p: Vec<_> = edges(&p).into_iter().map(|(a, b)| (around(&[a, b]), a, b)).collect();
        let mut least = f64::MAX;
        for (away, c, d) in far {
            if away > least {
                break;
            }
            let side = around(&[c, d]);
            for &(near, a, b) in &p {
                if between(near, side) > least {
                    continue;
                }
                if crossing(a, b, c, d) {
                    return 0.0;
                }
                least = least.min(to_segment(a, c, d)).min(to_segment(c, a, b));
            }
        }
        least
    }
    /// Whether two outlines share some copper. Closer than a nanometre counts as touching.
    pub fn touches(&self, o: &Self) -> bool {
        let ([a, b], [c, d]) = (self.bounds(), o.bounds());
        let near = (0..2).all(|k| a[k] <= d[k] + 1e-9 && c[k] <= b[k] + 1e-9);
        near && self.gap(o) < 1e-9
    }
}
fn around(points: &[P]) -> [P; 2] {
    let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in points {
        for k in 0..2 {
            (a[k], b[k]) = (a[k].min(p[k]), b[k].max(p[k]));
        }
    }
    [a, b]
}
/// Distance between two upright boxes: what lies in them cannot be closer.
pub fn between([a, b]: [P; 2], [c, d]: [P; 2]) -> f64 {
    let away = |k: usize| (c[k] - b[k]).max(a[k] - d[k]).max(0.0);
    away(0).hypot(away(1))
}
pub fn apart(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn signed_area(p: &[P]) -> f64 {
    let [ox, oy] = p[0];
    let part = |a: P, b: P| (a[0] - ox) * (b[1] - oy) - (b[0] - ox) * (a[1] - oy);
    (0..p.len()).map(|k| part(p[k], p[(k + 1) % p.len()])).sum::<f64>() / 2.0
}
fn inside(o: &[P], p: P) -> bool {
    let mut odd = false;
    for k in 0..o.len() {
        let (a, b) = (o[k], o[(k + 1) % o.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) {
            odd = !odd;
        }
    }
    odd
}
fn to_segment(p: P, a: P, b: P) -> f64 {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let l = u[0] * u[0] + u[1] * u[1];
    let t = if l > 0.0 { ((u[0] * v[0] + u[1] * v[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
    apart(p, [a[0] + t * u[0], a[1] + t * u[1]])
}
fn crossing(a: P, b: P, c: P, d: P) -> bool {
    let side = |a: P, b: P, p: P| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every side of one outline against every side of the other.
    fn by_all(p: &Shape, q: &Shape) -> f64 {
        let (p, q) = (p.outline(), q.outline());
        if inside(&q, p[0]) || inside(&p, q[0]) {
            return 0.0;
        }
        let mut least = f64::MAX;
        for k in 0..p.len() {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            for i in 0..q.len() {
                let (c, d) = (q[i], q[(i + 1) % q.len()]);
                if crossing(a, b, c, d) {
                    return 0.0;
                }
                least = least.min(to_segment(a, c, d)).min(to_segment(c, a, b));
            }
        }
        least
    }
    #[test]
    fn the_nearest_sides_are_found_without_trying_all() {
        let mut seed = 7u32;
        let mut any = |low: f64, high: f64| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            low + (high - low) * (seed >> 8) as f64 / (1u32 << 24) as f64
        };
        let mut apart = 0;
        for k in 0..400 {
            let mut p = || [any(0.0, 6.0), any(0.0, 6.0)];
            let (a, b, c, d) = (p(), p(), p(), p());
            let x = match k % 3 {
                0 => Shape::Disc { at: a, r: 0.4 },
                1 => Shape::Rect { at: a, half: [0.7, 0.3], angle: b[0] },
                _ => Shape::Track { a, b, r: 0.2 },
            };
            let y = if k % 2 == 0 {
                Shape::Track { a: c, b: d, r: 0.1 }
            } else {
                Shape::Area(vec![c, d, [d[0] + 1.0, d[1] + 0.5], [c[0] + 0.5, c[1] - 1.0]])
            };
            let (fast, slow) = (x.gap(&y), by_all(&x, &y));
            assert_eq!(fast, y.gap(&x));
            assert!(fast == slow || (slow == 0.0 || x.holds(y.outline()[0])) && fast == 0.0, "{fast} {slow}");
            apart += (fast > 0.0) as usize;
        }
        assert!(apart > 100, "{apart}");
    }
}
