//! Upright solids with holes, cut by planes. A ray meets them exactly: nothing is turned into triangles.
use crate::relief::{Relief, side_of, walk};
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
    /// For the eye only, like all that follow. A box with round edges of radius `edge`.
    Cushion = 5,
    /// Ink drawn like a track, its rim round over `edge`. With a `seam` it is that thick and lies on the relief.
    Stroke = 6,
    /// Solder that hangs between a pad of this size and the side of a block, which `holes[0]` names. `lean` is how
    /// much higher it climbs than the pad reaches out, and `edge` the thickness of the film on the pad.
    Fillet = 7,
    /// A box whose upper face is the relief.
    Drape = 8,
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
impl Hole {
    /// Where a ray goes into it and where it leaves it again.
    fn through(&self, ray: &Ray) -> Option<(f64, f64)> {
        let q = [ray.from[0] - self.at[0], ray.from[1] - self.at[1]];
        let e = [ray.along[0], ray.along[1]];
        if self.round {
            return disc(q, e, self.half[0]);
        }
        let (x, y) = (slab(q[0], e[0], self.half[0])?, slab(q[1], e[1], self.half[1])?);
        Some((x.0.max(y.0), x.1.min(y.1)))
    }
    /// The wall at a point of a ray. It faces the hole.
    fn wall(&self, ray: &Ray, t: f64) -> Vec3 {
        let w = [0, 1].map(|k| ray.from[k] - self.at[k] + ray.along[k] * t);
        if self.round {
            unit2([-w[0], -w[1]])
        } else if self.half[0] - w[0].abs() < self.half[1] - w[1].abs() {
            [-w[0].signum(), 0.0, 0.0]
        } else {
            [0.0, -w[1].signum(), 0.0]
        }
    }
    /// How far a place lies outside it, and the way towards it.
    fn beside(&self, p: [f64; 2]) -> (f64, Vec3) {
        let w = [0, 1].map(|k| p[k] - self.at[k]);
        if self.round {
            return (w[0].hypot(w[1]) - self.half[0], unit2([-w[0], -w[1]]));
        }
        let e = [0, 1].map(|k| (w[k].abs() - self.half[k]).max(0.0));
        let side = unit2([-e[0] * w[0].signum(), -e[1] * w[1].signum()]);
        (e[0].hypot(e[1]), side)
    }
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
    /// Matter of its own faces, if not the one that a cut shows.
    pub skin: Option<u32>,
    /// Radius of its upper edges, and of the lips of its holes. On straight solids they bend the light and nothing else.
    pub edge: f64,
    pub lip: f64,
    /// How much its sides lean inwards, per height.
    pub lean: f64,
    /// Where plating meets foil on a cut face: below zero a height, above zero the outer side of a barrel.
    pub seam: f64,
    /// How far the surface or the rim strays, for solids that only the eye sees.
    pub rag: f64,
    /// How far a cut face lies behind the cut, as after an etch that takes one material and leaves the others. Only on
    /// straight solids.
    pub sunk: f64,
    pub sight: Sight,
}
/// Which light meets a solid. Shapes that have to be walked are slow, and light that has bounced off something rough
/// cannot tell them from a simple shape of the same size, which takes their place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum Sight {
    #[default]
    All = 0,
    Eye = 1,
    Bounced = 2,
}
impl Default for Solid {
    fn default() -> Self {
        Self {
            kind: Kind::Box,
            centre: [0.0; 3],
            half: [1.0; 3],
            turn: 0.0,
            holes: [0, 0],
            matter: 0,
            id: 0,
            skin: None,
            edge: 0.0,
            lip: 0.0,
            lean: 0.0,
            seam: 0.0,
            rag: 0.0,
            sunk: 0.0,
            sight: Sight::All,
        }
    }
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
/// What a solid does with a ray that starts inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Within {
    /// Lets it go, and is not there for it.
    Free,
    /// Meets it from within where it leaves.
    Clear,
    /// Meets it at once.
    Shut,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f64,
    pub normal: Vec3,
    /// The normal that light goes by, bent near rounded edges.
    pub shade: Vec3,
    pub solid: u32,
    /// On a face that only exists because of the cut.
    pub cut: bool,
    /// Met from within.
    pub inside: bool,
    /// Which copy, inside a lattice.
    pub cell: Option<[u32; 2]>,
}

impl Hit {
    /// Met where it starts, inside something shut.
    fn at_once(t: f64) -> Self {
        let none = [0.0; 3];
        Self { t, normal: none, shade: none, solid: 0, cut: false, inside: true, cell: None }
    }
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
/// Where a + b t stays below c.
fn under(a: f64, b: f64, c: f64) -> Option<(f64, f64)> {
    let at = (c - a) / b;
    match b {
        b if b > 0.0 => Some((f64::NEG_INFINITY, at)),
        b if b < 0.0 => Some((at, f64::INFINITY)),
        _ => (a <= c).then_some((f64::NEG_INFINITY, f64::INFINITY)),
    }
}
/// The slab between two sides that lean towards each other by `k` per height.
fn wedge([p, z]: [f64; 2], [d, e]: [f64; 2], half: f64, k: f64) -> Option<(f64, f64)> {
    let (a, b) = (under(p + k * z, d + k * e, half)?, under(k * z - p, k * e - d, half)?);
    Some((a.0.max(b.0), a.1.min(b.1)))
}
/// The inside of a cone of radius `r` at height 0 that shrinks by `k` per height, below its tip.
fn cone(p: Vec3, d: Vec3, r: f64, k: f64) -> Option<(f64, f64)> {
    if k == 0.0 {
        return disc([p[0], p[1]], [d[0], d[1]], r);
    }
    // From the point of the ray nearest the middle, so that a far origin costs no digits.
    let near = -dot(p, d) / dot(d, d);
    let q = add(p, scale(d, near));
    let (wide, rate) = (r - k * q[2], -k * d[2]);
    let a = d[0] * d[0] + d[1] * d[1] - rate * rate;
    let b = q[0] * d[0] + q[1] * d[1] - wide * rate;
    let c = q[0] * q[0] + q[1] * q[1] - wide * wide;
    let root = b * b - a * c;
    if a > 0.0 {
        if root < 0.0 {
            return None;
        }
        let w = root.sqrt();
        return Some((near + (-b - w) / a, near + (-b + w) / a));
    }
    // Steeper than the side: it enters once and stays inside down to the base, or the other way round.
    if root < 0.0 || a == 0.0 {
        return (c <= 0.0).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let far = root.sqrt();
    let (one, two) = ((-b - far) / a, (-b + far) / a);
    let (low, high) = (one.min(two), one.max(two));
    Some(if rate > 0.0 { (near + high, f64::INFINITY) } else { (f64::NEG_INFINITY, near + low) })
}
pub(crate) fn unit2(v: [f64; 2]) -> Vec3 {
    let l = v[0].hypot(v[1]);
    if l > 0.0 { [v[0] / l, v[1] / l, 0.0] } else { [1.0, 0.0, 0.0] }
}

impl Solid {
    pub(crate) fn turned(&self, v: Vec3, back: bool) -> Vec3 {
        let (s, c) = self.turn.sin_cos();
        let s = if back { s } else { -s };
        [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]
    }
    /// Entry and exit of the solid without its holes, in the solid's own axes.
    fn outer(&self, p: Vec3, d: Vec3) -> Option<(f64, f64)> {
        let (za, zb) = slab(p[2], d[2], self.half[2])?;
        let (a, b) = match self.kind {
            Kind::Box | Kind::Lattice | Kind::Fillet | Kind::Drape | Kind::Cushion => {
                let more = if self.kind == Kind::Cushion { self.rag + self.seam } else { 0.0 };
                let k = if self.kind == Kind::Box { self.lean } else { 0.0 };
                let (xa, xb) = wedge([p[0], p[2]], [d[0], d[2]], self.half[0] + more, k)?;
                let (ya, yb) = wedge([p[1], p[2]], [d[1], d[2]], self.half[1] + more, k)?;
                (xa.max(ya), xb.min(yb))
            }
            Kind::Rod => cone(p, d, self.half[0], self.lean)?,
            Kind::Track | Kind::Stroke => {
                let mut out: Option<(f64, f64)> = None;
                let mut join = |i: Option<(f64, f64)>| {
                    if let Some((a, b)) = i.filter(|(a, b)| a <= b) {
                        out = Some(out.map_or((a, b), |o| (o.0.min(a), o.1.max(b))));
                    }
                };
                let r = self.half[1] + if self.kind == Kind::Stroke { self.rag } else { 0.0 };
                // Both ends clipped in height first: a leaning end reaches to its tip otherwise.
                let level = |i: Option<(f64, f64)>| i.map(|(a, b)| (a.max(za), b.min(zb)));
                for e in [-1.0, 1.0] {
                    join(level(cone([p[0] - e * self.half[0], p[1], p[2]], d, r, self.lean)));
                }
                let bar = slab(p[0], d[0], self.half[0]).zip(wedge([p[1], p[2]], [d[1], d[2]], r, self.lean));
                join(level(bar.map(|(x, y)| (x.0.max(y.0), x.1.min(y.1)))));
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
            Kind::Ball => {
                let r = dot(q, q).sqrt();
                (self.half[0] - r, scale(q, 1.0 / r))
            }
            _ => self.beside(q),
        };
        if lid.abs() < gap.abs() { up } else { side }
    }
    /// Distance to the nearest side of a straight solid, in its own axes, and the way out through it.
    fn beside(&self, q: Vec3) -> (f64, Vec3) {
        let less = self.lean * q[2];
        let half = match self.kind {
            Kind::Track => [self.half[0], self.half[1] - less],
            _ => [self.half[0] - less, self.half[1] - less],
        };
        let (gap, side) = side_of(half, self.kind, [q[0], q[1]]);
        (gap, scale([side[0], side[1], self.lean], 1.0 / (1.0 + self.lean * self.lean).sqrt()))
    }
    /// The normal that light goes by on one of its own faces, not on a cut: bent towards the next face near an edge.
    fn shaded(&self, at: Vec3, normal: Vec3, mine: &[Hole]) -> Vec3 {
        let straight = matches!(self.kind, Kind::Box | Kind::Rod | Kind::Track);
        if !straight || self.edge <= 0.0 && self.lip <= 0.0 {
            return normal;
        }
        let q = self.turned(sub(at, self.centre), false);
        if normal[2].abs() < 0.9 {
            let (top, bottom) = (self.half[2] - q[2], self.half[2] + q[2]);
            let (far, lid) = if top < bottom { (top, 1.0) } else { (bottom, -1.0) };
            // The wall of a hole looks into it, and the lips of holes are rounded by their own radius.
            let wall = mine.iter().any(|h| {
                let w = [at[0] - h.at[0], at[1] - h.at[1]];
                h.round && (w[0].hypot(w[1]) - h.half[0]).abs() < 1e-9
            });
            // Only upper edges are round: what lies below grows out of the next solid.
            let edge = if wall {
                self.lip
            } else if lid > 0.0 {
                self.edge
            } else {
                0.0
            };
            return Self { edge, ..*self }.bend(normal, [0.0, 0.0, lid], far);
        }
        for h in mine.iter().filter(|h| h.round) {
            let w = [at[0] - h.at[0], at[1] - h.at[1]];
            let far = w[0].hypot(w[1]) - h.half[0];
            if far < self.lip {
                return Self { edge: self.lip, ..*self }.bend(normal, unit2([-w[0], -w[1]]), far);
            }
        }
        if normal[2] < 0.0 {
            return normal;
        }
        let (far, side) = self.beside(q);
        self.bend(normal, self.turned(side, true), far)
    }
    /// First meeting with a solid that has no formula: from opening to opening, walking in between.
    fn stroll(
        &self,
        ray: &Ray,
        holes: &[Hole],
        clips: &[Clip],
        least: f64,
        within: Within,
        relief: Option<&Relief>,
    ) -> Option<Hit> {
        const CLOSE: f64 = 1e-11;
        let p = self.turned(sub(ray.from, self.centre), false);
        let d = self.turned(ray.along, false);
        let (mut t, mut end) = self.outer(p, d)?;
        let mut face: Option<(Vec3, bool)> = None;
        for c in clips {
            let (gap, rate) = (dot(sub(ray.from, c.at), c.normal), dot(ray.along, c.normal));
            let cross = -gap / rate;
            if rate < 0.0 {
                // A side of the solid may lie in the cut. Then it is the cut that shows.
                if cross > t - SLIVER * (1.0 + t.abs()) {
                    (t, face) = (cross.max(t), Some((c.normal, true)));
                }
            } else if rate > 0.0 {
                end = end.min(cross);
            } else if gap > 0.0 {
                return None;
            }
        }
        let mut buried = t < least;
        if buried {
            t = least;
            face = None;
        }
        if end - t <= SLIVER * (1.0 + t.abs()) {
            return None;
        }
        let mine = if self.kind == Kind::Drape {
            &holes[self.holes[0] as usize..(self.holes[0] + self.holes[1]) as usize]
        } else {
            &[]
        };
        let small = 1e-12 * (1.0 + t.abs());
        loop {
            // Out of every opening that the ray is in.
            while let Some((h, b)) = mine.iter().find_map(|h| {
                h.through(ray).filter(|(a, b)| *a <= t + small && *b > t + small).map(|(_, b)| (h, b))
            }) {
                if b >= end - small {
                    return None;
                }
                (t, face, buried) = (b, Some((h.wall(ray, b), false)), false);
            }
            let at = ray.at(t);
            let hit = |t: f64, normal: Vec3, shade: Vec3, cut: bool| {
                Some(Hit { t, normal, shade, solid: 0, cut, inside: false, cell: None })
            };
            if self.gap(at, holes, relief) < CLOSE {
                if buried {
                    return (within == Within::Shut).then(|| Hit::at_once(t));
                }
                let up = self.slope(at, holes, relief);
                // Met well below its own surface: through the side of its block.
                if self.kind == Kind::Drape && face.is_none() && self.gap(at, holes, relief) < -CLOSE {
                    let n = self.turned(self.outward([0, 1, 2].map(|k| p[k] + d[k] * t)), true);
                    return hit(t, n, n, false);
                }
                return match face {
                    Some((n, true)) => hit(t, n, n, true),
                    // The lip of an opening: how far below the surface the wall was met.
                    Some((n, false)) => {
                        let far = -self.gap(at, holes, relief);
                        hit(t, n, Self { edge: self.lip, ..*self }.bend(n, up, far), false)
                    }
                    None => hit(t, up, up, false),
                };
            }
            let next = mine.iter().filter_map(|h| h.through(ray)).filter(|(a, b)| *a > t + small && b > a);
            let stop = next.fold(end, |m, (a, _)| m.min(a));
            if let Some(t) = walk(self, ray, holes, relief, (t, stop)) {
                let at = ray.at(t);
                let up = self.slope(at, holes, relief);
                let mut shade = up;
                for h in mine {
                    let (far, side) = h.beside([at[0], at[1]]);
                    if far < self.lip {
                        shade = Self { edge: self.lip, ..*self }.bend(up, side, far);
                    }
                }
                return hit(t, up, shade, false);
            }
            if stop >= end {
                return None;
            }
            (t, face, buried) = (stop, None, false);
        }
    }
    /// First meeting beyond `least`. Solids that let light through can also be met from within.
    #[allow(clippy::too_many_arguments)]
    pub fn meet(
        &self,
        ray: &Ray,
        holes: &[Hole],
        clips: &[Clip],
        least: f64,
        within: Within,
        relief: Option<&Relief>,
    ) -> Option<Hit> {
        if self.kind.walked() {
            return self.stroll(ray, holes, clips, least, within, relief);
        }
        let p = self.turned(sub(ray.from, self.centre), false);
        let d = self.turned(ray.along, false);
        let (enter, leave) = self.outer(p, d)?;
        let (mut t, mut end) = (enter, leave);
        let mut face: Option<Vec3> = None;
        for c in clips {
            let rate = dot(ray.along, c.normal);
            let gap = dot(sub(ray.from, c.at), c.normal) + self.sunk;
            let cross = -gap / rate;
            if rate < 0.0 {
                // A side of the solid may lie in the cut. Then it is the cut that shows.
                if cross > t - SLIVER * (1.0 + t.abs()) {
                    (t, face) = (cross.max(t), Some(c.normal));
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
        let through = |h: &Hole| h.through(ray);
        let wall = |h: &Hole, t: f64| h.wall(ray, t);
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
            match within {
                Within::Free => return None,
                Within::Shut => return Some(Hit::at_once(least)),
                Within::Clear => {}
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
            return Some(Hit { t, normal, shade: normal, solid: 0, cut: false, inside: true, cell: None });
        }
        let normal =
            face.unwrap_or_else(|| self.turned(self.outward([0, 1, 2].map(|k| p[k] + d[k] * t)), true));
        let shade = if cut { normal } else { self.shaded(ray.at(t), normal, mine) };
        Some(Hit { t, normal, shade, solid: 0, cut, inside: false, cell: None })
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (s, c) = self.turn.sin_cos();
        let (s, c) = (s.abs(), c.abs());
        let more = self.lean.abs() * self.half[2];
        let r = match self.kind {
            Kind::Rod | Kind::Ball => [self.half[0] + more; 2],
            Kind::Track | Kind::Stroke => {
                let r = self.half[1] + self.rag + if self.kind == Kind::Track { more } else { 0.0 };
                [c * self.half[0] + r, s * self.half[0] + r]
            }
            _ => {
                let more = match self.kind {
                    Kind::Cushion => self.rag + self.seam,
                    Kind::Box => more,
                    _ => 0.0,
                };
                let half = [self.half[0] + more, self.half[1] + more];
                [c * half[0] + s * half[1], s * half[0] + c * half[1]]
            }
        };
        let r = [r[0], r[1], self.half[2]];
        (sub(self.centre, r), add(self.centre, r))
    }
    /// Volume in cubic metres, holes and rounded edges left out of account. What only the eye sees has none.
    pub fn volume(&self) -> f64 {
        use std::f64::consts::PI;
        let [a, b, h] = self.half;
        match self.kind {
            Kind::Box | Kind::Lattice => 8.0 * a * b * h,
            Kind::Rod => 2.0 * PI * a * a * h,
            Kind::Track => (4.0 * a * b + PI * b * b) * 2.0 * h,
            Kind::Ball => 2.0 * PI * (a * a * h - h * h * h / 3.0),
            Kind::Cushion | Kind::Stroke | Kind::Fillet | Kind::Drape => 0.0,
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
        (me, frame): (u32, &Solid),
        solids: &[Solid],
        holes: &[Hole],
        clips: &[Clip],
        (from, to): (f64, f64),
        least: f64,
        within: &impl Fn(u32) -> Within,
    ) -> Option<Hit> {
        if self.parts[1] == 0 {
            // Nothing in the cells to be seen: the box is solid, and only tells which cell a place belongs to.
            return frame
                .meet(ray, holes, clips, least, within(frame.matter), None)
                .filter(|h| h.t <= to)
                .map(|h| {
                    let at = ray.at(h.t);
                    let cell = [0, 1].map(|k| {
                        let c = ((at[k] - self.low[k]) / self.pitch[k]).floor();
                        c.clamp(0.0, self.count[k] as f64 - 1.0) as u32
                    });
                    Hit { solid: me, cell: Some(cell), ..h }
                });
        }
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
                if let Some(h) = s.meet(ray, holes, clips, least, within(s.matter), None)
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
#[derive(Clone, Debug, PartialEq)]
pub struct Bvh {
    pub nodes: Vec<Node>,
    /// First nodes of three trees, by `Sight`: what every light meets, what only the eye does, what only light that
    /// has bounced does. `u32::MAX`: there is no such solid.
    pub roots: [u32; 3],
}
impl Default for Bvh {
    fn default() -> Self {
        Self { nodes: vec![], roots: [u32::MAX; 3] }
    }
}
/// The box around some solids.
fn reach(solids: &[Solid]) -> (Vec3, Vec3) {
    solids.iter().map(Solid::bounds).fold(([f64::MAX; 3], [f64::MIN; 3]), |m, b| {
        ([0, 1, 2].map(|k| m.0[k].min(b.0[k])), [0, 1, 2].map(|k| m.1[k].max(b.1[k])))
    })
}
impl Bvh {
    const LEAF: usize = 2;
    /// Reorders the solids so that every leaf is a run of them.
    pub fn build(solids: &mut [Solid]) -> Self {
        let mut me = Self::default();
        solids.sort_by_key(|s| s.sight as u32);
        let mut first = 0;
        for all in solids.chunk_by_mut(|a, b| a.sight == b.sight) {
            me.roots[all[0].sight as usize] = me.nodes.len() as u32;
            // As if all of it were as tall as it is wide. The cost below counts on rays from far away, which meet a wide
            // thin box from above whatever is in it, so layers would not be parted before the boxes are as narrow as the
            // layers are thin. Most rays here set out from between the layers.
            let (low, high) = reach(all);
            let scale = [0, 1, 2].map(|k| if high[k] > low[k] { 1.0 / (high[k] - low[k]) } else { 0.0 });
            me.split(all, first, scale);
            first += all.len();
        }
        me
    }
    fn split(&mut self, solids: &mut [Solid], first: usize, scale: Vec3) {
        let (min, max) = reach(solids);
        let here = self.nodes.len();
        self.nodes.push(Node { min, max, next: first as u32, count: solids.len() as u32 });
        if solids.len() <= Self::LEAF {
            return;
        }
        let half = |b: (Vec3, Vec3)| {
            let e = [0, 1, 2].map(|k| (b.1[k] - b.0[k]) * scale[k]);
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
        self.split(left, first, scale);
        self.nodes[here].next = self.nodes.len() as u32;
        self.nodes[here].count = 0;
        self.split(right, first + cut, scale);
    }
    /// The nearest solid between `least` and `most`, looking through those made of `without`. `light`: which light
    /// this is; below a film (`Sight::All`) everything is plain.
    #[allow(clippy::too_many_arguments)]
    pub fn nearest(
        &self,
        ray: &Ray,
        solids: &[Solid],
        holes: &[Hole],
        lattices: &[Lattice],
        clips: &[Clip],
        (least, most): (f64, f64),
        within: impl Fn(u32) -> Within,
        relief: Option<&Relief>,
        (without, light): (Option<u32>, Sight),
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
        let own = (light != Sight::All).then_some(self.roots[light as usize]);
        for k in own.into_iter().chain([self.roots[0]]) {
            if let Some(t) = self.nodes.get(k as usize).and_then(|n| crosses(n, far)) {
                stack[top] = (k, t);
                top += 1;
            }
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
                if without == Some(s.matter) {
                    continue;
                }
                if s.kind == Kind::Lattice {
                    let l = &lattices[s.holes[0] as usize];
                    let ends = (start, (far + SLIVER * (1.0 + far.abs())).min(stop));
                    if let Some(h) = l.meet(ray, (i, s), solids, holes, clips, ends, least, &within)
                        && h.t < most
                        && wins(solids, h.t, h.solid, &best)
                    {
                        far = h.t;
                        best = Some(h);
                    }
                } else if let Some(h) = s.meet(ray, holes, clips, least, within(s.matter), relief)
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
