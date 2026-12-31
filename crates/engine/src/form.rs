//! What two things can touch each other with: corners, edges and round faces, all taken from the exact surfaces.
use crate::{
    shape::{Side, Solid},
    vec::*,
};

#[derive(Clone, Debug)]
pub struct Corner {
    pub at: V,
    /// The ways that lead away from it along the body.
    pub ways: Vec<V>,
}
#[derive(Clone, Debug)]
pub struct Edge {
    pub sides: [usize; 2],
    /// Along it, close enough together to tell where it is lowest.
    pub points: Vec<V>,
    pub closed: bool,
    /// Longest way between two neighbours.
    apart: f64,
    straight: bool,
    /// A ball around all of it.
    ball: (V, f64),
}
/// A round face: its side and places spread over it.
#[derive(Clone, Debug)]
pub struct Face {
    pub side: usize,
    pub points: Vec<V>,
    ball: (V, f64),
    /// One over the tightest circle on it.
    tight: f64,
}
#[derive(Clone, Debug, Default)]
pub struct Form {
    pub sides: Vec<Side>,
    /// 0 for a side that keeps matter in; the others are pieces taken away, counted from 1.
    pub groups: Vec<usize>,
    pub corners: Vec<Corner>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
    /// Middle of a ball that holds everything, and its radius.
    pub middle: V,
    pub reach: f64,
    /// Usual distance between neighbouring points on a face.
    pub apart: f64,
}

/// What one body offers another at some place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Corner(usize),
    /// Lowest place of an edge.
    Edge(usize),
    /// Some other place on an edge that lies nearly flat.
    Along(usize, usize),
    Face(usize),
    /// An edge across an edge of the other body, between these two of its sides.
    Cross(usize, [usize; 2]),
}
#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub kind: Kind,
    /// Side of the other body.
    pub side: usize,
    pub p: V,
    /// Out of the other body.
    pub n: V,
    pub gap: f64,
}
/// Directions may be off by this much before a contact counts as impossible.
const LOOSE: f64 = 0.15;
/// And by this much more while both may still turn before anybody looks again.
const WIDE: f64 = 0.15;
/// How deep something may be in the other body, as a share of its own size, and still be held by the side it came to.
const DEEP: f64 = 0.03;
/// Metres within which two sides count as equally close.
const SAME: f64 = 1e-5;
/// And metres by which that may change before anybody looks again.
const SOON: f64 = 5e-4;

/// How far a place is past a side, in metres close to it.
pub fn past(s: &Side, p: V) -> f64 {
    if let Some((tip, u)) = s.tip
        && dot(sub(p, tip), u) <= 0.0
    {
        return len(sub(p, tip));
    }
    s.value(p) / len(s.gradient(p)).max(0.2)
}
/// How far a place is outside of a body (less than nothing inside), and past which side.
pub fn outside(sides: &[Side], groups: &[usize], p: V) -> (f64, usize) {
    let (mut best, mut i) = ((f64::MIN, 0), 0);
    while i < sides.len() {
        let g = groups[i];
        if g == 0 {
            let v = past(&sides[i], p);
            if v > best.0 {
                best = (v, i);
            }
            i += 1;
            continue;
        }
        let mut most = (f64::MIN, i);
        while i < sides.len() && groups[i] == g {
            let v = past(&sides[i], p);
            if v > most.0 {
                most = (v, i);
            }
            i += 1;
        }
        if -most.0 > best.0 {
            best = (-most.0, most.1);
        }
    }
    best
}
/// A ball around these points, a little too large.
fn around(points: &[V]) -> (V, f64) {
    let mid = mul(points.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / points.len() as f64);
    (mid, 1.05 * points.iter().map(|p| len(sub(*p, mid))).fold(0.0, f64::max))
}
/// One over the tightest circle on a surface at some place, or a little more.
fn tight(s: &Side, p: V) -> f64 {
    let all: f64 = (0..3)
        .map(|k| {
            let mut d = [0.0; 3];
            d[k] = 1.0;
            let b = s.bend(d);
            dot(b, b)
        })
        .sum();
    all.sqrt() / len(s.gradient(p)).max(0.2)
}
fn sign(groups: &[usize], i: usize) -> f64 {
    if groups[i] == 0 { 1.0 } else { -1.0 }
}
/// Out of the matter at a side.
pub fn out(sides: &[Side], groups: &[usize], i: usize, p: V) -> V {
    let g = sides[i].gradient(p);
    let l = len(g);
    if l < 1e-9 {
        return sides[i].tip.map_or([0.0, 0.0, 1.0], |t| mul(t.1, -1.0));
    }
    mul(g, sign(groups, i) / l)
}
/// Solve a small set of equations; the last column is the right side.
fn solve<const N: usize>(m: &mut [[f64; N]], n: usize) -> bool {
    for i in 0..n {
        let k = (i..n).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).unwrap_or(i);
        if m[k][i].abs() < 1e-14 {
            return false;
        }
        m.swap(i, k);
        let row = m[i];
        for (j, r) in m.iter_mut().enumerate().take(n) {
            if j != i && r[i] != 0.0 {
                let f = r[i] / row[i];
                for c in i..n {
                    r[c] -= f * row[c];
                }
                r[N - 1] -= f * row[N - 1];
            }
        }
    }
    for (i, r) in m.iter_mut().enumerate().take(n) {
        r[N - 1] /= r[i];
    }
    true
}
/// The closest place where all of these are nothing: values and gradients come from `f`.
fn settle<const M: usize>(mut p: V, f: impl Fn(V) -> [(f64, V); M], size: f64) -> Option<V> {
    for _ in 0..24 {
        let c = f(p);
        let mut m = [[0.0; 4]; 3];
        for i in 0..M {
            for j in 0..M {
                m[i][j] = dot(c[i].1, c[j].1);
            }
            m[i][3] = -c[i].0;
        }
        if !solve(&mut m, M) {
            return None;
        }
        let d = (0..M).fold([0.0; 3], |d, i| mad(d, c[i].1, m[i][3]));
        p = add(p, d);
        if len(d) < 1e-13 * size {
            return Some(p);
        }
        if len(d) > 1e3 * size {
            return None;
        }
    }
    c_small(f(p), size).then_some(p)
}
fn c_small<const M: usize>(c: [(f64, V); M], size: f64) -> bool {
    c.iter().all(|c| c.0.abs() < 1e-10 * size)
}
/// Where on all of `on` the distance past `goal` is least, starting close to it. `s` turns a hole's side around.
fn lowest(goal: &Side, s: f64, on: &[&Side], from: V, step: f64, rounds: usize) -> Option<V> {
    let mut p = from;
    let n = 3 + on.len();
    // How hard each surface pushes back: a first guess from the directions alone.
    let mut force = [0.0; 2];
    let g = goal.gradient(p);
    let mut m = [[0.0; 3]; 2];
    for (i, a) in on.iter().enumerate() {
        for (j, b) in on.iter().enumerate() {
            m[i][j] = dot(a.gradient(p), b.gradient(p));
        }
        m[i][2] = -s * dot(g, a.gradient(p));
    }
    if solve(&mut m, on.len()) {
        force = [m[0][2], m[1][2]];
    }
    for _ in 0..rounds {
        let mut m = [[0.0; 6]; 5];
        for k in 0..3 {
            let mut d = [0.0; 3];
            d[k] = 1.0;
            let mut h = mul(goal.bend(d), s);
            for (c, f) in on.iter().zip(force) {
                h = mad(h, c.bend(d), f);
            }
            for j in 0..3 {
                m[j][k] = h[j];
            }
            m[k][k] += 0.001 / step;
        }
        let g = goal.gradient(p);
        for j in 0..3 {
            m[j][5] = -s * g[j];
        }
        for (i, c) in on.iter().enumerate() {
            let q = c.gradient(p);
            for j in 0..3 {
                m[j][3 + i] = q[j];
                m[3 + i][j] = q[j];
            }
            m[3 + i][5] = -c.value(p);
        }
        if !solve(&mut m, n) {
            return None;
        }
        let mut d = [m[0][5], m[1][5], m[2][5]];
        let l = len(d);
        if l > step {
            d = mul(d, step / l);
        }
        p = add(p, d);
        for i in 0..on.len() {
            force[i] = m[3 + i][5];
        }
        // The next round would be off by a hundredth of this at most.
        if l < 1e-9 {
            break;
        }
    }
    Some(p)
}

struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        (self.0 >> 8) as f64 / 16_777_216.0
    }
}

impl Form {
    /// The bench: everything below a level plane.
    pub fn bench() -> Self {
        Self {
            sides: vec![Side::plane([0.0, 0.0, 1.0], [0.0; 3])],
            groups: vec![0],
            reach: f64::INFINITY,
            ..Self::default()
        }
    }
    pub fn of(s: &Solid) -> Self {
        let mut me = Self {
            sides: s.sides().copied().collect(),
            groups: vec![0; s.keep.len()],
            middle: mul(add(s.lo, s.hi), 0.5),
            reach: 0.5 * len(sub(s.hi, s.lo)),
            ..Self::default()
        };
        for (i, c) in s.cut.iter().enumerate() {
            me.groups.extend(vec![i + 1; c.len()]);
        }
        let size = me.reach;
        me.apart = 0.35 * size;
        let mut dice = Dice(7);
        let mut any =
            || -> V { std::array::from_fn(|k| s.lo[k] + (s.hi[k] - s.lo[k]) * (1.2 * dice.roll() - 0.1)) };
        // Round faces.
        for i in 0..me.sides.len() {
            let q = me.sides[i];
            if !q.curved() {
                continue;
            }
            let mut points: Vec<V> = vec![];
            for _ in 0..900 {
                if let Some(p) = settle(any(), |p| [(q.value(p), q.gradient(p))], size)
                    && me.on(p)
                    && points.iter().all(|o| len(sub(*o, p)) > 0.6 * me.apart)
                {
                    points.push(p);
                }
            }
            if !points.is_empty() {
                let (mid, r) = around(&points);
                let tight = points.iter().map(|p| tight(&q, *p)).fold(0.0, f64::max);
                me.faces.push(Face { side: i, points, ball: (mid, r + me.apart), tight });
            }
        }
        // Edges, and corners where they end.
        let mut ends: Vec<(V, V)> = vec![];
        for i in 0..me.sides.len() {
            for j in i + 1..me.sides.len() {
                // Between two sides of the same hole nothing can touch from outside.
                if me.groups[i] == 0 || me.groups[i] != me.groups[j] {
                    for _ in 0..160 {
                        if let Some(p) = me.meet([i, j], any())
                            && !me.edges.iter().any(|e| e.sides == [i, j] && e.has(p))
                        {
                            me.follow([i, j], p, &mut ends);
                        }
                    }
                }
            }
        }
        for (p, way) in ends {
            match me.corners.iter_mut().find(|c| len(sub(c.at, p)) < 1e-6 * size) {
                Some(c) => c.ways.push(way),
                None => me.corners.push(Corner { at: p, ways: vec![way] }),
            }
        }
        for q in &me.sides {
            let Some((tip, u)) = q.tip else { continue };
            if me.on(tip) {
                // A way down the mantle on every eighth of a turn.
                let (a, b) = frame(u);
                let slope = (-q.value(add(tip, u)) / q.value(add(tip, a))).max(0.0).sqrt();
                let ways = (0..8)
                    .map(|k| {
                        let (s, c) = (k as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
                        unit(add(u, mul(add(mul(a, c), mul(b, s)), slope)))
                    })
                    .collect();
                me.corners.push(Corner { at: tip, ways });
            }
        }
        me
    }
    fn on(&self, p: V) -> bool {
        outside(&self.sides, &self.groups, p).0.abs() < 1e-7 * self.reach
    }
    /// The side that ends an edge before this place, if one does.
    fn ends(&self, edge: [usize; 2], p: V) -> Option<usize> {
        let slack = 1e-7 * self.reach;
        let (d, i) = outside(&self.sides, &self.groups, p);
        if d.abs() > slack {
            return Some(i);
        }
        // The side of a hole only shows where the hole is.
        edge.into_iter().filter(|i| self.groups[*i] > 0).find_map(|i| {
            (0..self.sides.len())
                .find(|k| self.groups[*k] == self.groups[i] && past(&self.sides[*k], p) > slack)
        })
    }
    /// A place on this edge close to `from`, if the edge exists there.
    fn meet(&self, [i, j]: [usize; 2], from: V) -> Option<V> {
        let (a, b) = (&self.sides[i], &self.sides[j]);
        let p = settle(from, |p| [(a.value(p), a.gradient(p)), (b.value(p), b.gradient(p))], self.reach)?;
        (self.ends([i, j], p).is_none() && self.along([i, j], p).is_some()).then_some(p)
    }
    /// Direction of an edge, and the ways that lead from it into its two faces.
    pub fn along(&self, [i, j]: [usize; 2], p: V) -> Option<[V; 3]> {
        fan(&self.sides, &self.groups, [i, j], p)
    }
    fn follow(&mut self, sides: [usize; 2], start: V, ends: &mut Vec<(V, V)>) {
        let mut half = vec![];
        for s in [1.0, -1.0] {
            let mut points = vec![start];
            let mut p = start;
            loop {
                let t = mul(self.along(sides, p).expect("on an edge")[0], s);
                let mut h = 0.4 * self.reach;
                let next = loop {
                    let q = self.meet_past(sides, mad(p, t, h));
                    // Not around more than an eleventh of a turn at once.
                    if let Some(q) = q
                        && let Some([u, ..]) = self.along(sides, q)
                        && s * dot(u, t) > 0.975
                    {
                        break Some(q);
                    }
                    h *= 0.6;
                    if h < 1e-7 * self.reach {
                        break None;
                    }
                };
                let Some(q) = next else { break };
                if self.ends(sides, q).is_some() {
                    // The edge ends on the way there.
                    let (mut a, mut b) = (p, q);
                    for _ in 0..60 {
                        let Some(m) = self.meet_past(sides, mul(add(a, b), 0.5)) else { break };
                        if self.ends(sides, m).is_none() { a = m } else { b = m }
                    }
                    let third = self.ends(sides, b).unwrap_or(sides[0]);
                    let [x, y, z] = [sides[0], sides[1], third].map(|i| self.sides[i]);
                    let f = |p| [&x, &y, &z].map(|s| (s.value(p), s.gradient(p)));
                    let end =
                        settle(a, f, self.reach).filter(|e| len(sub(*e, a)) < 1e-3 * self.reach).unwrap_or(a);
                    points.push(end);
                    let way = self.along(sides, a).map_or(t, |k| mul(k[0], s));
                    ends.push((end, mul(way, -1.0)));
                    break;
                }
                if points.len() > 3 && len(sub(q, start)) < 1.01 * h {
                    // All the way round.
                    if len(sub(q, start)) > 0.3 * h {
                        points.push(q);
                    }
                    self.edges.push(Edge::new(sides, points, true));
                    return;
                }
                points.push(q);
                p = q;
                if points.len() > 400 {
                    break;
                }
            }
            half.push(points);
        }
        let back = half.pop().unwrap_or_default();
        let points: Vec<V> =
            back.into_iter().rev().chain(half.pop().unwrap_or_default().into_iter().skip(1)).collect();
        self.edges.push(Edge::new(sides, points, false));
    }
    fn meet_past(&self, [i, j]: [usize; 2], from: V) -> Option<V> {
        let (a, b) = (&self.sides[i], &self.sides[j]);
        settle(from, |p| [(a.value(p), a.gradient(p)), (b.value(p), b.gradient(p))], self.reach)
    }

    /// Everything that this body could touch the other one with, a corner, an edge or a round face, if it is closer than
    /// `margin`: `still` tells which of it counts now. `ball` holds all of the other body.
    pub fn near(&self, other: &Other, ball: (V, f64), margin: f64, found: &mut Vec<Near>) {
        let (sides, groups) = (other.sides, other.groups);
        // Most of a large body is far from a small one: nothing needs to be known about it.
        let apart = |p: V| len(sub(p, ball.0)) - ball.1;
        let look = |p: V, slack: f64| {
            let d = apart(p);
            if d > margin + slack { (d, usize::MAX) } else { other.at(p) }
        };
        let slack = 1e-7 * self.reach + 1e-9;
        for (i, c) in self.corners.iter().enumerate() {
            let f = look(c.at, 0.0);
            if f.0 < margin {
                found.push(Near { kind: Kind::Corner(i), side: f.1, p: c.at, n: [0.0; 3], gap: f.0 });
            }
        }
        let mut far: Vec<(f64, usize)> = vec![];
        let mut close: Vec<V> = vec![];
        for (i, e) in self.edges.iter().enumerate() {
            if look(e.ball.0, e.ball.1).0 > e.ball.1 + margin {
                continue;
            }
            far.clear();
            far.extend(e.points.iter().map(|p| look(*p, e.apart)));
            let n = e.points.len();
            let last = if e.closed { n } else { n - 1 };
            for (k, f) in far.iter().copied().enumerate() {
                let end = !e.closed && (k == 0 || k == n - 1);
                if f.0 < margin && !end {
                    let p = e.points[k];
                    found.push(Near { kind: Kind::Along(i, k), side: f.1, p, n: [0.0; 3], gap: f.0 });
                }
                let (left, right) = ((k + n - 1) % n, (k + 1) % n);
                let low = (k == 0 && !e.closed || f.0 <= far[left].0)
                    && (k == n - 1 && !e.closed || f.0 < far[right].0);
                // Where the edge lies flat its own points say it all.
                let steep = (far[left].0 - f.0).max(far[right].0 - f.0) > 1e-7;
                if low && steep && f.0 < margin + 0.5 * e.apart && (!e.straight || other.sides[f.1].curved())
                {
                    let t = self.again(Kind::Edge(i), [f.1; 2], e.points[k], other, 12, WIDE);
                    found.extend(t.filter(|t| t.gap < margin));
                }
            }
            // And where it is lowest over a side that is already pressed on, though another may be closer by a hair.
            for j in other.held.iter().copied().filter(|j| !e.straight || sides[*j].curved()) {
                let low = |k: &usize| sign(groups, j) * past(&sides[j], e.points[*k]);
                let k = (0..n).min_by(|a, b| low(a).total_cmp(&low(b))).expect("points on an edge");
                if low(&k) < margin + 0.5 * e.apart
                    && !found.iter().any(|t| t.kind == Kind::Edge(i) && t.side == j)
                {
                    let t = self.again(Kind::Edge(i), [j; 2], e.points[k], other, 12, WIDE);
                    found.extend(t.filter(|t| t.gap < margin));
                }
            }
            for k in 0..last {
                let j = (k + 1) % n;
                self.dive(i, [e.points[k], e.points[j]], [far[k], far[j]], margin, other, 9, found);
            }
        }
        for (i, face) in self.faces.iter().enumerate() {
            if look(face.ball.0, face.ball.1).0 > face.ball.1 + margin {
                continue;
            }
            close.clear();
            close.extend(face.points.iter().filter(|p| apart(**p) < margin + 0.65 * self.apart));
            for (j, side) in sides.iter().enumerate() {
                let s = sign(groups, j);
                let (d, p) = close
                    .iter()
                    .map(|p| (s * past(side, *p), *p))
                    .fold((f64::MAX, [0.0; 3]), |a, b| if b.0 < a.0 { b } else { a });
                // Between its points a face comes closer by what it and the other side bend.
                let sag = 0.18 * (face.tight + tight(side, p)) * self.apart * self.apart;
                if d < margin + sag.min(0.6 * self.apart)
                    && other.at(p).0 < margin + self.apart
                    && let Some(t) = self.again(Kind::Face(i), [j; 2], p, other, 12, WIDE)
                    && t.gap < margin
                    && t.gap < d + slack
                {
                    found.push(t);
                }
            }
        }
    }
    fn corner(&self, i: usize, f: (f64, usize), other: &Other, found: &mut Vec<Near>) {
        let c = &self.corners[i];
        other.facing(self.reach, c.at, f, |side, gap, n| {
            if c.ways.iter().all(|w| dot(*w, n) > -LOOSE) && other.real(c.at, n, gap, 0.0) {
                found.push(Near { kind: Kind::Corner(i), side, p: c.at, n, gap });
            }
        });
    }
    fn beside(&self, i: usize, k: usize, f: (f64, usize), other: &Other, found: &mut Vec<Near>) {
        let e = &self.edges[i];
        let p = e.points[k];
        let Some([t, a, b]) = self.along(e.sides, p) else { return };
        other.facing(self.reach, p, f, |side, gap, n| {
            if dot(n, t).abs() < 0.2 && dot(n, a) > -LOOSE && dot(n, b) > -LOOSE && other.real(p, n, gap, 0.0)
            {
                found.push(Near { kind: Kind::Along(i, k), side, p, n, gap });
            }
        });
    }
    /// What there is now of something that `near` found, after both bodies may have moved a little: no contact, one, or one
    /// for each side that is as close.
    pub fn still(&self, was: &Near, other: &Other, margin: f64, found: &mut Vec<Near>) {
        let at = |p: V| Some(other.at(p)).filter(|f| f.0 < margin);
        match was.kind {
            Kind::Corner(i) => {
                if let Some(f) = at(self.corners[i].at) {
                    self.corner(i, f, other, found);
                }
            }
            Kind::Along(i, k) => {
                if let Some(f) = at(self.edges[i].points[k]) {
                    self.beside(i, k, f, other, found);
                }
            }
            Kind::Edge(_) | Kind::Face(_) => {
                let t = self.again(was.kind, [was.side; 2], was.p, other, 8, 0.0);
                found.extend(t.filter(|t| t.gap < margin));
            }
            Kind::Cross(_, pair) => {
                let t = self.again(was.kind, pair, was.p, other, 0, 0.0);
                found.extend(t.filter(|t| t.gap < margin));
            }
        }
    }
    /// The side of this body that lies against another one that touches it at `p`, `n` being out of the other one.
    pub fn against(&self, kind: Kind, p: V, n: V) -> Option<usize> {
        let of = |i: usize| -dot(out(&self.sides, &self.groups, i, p), n);
        let sides = match kind {
            Kind::Face(i) => return Some(self.faces[i].side),
            Kind::Edge(e) | Kind::Along(e, _) | Kind::Cross(e, _) => self.edges[e].sides.to_vec(),
            Kind::Corner(_) => (0..self.sides.len())
                .filter(|i| past(&self.sides[*i], p).abs() < 1e-6 * self.reach + 1e-9)
                .collect(),
        };
        sides.into_iter().filter(|i| of(*i) > 0.95).max_by(|a, b| of(*a).total_cmp(&of(*b)))
    }
    /// The same kind of contact after both bodies moved a little. `wide` is how much more its directions may be off.
    pub fn again(
        &self,
        kind: Kind,
        [j, k]: [usize; 2],
        from: V,
        other: &Other,
        rounds: usize,
        wide: f64,
    ) -> Option<Near> {
        let s = sign(other.groups, j);
        let step = 0.5 * self.apart;
        let same = if wide > 0.0 { SAME + SOON } else { SAME };
        let slack = 1e-7 * self.reach + 1e-9;
        let on = |p: V| outside(&self.sides, &self.groups, p).0.abs() < slack;
        let tell = |p: V, n: V, gap: f64| Some(Near { kind, side: j, p, n, gap });
        match kind {
            Kind::Corner(_) | Kind::Along(..) => {
                tell(from, other.out(j, from), s * past(&other.sides[j], from))
            }
            Kind::Edge(e) => {
                let e = &self.edges[e];
                let [a, b] = e.sides.map(|i| &self.sides[i]);
                let p = lowest(&other.sides[j], s, &[a, b], from, step, rounds)?;
                let p = self.meet_past(e.sides, p)?;
                let gap = s * past(&other.sides[j], p);
                let f = other.at(p);
                let n = other.out(j, p);
                let [t, a, b] = self.along(e.sides, p)?;
                (on(p)
                    && ((f.0 - gap).abs() < same || other.holds(j, gap, f.0, self.reach))
                    && dot(n, a) > -LOOSE - wide
                    && dot(n, b) > -LOOSE - wide
                    && dot(n, t).abs() < 0.05 + wide
                    && other.real(p, n, gap, wide))
                .then(|| tell(p, n, gap))?
            }
            Kind::Face(i) => {
                let a = &self.sides[self.faces[i].side];
                let p = lowest(&other.sides[j], s, &[a], from, step, rounds)?;
                let p = settle(p, |p| [(a.value(p), a.gradient(p))], self.reach)?;
                let gap = s * past(&other.sides[j], p);
                let (f, n) = (other.at(p), other.out(j, p));
                let own = out(&self.sides, &self.groups, self.faces[i].side, p);
                (on(p)
                    && ((f.0 - gap).abs() < same || other.holds(j, gap, f.0, self.reach))
                    && dot(n, own) < -0.99 + wide
                    && other.real(p, n, gap, wide))
                .then(|| tell(p, n, gap))?
            }
            Kind::Cross(e, _) => {
                let sides = self.edges[e].sides;
                let [a, b] = sides.map(|i| &self.sides[i]);
                let (c, d) = (&other.sides[j], &other.sides[k]);
                let (u, v) = (sign(other.groups, j), sign(other.groups, k));
                let f = |p: V| {
                    let same =
                        (u * c.value(p) - v * d.value(p), sub(mul(c.gradient(p), u), mul(d.gradient(p), v)));
                    [(a.value(p), a.gradient(p)), (b.value(p), b.gradient(p)), same]
                };
                let p = settle(from, f, self.reach)?;
                let w = s * past(c, p);
                if !on(p) || (other.at(p).0 - w).abs() > same {
                    return None;
                }
                let [t, a, b] = self.along(sides, p)?;
                let [t2, a2, b2] = fan(other.sides, other.groups, [j, k], p)?;
                let across = cross(t, t2);
                if len(across) < 0.05 {
                    return None;
                }
                let mut n = unit(across);
                if dot(n, add(other.out(j, p), other.out(k, p))) < 0.0 {
                    n = mul(n, -1.0);
                }
                let free = |d: [V; 2], n: V| d.iter().all(|d| dot(*d, n) > -LOOSE - wide);
                if !free([a, b], n) || !free([a2, b2], mul(n, -1.0)) {
                    return None;
                }
                let q =
                    settle(p, |p| [(c.value(p), c.gradient(p)), (d.value(p), d.gradient(p))], self.reach)?;
                tell(p, n, dot(sub(p, q), n))
            }
        }
    }
    /// Where an edge goes from being closest to one side of the other body to being closest to another.
    #[allow(clippy::too_many_arguments)]
    fn dive(
        &self,
        e: usize,
        [a, b]: [V; 2],
        [f, g]: [(f64, usize); 2],
        margin: f64,
        other: &Other,
        left: u32,
        found: &mut Vec<Near>,
    ) {
        let l = len(sub(a, b));
        if f.1 == g.1 || 0.5 * (f.0 + g.0 - 1.1 * l) > margin {
            return;
        }
        // Only now do the sides matter of what was too far away to look at.
        let sure = |p: V, f: (f64, usize)| if f.1 == usize::MAX { other.at(p) } else { f };
        let (f, g) = (sure(a, f), sure(b, g));
        if f.1 == g.1 {
            return;
        }
        if left == 0 || l < 2e-3 * self.reach {
            if other.groups[f.1] == 0 || other.groups[f.1] != other.groups[g.1] {
                let pair = [f.1.min(g.1), f.1.max(g.1)];
                if let Some(t) = self.again(Kind::Cross(e, pair), pair, mul(add(a, b), 0.5), other, 0, WIDE)
                    && t.gap < margin
                {
                    found.push(t);
                }
            }
            return;
        }
        let Some(m) = self.meet_past(self.edges[e].sides, mul(add(a, b), 0.5)) else { return };
        let h = other.at(m);
        self.dive(e, [a, m], [f, h], margin, other, left - 1, found);
        self.dive(e, [m, b], [h, g], margin, other, left - 1, found);
    }
}
impl Edge {
    fn new(sides: [usize; 2], points: Vec<V>, closed: bool) -> Self {
        let n = points.len();
        let last = if closed { n } else { n - 1 };
        let apart = (0..last).map(|k| len(sub(points[k], points[(k + 1) % n]))).fold(0.0, f64::max);
        let way = unit(sub(points[last % n], points[0]));
        let straight = !closed && points.iter().all(|p| len(cross(sub(*p, points[0]), way)) < 1e-6 * apart);
        Self { sides, closed, apart, straight, ball: around(&points), points }
    }
    /// Whether a place lies on it, between or at its points.
    fn has(&self, p: V) -> bool {
        let n = self.points.len();
        (0..if self.closed { n } else { n - 1 }).any(|k| {
            let (a, b) = (self.points[k], self.points[(k + 1) % n]);
            let (d, q) = (sub(b, a), sub(p, a));
            let f = (dot(d, q) / dot(d, d)).clamp(0.0, 1.0);
            // An arc between two points bows out by a small share of their distance.
            len(sub(q, mul(d, f))) < 0.08 * len(d) + 1e-9
        })
    }
}
fn fan(sides: &[Side], groups: &[usize], [i, j]: [usize; 2], p: V) -> Option<[V; 3]> {
    let (a, b) = (out(sides, groups, i, p), out(sides, groups, j, p));
    let t = cross(a, b);
    let l = len(t);
    if l < 1e-3 {
        return None;
    }
    let t = mul(t, 1.0 / l);
    let into = |n: V, away: V| {
        let d = cross(t, n);
        if dot(d, away) > 0.0 { mul(d, -1.0) } else { d }
    };
    Some([t, into(a, b), into(b, a)])
}
/// The other body, as this one sees it.
pub struct Other<'a> {
    pub sides: &'a [Side],
    pub groups: &'a [usize],
    /// Which of its sides the first one pressed on a moment ago. Close to a rim it is not clear from the place alone which
    /// side is touched, and that may not change under load.
    pub held: &'a [usize],
}
impl Other<'_> {
    /// Whether something that is `gap` past one side and `most` past the whole body still counts as touching that side.
    fn holds(&self, side: usize, gap: f64, most: f64, size: f64) -> bool {
        gap < 0.0 && gap > -DEEP * size && most < SAME && self.held.contains(&side)
    }
    fn at(&self, p: V) -> (f64, usize) {
        outside(self.sides, self.groups, p)
    }
    fn out(&self, i: usize, p: V) -> V {
        out(self.sides, self.groups, i, p)
    }
    /// Whether the foot of a contact lies on the other body, and not beside it.
    fn real(&self, p: V, n: V, gap: f64, wide: f64) -> bool {
        let soon = if wide > 0.0 { SOON } else { 0.0 };
        gap < SAME || self.at(mad(p, n, -gap)).0 < SAME + soon + (0.02 + wide) * gap
    }
    /// Every side that is as close as the closest one, or that held it before.
    fn facing(&self, size: f64, p: V, f: (f64, usize), mut tell: impl FnMut(usize, f64, V)) {
        let holds = |k: &usize| self.groups[*k] == 0 && self.holds(*k, past(&self.sides[*k], p), f.0, size);
        let held = self.held.iter().any(holds);
        let mut i = 0;
        while i < self.sides.len() {
            let g = self.groups[i];
            let end =
                if g == 0 { i + 1 } else { i + self.groups[i..].iter().take_while(|h| **h == g).count() };
            let d = |k: usize| sign(self.groups, k) * past(&self.sides[k], p);
            let least = (i..end).map(d).fold(f64::MAX, f64::min);
            if if held && g == 0 { holds(&i) } else { least >= f.0 - SAME } {
                for k in i..end {
                    if d(k) <= least + SAME {
                        tell(k, d(k), self.out(k, p));
                    }
                }
            }
            i = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners_and_edges_are_all_found() {
        for (s, corners, edges, faces) in [
            (Solid::ball(0.02), 0, 0, 1),
            (Solid::block([0.01, 0.02, 0.03]), 8, 12, 0),
            (Solid::rod(0.01, 0.05), 0, 2, 1),
            (Solid::disc(0.04, 0.002), 0, 2, 1),
            (Solid::tube(0.02, 0.01, 0.05), 0, 4, 2),
            (Solid::cup(0.02, 0.02, 0.001), 0, 3, 2),
            (Solid::cone(0.02, 0.03), 1, 1, 1),
            (Solid::prism(0.02, 0.03), 6, 9, 0),
            // Its rim is where both balls and the cylinder meet, so it is found three times.
            (Solid::lens(0.025, 0.04), 0, 3, 2),
            // Twelve arcs where the turned-off corners meet the flats, and a rim at both ends of the hole and of the turning.
            (Solid::nut(0.013, 0.0068, 0.0065), 12, 6 + 12 + 4, 3),
        ] {
            let f = Form::of(&s);
            let count = (f.corners.len(), f.edges.len(), f.faces.len());
            println!(
                "{} {count:?}, points on edges {}, on faces {}",
                s.name,
                f.edges.iter().map(|e| e.points.len()).sum::<usize>(),
                f.faces.iter().map(|e| e.points.len()).sum::<usize>()
            );
            assert_eq!(count, (corners, edges, faces), "{}", s.name);
            for c in &f.corners {
                assert!(c.ways.len() >= 3, "{} {c:?}", s.name);
            }
        }
    }
}
