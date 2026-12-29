//! Upright solids with holes, cut by planes. A ray meets them exactly: nothing is turned into triangles.
use gnostic_frames::{Vec3, add, dot, scale, sub};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum Kind {
    Box = 0,
    /// Upright cylinder of radius `half[0]`.
    Rod = 1,
    /// A rod drawn along its own x: straight for `half[0]` each way, then round ends of radius `half[1]`.
    Track = 2,
    /// A ball of radius `half[0]`, cut flat at `half[2]` above and below its centre.
    Ball = 3,
    /// A box filled with one small group of solids, repeated in rows and columns. `holes[0]` names the lattice.
    Lattice = 4,
}
/// A repeated group. Every copy is met exactly, however many there are. No part may reach out of its own cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lattice {
    /// Corner of the first cell.
    pub low: [f64; 2],
    pub pitch: [f64; 2],
    pub count: [u32; 2],
    /// First part in the scene's list of solids and how many follow. Their x and y are counted from the corner of
    /// their cell, their z is absolute.
    pub parts: [u32; 2],
}
/// An upright opening right through a solid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub at: [f64; 2],
    /// Radius twice for a round hole, half sizes for a square one.
    pub half: [f64; 2],
    pub round: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solid {
    pub kind: Kind,
    pub centre: Vec3,
    pub half: Vec3,
    /// Turn about z in radians.
    pub turn: f64,
    /// First hole in the scene's list and how many follow.
    pub holes: [u32; 2],
    pub matter: u32,
    /// The entity it belongs to, for picking.
    pub id: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: Vec3,
    pub along: Vec3,
}
impl Ray {
    pub fn at(&self, t: f64) -> Vec3 {
        add(self.from, scale(self.along, t))
    }
}
/// Everything on the side the normal points to is taken away.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub at: Vec3,
    pub normal: Vec3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f64,
    pub normal: Vec3,
    pub solid: u32,
    /// On a face that only exists because of the cut.
    pub cut: bool,
    /// Met from within.
    pub inside: bool,
    /// Which copy, inside a lattice.
    pub cell: Option<[u32; 2]>,
}

/// Where a ray is inside a slab |x| <= half, and which way the entry faces.
fn slab(p: f64, d: f64, half: f64) -> Option<(f64, f64)> {
    if d == 0.0 {
        return (p.abs() <= half).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let (a, b) = ((-half - p) / d, (half - p) / d);
    Some((a.min(b), a.max(b)))
}
/// The same for a disc in the plane.
fn disc(p: [f64; 2], d: [f64; 2], r: f64) -> Option<(f64, f64)> {
    let a = d[0] * d[0] + d[1] * d[1];
    if a == 0.0 {
        return (p[0] * p[0] + p[1] * p[1] <= r * r).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    // From the point nearest the axis, so that a far origin costs no digits.
    let near = -(p[0] * d[0] + p[1] * d[1]) / a;
    let q = [p[0] + near * d[0], p[1] + near * d[1]];
    let left = r * r - q[0] * q[0] - q[1] * q[1];
    (left >= 0.0).then(|| {
        let w = (left / a).sqrt();
        (near - w, near + w)
    })
}
fn unit2(v: [f64; 2]) -> Vec3 {
    let l = v[0].hypot(v[1]);
    if l > 0.0 { [v[0] / l, v[1] / l, 0.0] } else { [1.0, 0.0, 0.0] }
}

impl Solid {
    fn turned(&self, v: Vec3, back: bool) -> Vec3 {
        let (s, c) = self.turn.sin_cos();
        let s = if back { s } else { -s };
        [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]
    }
    /// Entry and exit of the solid without its holes, in the solid's own axes.
    fn outer(&self, p: Vec3, d: Vec3) -> Option<(f64, f64)> {
        let (za, zb) = slab(p[2], d[2], self.half[2])?;
        let (a, b) = match self.kind {
            Kind::Box | Kind::Lattice => {
                let (xa, xb) = slab(p[0], d[0], self.half[0])?;
                let (ya, yb) = slab(p[1], d[1], self.half[1])?;
                (xa.max(ya), xb.min(yb))
            }
            Kind::Rod => disc([p[0], p[1]], [d[0], d[1]], self.half[0])?,
            Kind::Track => {
                let mut out: Option<(f64, f64)> = None;
                let mut join = |i: Option<(f64, f64)>| {
                    if let Some((a, b)) = i.filter(|(a, b)| a <= b) {
                        out = Some(out.map_or((a, b), |o| (o.0.min(a), o.1.max(b))));
                    }
                };
                for e in [-1.0, 1.0] {
                    join(disc([p[0] - e * self.half[0], p[1]], [d[0], d[1]], self.half[1]));
                }
                let bar = slab(p[0], d[0], self.half[0]).zip(slab(p[1], d[1], self.half[1]));
                join(bar.map(|(x, y)| (x.0.max(y.0), x.1.min(y.1))));
                out?
            }
            Kind::Ball => {
                let near = -dot(p, d) / dot(d, d);
                let q = add(p, scale(d, near));
                let left = self.half[0] * self.half[0] - dot(q, q);
                if left < 0.0 {
                    return None;
                }
                let w = (left / dot(d, d)).sqrt();
                (near - w, near + w)
            }
        };
        let (a, b) = (a.max(za), b.min(zb));
        (a < b).then_some((a, b))
    }
    /// The outward direction at a point of the outer surface, in the solid's own axes.
    fn outward(&self, q: Vec3) -> Vec3 {
        // Whichever face is nearest, as a share of the solid's own size.
        let lid = self.half[2] - q[2].abs();
        let up = [0.0, 0.0, q[2].signum()];
        let (gap, side) = match self.kind {
            Kind::Box | Kind::Lattice => {
                let (x, y) = (self.half[0] - q[0].abs(), self.half[1] - q[1].abs());
                if x < y { (x, [q[0].signum(), 0.0, 0.0]) } else { (y, [0.0, q[1].signum(), 0.0]) }
            }
            Kind::Rod => (self.half[0] - q[0].hypot(q[1]), unit2([q[0], q[1]])),
            Kind::Track => {
                let x = q[0] - q[0].clamp(-self.half[0], self.half[0]);
                (self.half[1] - x.hypot(q[1]), unit2([x, q[1]]))
            }
            Kind::Ball => {
                let r = dot(q, q).sqrt();
                (self.half[0] - r, scale(q, 1.0 / r))
            }
        };
        if lid.abs() < gap.abs() { up } else { side }
    }
    /// First meeting beyond `least`. Solids that let light through can also be met from within.
    pub fn meet(&self, ray: &Ray, holes: &[Hole], clips: &[Clip], least: f64, clear: bool) -> Option<Hit> {
        let p = self.turned(sub(ray.from, self.centre), false);
        let d = self.turned(ray.along, false);
        let (enter, leave) = self.outer(p, d)?;
        let (mut t, mut end) = (enter, leave);
        let mut face: Option<Vec3> = None;
        for c in clips {
            let (gap, rate) = (dot(sub(ray.from, c.at), c.normal), dot(ray.along, c.normal));
            let cross = -gap / rate;
            if rate < 0.0 {
                if cross > t {
                    (t, face) = (cross, Some(c.normal));
                }
            } else if rate > 0.0 {
                end = end.min(cross);
            } else if gap > 0.0 {
                return None;
            }
        }
        // Where a cut runs along a face, rounding can leave a slice without thickness. It is not there.
        if end - t <= SLIVER * (1.0 + t.abs()) {
            return None;
        }
        let mine = &holes[self.holes[0] as usize..(self.holes[0] + self.holes[1]) as usize];
        // Where the ray goes into a hole and where it leaves it again, and the wall at a point of it, facing the hole.
        let e = [ray.along[0], ray.along[1]];
        let through = |h: &Hole| {
            let q = [ray.from[0] - h.at[0], ray.from[1] - h.at[1]];
            if h.round {
                disc(q, e, h.half[0])
            } else {
                slab(q[0], e[0], h.half[0])
                    .zip(slab(q[1], e[1], h.half[1]))
                    .map(|(x, y)| (x.0.max(y.0), x.1.min(y.1)))
            }
        };
        let wall = |h: &Hole, t: f64| {
            let w = [ray.from[0] - h.at[0] + e[0] * t, ray.from[1] - h.at[1] + e[1] * t];
            if h.round {
                unit2([-w[0], -w[1]])
            } else if h.half[0] - w[0].abs() < h.half[1] - w[1].abs() {
                [-w[0].signum(), 0.0, 0.0]
            } else {
                [0.0, -w[1].signum(), 0.0]
            }
        };
        // The ray may start inside: in the material, or in the air of a hole.
        let mut buried = t < least;
        if buried {
            if end <= least {
                return None;
            }
            t = least;
        }
        let small = 1e-12 * (1.0 + t.abs());
        let mut cut = face.is_some();
        loop {
            let mut moved = false;
            for h in mine {
                let Some((a, b)) = through(h) else { continue };
                if a <= t + small && b > t + small {
                    if b >= end - small {
                        return None;
                    }
                    (t, face, moved, cut, buried) = (b, Some(wall(h, b)), true, false, false);
                }
            }
            if !moved {
                break;
            }
        }
        if buried {
            if !clear {
                return None;
            }
            // Out through the far side, or into the nearest hole.
            let mut out = (end, None);
            for h in mine {
                if let Some((a, _)) = through(h).filter(|(a, b)| *a > t && *a < out.0 && b > a) {
                    out = (a, Some(wall(h, a)));
                }
            }
            let (t, normal) = out;
            let normal =
                normal.unwrap_or_else(|| self.turned(self.outward([0, 1, 2].map(|k| p[k] + d[k] * t)), true));
            return Some(Hit { t, normal, solid: 0, cut: false, inside: true, cell: None });
        }
        let normal =
            face.unwrap_or_else(|| self.turned(self.outward([0, 1, 2].map(|k| p[k] + d[k] * t)), true));
        Some(Hit { t, normal, solid: 0, cut, inside: false, cell: None })
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (s, c) = self.turn.sin_cos();
        let (s, c) = (s.abs(), c.abs());
        let r = match self.kind {
            Kind::Box | Kind::Lattice => {
                [c * self.half[0] + s * self.half[1], s * self.half[0] + c * self.half[1]]
            }
            Kind::Rod | Kind::Ball => [self.half[0]; 2],
            Kind::Track => [c * self.half[0] + self.half[1], s * self.half[0] + self.half[1]],
        };
        let r = [r[0], r[1], self.half[2]];
        (sub(self.centre, r), add(self.centre, r))
    }
    /// Volume in cubic metres, holes left out of account.
    pub fn volume(&self) -> f64 {
        use std::f64::consts::PI;
        let [a, b, h] = self.half;
        match self.kind {
            Kind::Box | Kind::Lattice => 8.0 * a * b * h,
            Kind::Rod => 2.0 * PI * a * a * h,
            Kind::Track => (4.0 * a * b + PI * b * b) * 2.0 * h,
            Kind::Ball => 2.0 * PI * (a * a * h - h * h * h / 3.0),
        }
    }
}

/// In metres, for places up to a metre from the frame's origin: more than rounding ever moves a face, and far less
/// than an atom.
const SLIVER: f64 = 1e-14;
/// Whether a face is in front of the best one so far. Of two in one place, as on a cut or where solids touch, the one
/// of the later matter is there.
fn wins(solids: &[Solid], t: f64, solid: u32, best: &Option<Hit>) -> bool {
    let Some(b) = best else { return true };
    let slack = SLIVER * (1.0 + b.t.abs());
    match solids[solid as usize].matter.cmp(&solids[b.solid as usize].matter) {
        std::cmp::Ordering::Greater => t <= b.t + slack,
        std::cmp::Ordering::Equal => t < b.t,
        std::cmp::Ordering::Less => t < b.t - slack,
    }
}
impl Lattice {
    /// Walk from cell to cell along the ray until one of them stops it.
    #[allow(clippy::too_many_arguments)]
    fn meet(
        &self,
        ray: &Ray,
        frame: &Solid,
        solids: &[Solid],
        holes: &[Hole],
        clips: &[Clip],
        (from, to): (f64, f64),
        least: f64,
        clear: &impl Fn(u32) -> bool,
    ) -> Option<Hit> {
        let (enter, leave) = frame.outer(sub(ray.from, frame.centre), ray.along)?;
        let (enter, leave) = (enter.max(from), leave.min(to));
        if enter > leave {
            return None;
        }
        let at = ray.at(enter);
        let mut cell = [0, 1].map(|k| {
            let c = ((at[k] - self.low[k]) / self.pitch[k]).floor();
            c.clamp(0.0, self.count[k] as f64 - 1.0) as i64
        });
        loop {
            // Where the ray leaves this cell, and through which side.
            let out = [0, 1].map(|k| {
                let side = cell[k] + (ray.along[k] > 0.0) as i64;
                if ray.along[k] == 0.0 {
                    f64::INFINITY
                } else {
                    (self.low[k] + side as f64 * self.pitch[k] - ray.from[k]) / ray.along[k]
                }
            });
            let k = (out[1] < out[0]) as usize;
            let shift = [0, 1].map(|k| self.low[k] + cell[k] as f64 * self.pitch[k]);
            let mut best: Option<Hit> = None;
            for i in self.parts[0]..self.parts[0] + self.parts[1] {
                let mut s = solids[i as usize];
                s.centre = [s.centre[0] + shift[0], s.centre[1] + shift[1], s.centre[2]];
                if let Some(h) = s.meet(ray, holes, clips, least, clear(s.matter))
                    && h.t <= to
                    && wins(solids, h.t, i, &best)
                {
                    best = Some(Hit { solid: i, cell: Some(cell.map(|c| c as u32)), ..h });
                }
            }
            if best.is_some() {
                return best;
            }
            if out[k] >= leave {
                return None;
            }
            cell[k] += if ray.along[k] > 0.0 { 1 } else { -1 };
            if cell[k] < 0 || cell[k] >= self.count[k] as i64 {
                return None;
            }
        }
    }
}

/// A box over either two more nodes or a few solids.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub min: Vec3,
    pub max: Vec3,
    /// Second child (the first is the next node), or the first solid.
    pub next: u32,
    /// Solids here, 0 for an inner node.
    pub count: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bvh {
    pub nodes: Vec<Node>,
}
impl Bvh {
    const LEAF: usize = 2;
    /// Reorders the solids so that every leaf is a run of them.
    pub fn build(solids: &mut [Solid]) -> Self {
        let mut me = Self::default();
        if !solids.is_empty() {
            me.split(solids, 0);
        }
        me
    }
    fn split(&mut self, solids: &mut [Solid], first: usize) {
        let whole = |s: &[Solid]| {
            s.iter().map(Solid::bounds).fold(([f64::MAX; 3], [f64::MIN; 3]), |m, b| {
                ([0, 1, 2].map(|k| m.0[k].min(b.0[k])), [0, 1, 2].map(|k| m.1[k].max(b.1[k])))
            })
        };
        let (min, max) = whole(solids);
        let here = self.nodes.len();
        self.nodes.push(Node { min, max, next: first as u32, count: solids.len() as u32 });
        if solids.len() <= Self::LEAF {
            return;
        }
        let half = |b: (Vec3, Vec3)| {
            let e = sub(b.1, b.0);
            e[0] * e[1] + e[1] * e[2] + e[2] * e[0]
        };
        // The cheapest cut by surface area, along each axis.
        let mut best = (f64::MAX, 0, 0);
        for axis in 0..3 {
            solids.sort_by(|a, b| a.centre[axis].total_cmp(&b.centre[axis]));
            let n = solids.len();
            let grow = |m: (Vec3, Vec3), s: &Solid| {
                let b = s.bounds();
                ([0, 1, 2].map(|k| f64::min(m.0[k], b.0[k])), [0, 1, 2].map(|k| f64::max(m.1[k], b.1[k])))
            };
            let mut right = vec![0.0; n];
            let mut m = ([f64::MAX; 3], [f64::MIN; 3]);
            for k in (1..n).rev() {
                m = grow(m, &solids[k]);
                right[k] = half(m);
            }
            m = ([f64::MAX; 3], [f64::MIN; 3]);
            for k in 1..n {
                m = grow(m, &solids[k - 1]);
                let cost = half(m) * k as f64 + right[k] * (n - k) as f64;
                if cost < best.0 {
                    best = (cost, axis, k);
                }
            }
        }
        let (_, axis, cut) = best;
        solids.sort_by(|a, b| a.centre[axis].total_cmp(&b.centre[axis]));
        let (left, right) = solids.split_at_mut(cut);
        self.split(left, first);
        self.nodes[here].next = self.nodes.len() as u32;
        self.nodes[here].count = 0;
        self.split(right, first + cut);
    }
    /// The nearest solid between `least` and `most`.
    #[allow(clippy::too_many_arguments)]
    pub fn nearest(
        &self,
        ray: &Ray,
        solids: &[Solid],
        holes: &[Hole],
        lattices: &[Lattice],
        clips: &[Clip],
        (least, most): (f64, f64),
        clear: impl Fn(u32) -> bool,
    ) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let mut far = most;
        // The stretch of the ray that the cuts leave. Only used to pass over boxes; every solid still does its own cut.
        let (mut start, mut stop) = (least, most);
        for c in clips {
            let (gap, rate) = (dot(sub(ray.from, c.at), c.normal), dot(ray.along, c.normal));
            if rate < 0.0 {
                start = start.max(-gap / rate);
            } else if rate > 0.0 {
                stop = stop.min(-gap / rate);
            } else if gap > 0.0 {
                return None;
            }
        }
        let crosses = |n: &Node, far: f64| -> Option<f64> {
            let (mut a, mut b) = (start, far.min(stop));
            for x in 0..3 {
                if ray.along[x] == 0.0 {
                    if ray.from[x] < n.min[x] || ray.from[x] > n.max[x] {
                        return None;
                    }
                } else {
                    let to = 1.0 / ray.along[x];
                    let (u, v) = ((n.min[x] - ray.from[x]) * to, (n.max[x] - ray.from[x]) * to);
                    (a, b) = (a.max(u.min(v)), b.min(u.max(v)));
                }
            }
            // A hair wider, since a face and its box round apart.
            (a <= b + SLIVER * (1.0 + b.abs())).then_some(a)
        };
        let mut stack = [(0u32, 0f64); 64];
        let mut top = 0;
        if let Some(t) = self.nodes.first().and_then(|n| crosses(n, far)) {
            stack[0] = (0, t);
            top = 1;
        }
        while top > 0 {
            top -= 1;
            let (k, near) = stack[top];
            if near > far + SLIVER * (1.0 + far.abs()) {
                continue;
            }
            let n = &self.nodes[k as usize];
            if n.count == 0 {
                let (a, b) = (k + 1, n.next);
                let at = |k: u32| crosses(&self.nodes[k as usize], far);
                let mut push = |k: u32, t: f64| {
                    stack[top] = (k, t);
                    top += 1;
                };
                match (at(a), at(b)) {
                    // The nearer one last, so that it is looked at first.
                    (Some(s), Some(t)) if s <= t => {
                        push(b, t);
                        push(a, s);
                    }
                    (Some(s), Some(t)) => {
                        push(a, s);
                        push(b, t);
                    }
                    (Some(s), None) => push(a, s),
                    (None, Some(t)) => push(b, t),
                    (None, None) => {}
                }
                continue;
            }
            for i in n.next..n.next + n.count {
                let s = &solids[i as usize];
                if s.kind == Kind::Lattice {
                    let l = &lattices[s.holes[0] as usize];
                    let ends = (start, (far + SLIVER * (1.0 + far.abs())).min(stop));
                    if let Some(h) = l.meet(ray, s, solids, holes, clips, ends, least, &clear)
                        && h.t < most
                        && wins(solids, h.t, h.solid, &best)
                    {
                        far = h.t;
                        best = Some(h);
                    }
                } else if let Some(h) = s.meet(ray, holes, clips, least, clear(s.matter))
                    && h.t < most
                    && wins(solids, h.t, i, &best)
                {
                    far = h.t;
                    best = Some(Hit { solid: i, ..h });
                }
            }
        }
        best
    }
}
