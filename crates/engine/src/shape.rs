//! The form of things. A solid is what several simple bodies have in common, minus pieces of the same kind. Its surfaces
//! are exact: a ball is a sphere, not many small triangles, however close one looks.
use crate::vec::*;
use std::{f64::consts::PI, sync::Mutex};

/// All points where a second-degree polynomial is not positive: half spaces, balls, cylinders, cones. The polynomial is
/// scaled so that it counts metres close to the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    /// Factors of xx, yy, zz, xy, xz, yz.
    pub a: [f64; 6],
    pub b: V,
    pub c: f64,
    /// A cone's tip and where it opens; the other half of the double cone does not count.
    pub tip: Option<(V, V)>,
}
impl Side {
    /// Everything on the far side of the plane through `at` that `normal` points away from.
    pub fn plane(normal: V, at: V) -> Self {
        let n = unit(normal);
        Self { a: [0.0; 6], b: n, c: -dot(n, at), tip: None }
    }
    pub fn ball(at: V, r: f64) -> Self {
        let s = 0.5 / r;
        Self { a: [s, s, s, 0.0, 0.0, 0.0], b: mul(at, -2.0 * s), c: (dot(at, at) - r * r) * s, tip: None }
    }
    pub fn cylinder(at: V, axis: V, r: f64) -> Self {
        let (u, s) = (unit(axis), 0.5 / r);
        let a = [
            s * (1.0 - u[0] * u[0]),
            s * (1.0 - u[1] * u[1]),
            s * (1.0 - u[2] * u[2]),
            -2.0 * s * u[0] * u[1],
            -2.0 * s * u[0] * u[2],
            -2.0 * s * u[1] * u[2],
        ];
        let off = sub(at, mul(u, dot(at, u)));
        Self { a, b: mul(off, -2.0 * s), c: (dot(off, off) - r * r) * s, tip: None }
    }
    /// A cone that opens along `axis` from its tip and has radius `r` after the distance `h`.
    pub fn cone(tip: V, axis: V, r: f64, h: f64) -> Self {
        let u = unit(axis);
        let k = 1.0 + (r / h).powi(2);
        // At half its height a step away from the surface counts as that many metres.
        let s = 1.0 / (r * k.sqrt());
        let m = |i: usize, j: usize| f64::from(i == j) - k * u[i] * u[j];
        let a = [m(0, 0), m(1, 1), m(2, 2), 2.0 * m(0, 1), 2.0 * m(0, 2), 2.0 * m(1, 2)].map(|v| v * s);
        let mut one = Self { a, b: [0.0; 3], c: 0.0, tip: Some((tip, u)) };
        let g = one.gradient(tip);
        one.b = mul(g, -1.0);
        one.c = -(one.value(tip));
        one
    }
    /// The same surface as somebody else sees it, whose places become ours through `way`.
    pub fn seen(&self, way: &Pose) -> Self {
        let a = &self.a;
        let turn = |d: V| {
            [
                a[0] * d[0] + 0.5 * (a[3] * d[1] + a[4] * d[2]),
                0.5 * (a[3] * d[0] + a[5] * d[2]) + a[1] * d[1],
                0.5 * (a[4] * d[0] + a[5] * d[1]) + a[2] * d[2],
            ]
        };
        // `way.axes` are their directions, written in ours.
        let q = way.axes.map(turn);
        let m = |i: usize, j: usize| dot(way.axes[i], q[j]);
        Self {
            a: [m(0, 0), m(1, 1), m(2, 2), 2.0 * m(0, 1), 2.0 * m(0, 2), 2.0 * m(1, 2)],
            b: way.inner_way(self.gradient(way.at)),
            c: self.value(way.at),
            tip: self.tip.map(|(p, u)| (way.inner(p), way.inner_way(u))),
        }
    }
    /// Second derivatives times a direction.
    pub fn bend(&self, d: V) -> V {
        sub(self.gradient(d), self.b)
    }
    pub fn curved(&self) -> bool {
        self.a.iter().any(|v| *v != 0.0)
    }
    pub fn value(&self, [x, y, z]: V) -> f64 {
        let a = &self.a;
        x * (a[0] * x + a[3] * y + a[4] * z + self.b[0])
            + y * (a[1] * y + a[5] * z + self.b[1])
            + z * (a[2] * z + self.b[2])
            + self.c
    }
    pub fn gradient(&self, [x, y, z]: V) -> V {
        let a = &self.a;
        [
            2.0 * a[0] * x + a[3] * y + a[4] * z + self.b[0],
            2.0 * a[1] * y + a[3] * x + a[5] * z + self.b[1],
            2.0 * a[2] * z + a[4] * x + a[5] * y + self.b[2],
        ]
    }
    pub fn holds(&self, p: V) -> bool {
        self.value(p) <= 0.0 && self.tip.is_none_or(|(t, u)| dot(sub(p, t), u) >= 0.0)
    }
    /// From where to where a straight way runs inside.
    pub fn span(&self, o: V, d: V) -> Option<[f64; 2]> {
        let q = {
            let a = &self.a;
            d[0] * (a[0] * d[0] + a[3] * d[1] + a[4] * d[2])
                + d[1] * (a[1] * d[1] + a[5] * d[2])
                + a[2] * d[2] * d[2]
        };
        let half = 0.5 * dot(self.gradient(o), d);
        let c = self.value(o);
        if q.abs() < 1e-14 * half.abs().max(1e-300) || q == 0.0 {
            if half == 0.0 {
                return (c <= 0.0).then_some([f64::NEG_INFINITY, f64::INFINITY]);
            }
            let t = -c / (2.0 * half);
            return Some(if half > 0.0 { [f64::NEG_INFINITY, t] } else { [t, f64::INFINITY] });
        }
        let disc = half * half - q * c;
        if disc < 0.0 {
            // Only a cone is entered twice, and a way that misses its mantle never leaves the outside of a double cone.
            return None;
        }
        // The root that does not cancel first.
        let r = -(half + disc.sqrt().copysign(half));
        let (mut t0, mut t1) = (r / q, if r == 0.0 { 0.0 } else { c / r });
        if t0 > t1 {
            (t0, t1) = (t1, t0);
        }
        if q > 0.0 {
            return match self.tip {
                None => Some([t0, t1]),
                Some((tip, u)) => (dot(sub(mad(o, d, 0.5 * (t0 + t1)), tip), u) >= 0.0).then_some([t0, t1]),
            };
        }
        // Steeper than the mantle: inside before the first and after the second root, once in each half.
        let (_, u) = self.tip?;
        Some(if dot(d, u) >= 0.0 { [t1, f64::INFINITY] } else { [f64::NEG_INFINITY, t0] })
    }
}

/// Where a way enters or leaves a solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meet {
    pub t: f64,
    /// Which of the solid's sides, counted through `keep` and then through `cut`.
    pub side: usize,
    /// Pointing out of the solid.
    pub normal: V,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
    pub keep: Vec<Side>,
    pub cut: Vec<Vec<Side>>,
    /// A box around it.
    pub lo: V,
    pub hi: V,
    /// Name for people.
    pub name: String,
    /// Length and cross-section, where there is one that a current could run along: the x axis.
    pub wire: Option<[f64; 2]>,
    /// Volume and surface from a formula, where there is one.
    known: Option<[f64; 2]>,
    /// Its middle by weight, and how far from the axes through it the weight lies on average, squared.
    weight: Option<[V; 2]>,
}
const X: V = [1.0, 0.0, 0.0];
const Y: V = [0.0, 1.0, 0.0];
const Z: V = [0.0, 0.0, 1.0];
fn slab(axis: V, half: f64) -> [Side; 2] {
    [Side::plane(axis, mul(axis, half)), Side::plane(mul(axis, -1.0), mul(axis, -half))]
}
/// Weight of a pipe of length `l` along the first direction: mean squared distance from that axis and from the others.
fn pipe(r: f64, hole: f64, l: f64) -> V {
    let s = r * r + hole * hole;
    [0.5 * s, 0.25 * s + l * l / 12.0, 0.25 * s + l * l / 12.0]
}
/// All of them stand around the origin.
impl Solid {
    fn new(name: &str, half: V, keep: Vec<Side>) -> Self {
        Self {
            keep,
            cut: vec![],
            lo: mul(half, -1.0),
            hi: half,
            name: name.into(),
            wire: None,
            known: None,
            weight: None,
        }
    }
    fn with(self, volume: f64, area: f64) -> Self {
        Self { known: Some([volume, area]), ..self }
    }
    fn weighing(self, middle: V, spread: V) -> Self {
        Self { weight: Some([middle, spread]), ..self }
    }
    /// Middle by weight, and the mean squared distance of the weight from the three axes through it that lie along the
    /// body's own: moments of inertia per kilogram.
    pub fn weight(&self) -> [V; 2] {
        self.weight.unwrap_or_else(|| self.weigh(300))
    }
    /// m³ and m².
    pub fn size(&self) -> [f64; 2] {
        self.known.unwrap_or_else(|| self.measure(64))
    }
    pub fn ball(d: f64) -> Self {
        Self::new("ball", [0.5 * d; 3], vec![Side::ball([0.0; 3], 0.5 * d)])
            .with(PI * d * d * d / 6.0, PI * d * d)
            .weighing([0.0; 3], [0.1 * d * d; 3])
    }
    pub fn block(size: V) -> Self {
        let h = mul(size, 0.5);
        let keep = [slab(X, h[0]), slab(Y, h[1]), slab(Z, h[2])].concat();
        Self { wire: Some([size[0], size[1] * size[2]]), ..Self::new("block", h, keep) }
            .with(
                size[0] * size[1] * size[2],
                2.0 * (size[0] * size[1] + size[1] * size[2] + size[2] * size[0]),
            )
            .weighing(
                [0.0; 3],
                [[1, 2], [2, 0], [0, 1]].map(|[i, j]| (size[i].powi(2) + size[j].powi(2)) / 12.0),
            )
    }
    /// A box between two corners around something with this volume and surface.
    pub fn around(lo: V, hi: V, size: [f64; 2]) -> Self {
        let mid = mul(add(lo, hi), 0.5);
        let mut b = Self::block(sub(hi, lo));
        let way = Pose { at: mul(mid, -1.0), ..Default::default() };
        b.keep.iter_mut().for_each(|s| *s = s.seen(&way));
        Self { lo, hi, known: Some(size), wire: None, weight: b.weight.map(|w| [mid, w[1]]), ..b }
    }
    /// What is left of something after its sides have moved: between these corners, with this volume and surface, and with
    /// its weight as [`Self::weight`] says it.
    pub(crate) fn left(
        name: &str,
        keep: Vec<Side>,
        [lo, hi]: [V; 2],
        [volume, area]: [f64; 2],
        [middle, spread]: [V; 2],
    ) -> Self {
        let s = Self { keep, lo, hi, name: name.into(), ..Self::default() };
        s.with(volume, area).weighing(middle, spread)
    }
    /// Lies along x.
    pub fn rod(d: f64, l: f64) -> Self {
        let (r, h) = (0.5 * d, 0.5 * l);
        let keep = [vec![Side::cylinder([0.0; 3], X, r)], slab(X, h).to_vec()].concat();
        Self { wire: Some([l, PI * r * r]), ..Self::new("rod", [h, r, r], keep) }
            .with(PI * r * r * l, 2.0 * PI * r * (r + l))
            .weighing([0.0; 3], pipe(r, 0.0, l))
    }
    /// Stands along z.
    pub fn disc(d: f64, h: f64) -> Self {
        let r = 0.5 * d;
        let keep = [vec![Side::cylinder([0.0; 3], Z, r)], slab(Z, 0.5 * h).to_vec()].concat();
        let [round, over, _] = pipe(r, 0.0, h);
        Self::new("disc", [r, r, 0.5 * h], keep)
            .with(PI * r * r * h, 2.0 * PI * r * (r + h))
            .weighing([0.0; 3], [over, over, round])
    }
    pub fn tube(d: f64, hole: f64, l: f64) -> Self {
        let mut s = Self::rod(d, l);
        s.cut.push(vec![Side::cylinder([0.0; 3], X, 0.5 * hole)]);
        let end = 0.25 * PI * (d * d - hole * hole);
        s.wire = Some([l, end]);
        Self { name: "tube".into(), ..s }
            .with(end * l, 2.0 * end + PI * (d + hole) * l)
            .weighing([0.0; 3], pipe(0.5 * d, 0.5 * hole, l))
    }
    /// Stands along z, with its hole.
    pub fn ring(d: f64, hole: f64, h: f64) -> Self {
        let mut s = Self::disc(d, h);
        s.cut.push(vec![Side::cylinder([0.0; 3], Z, 0.5 * hole)]);
        let end = 0.25 * PI * (d * d - hole * hole);
        let [round, over, _] = pipe(0.5 * d, 0.5 * hole, h);
        Self { name: "ring".into(), ..s }
            .with(end * h, 2.0 * end + PI * (d + hole) * h)
            .weighing([0.0; 3], [over, over, round])
    }
    /// Open at the top.
    pub fn cup(d: f64, h: f64, wall: f64) -> Self {
        let mut s = Self::disc(d, h);
        let floor = Side::plane([0.0, 0.0, -1.0], [0.0, 0.0, -0.5 * h + wall]);
        s.cut.push(vec![Side::cylinder([0.0; 3], Z, 0.5 * d - wall), floor]);
        let (r, q) = (0.5 * d, 0.5 * d - wall);
        // A full disc less the one that is missing inside.
        let (full, gone) = (PI * r * r * h, PI * q * q * (h - wall));
        let (all, up) = (full - gone, 0.5 * wall);
        let low = -gone * up / all;
        let ([a, b, _], [c, e, _]) = (pipe(r, 0.0, h), pipe(q, 0.0, h - wall));
        let round = (full * a - gone * c) / all;
        let over = (full * (b + low * low) - gone * (e + (up - low).powi(2))) / all;
        Self { name: "cup".into(), ..s }
            .with(PI * (r * r * h - q * q * (h - wall)), 2.0 * PI * (r * r + r * h + q * (h - wall)))
            .weighing([0.0, 0.0, low], [over, over, round])
    }
    /// Stands on its base.
    pub fn cone(d: f64, h: f64) -> Self {
        let tip = [0.0, 0.0, 0.5 * h];
        let keep = vec![
            Side::cone(tip, [0.0, 0.0, -1.0], 0.5 * d, h),
            Side::plane([0.0, 0.0, -1.0], [0.0, 0.0, -0.5 * h]),
        ];
        let r = 0.5 * d;
        let over = 0.15 * r * r + 0.0375 * h * h;
        Self::new("cone", [r, r, 0.5 * h], keep)
            .with(PI * r * r * h / 3.0, PI * r * (r + r.hypot(h)))
            .weighing([0.0, 0.0, -0.25 * h], [over, over, 0.3 * r * r])
    }
    /// Three equal sides of this width, lying along x.
    pub fn prism(w: f64, l: f64) -> Self {
        let r = w / (2.0 * 3f64.sqrt());
        let mut keep = slab(X, 0.5 * l).to_vec();
        for i in 0..3 {
            let a = (90.0 + 60.0 + 120.0 * i as f64).to_radians();
            let n = [0.0, a.cos(), a.sin()];
            keep.push(Side::plane(n, mul(n, r)));
        }
        let mut s = Self::new("prism", [0.5 * l, 0.5 * w, r], keep);
        s.hi[2] = 2.0 * r;
        let over = w * w / 24.0 + l * l / 12.0;
        s.with(0.25 * 3f64.sqrt() * w * w * l, 0.5 * 3f64.sqrt() * w * w + 3.0 * w * l)
            .weighing([0.0; 3], [w * w / 12.0, over, over])
    }
    /// Two equal round faces of radius `bend`, standing upright and looking along y.
    pub fn lens(d: f64, bend: f64) -> Self {
        let r = 0.5 * d;
        let sag = bend - (bend * bend - r * r).max(0.0).sqrt();
        let c = bend - sag;
        let keep = vec![
            Side::ball([0.0, c, 0.0], bend),
            Side::ball([0.0, -c, 0.0], bend),
            Side::cylinder([0.0; 3], Y, r),
        ];
        Self::new("lens", [r, sag, r], keep).counted()
    }
    /// Six sides, this wide between two flats, with a hole along z.
    pub fn nut(w: f64, hole: f64, h: f64) -> Self {
        let mut keep = slab(Z, 0.5 * h).to_vec();
        for i in 0..6 {
            let a = (60.0 * i as f64).to_radians();
            let n = [a.sin(), a.cos(), 0.0];
            keep.push(Side::plane(n, mul(n, 0.5 * w)));
        }
        let r = w / 3f64.sqrt();
        // Corners turned off at 30 degrees, as on every real nut.
        for s in [1.0, -1.0] {
            let reach = 0.5 * w * 0.99;
            let tip = [0.0, 0.0, s * (0.5 * h + reach * 30f64.to_radians().tan())];
            keep.push(Side::cone(tip, [0.0, 0.0, -s], reach, reach * 30f64.to_radians().tan()));
        }
        let mut s = Self::new("nut", [r, 0.5 * w, 0.5 * h], keep);
        s.cut.push(vec![Side::cylinder([0.0; 3], Z, 0.5 * hole)]);
        s.counted()
    }
    /// Volume and surface once and for all, where no formula is at hand.
    fn counted(self) -> Self {
        // That takes a while, and the same few come again and again.
        static KNOWN: Mutex<Vec<Solid>> = Mutex::new(vec![]);
        let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(k) = known.iter().find(|k| k.keep == self.keep && k.cut == self.cut) {
            return k.clone();
        }
        let [volume, area] = self.measure(72);
        let [middle, spread] = self.weigh(300);
        let me = self.with(volume, area).weighing(middle, spread);
        if known.len() == 16 {
            known.remove(0);
        }
        known.push(me.clone());
        me
    }

    pub fn holds(&self, p: V) -> bool {
        self.keep.iter().all(|s| s.holds(p)) && !self.cut.iter().any(|c| c.iter().all(|s| s.holds(p)))
    }
    pub fn sides(&self) -> impl Iterator<Item = &Side> {
        self.keep.iter().chain(self.cut.iter().flatten())
    }
    /// Whether all of a box along the axes is inside or outside. `None` where a border may cross it.
    pub fn whole(&self, lo: V, hi: V) -> Option<bool> {
        let (m, h) = (mul(add(lo, hi), 0.5), mul(sub(hi, lo), 0.5));
        // What a side holds is convex: with all corners it holds the box.
        let within = |s: &Side| {
            if !s.curved() {
                return s.value(m) + (0..3).map(|k| s.b[k].abs() * h[k]).sum::<f64>() <= 0.0;
            }
            (0..8).all(|i| s.holds([0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] })))
        };
        // Flat, or bent upwards everywhere, as all but cones are, it is nowhere below its tangent plane.
        let beyond = |s: &Side| {
            let g = s.gradient(m);
            s.tip.is_none() && s.value(m) > (0..3).map(|k| g[k].abs() * h[k]).sum::<f64>()
        };
        if self.keep.iter().any(beyond) || self.cut.iter().any(|c| c.iter().all(within)) {
            return Some(false);
        }
        (self.keep.iter().all(within) && self.cut.iter().all(|c| c.iter().any(beyond))).then_some(true)
    }
    /// Clearly inside, clearly outside, or too close to a surface to say from the middle of a ball of this radius.
    pub fn clear(&self, p: V, r: f64) -> Option<bool> {
        let far = |s: &Side| (s.value(p) / len(s.gradient(p)).clamp(0.5, 2.0), s.holds(p));
        let mut inside = true;
        for s in &self.keep {
            let (v, holds) = far(s);
            if v > r && !holds {
                return Some(false);
            }
            inside &= holds && -v > 2.0 * r;
        }
        for c in &self.cut {
            if c.iter().all(|s| s.holds(p) && -far(s).0 > 2.0 * r) {
                return Some(false);
            }
            inside &= c.iter().any(|s| far(s).0 > r);
        }
        inside.then_some(true)
    }
    fn common(sides: &[Side], first: usize, o: V, d: V) -> Option<([f64; 2], [usize; 2])> {
        let (mut t, mut who) = ([f64::NEG_INFINITY, f64::INFINITY], [first; 2]);
        for (i, s) in sides.iter().enumerate() {
            let [a, b] = s.span(o, d)?;
            if a > t[0] {
                (t[0], who[0]) = (a, first + i);
            }
            if b < t[1] {
                (t[1], who[1]) = (b, first + i);
            }
        }
        (t[0] < t[1]).then_some((t, who))
    }
    /// The next border after `from`. `inside` says whether the way starts inside.
    pub fn meet(&self, o: V, d: V, from: f64, inside: bool) -> Option<Meet> {
        let (t, who) = Self::common(&self.keep, 0, o, d)?;
        let mut first = self.keep.len();
        let cuts: Vec<_> = self
            .cut
            .iter()
            .filter_map(|c| {
                let at = first;
                first += c.len();
                Self::common(c, at, o, d)
            })
            .collect();
        let (mut at, mut side) = if inside { (t[1], who[1]) } else { (t[0], who[0]) };
        if inside {
            for (c, w) in &cuts {
                if c[0] > from && c[0] < at {
                    (at, side) = (c[0], w[0]);
                }
            }
            if at <= from {
                return None;
            }
        } else {
            // Not before the start: from there on, only leaving a cut piece can bring the way into the solid.
            let mut open = at <= from;
            at = at.max(from);
            for _ in 0..=cuts.len() {
                for (c, w) in &cuts {
                    if c[0] <= at && c[1] > at {
                        (at, side, open) = (c[1], w[1], false);
                    }
                }
            }
            if open || at >= t[1] {
                return None;
            }
        }
        let g = unit(self.side(side).gradient(mad(o, d, at)));
        Some(Meet { t: at, side, normal: if side < self.keep.len() { g } else { mul(g, -1.0) } })
    }
    /// Every border that a way meets which starts outside, one after another.
    pub fn meets(&self, o: V, d: V, mut each: impl FnMut(Meet)) {
        if self.cut.len() > 1 {
            let (mut from, mut inside) = (0.0, false);
            while let Some(m) = self.meet(o, d, from, inside) {
                each(m);
                (from, inside) = (m.t, !inside);
            }
            return;
        }
        let Some((t, who)) = Self::common(&self.keep, 0, o, d) else { return };
        let mut tell = |t: f64, side: usize, turn: f64| {
            each(Meet { t, side, normal: mul(unit(self.side(side).gradient(mad(o, d, t))), turn) });
        };
        let hole = self.cut.first().and_then(|c| Self::common(c, self.keep.len(), o, d));
        match hole.filter(|(c, _)| c[0] < t[1] && c[1] > t[0]) {
            None => {
                tell(t[0], who[0], 1.0);
                tell(t[1], who[1], 1.0);
            }
            Some((c, w)) => {
                if c[0] > t[0] {
                    tell(t[0], who[0], 1.0);
                    tell(c[0], w[0], -1.0);
                }
                if c[1] < t[1] {
                    tell(c[1], w[1], -1.0);
                    tell(t[1], who[1], 1.0);
                }
            }
        }
    }
    pub fn side(&self, i: usize) -> &Side {
        self.sides().nth(i).expect("a side of this solid")
    }
    /// Middle and spread of the weight by adding up many parallel sticks, for what has no simple formula.
    pub fn weigh(&self, n: usize) -> [V; 2] {
        let (mut all, mut first, mut second) = (0.0, [0.0; 3], [0.0; 3]);
        // Along the shortest direction, so that as many sticks as possible share the work.
        let size = sub(self.hi, self.lo);
        let k = (0..3).min_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(2);
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let mut d = [0.0; 3];
        d[k] = 1.0;
        for c in 0..n * n {
            let mut o = [0.0; 3];
            o[i] = self.lo[i] + size[i] * ((c % n) as f64 + 0.5) / n as f64;
            o[j] = self.lo[j] + size[j] * ((c / n) as f64 + 0.5) / n as f64;
            o[k] = self.lo[k] - size[k];
            let (mut from, mut inside) = (0.0, false);
            self.meets(o, d, |m| {
                if inside {
                    let (a, b) = (o[k] + from, o[k] + m.t);
                    let l = b - a;
                    all += l;
                    first[i] += l * o[i];
                    first[j] += l * o[j];
                    first[k] += 0.5 * (b * b - a * a);
                    second[i] += l * o[i] * o[i];
                    second[j] += l * o[j] * o[j];
                    second[k] += (b * b * b - a * a * a) / 3.0;
                }
                (from, inside) = (m.t, !inside);
            });
        }
        let middle = mul(first, 1.0 / all);
        let s = [0, 1, 2].map(|k| second[k] / all - middle[k] * middle[k]);
        [middle, [s[1] + s[2], s[2] + s[0], s[0] + s[1]]]
    }
    /// Volume and surface by counting along many parallel ways: the second from how often they cross the border, as
    /// Cauchy and Crofton found. For what has no simple formula.
    pub fn measure(&self, n: usize) -> [f64; 2] {
        let (c, r) = (mul(add(self.lo, self.hi), 0.5), 0.5 * len(sub(self.hi, self.lo)));
        let (mut volume, mut crossings, mut ways) = (0.0, 0.0, 0.0);
        const TURNS: usize = 48;
        for k in 0..TURNS {
            // Directions spread evenly over the ball.
            let z = 1.0 - (2.0 * k as f64 + 1.0) / TURNS as f64;
            let a = k as f64 * 2.399_963_229_728_653;
            let s = (1.0 - z * z).sqrt();
            let d = [s * a.cos(), s * a.sin(), z];
            let (u, v) = frame(d);
            for i in 0..n * n {
                let [x, y] = [i % n, i / n].map(|q| ((q as f64 + 0.5) / n as f64 * 2.0 - 1.0) * r);
                let o = mad(mad(mad(c, u, x), v, y), d, -2.0 * r);
                ways += 1.0;
                let (mut from, mut inside) = (0.0, false);
                self.meets(o, d, |m| {
                    if inside {
                        volume += m.t - from;
                    }
                    crossings += 1.0;
                    (from, inside) = (m.t, !inside);
                });
            }
        }
        let area = 4.0 * r * r / ways;
        [volume * area, 2.0 * crossings * area]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volumes_and_surfaces_agree_with_formulas() {
        let cone = Solid::cone(2.0, 3.0);
        let slant = (1.0f64 + 9.0).sqrt();
        let nut = Solid::nut(13.0, 6.8, 6.5).measure(300);
        println!("nut {nut:?}");
        assert!((nut[0] / ((13f64.powi(2) * 3f64.sqrt() / 2.0 - PI * 3.4 * 3.4) * 6.5) - 1.0).abs() < 0.03);
        for (s, volume, area) in [
            (Solid::ball(2.0), 4.0 / 3.0 * PI, 4.0 * PI),
            (Solid::block([1.0, 2.0, 3.0]), 6.0, 22.0),
            (Solid::rod(2.0, 5.0), 5.0 * PI, 12.0 * PI),
            (Solid::tube(2.0, 1.0, 5.0), 3.75 * PI, 15.0 * PI + 1.5 * PI),
            (cone, PI, PI * (1.0 + slant)),
            (Solid::prism(2.0, 3.0), 3f64.sqrt() * 3.0, 2.0 * 3f64.sqrt() + 18.0),
            (Solid::cup(2.0, 2.0, 0.2), PI * (2.0 - 0.64 * 1.8), PI * (2.0 + 4.0 + 2.0 * 0.8 * 1.8)),
        ] {
            if let Some([v, a]) = s.known {
                assert!((v / volume - 1.0).abs() < 1e-12 && (a / area - 1.0).abs() < 1e-12, "{}", s.name);
            }
            let [v, a] = s.measure(300);
            println!("{}: {v:.4} of {volume:.4}, {a:.4} of {area:.4}", s.name);
            assert!((v / volume - 1.0).abs() < 0.004 && (a / area - 1.0).abs() < 0.01, "{}", s.name);
        }
    }
    #[test]
    fn weights_agree_with_formulas() {
        for s in [
            Solid::ball(2.0),
            Solid::block([1.0, 2.0, 3.0]),
            Solid::rod(2.0, 5.0),
            Solid::disc(5.0, 1.0),
            Solid::tube(2.0, 1.0, 5.0),
            Solid::ring(5.0, 3.0, 1.0),
            Solid::cup(2.0, 2.0, 0.2),
            Solid::cone(2.0, 3.0),
            Solid::prism(2.0, 3.0),
        ] {
            let ([a, b], [c, d]) = (s.weight(), s.weigh(400));
            for k in 0..3 {
                assert!(
                    (a[k] - c[k]).abs() < 2e-3 && (b[k] / d[k] - 1.0).abs() < 3e-3,
                    "{} {a:?} {c:?} {b:?} {d:?}",
                    s.name
                );
            }
        }
    }
    #[test]
    fn a_surface_looks_the_same_from_elsewhere() {
        let way = Pose { at: [0.3, -0.2, 0.7], ..Pose::default().turned([1.0, 2.0, -0.5], 0.8) };
        for s in [
            Side::plane([1.0, 2.0, 3.0], [0.1, 0.2, 0.3]),
            Side::ball([0.1, 0.2, 0.3], 2.0),
            Side::cylinder([0.1, 0.2, 0.3], [1.0, -1.0, 0.4], 0.7),
            Side::cone([0.0, 0.4, 0.3], [0.3, 0.1, -1.0], 0.7, 1.4),
        ] {
            let t = s.seen(&way);
            for p in [[0.4, -1.0, 2.0], [0.0, 0.7, -0.3]] {
                assert!((t.value(p) - s.value(way.outer(p))).abs() < 1e-12);
                assert!(len(sub(way.outer_way(t.gradient(p)), s.gradient(way.outer(p)))) < 1e-12);
                assert_eq!(t.holds(p), s.holds(way.outer(p)));
            }
        }
    }
    #[test]
    fn a_way_through_a_tube_meets_four_borders() {
        let t = Solid::tube(2.0, 1.0, 5.0);
        let (o, d) = ([0.0, -3.0, 0.0], [0.0, 1.0, 0.0]);
        let mut from = 0.0;
        for (i, want) in [2.0, 2.5, 3.5, 4.0].into_iter().enumerate() {
            let m = t.meet(o, d, from, i % 2 == 1).unwrap();
            assert!((m.t - want).abs() < 1e-12, "{m:?}");
            assert!((m.normal[1] - [-1.0, 1.0, -1.0, 1.0][i]).abs() < 1e-12, "{m:?}");
            from = m.t;
        }
        assert_eq!(t.meet(o, d, from, false), None);
        // From inside the hole.
        assert!((t.meet([0.0; 3], d, 0.0, false).unwrap().t - 0.5).abs() < 1e-12);
    }
    #[test]
    fn inside_and_outside_agree_with_the_ways() {
        for s in [
            Solid::nut(13.0, 6.8, 6.5),
            Solid::cup(2.0, 2.0, 0.2),
            Solid::lens(25.0, 40.0),
            Solid::cone(2.0, 3.0),
        ] {
            let mut n = 0u32;
            let mut roll = || {
                n = n.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
                (n >> 8) as f64 / 16_777_216.0
            };
            for _ in 0..4000 {
                let p: V = std::array::from_fn(|k| s.lo[k] + (s.hi[k] - s.lo[k]) * roll());
                let d = unit([roll() - 0.5, roll() - 0.5, roll() - 0.5]);
                let o = mad(p, d, -100.0);
                let (mut from, mut inside) = (0.0, false);
                while let Some(m) = s.meet(o, d, from, inside) {
                    if m.t > 100.0 {
                        break;
                    }
                    (from, inside) = (m.t, !inside);
                }
                assert_eq!(inside, s.holds(p), "{} at {p:?}", s.name);
                if let Some(c) = s.clear(p, 0.05 * s.hi[2]) {
                    for _ in 0..8 {
                        let q =
                            mad(p, unit([roll() - 0.5, roll() - 0.5, roll() - 0.5]), 0.05 * s.hi[2] * roll());
                        assert_eq!(s.holds(q), c, "{} near {p:?}", s.name);
                    }
                }
            }
        }
    }
}
