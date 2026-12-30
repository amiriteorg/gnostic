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
    fn bounds(&self) -> [P; 2] {
        let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in self.outline() {
            for k in 0..2 {
                (a[k], b[k]) = (a[k].min(p[k]), b[k].max(p[k]));
            }
        }
        [a, b]
    }
    /// Smallest distance between two outlines, 0 where they overlap or touch.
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
    pub fn gap(&self, o: &Self) -> f64 {
        if let (Self::Disc { at, r }, Self::Disc { at: b, r: s }) = (self, o) {
            return (apart(*at, *b) - r - s).max(0.0);
        }
        let (p, q) = (self.outline(), o.outline());
        if inside(&q, p[0]) || inside(&p, q[0]) || self.holds(q[0]) || o.holds(p[0]) {
            return 0.0;
        }
        let edges = |p: &[P]| (0..p.len()).map(|k| (p[k], p[(k + 1) % p.len()])).collect::<Vec<_>>();
        let (p, q) = (edges(&p), edges(&q));
        let mut least = f64::MAX;
        for &(a, b) in &p {
            for &(c, d) in &q {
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
