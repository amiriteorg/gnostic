//! The form of something that melts. It has no formula any more: a grid of cubes in the directions of the room knows how
//! far each place is from the surface. How it changes is worked out on the card, in `gpu/flow.wgsl`; this is the copy that
//! the processor uses to point at things and to find out what lies close together.
use crate::{
    bath::Bath,
    heat::{Cell, Grid, Patch},
    shape::{Meet, Solid},
    thaw::thaws,
    vec::*,
    world::{Body, World, lowest},
};
use gnostic_matter::Liquid;
use std::f64::consts::PI;

/// The angles inside a melt at which its surface meets what it lies on, in degrees: while its edge draws back, and while it
/// creeps on. In between the edge clings to its place, as it does on everything that is not perfectly smooth. Molten metals
/// do not wet stone, soot or oxide: 110 to 160 degrees were measured, depending on metal, ground and gas. How far the two
/// lie apart was hardly ever measured; these are chosen. The same as in `gpu/solid.wgsl`.
pub const MEETS: [f64; 2] = [115.0, 140.0];
/// Farther from the surface than this, in cubes, nobody needs to know how far.
const FAR: f64 = 7.5;

/// Where a melt may go: a box of cubes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basin {
    pub lo: V,
    /// Metres from cube to cube.
    pub step: f64,
    pub n: [usize; 3],
    /// Whether its lowest layer stands on the bench.
    pub floor: bool,
    /// What holds all of it, like a cup.
    pub cup: Option<usize>,
}
/// What stands all around a body, higher than all of it would reach as a liquid.
struct Cup {
    body: usize,
    /// How far from its middle that body can get at most.
    far: f64,
}
/// Cubes for what lies in a cup, and the cup.
const IN_CUPS: f64 = 110_000.0;
/// As many cubes deep as anything is said to lie in something else.
const FAR_IN: f32 = 9.0;
/// Number of the side of a [`Patch`] where a melt meets another body.
pub const WALL: usize = 1;
/// Room for splashes above a level, in metres: four fifths of how far things fall into it, but at least and at most this much.
const SPLASH: [f64; 2] = [0.015, 0.045];
/// Middle of a body's box in the room, and how far that reaches to every side.
fn span(b: &Body) -> [V; 2] {
    extent(&b.part.solid, &b.pose)
}
fn extent(s: &Solid, pose: &Pose) -> [V; 2] {
    let half = mul(sub(s.hi, s.lo), 0.5);
    let wide = [0, 1, 2].map(|k| (0..3).map(|a| (half[a] * pose.axes[a][k]).abs()).sum());
    [pose.outer(mul(add(s.lo, s.hi), 0.5)), wide]
}
/// How high a body's lowest point is.
fn from(b: &Body) -> f64 {
    b.pose.at[2] + lowest(&b.part.solid, &b.pose)
}
/// Metres to a body from a place in all directions of the level, if it stands all around that.
fn around(c: &Body, [x, y, z]: V) -> Option<[f64; 24]> {
    let mut far = [0.0; 24];
    for (k, far) in far.iter_mut().enumerate() {
        let a = 2.0 * PI * k as f64 / 24.0;
        let (o, d) = (c.pose.inner([x, y, z]), c.pose.inner_way([a.cos(), a.sin(), 0.0]));
        *far = c.part.solid.meet(o, d, 0.0, false).filter(|m| dot(m.normal, d) < 0.0)?.t;
    }
    Some(far)
}
fn farthest(all: [f64; 24]) -> f64 {
    all.into_iter().fold(0.0, f64::max)
}
fn within(w: &World, b: &Body, volume: f64) -> Option<Cup> {
    let s = &b.part.solid;
    let [mid, _] = span(b);
    let low = from(b);
    let all = w.bodies.iter().enumerate();
    all.filter(|(_, c)| !std::ptr::eq(*c, b) && !c.ghost && c.blob.is_none()).find_map(|(body, c)| {
        let far = |z: f64| around(c, [mid[0], mid[1], z]).map(farthest);
        let foot = far(low + 0.3 * (s.hi[2] - s.lo[2]).min(1e-2))?;
        // What still has to melt is a little higher, and so is water that creeps up the wall.
        let more = if b.part.material.melts().is_some_and(|t| b.kelvin > t) { 1.0 } else { 1.15 };
        let top = far(low + more * volume / (PI * foot * foot) + 2e-3)?;
        Some(Cup { body, far: foot.max(top) })
    })
}
impl Basin {
    /// Room for a body and for the puddle that it may become, in about `fine` cubes for the body itself. `None` if it is too
    /// thin for cubes that are few enough.
    pub fn around(w: &World, b: &Body, liquid: &Liquid, fine: f64) -> Option<Self> {
        const MOST: usize = 230_000;
        let s = &b.part.solid;
        let [volume, area] = s.size();
        let [mid, wide] = span(b);
        // A sheet is this thick, a ball more than twice as much.
        let thin = 2.0 * volume / area;
        let floor = !w.bare;
        // Until its own weight flattens it, a puddle grows like a ball, then only sideways.
        let ball = (0.75 * volume / PI).cbrt();
        let rise = 2.0 * (meets(b)[1].to_radians() / 2.0).sin();
        let high = if w.gravity > 0.0 {
            (rise * (liquid.tension / (liquid.density * w.gravity)).sqrt()).min(2.0 * ball)
        } else {
            2.0 * ball
        };
        // Half as wide again, for what is still solid in it and for a melt that comes out on one side.
        let puddle = 1.4 * (1.15 * volume / (PI * high)).sqrt().max(ball);
        let drop = (mid[2] - wide[2]).max(0.0);
        let mut puddle =
            if floor && w.gravity > 0.0 { puddle * (1.0 + (drop / ball).min(2.0) * 0.4) } else { 1.2 * ball };
        let mut step = (volume / fine).cbrt().min(0.45 * thin);
        // In something like a cup it cannot run away, and there it is best to know its surface and its wall well.
        let cup = within(w, b, volume).filter(|_| floor && w.gravity > 0.0);
        let mut high = mid[2] + wide[2];
        if let Some(c) = &cup {
            puddle = c.far;
            // What falls into it makes it rise and splash.
            let more: f64 = (0..w.bodies.len())
                .filter(|j| swims(w, b, c.body, *j) && len(span(&w.bodies[*j])[1]) < 2.0 * c.far)
                .map(|j| w.bodies[j].part.solid.size()[0])
                .sum();
            if more > 0.0 {
                let level = from(b) + (volume + more) / (PI * c.far * c.far);
                let falls = (0..w.bodies.len())
                    .filter(|j| swims(w, b, c.body, *j))
                    .map(|j| from(&w.bodies[j]) - level)
                    .fold(0.0, f64::max);
                high = high.max(level + (0.8 * falls).clamp(SPLASH[0], SPLASH[1]));
            }
            let room = 4.0 * (c.far + 3.0 * step).powi(2) * (high + 4.0 * step);
            step = step.min((room / IN_CUPS).cbrt());
        }
        loop {
            // Whatever it stands on begins where a layer of cubes begins.
            if floor && drop > step {
                step = drop / (drop / step).round();
            }
            let even = |v: f64, by: usize| ((v / step).ceil() as usize).next_multiple_of(by);
            let n = if floor {
                [
                    even(2.0 * puddle.max(wide[0]) + 7.0 * step, 8),
                    even(2.0 * puddle.max(wide[1]) + 7.0 * step, 8),
                    even(high + 4.0 * step, 4),
                ]
            } else {
                [0, 1, 2].map(|k| even(2.0 * puddle.max(wide[k]) + 8.0 * step, 8))
            };
            if n.iter().product::<usize>() <= MOST {
                let size = n.map(|n| 0.5 * n as f64 * step);
                let lo = [mid[0] - size[0], mid[1] - size[1], if floor { 0.0 } else { mid[2] - size[2] }];
                return Some(Self { lo, step, n, floor, cup: cup.map(|c| c.body) });
            }
            step *= 1.08;
            if step > 0.62 * thin {
                return None;
            }
        }
    }
    pub fn cubes(&self) -> usize {
        self.n.iter().product()
    }
    pub fn place(&self, c: usize) -> [usize; 3] {
        [c % self.n[0], c / self.n[0] % self.n[1], c / (self.n[0] * self.n[1])]
    }
    pub fn middle(&self, c: usize) -> V {
        let p = self.place(c);
        [0, 1, 2].map(|k| self.lo[k] + (p[k] as f64 + 0.5) * self.step)
    }
    /// What a melt stands on or in, or may run against. Whatever begins higher up than the body itself lies on it, and has
    /// nothing to hold it once that has melted; unless both are in a cup.
    pub fn holders(&self, w: &World, me: usize) -> Vec<usize> {
        let least = from(&w.bodies[me]) + 0.5 * self.step;
        (0..w.bodies.len())
            .filter(|j| {
                *j != me
                    && !w.bodies[*j].ghost
                    && (self.cup.is_some() || from(&w.bodies[*j]) <= least)
                    && !self.swims(w, me, *j)
                    && self.near(&w.bodies[*j], 0.0)
            })
            .collect()
    }
    /// Whether a body may move about in what is held here: see [`swims`].
    pub fn swims(&self, w: &World, me: usize, j: usize) -> bool {
        self.cup.is_some_and(|c| swims(w, &w.bodies[me], c, j))
    }
    /// Whether a body reaches into the box, or comes this close to it.
    pub fn near(&self, b: &Body, close: f64) -> bool {
        let [mid, wide] = span(b);
        (0..3).all(|k| {
            let far = wide[k] + close;
            mid[k] + far > self.lo[k] && mid[k] - far < self.lo[k] + self.n[k] as f64 * self.step
        })
    }
    /// The liquid in the cup as those know it that fall into it, so many m³ of it.
    pub fn bath(&self, w: &World, me: usize, liquid: Liquid, volume: f64) -> Option<Bath> {
        let (b, cup) = (&w.bodies[me], &w.bodies[self.cup?]);
        let ([mid, _], [at, wide]) = (span(b), span(cup));
        let (low, rim) = (from(b), at[2] + wide[2]);
        let far = |z: f64| around(cup, [mid[0], mid[1], z.clamp(low + 1e-5, rim - 1e-5)]);
        let most = [0.05, 0.5, 1.0].map(|k| far(low + k * (rim - low)).map_or(0.0, farthest));
        // An open side ends it below the rim.
        let area = |z: f64| far(z).map_or(0.0, |r| PI * r.iter().map(|r| r * r).sum::<f64>() / 24.0);
        Some(Bath::within(
            me,
            liquid,
            volume,
            [mid[0], mid[1]],
            most[0].max(most[1]).max(most[2]),
            [low, rim],
            area,
        ))
    }
    /// How deep every cube's middle lies in some other body that stays where it is, in cubes; less than zero outside.
    pub fn walls(&self, w: &World, me: usize) -> Vec<f32> {
        let mut out = vec![-FAR_IN; self.cubes()];
        for b in self.holders(w, me).into_iter().map(|j| &w.bodies[j]) {
            match &b.blob {
                Some(o) => self.deepen(&mut out, span(b), |p| -o.away(p)),
                None => {
                    self.deepen(&mut out, span(b), |p| -away(&b.part.solid, b.pose.inner(p), |_, _| false))
                }
            }
        }
        self.close(&mut out, w, me);
        let unseen = self.go_on(&mut out, w, me);
        self.thicken(&mut out, w, me);
        // As deep as this nothing clings to it.
        out.iter_mut().zip(unseen).filter(|(v, unseen)| *unseen && **v > 0.0).for_each(|(v, _)| *v = FAR_IN);
        out
    }
    /// Hears how many metres deep the cubes in and around this box lie in something.
    fn deepen(&self, walls: &mut [f32], [mid, wide]: [V; 2], deep: impl Fn(V) -> f64) {
        let range = [0, 1, 2].map(|k| {
            let x = |v: f64| ((v - self.lo[k]) / self.step).clamp(0.0, self.n[k] as f64) as usize;
            let far = wide[k] + 4.0 * self.step;
            x(mid[k] - far)..x(mid[k] + far)
        });
        for k in range[2].clone() {
            for j in range[1].clone() {
                for i in range[0].clone() {
                    let c = i + self.n[0] * (j + self.n[1] * k);
                    walls[c] = walls[c].max((deep(self.middle(c)) / self.step) as f32);
                }
            }
        }
    }
    /// A wall thinner than a cube may lie between two middles, and nothing would hold the melt there. Then the cube behind
    /// it becomes a wall.
    fn close(&self, walls: &mut [f32], w: &World, me: usize) {
        let own = &w.bodies[me];
        let by = [1, self.n[0], self.n[0] * self.n[1]];
        for b in self.holders(w, me).into_iter().map(|j| &w.bodies[j]).filter(|b| b.blob.is_none()) {
            for c in 0..walls.len() {
                // Only next to a surface, and the middle of a cube beside one is less than a cube away from it.
                if walls[c] > 0.0 || walls[c] < -1.0 {
                    continue;
                }
                let (p, at) = (self.middle(c), self.place(c));
                for k in (0..3).filter(|k| at[*k] + 1 < self.n[*k]) {
                    let o = c + by[k];
                    if walls[o] > 0.0 || walls[c] > 0.0 {
                        continue;
                    }
                    let way = [0, 1, 2].map(|a| if a == k { 1.0 } else { 0.0 });
                    let hit = b.part.solid.meet(b.pose.inner(p), b.pose.inner_way(way), 0.0, false);
                    if hit.is_some_and(|m| m.t < self.step) {
                        let far =
                            |c: usize| away(&own.part.solid, own.pose.inner(self.middle(c)), |_, _| false);
                        walls[if far(o) > far(c) { o } else { c }] = 0.05;
                    }
                }
            }
        }
    }
    /// Above its rim a cup goes on unseen, so that a splash falls back into it. Tells where nothing real is in the way there.
    fn go_on(&self, walls: &mut [f32], w: &World, me: usize) -> Vec<bool> {
        let mut unseen = vec![false; walls.len()];
        let Some(cup) = self.cup else { return unseen };
        let ([mid, wide], layer, b) = (span(&w.bodies[cup]), self.n[0] * self.n[1], &w.bodies[me]);
        let first = ((mid[2] + wide[2] - self.lo[2]) / self.step - 0.5).ceil().max(1.0) as usize;
        for c in first * layer..walls.len() {
            unseen[c] = walls[c] <= 0.0;
            let own = || away(&b.part.solid, b.pose.inner(self.middle(c)), |_, _| false) < 0.0;
            if walls[c - layer] > walls[c] && !own() {
                walls[c] = walls[c - layer];
            }
        }
        unseen
    }
    /// Into a wall the surface of the melt goes on as it comes to it, however thin the wall is. So the depth has to grow on
    /// through it, measured from the side where the melt is: also behind the wall, in whatever the melt could only reach by
    /// a detour.
    fn thicken(&self, walls: &mut [f32], w: &World, me: usize) {
        const DETOUR: u32 = 6;
        const FAR: isize = 4;
        let wall: Vec<bool> = walls.iter().map(|v| *v > 0.0).collect();
        if !wall.contains(&true) {
            return;
        }
        let b = &w.bodies[me];
        let from: Vec<usize> = (0..walls.len())
            .filter(|c| !wall[*c] && away(&b.part.solid, b.pose.inner(self.middle(*c)), |_, _| false) < 0.0)
            .collect();
        // Cubes from the body, straight through everything or around the walls.
        let way = |through: bool| {
            let mut far = vec![u32::MAX; wall.len()];
            from.iter().for_each(|c| far[*c] = 0);
            let mut next = std::collections::VecDeque::from(from.clone());
            while let Some(c) = next.pop_front() {
                for o in self.beside(c) {
                    if far[o] == u32::MAX && (through || !wall[o]) {
                        far[o] = far[c] + 1;
                        next.push_back(o);
                    }
                }
            }
            far
        };
        let (straight, around) = (way(true), way(false));
        let behind: Vec<bool> =
            (0..wall.len()).map(|c| !wall[c] && around[c] > straight[c].saturating_add(DETOUR)).collect();
        // Places that the melt can reach next to a wall, and how far they are from it.
        let mut deep = vec![f32::MAX; wall.len()];
        for c in (0..wall.len()).filter(|c| !wall[*c] && !behind[*c] && self.beside(*c).any(|o| wall[o])) {
            let p = self.place(c).map(|v| v as isize);
            for i in 0..(2 * FAR + 1).pow(3) {
                let n = 2 * FAR + 1;
                let d = [i % n - FAR, i / n % n - FAR, i / (n * n) - FAR];
                let q = [0, 1, 2].map(|k| p[k] + d[k]);
                if (0..3).any(|k| q[k] < 0 || q[k] >= self.n[k] as isize) {
                    continue;
                }
                let o = q[0] as usize + self.n[0] * (q[1] as usize + self.n[1] * q[2] as usize);
                if wall[o] || behind[o] {
                    let far = (d.iter().map(|v| v * v).sum::<isize>() as f32).sqrt();
                    deep[o] = deep[o].min(far + walls[c]);
                }
            }
        }
        for c in (0..wall.len()).filter(|c| wall[*c] || behind[*c]) {
            // Close to the melt's side the wall itself knows better.
            if deep[c] > walls[c] + 0.4 {
                walls[c] = deep[c].min(FAR_IN);
            }
        }
    }
    /// The cubes that share a side with this one.
    fn beside(&self, c: usize) -> impl Iterator<Item = usize> + use<> {
        let (p, n) = (self.place(c), self.n);
        let by = [1, n[0], n[0] * n[1]];
        (0..3)
            .flat_map(move |k| [(p[k] > 0).then(|| c - by[k]), (p[k] + 1 < n[k]).then(|| c + by[k])])
            .flatten()
    }
}
/// Metres to the surface of a solid, less than zero inside; right close to the surface, and never less than the truth by
/// much farther out. Sides for which `free` says so do not count.
fn away(s: &Solid, p: V, free: impl Fn(V, V) -> bool) -> f64 {
    let far = |q: &crate::shape::Side| {
        let g = q.gradient(p);
        let v = q.value(p) / len(g).max(0.3);
        match q.tip.map(|(tip, way)| (sub(p, tip), way)) {
            // Behind the tip of a cone.
            Some((d, way)) if dot(d, way) < 0.0 => (v.max(len(d)), g),
            _ => (v, g),
        }
    };
    let mut most = f64::MIN;
    for q in &s.keep {
        let (v, g) = far(q);
        // Only a side that `p` lies behind can rest on something.
        if q.curved() || v > 0.0 || !free(p, mul(g, -v / len(g))) {
            most = most.max(v);
        }
    }
    for c in &s.cut {
        let inside = c.iter().map(|q| far(q).0).fold(f64::MIN, f64::max);
        most = most.max(-inside);
    }
    most
}

/// By how much a body has to be thicker than it is, so that a melt in cubes of this size finds no way through it.
pub fn thicker(s: &Solid, step: f64) -> f64 {
    let [volume, area] = s.size();
    (0.6 * step - volume / area).max(0.0)
}
/// Whether body `j` may move about in the melt `b` that cup `c` holds. That has to wet things and be liquid from the start,
/// nothing may hold the body unless it melts away in there, and the cup must not stand on it.
fn swims(w: &World, b: &Body, c: usize, j: usize) -> bool {
    let (m, o) = (b.part.material, &w.bodies[j]);
    m.wets().is_some()
        && m.melts().is_some_and(|t| b.kelvin > t)
        && c != j
        && !std::ptr::eq(o, b)
        && (!o.fixed || thaws(o, m))
        && !o.ghost
        && o.blob.is_none()
        && from(o) > from(&w.bodies[c]) - 1e-4
}

/// A face of one of its cubes behind which another body begins.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub cell: usize,
    /// Where the other begins, and the direction to there.
    pub at: V,
    pub out: V,
    /// m² of the other's surface that this face stands for.
    pub area: f64,
    /// Metres from there to the middle of the cube.
    pub way: f64,
}
/// The form itself.
#[derive(Clone, Debug)]
pub struct Blob {
    pub basin: Basin,
    /// Cubes to the surface from the middle of every cube, less than zero inside.
    pub phi: Vec<f32>,
    /// Where the surface is less than a cube away. That cannot be seen from `phi` beside a wall, into which it goes on.
    open: Vec<bool>,
    /// How deep every cube lies in something else; and in what always stays where it is, if anything moves about in it.
    pub walls: Vec<f32>,
    still: Vec<f32>,
    /// A box around what is inside.
    pub low: V,
    pub high: V,
    /// Counts how often it changed.
    pub version: u32,
    /// Cosines of the angles at which its surface meets what it lies on: while its edge draws back, and while it creeps on.
    pub lean: [f64; 2],
    /// Metres of liquid under what is still solid and melts from below, from `share::squeezed`, or 0.
    pub film: f64,
}
/// Which cubes lie less than one cube deep.
fn near(phi: &[f32]) -> Vec<bool> {
    phi.iter().map(|v| *v > -1.0).collect()
}
/// The angles of what a body becomes when it melts.
fn meets(b: &Body) -> [f64; 2] {
    b.part.material.wets().unwrap_or(MEETS)
}
impl Blob {
    /// A body as it is, on a grid.
    pub fn cast(w: &World, me: usize, basin: Basin) -> Self {
        let b = &w.bodies[me];
        let walls = basin.walls(w, me);
        let h = basin.step;
        let deep = |p: V| {
            let x = [0, 1, 2].map(|k| ((p[k] - basin.lo[k]) / h).floor());
            if basin.floor && x[2] < 0.0 {
                return true;
            }
            if (0..3).any(|k| x[k] < 0.0 || x[k] >= basin.n[k] as f64) {
                return false;
            }
            let x = x.map(|v| v as usize);
            walls[x[0] + basin.n[0] * (x[1] + basin.n[1] * x[2])] > 0.0
        };
        // Where it stands on something, no surface runs between the two.
        let stands = |p: V, to: V| {
            let q = b.pose.outer(mad(p, to, 1.0));
            let down = b.pose.outer_way(to);
            down[2] < -0.9 * len(down) && deep(mad(q, [0.0, 0.0, -1.0], 0.5 * h))
        };
        let mut phi: Vec<f32> = (0..basin.cubes())
            .map(|c| {
                let v = away(&b.part.solid, b.pose.inner(basin.middle(c)), stands) / h;
                v.clamp(-1e3, FAR) as f32
            })
            .collect();
        spread(&mut phi, basin.n);
        let lean = meets(b).map(|a| a.to_radians().cos());
        let open = near(&phi);
        let mut me = Self {
            basin,
            phi,
            open,
            walls,
            still: vec![],
            low: [0.0; 3],
            high: [0.0; 3],
            version: 0,
            lean,
            film: 0.0,
        };
        me.bound();
        me
    }
    /// Where it touches a solid that is at `pose` now. `grid` is [`Self::grid`].
    pub fn touches(&self, grid: &Grid, s: &Solid, pose: &Pose) -> Vec<Touch> {
        let b = &self.basin;
        let h = b.step;
        let thick = thicker(s, h);
        let deep = |p: V| (thick - away(s, pose.inner(p), |_, _| false)) / h;
        let [mid, wide] = extent(s, pose);
        // What goes around all of it stays where it is, and its walls are known.
        if (0..2).all(|k| 2.0 * wide[k] > (b.n[k] as f64 - 8.0) * h) {
            let all = grid.skin.iter().filter(|p| p.side == WALL);
            let own = all.filter(|p| deep(mad(b.middle(p.cell), p.out, h)) > 0.0);
            let way = |c: usize| (-self.walls[c] as f64).clamp(0.1, 1.0) * h;
            return own
                .map(|p| Touch { cell: p.cell, at: p.at, out: p.out, area: p.area, way: way(p.cell) })
                .collect();
        }
        let ends = [0, 1, 2].map(|k| {
            let [a, b] = [-1.0, 1.0].map(|s| (mid[k] + s * (wide[k] + thick) - b.lo[k]) / h);
            [
                (a.floor() as i64 - 2).clamp(0, self.basin.n[k] as i64) as usize,
                (b.ceil() as i64 + 2).clamp(0, self.basin.n[k] as i64) as usize,
            ]
        });
        let n = ends.map(|[a, b]| b - a);
        let place = |i: usize| [i % n[0], i / n[0] % n[1], i / (n[0] * n[1])];
        let stride = [1, n[0], n[0] * n[1]];
        let cube = |p: [usize; 3]| {
            let p = [0, 1, 2].map(|k| p[k] + ends[k][0]);
            p[0] + b.n[0] * (p[1] + b.n[1] * p[2])
        };
        let all: Vec<f64> = (0..n.iter().product()).map(|i| deep(b.middle(cube(place(i))))).collect();
        let still = if self.still.is_empty() { &self.walls } else { &self.still };
        let mut out = vec![];
        for (i, own) in all.iter().enumerate().filter(|a| *a.1 <= 0.0 && *a.1 > -2.0) {
            let p = place(i);
            let c = cube(p);
            if self.phi[c] >= 0.0 || still[c] > 0.0 {
                continue;
            }
            let beside = |k: usize, up: bool| {
                if up {
                    (p[k] + 1 < n[k]).then(|| all[i + stride[k]])
                } else {
                    (p[k] > 0).then(|| all[i - stride[k]])
                }
            };
            let steep = [0, 1, 2].map(|k| beside(k, true).unwrap_or(*own) - beside(k, false).unwrap_or(*own));
            let part = steep.map(|v| if len(steep) < 0.2 { 1.0 } else { v.abs() / len(steep) });
            for (k, up) in (0..6).map(|i| (i / 2, i % 2 == 1)) {
                let Some(next) = beside(k, up).filter(|d| *d > 0.0) else { continue };
                let mut way = [0.0; 3];
                way[k] = if up { 1.0 } else { -1.0 };
                // What was under it a moment ago has no heat yet.
                let Some(cell) = grid.near(b.middle(c)) else { continue };
                let to = (-own / (next - own).max(1e-3)).clamp(0.0, 1.0);
                out.push(Touch {
                    cell,
                    at: mad(b.middle(c), way, to * h),
                    out: way,
                    area: part[k] * h * h,
                    way: (-own).clamp(0.1, 1.0) * h,
                });
            }
        }
        out
    }
    /// Hears where the things are now that move about in it.
    pub fn mind(&mut self, things: &[&Body]) {
        if self.still.is_empty() {
            self.still = self.walls.clone();
        }
        self.walls.copy_from_slice(&self.still);
        for b in things.iter().filter(|b| self.basin.near(b, 0.0)) {
            let thick = thicker(&b.part.solid, self.basin.step);
            let deep = |p: V| thick - away(&b.part.solid, b.pose.inner(p), |_, _| false);
            self.basin.deepen(&mut self.walls, span(b), deep);
        }
    }
    /// News from the card.
    pub fn renew(&mut self, mut phi: Vec<f32>) {
        self.open = near(&phi);
        // Into a wall it goes on, but not so far that it would come out on the other side.
        for (v, deep) in phi.iter_mut().zip(&self.walls) {
            *v = v.max(deep - 0.6);
        }
        self.phi = phi;
        self.version += 1;
        self.bound();
    }
    /// How high whatever lies under it reaches, or the bench.
    pub fn ground(&self) -> f64 {
        let b = &self.basin;
        let layer = b.n[0] * b.n[1];
        let under = |c: &usize| self.inside(*c);
        let mut stands = vec![false; layer];
        (0..self.phi.len()).filter(under).for_each(|c| stands[c % layer] = true);
        let low = self.low[2];
        (0..self.phi.len())
            .filter(|c| stands[c % layer] && self.walls[*c] > 0.0)
            .map(|c| b.lo[2] + ((c / layer) as f64 + 1.0) * b.step)
            .filter(|z| *z <= low + b.step)
            .fold(0.0, f64::max)
    }
    fn inside(&self, c: usize) -> bool {
        self.phi[c] < 0.0 && self.walls[c] <= 0.0
    }
    fn bound(&mut self) {
        let (mut lo, mut hi) = ([usize::MAX; 3], [0; 3]);
        for c in (0..self.phi.len()).filter(|c| self.inside(*c)) {
            let p = self.basin.place(c);
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k] + 1));
            }
        }
        if lo[0] < usize::MAX {
            let at = |p: [usize; 3]| [0, 1, 2].map(|k| self.basin.lo[k] + p[k] as f64 * self.basin.step);
            (self.low, self.high) = (at(lo), at(hi));
        }
    }
    fn get(&self, p: [isize; 3]) -> f64 {
        let n = self.basin.n;
        let q = [0, 1, 2].map(|k| p[k].clamp(0, n[k] as isize - 1) as usize);
        self.phi[q[0] + n[0] * (q[1] + n[1] * q[2])] as f64
    }
    /// Cubes to the surface.
    fn near(&self, p: V) -> f64 {
        let b = &self.basin;
        let x = [0, 1, 2].map(|k| {
            let v = (p[k] - b.lo[k]) / b.step - 0.5;
            v.clamp(if k == 2 && b.floor { -0.5 } else { 0.0 }, b.n[k] as f64 - 1.0)
        });
        let i = x.map(f64::floor);
        let f = [0, 1, 2].map(|k| x[k] - i[k]);
        // Below the middles of the lowest cubes it goes on as it comes down to them.
        let [back, on] = self.lean;
        let mut sum = 0.0;
        for c in 0..8usize {
            let o = [c & 1, c >> 1 & 1, c >> 2];
            let w: f64 = (0..3).map(|k| if o[k] == 1 { f[k] } else { 1.0 - f[k] }).product();
            if w > 0.0 {
                let q = [0, 1, 2].map(|k| i[k] as isize + o[k] as isize);
                sum += w * self.get(q);
                if q[2] < 0 {
                    sum -= w * (self.get([q[0], q[1], 1]) - self.get(q)).clamp(on, back);
                }
            }
        }
        sum
    }
    /// Metres to the surface, less than zero inside.
    pub fn away(&self, p: V) -> f64 {
        let b = &self.basin;
        // Outside of the grid at least as far as the grid.
        let out: V = [0, 1, 2].map(|k| {
            let hi = b.lo[k] + b.n[k] as f64 * b.step;
            (b.lo[k] - p[k]).max(p[k] - hi).max(0.0)
        });
        self.near(p) * b.step + len(out)
    }
    pub fn holds(&self, p: V) -> bool {
        self.away(p) <= 0.0
    }
    /// Direction out of it.
    pub fn slope(&self, p: V) -> V {
        let h = 0.75 * self.basin.step;
        let g = [0, 1, 2].map(|k| {
            let (mut a, mut b) = (p, p);
            a[k] += h;
            b[k] -= h;
            self.near(a) - self.near(b)
        });
        if len(g) > 1e-6 { unit(g) } else { [0.0, 0.0, 1.0] }
    }
    /// Where a way from outside meets it, after `from`; `cut` takes away what lies on the side that its direction points to.
    pub fn meet(&self, o: V, d: V, from: f64, cut: Option<(V, V)>) -> Option<Meet> {
        let b = &self.basin;
        let (mut t, mut end) = (from, f64::INFINITY);
        for k in 0..3 {
            let (lo, hi) = (b.lo[k], b.lo[k] + b.n[k] as f64 * b.step);
            if d[k].abs() < 1e-12 {
                if o[k] < lo || o[k] > hi {
                    return None;
                }
                continue;
            }
            let (a, c) = ((lo - o[k]) / d[k], (hi - o[k]) / d[k]);
            t = t.max(a.min(c));
            end = end.min(a.max(c));
        }
        let value = |t: f64| {
            let p = mad(o, d, t);
            let open = cut.map_or(f64::MIN, |(at, n)| dot(sub(p, at), n) / b.step);
            (self.near(p), open)
        };
        let mut old = (t, 1.0);
        while t < end {
            let (near, open) = value(t);
            let v = near.max(open);
            if v < 0.0 {
                let at = old.0 + (t - old.0) * old.1 / (old.1 - v);
                let normal = match cut {
                    Some((_, n)) if open > near => n,
                    _ => self.slope(mad(o, d, at)),
                };
                return Some(Meet { t: at, side: 0, normal });
            }
            old = (t, v);
            t += (0.9 * v).max(0.1) * b.step;
        }
        None
    }
    /// The boxes that hold its heat and the pieces of its surface, for a body of so many kilograms and this density.
    pub fn grid(&self, kilograms: f64, density: f64) -> Grid {
        let b = &self.basin;
        let h = b.step;
        let stride = [1, b.n[0], b.n[0] * b.n[1]];
        let all = (0..self.phi.len()).filter(|c| self.inside(*c)).count().max(1);
        let fill = kilograms / (all as f64 * density * h.powi(3));
        let mut g = Grid {
            lo: b.lo,
            step: [h; 3],
            n: b.n,
            boxes: vec![Cell::default(); self.phi.len()],
            skin: vec![],
        };
        for c in (0..self.phi.len()).filter(|c| self.inside(*c)) {
            let p = b.place(c);
            let m = b.middle(c);
            let mut cell = Cell { fill, ..Default::default() };
            let mut add = |side: usize, at: V, out: V, part: f64| {
                cell.bare += part * h * h;
                g.skin.push(Patch { cell: c, side, at, out, area: part * h * h });
            };
            // One layer of cubes lies less than one cube deep below the surface: as many as the surface has faces.
            if self.open[c] {
                let n = self.slope(m);
                add(0, mad(m, n, -self.phi[c] as f64 * h), n, 1.0);
            }
            if p[2] == 0 && b.floor {
                add(0, [m[0], m[1], 0.0], [0.0, 0.0, -1.0], 1.0);
            }
            // The steps by which the cubes follow a wall that runs aslant have more surface than the wall.
            let deep = |k: usize, up: bool| {
                let there = if up { (p[k] + 1).min(b.n[k] - 1) } else { p[k].saturating_sub(1) };
                self.walls[c - p[k] * stride[k] + there * stride[k]] as f64
            };
            let steep = [0, 1, 2].map(|k| deep(k, true) - deep(k, false));
            let part = steep.map(|v| if len(steep) < 0.2 { 1.0 } else { v.abs() / len(steep) });
            for k in 0..3 {
                let up = p[k] + 1 < b.n[k];
                cell.open[k] = f64::from(up && self.inside(c + stride[k]));
                for (there, next) in [(up, c + stride[k]), (p[k] > 0, c.wrapping_sub(stride[k]))] {
                    if there && self.walls[next] > 0.0 {
                        let mut out = [0.0; 3];
                        out[k] = if next > c { 1.0 } else { -1.0 };
                        // The wall itself lies between the two middles.
                        let deep = (-self.walls[c] as f64
                            / (self.walls[next] - self.walls[c]).max(1e-3) as f64)
                            .clamp(0.0, 1.0);
                        add(WALL, mad(m, out, deep * h), out, part[k]);
                    }
                }
            }
            g.boxes[c] = cell;
        }
        g.skin.sort_by_key(|p| p.cell);
        g
    }
}

/// Makes distances out of values that are only right next to the surface, by going over them from every corner.
fn spread(phi: &mut [f32], n: [usize; 3]) {
    let stride = [1, n[0], n[0] * n[1]];
    // Next to the surface: what the straight line between two middles says is kept.
    let known: Vec<bool> = (0..phi.len())
        .map(|c| {
            let p = [c % n[0], c / n[0] % n[1], c / stride[2]];
            let v = phi[c];
            (0..3).any(|k| {
                p[k] > 0 && phi[c - stride[k]] * v <= 0.0 || p[k] + 1 < n[k] && phi[c + stride[k]] * v <= 0.0
            })
        })
        .collect();
    for (v, k) in phi.iter_mut().zip(&known) {
        if !k {
            *v = if *v < 0.0 { -99.0 } else { 99.0 };
        }
    }
    let ways =
        |n: usize, back: bool| -> Vec<usize> { if back { (0..n).rev().collect() } else { (0..n).collect() } };
    for s in 0..8 {
        let [xs, ys, zs] = [0, 1, 2].map(|k| ways(n[k], s >> k & 1 == 1));
        for &z in &zs {
            for &y in &ys {
                for &x in &xs {
                    let c = x + n[0] * (y + n[1] * z);
                    if known[c] {
                        continue;
                    }
                    let out = phi[c] > 0.0;
                    let of = |c: usize| if out { phi[c].max(0.0) } else { (-phi[c]).max(0.0) };
                    let mut d = [f32::MAX; 3];
                    for (k, p) in [x, y, z].into_iter().enumerate() {
                        if p > 0 {
                            d[k] = d[k].min(of(c - stride[k]));
                        }
                        if p + 1 < n[k] {
                            d[k] = d[k].min(of(c + stride[k]));
                        }
                    }
                    d.sort_by(f32::total_cmp);
                    let mut v = d[0] + 1.0;
                    if v > d[1] {
                        v = 0.5 * (d[0] + d[1] + (2.0 - (d[0] - d[1]).powi(2)).max(0.0).sqrt());
                        if v > d[2] {
                            let s = d[0] + d[1] + d[2];
                            let q = d.iter().map(|v| v * v).sum::<f32>() - 1.0;
                            v = (s + (s * s - 3.0 * q).max(0.0).sqrt()) / 3.0;
                        }
                    }
                    if v < phi[c].abs() {
                        phi[c] = if out { v } else { -v };
                    }
                }
            }
        }
    }
    for v in phi {
        *v = v.min(FAR as f32);
    }
}
