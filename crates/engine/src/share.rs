//! Heat that things hand to each other where they lie close together.
//!
//! Two surfaces that touch do so only at the tips of their roughness. Between them lies air, a few thousandths of a
//! millimetre of it, and in a room nearly all heat takes that way. How thick it is follows from how rough both surfaces are
//! and, where they bend away from each other, from their shapes. Farther out the same air belongs to nobody, and what a
//! surface loses to it is already part of [`crate::heat::still_air`]; in between, one passes into the other.
//!
//! What bodies radiate at each other is worked out on the card, in `gpu/glow.wgsl`.
use crate::{
    blob::{Blob, Touch, WALL},
    heat::{Grid, air, over_plate, still_air, still_skin},
    shape::Solid,
    vec::*,
    world::{Body, World},
};
use gnostic_matter::Material;
use std::{
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
};

/// How closely two boxes of different bodies hang together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tie {
    /// Numbers of both boxes, counted through all bodies.
    pub boxes: [u32; 2],
    /// m² that face each other.
    pub area: f64,
    /// One over the thickness of the air between them, on average, in 1/m.
    pub thin: f64,
    /// Metres that, times how well both solids conduct, make up what goes through the places where they really touch.
    pub pressed: f64,
    /// Metres from the middle of each box to its surface.
    pub way: [f64; 2],
    /// From this temperature on each side is wet, in K: its liquid then fills what else holds air. 0 for what does not wet.
    pub melts: [f64; 2],
    /// Metres of its own liquid that the weight of a side leaves under it while it melts from below, from [`squeezed`];
    /// 0 for what does not lie on the other.
    pub films: [f64; 2],
}
/// How well the liquid conducts that fills a gap, in W/m/K. Water is the only one here that wets what it touches.
pub const SOAKED: f64 = 0.6;
/// The warmest that the liquid gets under something that melts from below, as a share of how much warmer the other side is.
const LEAVES: f64 = 0.4;
/// In a gap wider than a fifth of a millimetre nothing stays by itself.
const NARROW: f64 = 5e3;
/// Surface that lies under something else.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cover {
    pub cell: u32,
    /// m² that lose nothing to the open air, and m² that lose nothing at all.
    pub air: f64,
    pub all: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shared {
    pub ties: Vec<Tie>,
    pub covers: Vec<Cover>,
}
/// W/K between two boxes at these temperatures, whose materials conduct this well.
pub fn conductance(t: &Tie, kelvin: [f64; 2], k: [f64; 2]) -> f64 {
    for (i, j) in [(0, 1), (1, 0)] {
        // The liquid of what melts here is pressed out as it comes, half as warm as the other side at most. Otherwise it stays,
        // and the boxes know how thick it is.
        let (film, over) = (t.films[i] / SOAKED, kelvin.map(|v| v - t.melts[i]));
        if film > 0.0 && film < t.way[i] / k[i] && over[j] > 0.0 && over[i] < LEAVES * over[j] {
            return t.area / (film + t.way[j] / k[j]);
        }
    }
    let both = 2.0 * k[0] * k[1] / (k[0] + k[1]);
    let way = (t.way[0] / k[0] + t.way[1] / k[1]) / t.area;
    let filled = |with: f64| {
        let gap = with * t.thin * t.area + both * t.pressed;
        gap / (1.0 + way * gap)
    };
    let dry = filled(air(0.5 * (kelvin[0] + kelvin[1])).0);
    // How warm the surface itself is.
    let face = |i: usize| kelvin[i] + dry * (kelvin[1 - i] - kelvin[i]) * t.way[i] / (k[i] * t.area);
    let wet = t.thin > NARROW && (0..2).any(|i| t.melts[i] > 0.0 && face(i) >= t.melts[i]);
    if wet { filled(SOAKED) } else { dry }
}

/// Something that melts from below, on something warmer, sinks as fast as its liquid gets out from under it: the thinner the
/// film between the two, the faster it melts, and the harder the film is to press out. For a flat round foot of `area` m²
/// that rests with `newton` on something `over` kelvin hotter than its melting point, Stefan's law for two plates that
/// approach each other (1874), N = 3π/2 μ v r⁴ / h³, and v = k `over` / (ρ L h) leave only one thickness h.
/// `newton` is what it would weigh right on the ground, less than nothing if the liquid around it lifts it off; for every
/// metre above the ground the liquid carries `lifts` newton less.
/// What heats the liquid to half of `over` before it leaves does not melt anything: the film is given as much thicker.
/// Metres, metres per second that the solid sinks, and newton per metre per second with which the film holds it back when it
/// slides.
pub fn squeezed(m: &Material, area: f64, newton: f64, lifts: f64, over: f64) -> Option<[f64; 3]> {
    let melts = m.melts()?;
    let [_, latent] = m.fusion()?;
    let l = m.liquid(melts + 0.5 * over)?;
    if area <= 0.0 || over <= 0.0 || (newton <= 0.0 && lifts <= 0.0) {
        return None;
    }
    let warms = m.heat_capacity(melts + 0.5 * over)? * 0.5 * over / latent;
    let flows = SOAKED * over / (l.density * latent * (1.0 + warms));
    let holds = 1.5 / std::f64::consts::PI * l.viscosity * flows * area * area;
    // Too thin below, thick enough above.
    let rests = |h: f64| h.powi(4) * (newton + lifts * h * (1.0 + warms)) >= holds;
    let mut low = if newton < 0.0 { -newton / (lifts * (1.0 + warms)) } else { 0.0 };
    let mut high = low + 1e-5;
    while !rests(high) {
        high += high - low;
    }
    for _ in 0..40 {
        let h = 0.5 * (low + high);
        *if rests(h) { &mut high } else { &mut low } = h;
    }
    let thick = high * (1.0 + warms);
    Some([thick, flows * l.density / m.density / high, l.viscosity * area / thick])
}

/// Farther than this no air is counted as lying between two things.
const FAR: f64 = 8e-3;
/// Deeper than this inside each other, two things are one piece.
const ONE: f64 = 2e-5;
/// A millionth of a square millimetre: less than this of two boxes does not count as touching.
const LEAST: f64 = 1e-12;
/// Pressure over hardness where something light rests on something else; what follows from it depends on it very little.
const LIGHT: f64 = 1e-6;
/// Roughness of the bench, as the instruments see it.
pub const HONED: f64 = 0.22;

/// Slope and height in metres of a surface's unevenness, from how it spreads light. The two belong together as Antonetti,
/// White and Simons found (1993): slope = 0.124 (height in µm)^0.743.
pub fn uneven(rough: f64) -> [f64; 2] {
    // From the width of the spread to the mean slope of a random surface.
    let slope = 0.564 * rough;
    [slope.max(0.007), 1e-6 * (slope / 0.124).powf(1.0 / 0.743).clamp(0.02, 10.0)]
}
/// How thick a layer of air between two flat surfaces would let as much heat through as the one between two rough ones that
/// touch, in metres. `height` is that of both together, `share` the pressure over the hardness, `bar` the pressure of the
/// air. After Song and Yovanovich, J. Thermophysics 2, 43 (1988).
pub fn apart(height: f64, share: f64, kelvin: f64, bar: f64) -> f64 {
    // 0.8 to 0.85 was measured for nitrogen on steel and other metals as they come.
    const TAKES: f64 = 0.85;
    // 0.067 µm between two hits at 20 °C, and farther the thinner and hotter the air.
    let free = 0.067e-6 / bar * (kelvin / 293.15) * (1.0 + 110.4 / 293.15) / (1.0 + 110.4 / kelvin);
    let jump = 2.0 * (2.0 - TAKES) / TAKES * (2.0 * 1.4 / 2.4) / 0.71 * free;
    // So far from each other that only this share of the peaks reaches across.
    let middle = height * 2f64.sqrt() * 0.9638 * (-(5.589 * share).ln()).sqrt() + jump;
    // Where they come closer the air lets through more than it lets through less elsewhere.
    let s = (height / middle).powi(2);
    middle / (1.0 + s + 3.0 * s * s)
}
/// One over the thickness of a solid layer that would let as much heat through as the peaks that touch: 1.25 slope / height
/// × share^0.95 (Yovanovich).
pub fn peaks(slope: f64, height: f64, share: f64) -> f64 {
    1.25 * slope / height * share.powf(0.95)
}

/// One of the things on the bench, or the bench, as this module needs it.
#[derive(Clone, Copy)]
pub struct Piece<'a> {
    /// None for the bench.
    pub solid: Option<&'a Solid>,
    /// Its form if it has begun to melt; the solid is then a box around it.
    pub blob: Option<&'a Blob>,
    /// How often it has lost some of its surface: see [`Body::worn`].
    pub worn: u32,
    pub grid: &'a Grid,
    /// Number of its first box among those of all bodies.
    pub first: u32,
    pub pose: Pose,
    pub material: &'static Material,
    pub kelvin: f64,
    pub rough: f64,
    /// Metres of still air around it that its warmth has to cross.
    pub film: f64,
    pub gravity: f64,
}
impl<'a> Piece<'a> {
    pub fn of(b: &'a Body, grid: &'a Grid, first: u32, kelvin: f64, w: &World) -> Self {
        let film = if w.air { air(0.5 * (kelvin + w.room)).0 / still_air(b, kelvin, w.room) } else { 0.0 };
        Self {
            solid: Some(&b.part.solid),
            blob: b.blob.as_deref(),
            worn: b.worn,
            grid,
            first,
            pose: b.pose,
            material: b.part.material,
            kelvin,
            rough: b.part.rough,
            film,
            gravity: w.gravity,
        }
    }
    pub fn bench(grid: &'a Grid, first: u32, kelvin: f64, w: &World) -> Self {
        let film =
            if w.air { air(0.5 * (kelvin + w.room)).0 / over_plate(0.05, kelvin, w.room) } else { 0.0 };
        Self {
            solid: None,
            blob: None,
            worn: 0,
            grid,
            first,
            pose: Pose::default(),
            material: Material::stone(),
            kelvin,
            rough: HONED,
            film,
            gravity: w.gravity,
        }
    }
    /// The film under it, if this side of it faces down.
    fn film_below(&self, down: bool) -> f64 {
        self.blob.filter(|_| down).map_or(0.0, |b| b.film)
    }
    /// The temperature from which on it is wet, or 0.
    fn wets(&self) -> f64 {
        self.material.melts().filter(|_| self.material.wets().is_some()).unwrap_or(0.0)
    }
    fn version(&self) -> u32 {
        self.blob.map_or(self.worn, |b| b.version + 1)
    }
    /// Middle and reach in the room.
    fn ball(&self) -> (V, f64) {
        self.solid.map_or(([0.0; 3], f64::INFINITY), |s| {
            (self.pose.outer(mul(add(s.lo, s.hi), 0.5)), 0.5 * len(sub(s.hi, s.lo)))
        })
    }
    fn way(&self, cell: usize) -> f64 {
        if let Some(b) = self.blob {
            // The cubes of what flows are cut by nothing: some of their middles lie closer to a wall than others.
            let near = if b.walls[cell] > -1.0 { -b.walls[cell] as f64 } else { 0.5 };
            return near.clamp(0.1, 1.0) * b.basin.step;
        }
        let b = &self.grid.boxes[cell];
        0.5 * b.fill * self.grid.volume() / (b.bare + b.driven).max(1e-30)
    }
    /// The box of the bench or a body at a place in the room.
    fn at(&self, p: V) -> Option<usize> {
        if self.solid.is_none() {
            let g = self.grid;
            if (0..2).any(|k| p[k] < g.lo[k] || p[k] > g.lo[k] + g.step[k] * g.n[k] as f64) {
                return None;
            }
            return g.near([p[0], p[1], 0.0]);
        }
        self.grid.near(self.pose.inner(p))
    }
}
/// Of two things, the one with the finer boxes looks for the other.
fn looks(all: &[Piece], i: usize, j: usize) -> bool {
    if all[i].solid.is_none() || all[j].solid.is_none() {
        return all[j].solid.is_none();
    }
    let (a, b) = (all[i].grid.volume(), all[j].grid.volume());
    a < b || a == b && i < j
}
/// Whether `j` is a liquid in a cup, which the solid `i` may lie in or hold: where the two touch, [`soaked`] knows.
fn wet(all: &[Piece], i: usize, j: usize) -> bool {
    all[i].solid.is_some() && all[i].blob.is_none() && all[j].blob.is_some_and(|b| b.basin.cup.is_some())
}
/// How far heat finds its way through the air from one to the other.
pub fn reach(a: &Piece, b: &Piece) -> f64 {
    (2.0 * a.film.min(b.film)).clamp(ONE, FAR)
}
/// Whose surfaces may be close enough to `i` to matter: what `i` has to look at.
pub fn around(all: &[Piece], i: usize) -> Vec<usize> {
    let (at, r) = all[i].ball();
    if all[i].solid.is_none() {
        return vec![];
    }
    (0..all.len())
        .filter(|j| *j != i)
        .filter(|j| {
            let far = reach(&all[i], &all[*j]);
            match all[*j].solid {
                None => at[2] - r < far,
                Some(_) => {
                    let (b, s) = all[*j].ball();
                    len(sub(at, b)) < r + s + far
                }
            }
        })
        .collect()
}

/// Numbers of boxes come by the ten thousand, and nobody chooses them to do harm: a quick way to find them again is enough.
#[derive(Default)]
struct Quick(u64);
impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u32(*b as u32));
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (self.0.rotate_left(5) ^ v as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
}
type Found<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;
/// Side of the square of spots at which one place of a surface is looked at.
const N: usize = 4;
/// The middles of `N` × `N` equal parts of a square this wide.
fn squares(wide: f64) -> impl Iterator<Item = [f64; 2]> {
    (0..N * N).map(move |s| [s % N, s / N].map(|x| ((x as f64 + 0.5) / N as f64 - 0.5) * wide))
}
/// Different boxes among the spots of one place, and how many of the spots lie before each.
struct Few {
    boxes: [(usize, u32); N * N],
    count: usize,
}
impl Few {
    fn of(cells: impl Iterator<Item = usize>) -> Self {
        let mut few = Self { boxes: [(0, 0); N * N], count: 0 };
        for cell in cells {
            if let Some(b) = few.boxes[..few.count].iter_mut().find(|b| b.0 == cell) {
                b.1 += 1;
            } else {
                few.boxes[few.count] = (cell, 1);
                few.count += 1;
            }
        }
        few
    }
    fn iter(&self) -> impl Iterator<Item = (usize, f64)> {
        self.boxes[..self.count].iter().map(|b| (b.0, b.1 as f64))
    }
}
/// What two bodies share, while it is being put together.
#[derive(Default)]
struct Sum {
    ties: Found<[u32; 2], Tie>,
    covers: Found<u32, Cover>,
}
impl Sum {
    fn cover(&mut self, cell: u32) -> &mut Cover {
        self.covers.entry(cell).or_insert(Cover { cell, ..Default::default() })
    }
    /// In the same order every time. What touches only at a point, or not at all, shares nothing: the card divides by the area.
    fn done(self) -> Shared {
        let ties = self.ties.into_values().filter(|t| t.area > LEAST).collect();
        let mut out = Shared { ties, covers: self.covers.into_values().collect() };
        out.ties.sort_unstable_by_key(|t| t.boxes);
        out.covers.sort_unstable_by_key(|c| c.cell);
        out
    }
}

/// Everything that body `i` shares with those that it has to look for. `near` comes from [`around`].
pub fn find(all: &[Piece], i: usize, near: &[usize]) -> Shared {
    let me = &all[i];
    let Some(own) = me.solid else { return Shared::default() };
    if !near.iter().any(|j| looks(all, i, *j)) {
        return Shared::default();
    }
    struct Other {
        j: usize,
        reach: f64,
        rest: f64,
        mine: bool,
    }
    let mut others: Vec<Other> = near
        .iter()
        .map(|j| {
            let o = &all[*j];
            Other {
                j: *j,
                reach: reach(me, o),
                rest: apart(
                    uneven(me.rough)[1].hypot(uneven(o.rough)[1]),
                    LIGHT,
                    0.5 * (me.kelvin + o.kelvin),
                    1.0,
                ),
                mine: looks(all, i, *j),
            }
        })
        .collect();
    // What flows first: where that touches, hardly anything has to be asked of the others.
    others.sort_by_key(|o| all[o.j].blob.is_none());
    // The closest thing before a place of this body's surface: which, how far, and where. Places are the body's own.
    let before = |p: V, n: V| -> Option<(usize, f64, V)> {
        let (at, out) = (me.pose.outer(p), me.pose.outer_way(n));
        let mut best: Option<(usize, f64, V)> = None;
        for (k, o) in others.iter().enumerate() {
            let most = best.map_or(o.reach, |b| b.1.min(o.reach));
            let other = &all[o.j];
            let gap = match other.solid {
                None => (out[2] < -0.2).then(|| (at[2] / -out[2]).max(0.0)),
                Some(s) => {
                    let (q, d) = (other.pose.inner(at), other.pose.inner_way(out));
                    if (0..3).any(|a| q[a] < s.lo[a] - most || q[a] > s.hi[a] + most) {
                        continue;
                    }
                    let start = mad(q, d, -ONE);
                    if let Some(b) = other.blob {
                        // Its cubes know the surface to a part of their size: closer than that it touches.
                        let deep = b.away(q);
                        if deep < 0.3 * b.basin.step {
                            Some(0.0)
                        } else {
                            b.meet(q, d, 0.0, None).map(|m| m.t)
                        }
                    } else if me.blob.is_some() && s.holds(q) {
                        Some(0.0)
                    } else if s.holds(q) && s.holds(start) {
                        Some(-1.0)
                    } else if most <= 0.0 {
                        // Nothing can lie closer than what touches already, but this may touch as well.
                        s.holds(q).then_some(0.0)
                    } else {
                        s.meet(start, d, 0.0, false)
                            .filter(|m| dot(m.normal, d) < -0.2)
                            .map(|m| (m.t - ONE).max(0.0))
                    }
                }
            };
            // Of two at the same distance, the one with the lower number.
            let first = best.is_some_and(|b| o.j < others[b.0].j);
            if let Some(g) = gap.filter(|g| *g < most || *g == most && first) {
                best = Some((k, g, mad(at, out, g.max(0.0))));
            }
        }
        best
    };
    // Whether all of such a place lies so deep in a liquid that wets the body that nothing else can be next to it.
    let drowned = |p: V, wide: f64| {
        let at = me.pose.outer(p);
        let deep = |o: &Other| {
            let b = all[o.j].blob.filter(|_| wet(all, i, o.j));
            b.is_some_and(|b| b.away(all[o.j].pose.inner(at)) < -wide)
        };
        let clear = |o: &Other| {
            let (q, h) = (all[o.j].pose.inner(at), [wide; 3]);
            let beyond = |s: &Solid| s.whole(sub(q, h), add(q, h)) == Some(false);
            wet(all, i, o.j) || all[o.j].solid.map_or(at[2] > wide, beyond)
        };
        others.iter().any(deep) && others.iter().all(clear)
    };
    let mut found = Sum::default();
    let mut spots = Vec::with_capacity(N * N);
    for p in &me.grid.skin {
        let Some((_, first, _)) = before(p.at, p.out) else { continue };
        let wide = p.area.sqrt();
        if first == 0.0 && drowned(p.at, wide) {
            continue;
        }
        spots.clear();
        // Close to a touch the air gets thinner so fast that one look is not enough.
        if me.blob.is_none() && first >= 0.0 && first < wide {
            let (u, v) = frame(p.out);
            let side = own.side(p.side);
            spots.extend(squares(wide).filter_map(|[a, b]| {
                let mut q = mad(mad(p.at, u, a), v, b);
                for _ in 0..3 {
                    let g = side.gradient(q);
                    q = mad(q, p.out, -side.value(q) / dot(g, p.out));
                }
                own.holds(mad(q, p.out, -1e-6)).then_some(q)
            }));
        }
        if spots.is_empty() {
            spots.push(p.at);
        }
        let w = p.area / spots.len() as f64;
        for q in &spots {
            let Some((k, gap, there)) = before(*q, p.out) else { continue };
            let o = &others[k];
            let other = &all[o.j];
            if !o.mine || p.side == WALL && wet(all, o.j, i) || gap <= 0.0 && wet(all, i, o.j) {
                continue;
            }
            let Some(cell) = other.at(there) else { continue };
            // A face of a cube of what flows is flat, and lies the same way before several boxes of the other.
            let (cells, w) = if me.blob.is_some() {
                let (u, v) = frame(p.out);
                let [u, v] = [u, v].map(|u| me.pose.outer_way(u));
                let before = squares(wide).map(|[a, b]| other.at(mad(mad(there, u, a), v, b)));
                (Few::of(before.map(|c| c.unwrap_or(cell))), w / (N * N) as f64)
            } else {
                (Few::of(std::iter::once(cell)), w)
            };
            let share = (1.0 - gap.max(0.0) / o.reach).clamp(0.0, 1.0);
            for (cell, parts) in cells.iter() {
                let w = w * parts;
                let boxes = [me.first + p.cell as u32, other.first + cell as u32];
                let t = found.ties.entry(boxes).or_insert_with(|| Tie {
                    boxes,
                    way: [me.way(p.cell), other.way(cell)],
                    melts: [me.wets(), other.wets()],
                    films: {
                        let up = me.pose.outer_way(p.out)[2];
                        [me.film_below(up < -0.7), other.film_below(up > 0.7)]
                    },
                    ..Default::default()
                });
                t.area += w;
                if gap < 0.0 {
                    // One piece: as if a thousandth of a millimetre of solid lay between them.
                    t.pressed += w * 1e6;
                } else if other.film > 0.0 {
                    t.thin += w * share / (gap + o.rest);
                }
                for b in boxes {
                    let c = found.cover(b);
                    if gap < 0.0 { c.all += w } else { c.air += w * share }
                }
            }
        }
    }
    for t in found.ties.values_mut() {
        t.thin /= t.area.max(LEAST);
    }
    found.done()
}
/// What body `i` shares with a liquid in a cup that wets it: they touch wherever a cube of the one has the other beside it.
/// Were every place of the body to look for the closest cube instead, those whose middle lies just before it would get
/// nearly all of it, and too much heat would pass.
pub fn soaked(all: &[Piece], i: usize, j: usize) -> Shared {
    let (me, other) = (&all[i], &all[j]);
    let (Some(own), Some(blob)) = (me.solid, other.blob) else { return Shared::default() };
    // Its cubes know the surface to a part of their size: closer than that it touches.
    let under = |p: V| blob.away(p) < 0.3 * blob.basin.step;
    let mut touches = blob.touches(other.grid, own, &me.pose);
    let sum: f64 = touches.iter().map(|t| t.area).sum();
    let around = len(sub(own.hi, own.lo)) > 0.7 * blob.basin.n[0] as f64 * blob.basin.step;
    let mut real = sum;
    if !around {
        let skin = me.grid.skin.iter().map(|p| (p, me.pose.outer(p.at))).filter(|p| under(p.1));
        let skin: Vec<_> = skin.collect();
        real = skin.iter().map(|p| p.0.area).sum();
        if sum < 0.3 * real {
            // It is too small for the cubes to see it.
            touches = skin
                .iter()
                .filter_map(|(p, at)| {
                    let (cell, out) = (other.at(*at)?, me.pose.outer_way(p.out));
                    Some(Touch {
                        cell,
                        at: *at,
                        out: mul(out, -1.0),
                        area: p.area,
                        way: 0.5 * blob.basin.step,
                    })
                })
                .collect();
        }
    }
    let sum: f64 = touches.iter().map(|t| t.area).sum();
    if sum <= 0.0 || real <= 0.0 {
        return Shared::default();
    }
    let size = real / sum;
    let high = uneven(me.rough)[1].hypot(uneven(other.rough)[1]);
    let rest = apart(high, LIGHT, 0.5 * (me.kelvin + other.kelvin), 1.0);
    // Where something is much warmer or colder than the liquid, the skin between the two is far thinner than a cube. What is
    // known about such skins then says how much gets through.
    let lies = me.pose.axes[0][2].abs() < 0.5;
    let skin = still_skin(own, lies, me.kelvin, other.material, other.kelvin, me.gravity).unwrap_or(f64::MAX);
    let melts = [me.wets(), other.wets()];
    let mut found = Sum::default();
    for t in &touches {
        // The heat of a cube is what all of it holds on average, from the body to its far side, and across a skin warmth goes
        // down along a parabola: to there is as far as this many metres on which it would go down evenly.
        let far = t.way + 0.5 * blob.basin.step;
        let x = far / (2.0 * skin);
        let way = if x < 1.0 { 0.5 * far * (1.0 - x / 3.0) } else { skin * (1.0 - 1.0 / (3.0 * x)) };
        // A face is flat, and lies the same way before several boxes of the body.
        let (u, v) = frame(t.out);
        let (at, u, v) = (me.pose.inner(t.at), me.pose.inner_way(u), me.pose.inner_way(v));
        let wide = t.area.sqrt().min(blob.basin.step);
        let cells = Few::of(squares(wide).filter_map(|[a, b]| me.grid.near(mad(mad(at, u, a), v, b))));
        let of = other.first + t.cell as u32;
        let mut sum = 0.0;
        for (cell, parts) in cells.iter() {
            let w = t.area / (N * N) as f64 * parts;
            let boxes = [me.first + cell as u32, of];
            let tie = found.ties.entry(boxes).or_insert_with(|| Tie {
                boxes,
                thin: 1.0 / rest,
                way: [me.way(cell), way],
                melts,
                films: [0.0, other.film_below(t.out[2] < -0.7)],
                ..Default::default()
            });
            tie.area += w * size;
            found.cover(boxes[0]).air += w * size;
            sum += w;
        }
        if sum > 0.0 {
            found.cover(of).air += sum;
        }
    }
    found.done()
}
/// What goes through the spots where the tips of two rough surfaces are pressed into each other with this many newtons,
/// nearly the same however large the surfaces are.
pub fn press(all: &[Piece], i: usize, j: usize, at: V, newton: f64) -> Option<Tie> {
    let (a, b) = (&all[i], &all[j]);
    let hard = |p: &Piece| if p.solid.is_none() { Some(8e9) } else { p.material.hardness(p.kelvin, false) };
    let soft = hard(a)?.min(hard(b)?).max(1e6);
    let [u, v] = [a, b].map(|p| uneven(p.rough));
    let cells = [a.at(at)?, b.at(at)?];
    let face = |p: &Piece| p.grid.volume().powf(2.0 / 3.0);
    Some(Tie {
        boxes: [a.first + cells[0] as u32, b.first + cells[1] as u32],
        area: face(a).min(face(b)),
        thin: 0.0,
        pressed: peaks(u[0].hypot(v[0]), u[1].hypot(v[1]), LIGHT) / LIGHT * newton / soft,
        way: [a.way(cells[0]), b.way(cells[1])],
        melts: [0.0; 2],
        films: [0.0; 2],
    })
}

/// What all bodies share, kept up to date while they move about.
#[derive(Default)]
pub struct Watch {
    seen: Vec<Option<Seen>>,
    turn: usize,
}
struct Seen {
    near: Vec<usize>,
    poses: Vec<Pose>,
    /// How often the form of those that melt had changed.
    versions: Vec<u32>,
    kelvin: Vec<f64>,
    rests: bool,
    shared: Shared,
}
impl Watch {
    /// Look again wherever something moved or became much warmer, one body after another for as long as `more` says.
    /// `pushes` are the places where bodies press on each other, with the force in N; the bench has the last number.
    /// `true` if anything is different now.
    pub fn update(
        &mut self,
        all: &[Piece],
        rests: &[bool],
        pushes: &[([usize; 2], V, f64)],
        mut more: impl FnMut() -> bool,
    ) -> bool {
        // First what each has through the air and by leaning on others, then what it has with a liquid that wets it.
        // The first time all of them at once: whoever came last would otherwise get its heat later than the others.
        let first = self.seen.is_empty();
        self.seen.resize_with(2 * all.len(), || None);
        let mut changed = false;
        for _ in 0..2 * all.len() {
            let turn = self.turn % (2 * all.len());
            let (i, dips) = (turn / 2, turn % 2 == 1);
            let near = around(all, i).into_iter();
            let near: Vec<usize> =
                near.filter(|j| if dips { wet(all, i, *j) } else { looks(all, i, *j) }).collect();
            let still = near.is_empty() || rests.get(i).copied().unwrap_or(true);
            let group = || std::iter::once(i).chain(near.iter().copied()).map(|j| &all[j]);
            let same = self.seen[turn].as_ref().is_some_and(|s| {
                s.near == near
                    && s.rests == still
                    && group().zip(&s.poses).all(|(p, q)| {
                        // Seen again only if some place of it moved by more than a thousandth of a millimetre.
                        let turned = (0..3).map(|k| len(sub(p.pose.axes[k], q.axes[k]))).fold(0.0, f64::max);
                        let r = p.solid.map_or(0.0, |_| p.ball().1);
                        len(sub(p.pose.at, q.at)) + r * turned < 1e-6
                    })
                    && group().zip(&s.versions).all(|(p, v)| p.version() == *v)
                    && group()
                        .zip(&s.kelvin)
                        .all(|(p, k)| (p.kelvin / k - 1.0).abs() < if dips { 0.02 } else { 0.12 })
            });
            if !same {
                // Everything around it may stand in the way, also what it does not look for itself.
                let mut shared = if dips { Shared::default() } else { find(all, i, &around(all, i)) };
                for j in near.iter().filter(|_| dips) {
                    let more = soaked(all, i, *j);
                    shared.ties.extend(more.ties);
                    shared.covers.extend(more.covers);
                }
                if still && !dips {
                    for (pair, at, newton) in pushes.iter().filter(|p| p.0.contains(&i)) {
                        let j = if pair[0] == i { pair[1] } else { pair[0] };
                        if j < all.len() && looks(all, i, j) {
                            shared.ties.extend(press(all, i, j, *at, *newton));
                        }
                    }
                }
                changed |=
                    self.seen[turn].as_ref().map_or(shared != Shared::default(), |s| s.shared != shared);
                self.seen[turn] = Some(Seen {
                    poses: group().map(|p| p.pose).collect(),
                    versions: group().map(|p| p.version()).collect(),
                    kelvin: group().map(|p| p.kelvin).collect(),
                    near,
                    rests: still,
                    shared,
                });
            }
            self.turn += 1;
            if !same && !first && !more() {
                break;
            }
        }
        changed
    }
    pub fn all(&self) -> Shared {
        let mut out = Shared::default();
        for s in self.seen.iter().flatten() {
            out.ties.extend(&s.shared.ties);
            out.covers.extend(&s.shared.covers);
        }
        out
    }
}
