//! A world: things on a bench, the air and the light around them. It can be written down in a few words.
use crate::{
    blob::Blob,
    magnet::{Pole, Way},
    motion::{EARTH, Press},
    shape::Solid,
    vec::*,
};
use gnostic_matter::{Material, Oxide};
use std::sync::Arc;

pub const ZERO: f64 = 273.15;

#[derive(Clone, Debug, PartialEq)]
pub enum Drive {
    /// One end is kept at this temperature, as in a bath.
    Hold { end: End, kelvin: f64 },
    /// This much heat goes in at one end, in watts.
    Feed { end: End, watts: f64 },
}
/// One end of a body along one of its own axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub axis: usize,
    pub far: bool,
}

/// A piece made of one material.
#[derive(Clone, Debug)]
pub struct Part {
    pub solid: Solid,
    pub material: &'static Material,
    /// Something else that covers it, too thin to matter for its heat and too thick to see through.
    pub skin: Option<&'static Material>,
    /// Nanometres of its own oxide at the start; without a number what air makes of it at once.
    pub oxide: Option<f64>,
    /// How it is magnetised, if it is a magnet.
    pub north: Option<Way>,
    /// A magnetic viewing film lies on its flat top: in there, small flakes of nickel turn along the field.
    pub film: bool,
    /// Slope of the surface's small unevenness; 0 is a perfect mirror.
    pub rough: f64,
    /// Radius of its edges in metres.
    pub edge: f64,
    /// Milligrams of dye in a litre of it: see [`gnostic_matter::Dye`].
    pub dyed: f64,
}
impl Part {
    /// What meets the light.
    pub fn face(&self) -> &'static Material {
        self.skin.unwrap_or(self.material)
    }
    /// Whether it is white, as stone is: light comes back from below its surface.
    pub fn white(&self) -> bool {
        self.face().opaque() && !self.face().metal
    }
    /// Nanometres of oxide at the start. Whatever else covers it keeps the air away.
    pub fn film(&self) -> f64 {
        self.grows().map_or(0.0, |o| self.oxide.unwrap_or(o.first))
    }
    /// What air makes of its surface.
    pub fn grows(&self) -> Option<&'static Oxide> {
        self.material.oxide().filter(|_| self.skin.is_none())
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    pub name: String,
    pub part: Part,
    pub pose: Pose,
    /// Temperature at the start.
    pub kelvin: f64,
    pub drives: Vec<Drive>,
    /// Amperes along its x axis.
    pub current: f64,
    /// Held in place: it neither falls nor gives way.
    pub fixed: bool,
    /// Speed at the start in m/s, and turning in radians per second around the directions of the room.
    pub speed: V,
    pub spin: V,
    /// Line of the text that describes it, from 0.
    pub line: usize,
    /// Its form once it has begun to melt; its solid is then only a box around that, and its pose the room's own.
    pub blob: Option<Arc<Blob>>,
    /// How often it has lost some of its surface, as ice does in water.
    pub worn: u32,
    /// Others pass through it.
    pub ghost: bool,
}

/// A ball of inked water, in metres and milligrams of dye in a litre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub at: V,
    pub wide: f64,
    pub strength: f64,
}
/// Whether the dye that there is here colours it.
pub fn inked(m: &Material) -> bool {
    matches!(m.id.as_str(), "water" | "ice")
}
/// More dye than that in a litre of water would fall out of it again.
pub const DARKEST: f64 = 20_000.0;

/// Something that presses from outside on whatever it meets first, always as hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poke {
    pub from: V,
    /// Its direction, and N.
    pub along: V,
    pub newton: f64,
}
/// Light that was followed through clear things.
struct Run {
    /// Where it has ended, or from where it runs on, and how.
    at: V,
    way: V,
    /// How often glass has turned it.
    turns: usize,
    /// What it has ended on, and the cosine at which it falls on it.
    on: Option<(usize, f64)>,
}
/// Sunlight that comes in through an opening in a blind and lights nothing else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// The middle of the opening, and where its light goes.
    pub from: V,
    pub along: V,
    /// Width and height of the opening, or of each slit in it.
    pub size: [f64; 2],
    pub round: bool,
    /// How many slits there are side by side, and how far from one to the next.
    pub slits: u32,
    pub every: f64,
    /// Radians that the sun is wide.
    pub wide: f64,
    /// Light on what stands upright in it, in lux.
    pub lux: f64,
}
impl Sun {
    /// As wide as it is in the sky, and as bright as on a clear day.
    pub const WIDE: f64 = 0.0093;
    pub const LUX: f64 = 100_000.0;
    /// Across the opening, level, and up it.
    pub fn across(&self) -> [V; 2] {
        let level = cross(self.along, [0.0, 0.0, 1.0]);
        let u = if len(level) > 1e-6 { unit(level) } else { [1.0, 0.0, 0.0] };
        [u, cross(u, self.along)]
    }
    /// Nine places in it, from which a few ways may stand for all.
    fn ways(&self) -> [V; 9] {
        let [u, v] = self.across();
        let row = self.every * (self.slits - 1) as f64;
        std::array::from_fn(|i| {
            let [x, y] = [i % 3, i / 3].map(|k| k as f64 - 1.0);
            let o = mad(self.from, u, x * 0.5 * (row + 0.7 * self.size[0]));
            mad(o, v, y * 0.35 * self.size[1])
        })
    }
    /// Square metres of it.
    pub fn area(&self) -> f64 {
        let [w, h] = self.size;
        if self.round { std::f64::consts::FRAC_PI_4 * w * w } else { self.slits as f64 * w * h }
    }
}
/// More would break everything here.
pub const HARDEST: f64 = 100_000.0;

#[derive(Clone, Debug)]
pub struct World {
    pub bodies: Vec<Body>,
    /// Drops of ink in its water at the start.
    pub inks: Vec<Drop>,
    pub pokes: Vec<Poke>,
    pub sun: Option<Sun>,
    /// Share of the light that mist in the air scatters on each metre.
    pub mist: f64,
    /// Temperature of the room: its walls, its bench and its air.
    pub room: f64,
    /// `false` for a vacuum.
    pub air: bool,
    /// Light that falls on the bench, in lux.
    pub lux: f64,
    /// No bench: bodies float in the room.
    pub bare: bool,
    /// Pull downwards in m/s².
    pub gravity: f64,
    /// Friction as a share of the force that presses two things together. Chosen, since it depends on dust and grease more
    /// than on the material: dry metals usually lie between 0.2 and 0.6.
    pub friction: f64,
}
impl Default for World {
    fn default() -> Self {
        Self {
            bodies: vec![],
            inks: vec![],
            pokes: vec![],
            sun: None,
            mist: 0.0,
            room: ZERO + 20.0,
            air: true,
            lux: 600.0,
            bare: false,
            gravity: EARTH,
            friction: 0.35,
        }
    }
}

struct Words<'a> {
    all: Vec<&'a str>,
    at: usize,
}
impl<'a> Words<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.all.get(self.at).copied()
    }
    fn next(&mut self) -> Option<&'a str> {
        self.at += 1;
        self.all.get(self.at - 1).copied()
    }
    fn number(&mut self) -> Option<f64> {
        let n = self.peek()?.parse().ok().filter(|n: &f64| n.is_finite())?;
        self.at += 1;
        Some(n)
    }
    fn need(&mut self, what: &str) -> Result<f64, String> {
        self.number()
            .ok_or_else(|| format!("expected {what} after “{}”", self.all[self.at.saturating_sub(1)]))
    }
    /// Kelvin from a number and its unit.
    fn kelvin(&mut self, n: f64) -> Option<f64> {
        let k = match self.peek()? {
            "C" | "°C" => n + ZERO,
            "K" => n,
            _ => return None,
        };
        self.at += 1;
        Some(k)
    }
    fn temperature(&mut self) -> Result<f64, String> {
        let n = self.need("a temperature")?;
        let k = self.kelvin(n).ok_or("a temperature needs C or K")?;
        warm(k)
    }
    /// Several lengths with one unit, in metres.
    fn lengths(&mut self) -> Result<Vec<f64>, String> {
        let mut out = vec![self.need("a size")?];
        while self.peek() == Some("x") {
            self.at += 1;
            out.push(self.need("a size")?);
        }
        let unit = match self.next() {
            Some("m") => 1.0,
            Some("cm") => 1e-2,
            Some("mm") => 1e-3,
            Some("um" | "µm") => 1e-6,
            other => {
                return Err(format!("a size needs a unit such as mm, not “{}”", other.unwrap_or("nothing")));
            }
        };
        if out.iter().any(|v| *v <= 0.0) {
            return Err("a size must be more than nothing".into());
        }
        Ok(out.into_iter().map(|v| v * unit).collect())
    }
    /// Milligrams of dye in a litre.
    fn dye(&mut self) -> Result<f64, String> {
        let n = self.need("milligrams of dye in a litre")?;
        self.at += usize::from(self.peek() == Some("mg/L"));
        if !(0.0..=DARKEST).contains(&n) {
            return Err(format!("from 0 to {DARKEST} mg of dye stay dissolved in a litre"));
        }
        Ok(n)
    }
    fn material(&mut self) -> Result<&'static Material, String> {
        let first = self.next().ok_or("a body needs a material")?;
        // Two words first: silica glass, window glass.
        let two = format!("{first} {}", self.peek().unwrap_or(""));
        if let Some(m) = Material::find(&two) {
            self.at += 1;
            return Ok(m);
        }
        Material::find(first).ok_or_else(|| {
            let all: Vec<_> = Material::all().iter().map(|m| m.id.as_str()).collect();
            format!("“{first}” is not among the known materials: {}", all.join(", "))
        })
    }
    fn end(&mut self) -> Result<End, String> {
        let e = |axis, far| Ok(End { axis, far });
        match self.next() {
            Some("left") => e(0, false),
            Some("right") => e(0, true),
            Some("front") => e(1, false),
            Some("back") => e(1, true),
            Some("bottom") => e(2, false),
            Some("top") => e(2, true),
            _ => Err("say which end: left, right, front, back, bottom or top".into()),
        }
    }
}
fn warm(k: f64) -> Result<f64, String> {
    if (200.0..=4000.0).contains(&k) {
        Ok(k)
    } else {
        Err("temperatures from 200 K to 4000 K are known here".into())
    }
}

fn solid(kind: &str, w: &mut Words) -> Result<Option<Solid>, String> {
    let wants = match kind {
        "ball" | "cube" => 1,
        "rod" | "wire" | "disc" | "cone" | "prism" | "lens" => 2,
        "block" | "tube" | "ring" | "cup" | "nut" => 3,
        _ => return Ok(None),
    };
    let s = w.lengths()?;
    if s.len() != wants {
        return Err(format!("a {kind} needs {wants} size{}", if wants == 1 { "" } else { "s" }));
    }
    let fits = |ok: bool, why: &str| if ok { Ok(()) } else { Err(why.to_owned()) };
    Ok(Some(match kind {
        "ball" => Solid::ball(s[0]),
        "cube" => Solid::block([s[0]; 3]),
        "block" => Solid::block([s[0], s[1], s[2]]),
        "rod" | "wire" => Solid::rod(s[0], s[1]),
        "disc" => Solid::disc(s[0], s[1]),
        "cone" => Solid::cone(s[0], s[1]),
        "prism" => Solid::prism(s[0], s[1]),
        "lens" => {
            fits(2.0 * s[1] > s[0], "the faces of a lens bend too much for its width")?;
            Solid::lens(s[0], s[1])
        }
        "tube" | "ring" | "nut" => {
            fits(s[1] < s[0], "the hole must be smaller than the body")?;
            match kind {
                "tube" => Solid::tube(s[0], s[1], s[2]),
                "ring" => Solid::ring(s[0], s[1], s[2]),
                _ => Solid::nut(s[0], s[1], s[2]),
            }
        }
        _ => {
            fits(2.0 * s[2] < s[0] && s[2] < s[1], "the wall must be thinner than the cup")?;
            Solid::cup(s[0], s[1], s[2])
        }
    }))
}

/// Half the sizes of a block, seen along one of its axes.
fn boxed(s: &Solid, axis: usize) -> V {
    let half = mul(sub(s.hi, s.lo), 0.5);
    [half[(axis + 1) % 3], half[(axis + 2) % 3], half[axis]]
}
/// How a magnet of this shape is magnetised: along its axis, otherwise upwards.
fn poles(kind: &str, s: &Solid) -> Result<Way, String> {
    let half = mul(sub(s.hi, s.lo), 0.5);
    let round = |axis: usize, hole: f64| Way {
        pole: Pole::Round([half[(axis + 1) % 3], half[axis], hole]),
        axis,
        back: false,
    };
    Ok(match kind {
        "ball" => Way { pole: Pole::Ball(half[0]), axis: 2, back: false },
        "cube" | "block" => Way { pole: Pole::Block(boxed(s, 2)), axis: 2, back: false },
        "rod" | "wire" => round(0, 0.0),
        "disc" => round(2, 0.0),
        "tube" | "ring" => {
            let axis = if kind == "tube" { 0 } else { 2 };
            // The volume tells the hole.
            let ([r, h, _], volume) = (
                match round(axis, 0.0).pole {
                    Pole::Round(r) => r,
                    _ => unreachable!(),
                },
                s.size()[0],
            );
            round(axis, (r * r - volume / (std::f64::consts::TAU * h)).max(0.0).sqrt())
        }
        _ => {
            return Err(format!(
                "the field of a {kind} is not known here; a magnet can be a ball, cube, block, rod, disc, tube or ring"
            ));
        }
    })
}

impl World {
    /// One thing in each line, for example `ball 20 mm iron 1200 C at -30 0 finish satin`. The shape and its size come
    /// first, then the material, then anything else in any order. `#` starts a remark.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut world = Self::default();
        for (i, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").replace('×', " x ").replace(',', " ");
            let mut w = Words { all: line.split_whitespace().collect(), at: 0 };
            let Some(first) = w.next() else { continue };
            let told = |e: String| format!("Line {}: {e}.", i + 1);
            match first {
                "air" | "room" => {
                    world.room = w.temperature().map_err(told)?;
                }
                "vacuum" => world.air = false,
                "floating" => (world.bare, world.gravity) = (true, 0.0),
                "gravity" => {
                    world.gravity = w.need("m/s²").map_err(told)?;
                    if !(0.0..=300.0).contains(&world.gravity) {
                        return Err(told(
                            "gravity from 0 to 300 m/s²; the Earth pulls with 9.81, the Moon with 1.62"
                                .into(),
                        ));
                    }
                }
                "friction" => {
                    world.friction = w.need("a number").map_err(told)?;
                    if !(0.0..=2.0).contains(&world.friction) {
                        return Err(told("friction from 0 to 2".into()));
                    }
                }
                "light" => {
                    world.lux = if w.peek() == Some("off") { 0.0 } else { w.need("lux").map_err(told)? };
                    if !(0.0..=200_000.0).contains(&world.lux) {
                        return Err(told("light between 0 and 200000 lux".into()));
                    }
                }
                "ink" => world.inks.push(Self::ink(&mut w).map_err(told)?),
                "press" => world.pokes.push(Self::poke(&mut w).map_err(told)?),
                "sun" => world.sun = Some(Self::sun(&mut w).map_err(told)?),
                "mist" => {
                    world.mist = w.need("a number").map_err(told)?;
                    if !(0.0..=20.0).contains(&world.mist) {
                        return Err(told(
                            "mist from 0 to 20; at 1, a tenth of the light is gone after 105 mm".into(),
                        ));
                    }
                }
                kind => {
                    let mut b = Self::body(kind, &mut w, world.room).map_err(told)?;
                    b.line = i;
                    world.bodies.push(b);
                }
            }
        }
        if world.bodies.len() > crate::MOST {
            return Err(format!("At most {} bodies fit in one world.", crate::MOST));
        }
        Ok(world)
    }
    /// Whether a body will move by its own weight if nothing holds it up.
    pub fn falls(&self, b: &Body) -> bool {
        !self.bare && !b.fixed && self.gravity > 0.0
    }
    /// The middle of all bodies, and a distance from it that holds them all.
    pub fn extent(&self) -> (V, f64) {
        let mut balls = vec![];
        for b in &self.bodies {
            let s = &b.part.solid;
            let (p, r) = (b.pose.outer(mul(add(s.lo, s.hi), 0.5)), 0.5 * len(sub(s.hi, s.lo)));
            balls.push((p, r));
            if self.falls(b) && p[2] > 2.0 * r {
                balls.push(([p[0], p[1], r], r));
            }
        }
        if balls.is_empty() {
            return ([0.0; 3], 0.05);
        }
        let lo: V = std::array::from_fn(|k| balls.iter().map(|b| b.0[k] - b.1).fold(f64::MAX, f64::min));
        let hi: V = std::array::from_fn(|k| balls.iter().map(|b| b.0[k] + b.1).fold(f64::MIN, f64::max));
        let mid = mul(add(lo, hi), 0.5);
        (mid, balls.iter().map(|b| len(sub(b.0, mid)) + b.1).fold(0.0, f64::max))
    }
    /// Where the sun's light is to be seen: places, and how far around each.
    pub fn sunlit(&self) -> Vec<(V, f64)> {
        let Some(s) = self.sun else { return vec![] };
        let (mid, _) = self.extent();
        let row = s.every * (s.slits - 1) as f64;
        let wide = 0.5 * len([s.size[0], s.size[1], row]);
        let down = -s.along[2];
        // As far behind the things as it has come until there, or to where it meets the bench.
        let far = len(sub(mid, s.from)).min(0.12);
        let goes = far.min(mid[2].max(0.0) / down.max(1e-3));
        let mut all = vec![(mad(mid, s.along, goes), wide)];
        // Where glass turns it, a few ways in two colours say where it goes instead.
        let mut turned = vec![];
        for (o, um) in s.ways().into_iter().flat_map(|o| [(o, 0.45), (o, 0.65)]) {
            turned.extend(self.turned(o, s.along, um, far).map(|p| (p, 0.25 * wide)));
        }
        if turned.len() > 9 {
            all = turned;
        }
        // What comes in from high above shows nothing of its way there.
        if down < 0.25 && len(sub(s.from, mid)) < 0.3 {
            all.push((s.from, wide));
        }
        if down > 1e-3 {
            let lands = mad(s.from, s.along, s.from[2] / down);
            if len(sub(lands, mid)) < 0.3 {
                all.push((lands, wide));
            }
        }
        all
    }
    /// Where light of this wavelength ends up that runs through clear things: on the bench or on something else, or so `far`
    /// behind the last of them. Nowhere if it meets no clear thing.
    fn turned(&self, o: V, d: V, um: f64, far: f64) -> Option<V> {
        let Run { at, way, turns, on } = self.run(o, d, um)?;
        let bench = if way[2] < 0.0 { -at[2] / way[2] } else { f64::MAX };
        (turns > 0).then(|| if on.is_some() { at } else { mad(at, way, bench.min(far)) })
    }
    /// Follows light through clear things, until it meets something that lets none through or runs on with nothing in its way.
    fn run(&self, mut o: V, mut d: V, um: f64) -> Option<Run> {
        let mut inside = None;
        for turn in 0..24 {
            let hits = self.bodies.iter().enumerate().filter(|(i, b)| {
                // Water and what melts are left to the picture.
                b.blob.is_none() && inside.is_none_or(|k| k == *i)
            });
            let hits = hits.filter_map(|(i, b)| {
                let (p, q) = (b.pose.inner(o), b.pose.inner_way(d));
                b.part.solid.meet(p, q, 1e-7, inside.is_some()).map(|m| (i, m.t, b.pose.outer_way(m.normal)))
            });
            let bench = if d[2] < 0.0 && inside.is_none() { -o[2] / d[2] } else { f64::MAX };
            let Some((i, t, n)) = hits.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|h| h.1 < bench) else {
                return inside.is_none().then_some(Run { at: o, way: d, turns: turn, on: None });
            };
            let (b, m) = (&self.bodies[i], self.bodies[i].part.material);
            if b.part.skin.is_some() || m.opaque() || m.absorption(um, b.kelvin) * t.min(0.01) > 3.0 {
                return Some(Run { at: mad(o, d, t), way: d, turns: turn, on: Some((i, -dot(n, d))) });
            }
            let (n, c) =
                if inside.is_some() { (mul(n, -1.0), -dot(mul(n, -1.0), d)) } else { (n, -dot(n, d)) };
            let index = m.index(um, b.kelvin).n;
            let e = if inside.is_some() { index } else { 1.0 / index };
            o = mad(o, d, t);
            let rest = 1.0 - e * e * (1.0 - c * c);
            if rest < 0.0 {
                d = mad(d, n, 2.0 * c);
            } else {
                d = unit(mad(mul(d, e), n, e * c - rest.sqrt()));
                inside = if inside.is_some() { None } else { Some(i) };
            }
        }
        None
    }
    /// Lux that the sun brings to white stone, about, straight or through glass: a camera has to be ready for that.
    pub fn sun_on_white(&self) -> f64 {
        let Some(s) = self.sun else { return 0.0 };
        if !self.bodies.iter().any(|b| b.part.white()) {
            return 0.0;
        }
        let wide = s.size[0].min(s.size[1]);
        let mut most = 0.0f64;
        for o in s.ways() {
            let ends = [0.45, 0.65].map(|um| {
                let r = self.run(o, s.along, um)?;
                r.on.filter(|(i, _)| self.bodies[*i].part.white()).map(|(_, c)| (r.at, r.turns, c))
            });
            let Some((p, turns, c)) = ends.into_iter().flatten().next() else { continue };
            // Behind glass the colours lie side by side, each as wide as the opening and the disc of the sun make it.
            let gap = if let [Some(a), Some(b)] = ends { len(sub(a.0, b.0)) } else { wide };
            let spread = if turns > 0 { wide / (wide + gap + s.wide * len(sub(p, o))) } else { 1.0 };
            most = most.max(s.lux * c * spread);
        }
        most
    }
    /// Such as `press 300 N from 0 0 80`, or `press 300 N from 80 0 20 along -1 0 0`.
    fn poke(w: &mut Words) -> Result<Poke, String> {
        let newton = w.need("N")?;
        w.at += usize::from(w.peek() == Some("N"));
        if !(0.0..=HARDEST).contains(&newton) {
            return Err(format!("from 0 to {HARDEST} N can press on something"));
        }
        let (mut from, mut along) = (None, [0.0, 0.0, -1.0]);
        while let Some(word) = w.next() {
            let mut three = || -> Result<V, String> {
                Ok([w.need("three numbers")?, w.need("three numbers")?, w.need("three numbers")?])
            };
            match word {
                "from" => from = Some(mul(three()?, 1e-3)),
                "along" => along = three()?,
                _ => return Err(format!("“{word}” means nothing here")),
            }
        }
        if len(along) < 1e-9 {
            return Err("along needs a direction, such as 0 0 -1".into());
        }
        let from = from.ok_or("where does it press from? Say from and three numbers in mm")?;
        Ok(Poke { from, along: unit(along), newton })
    }
    /// Which places of which bodies are pressed on.
    pub fn presses(&self) -> Vec<Press> {
        let meets = |p: &Poke| {
            let met = self.bodies.iter().enumerate().filter_map(|(body, b)| {
                let (o, d) = (b.pose.inner(p.from), b.pose.inner_way(p.along));
                let m = b.part.solid.meet(o, d, 0.0, false)?;
                Some((m.t, Press { body, at: mad(o, d, m.t), force: mul(p.along, p.newton) }))
            });
            met.min_by(|a, b| a.0.total_cmp(&b.0)).map(|m| m.1)
        };
        self.pokes.iter().filter_map(meets).collect()
    }
    /// Such as `sun 1 x 12 mm from -90 0 12 to 0 0 4`, with `slits 5 every 4`, or `sun 30 mm from 0 0 100 to 0 0 0`, which is
    /// round.
    fn sun(w: &mut Words) -> Result<Sun, String> {
        let (size, round) = match w.lengths()?[..] {
            [d] => ([d, d], true),
            [x, y] => ([x, y], false),
            _ => return Err("an opening is round and has one size, or it has two".into()),
        };
        let (mut from, mut to) = (None, [0.0; 3]);
        let mut sun = Sun {
            from: [0.0; 3],
            along: [0.0, 0.0, -1.0],
            size,
            round,
            slits: 1,
            every: 4.0 * size[0],
            wide: Sun::WIDE,
            lux: Sun::LUX,
        };
        while let Some(word) = w.next() {
            let mut three = || -> Result<V, String> {
                Ok([w.need("three numbers")?, w.need("three numbers")?, w.need("three numbers")?])
            };
            match word {
                "from" => from = Some(mul(three()?, 1e-3)),
                "to" => to = mul(three()?, 1e-3),
                "slits" if !round => {
                    let n = w.need("a number")?;
                    if !(1.0..=50.0).contains(&n) {
                        return Err("from 1 to 50 slits".into());
                    }
                    sun.slits = n as u32;
                }
                "every" => sun.every = w.need("millimetres")? * 1e-3,
                "wide" => {
                    let degrees = w.need("degrees")?;
                    if !(0.0..=40.0).contains(&degrees) {
                        return Err("a sun from 0 to 40 degrees wide; the real one has 0.53".into());
                    }
                    sun.wide = degrees.to_radians();
                }
                _ => return Err(format!("“{word}” means nothing here")),
            }
        }
        if sun.slits > 1 && sun.every < size[0] {
            return Err("the slits would run into each other".into());
        }
        sun.from = from.ok_or("where is the opening? Say from and three numbers in mm")?;
        let way = sub(to, sun.from);
        if len(way) < 1e-6 {
            return Err("the light has to go somewhere else than where it comes from".into());
        }
        sun.along = unit(way);
        Ok(sun)
    }
    /// Such as `ink 6 mm 500 mg/L at 0 0 40`.
    fn ink(w: &mut Words) -> Result<Drop, String> {
        let &[wide] = &w.lengths()?[..] else { return Err("a drop has one size".into()) };
        let strength = w.dye()?;
        let mut at = [0.0; 3];
        match w.next() {
            Some("at") => (),
            _ => return Err("where is the drop? Say at and three numbers in mm".into()),
        }
        for v in &mut at {
            *v = w.need("three numbers")? * 1e-3;
        }
        match w.next() {
            Some(word) => Err(format!("“{word}” means nothing here")),
            None => Ok(Drop { at, wide, strength }),
        }
    }
    fn body(kind: &str, w: &mut Words, room: f64) -> Result<Body, String> {
        let solid = solid(kind, w)?.ok_or_else(|| {
            format!(
                "“{kind}” is not a shape. Known are ball, cube, block, rod, wire, tube, disc, ring, cup, cone, prism, lens and nut"
            )
        })?;
        let material = w.material()?;
        let least = [0, 1, 2].map(|k| solid.hi[k] - solid.lo[k]).into_iter().fold(f64::MAX, f64::min);
        let mut part = Part {
            solid,
            material,
            skin: None,
            oxide: None,
            north: None,
            film: false,
            rough: 0.12,
            edge: 0.03 * least,
            dyed: 0.0,
        };
        if !material.opaque() {
            part.rough = 0.0;
        }
        if material.hard().is_some() {
            part.north = Some(poles(kind, &part.solid)?);
        }
        let mut b = (None, room, vec![], 0.0);
        let (mut fixed, mut speed, mut spin) = (false, [0.0; 3], [0.0; 3]);
        let (mut at, mut up) = ([0.0; 2], None);
        let mut pose = Pose::default();
        while let Some(word) = w.peek() {
            if let Some(n) = w.number() {
                b.1 = w
                    .kelvin(n)
                    .ok_or_else(|| format!("what is {n}? A temperature needs C or K"))
                    .and_then(warm)?;
                continue;
            }
            w.at += 1;
            match word {
                "at" => {
                    at = [w.need("a place")? * 1e-3, w.need("two numbers")? * 1e-3];
                    up = w.number().map(|z| z * 1e-3);
                }
                "turn" => {
                    let by = w.need("degrees")?.to_radians();
                    let axis = match w.peek() {
                        Some("x") => [1.0, 0.0, 0.0],
                        Some("y") => [0.0, 1.0, 0.0],
                        Some("z") => [0.0, 0.0, 1.0],
                        _ => [0.0; 3],
                    };
                    w.at += usize::from(axis != [0.0; 3]);
                    pose = pose.turned(if axis == [0.0; 3] { [0.0, 0.0, 1.0] } else { axis }, by);
                }
                "stand" => pose = pose.turned([0.0, 1.0, 0.0], -std::f64::consts::FRAC_PI_2),
                "finish" => {
                    part.rough =
                        match w.next() {
                            Some("mirror") => 0.0,
                            Some("polished") => 0.03,
                            Some("satin") => 0.12,
                            Some("matte") => 0.3,
                            Some("rough") => 0.5,
                            Some(n) => n.parse().ok().filter(|v| (0.0..=1.0).contains(v)).ok_or(
                                "a finish is mirror, polished, satin, matte, rough or a number up to 1",
                            )?,
                            None => return Err("which finish?".into()),
                        }
                }
                "skin" => part.skin = Some(w.material()?),
                "oxide" => {
                    part.oxide = Some(w.need("nanometres")?.clamp(0.0, 1e5));
                    w.at += usize::from(w.peek() == Some("nm"));
                    if material.oxide().is_none() {
                        return Err(format!("how {} oxidises is not in this collection", material.name));
                    }
                }
                "north" => {
                    let Some(way) = &mut part.north else {
                        return Err(format!("{} is no magnet", material.name));
                    };
                    let end = w.end()?;
                    match way.pole {
                        Pole::Block(_) => way.pole = Pole::Block(boxed(&part.solid, end.axis)),
                        Pole::Round(_) if end.axis != way.axis => {
                            return Err(format!("this {kind} is magnetised along its own axis"));
                        }
                        _ => {}
                    }
                    (way.axis, way.back) = (end.axis, !end.far);
                }
                "film" => {
                    if !matches!(kind, "block" | "cube" | "disc") {
                        return Err(
                            "a viewing film needs something flat to lie on: a block, a cube or a disc".into(),
                        );
                    }
                    // Its foil is clear plastic, and light treats that much like glass.
                    (part.film, part.skin) = (true, Material::find("glass"));
                }
                "dyed" => {
                    part.dyed = w.dye()?;
                    if !inked(material) {
                        return Err(format!("this dye colours water and ice, not {}", material.name));
                    }
                }
                "edge" => part.edge = w.need("millimetres")?.clamp(0.0, 1e3 * least) * 1e-3,
                "hold" => {
                    let end = w.end()?;
                    b.2.push(Drive::Hold { end, kelvin: w.temperature()? });
                }
                "feed" => {
                    let end = w.end()?;
                    let watts = w.need("watts")?;
                    w.at += usize::from(w.peek() == Some("W"));
                    b.2.push(Drive::Feed { end, watts });
                }
                "current" => {
                    b.3 = w.need("amperes")?;
                    w.at += usize::from(w.peek() == Some("A"));
                    if part.solid.wire.is_none() || material.resistivity(ZERO).is_none() {
                        return Err("a current needs a metal rod, wire, tube or block".into());
                    }
                }
                "fixed" => fixed = true,
                "moving" => {
                    for v in &mut speed {
                        *v = w.need("three speeds in m/s")?;
                    }
                    if len(speed) > 20.0 {
                        return Err("nothing here may start faster than 20 m/s".into());
                    }
                }
                "spinning" => {
                    let turns = w.need("turns per second")?;
                    let k = match w.next() {
                        Some("x") => 0,
                        Some("y") => 1,
                        Some("z") => 2,
                        _ => return Err("spinning around x, y or z?".into()),
                    };
                    if turns.abs() > 200.0 {
                        return Err("nothing here may spin more than 200 times per second".into());
                    }
                    spin[k] += turns * std::f64::consts::TAU;
                }
                "name" => b.0 = w.next().map(str::to_owned),
                _ => return Err(format!("“{word}” means nothing here")),
            }
        }
        if part.film {
            // Foil is never as smooth as a mirror.
            part.rough = part.rough.max(0.07);
        }
        if !b.2.is_empty() || b.3 != 0.0 {
            material
                .conducts()
                .then_some(())
                .ok_or(format!("the heat of {} was never measured in this collection", material.name))?;
        }
        pose.at = [at[0], at[1], 0.0];
        pose.at[2] = up.unwrap_or(0.0) - lowest(&part.solid, &pose);
        let name = b.0.unwrap_or_else(|| format!("{} {kind}", material.name));
        // A wire hangs between its clamps, and water has nowhere to go here.
        let ghost = material.stiffness(b.1).is_none();
        let fixed = fixed || b.3 != 0.0 || ghost;
        Ok(Body {
            name,
            part,
            pose,
            kelvin: b.1,
            drives: b.2,
            current: b.3,
            fixed,
            speed,
            spin,
            line: 0,
            blob: None,
            worn: 0,
            ghost,
        })
    }
}

/// Height of a body's lowest point, seen from its middle.
pub fn lowest(s: &Solid, pose: &Pose) -> f64 {
    let p = Pose { at: [0.0; 3], ..*pose };
    let (mut best, mut mid) = (f64::MAX, [0.0; 2]);
    let r = len(s.hi).max(len(s.lo));
    let mut reach = r;
    for _ in 0..6 {
        let from = mid;
        for i in 0..41 * 41 {
            let [x, y] = [i % 41, i / 41].map(|q| (q as f64 / 20.0 - 1.0) * reach);
            let o = [from[0] + x, from[1] + y, -2.0 * r];
            if let Some(m) = s.meet(p.inner(o), p.inner_way([0.0, 0.0, 1.0]), 0.0, false)
                && m.t - 2.0 * r < best - 1e-12
            {
                (best, mid) = (m.t - 2.0 * r, [o[0], o[1]]);
            }
        }
        reach *= 0.1;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_world_in_a_few_words() {
        let w = World::read(
            "room 20 C\nlight 500 lux\n# a hot ball\nball 20 mm iron 1200 C at -30 0 finish satin skin magnetite\n\
             rod 8 x 120 mm copper hold left 100 C at 0 30\nprism 25 × 60 mm silica glass turn 30\nwire 0.2x50 mm W current 3 A",
        );
        // Sizes may also be written without spaces only when they stay readable.
        assert!(w.is_err());
        let w = World::read(
            "ball 20 mm iron 1200 C at -30 0 skin magnetite\nblock 10 x 20 x 30 mm silica glass 300 K stand",
        )
        .unwrap();
        assert_eq!(w.bodies.len(), 2);
        let b = &w.bodies[0];
        assert!((b.kelvin - 1473.15).abs() < 1e-9 && (b.pose.at[2] - 0.01).abs() < 1e-6, "{:?}", b.pose);
        assert_eq!(b.part.face().id, "magnetite");
        assert!((w.bodies[1].pose.at[2] - 0.005).abs() < 1e-6, "{:?}", w.bodies[1].pose);
    }
    #[test]
    fn a_press_finds_the_first_thing_in_its_way() {
        let w = World::read(
            "cube 20 mm iron\ncube 10 mm copper at 0 0 20\npress 300 N from 2 0 80\npress 5 N from 80 0 7 along -2 0 0\npress 9 N from 50 0 80",
        );
        let p = w.unwrap().presses();
        assert_eq!(p.iter().map(|p| p.body).collect::<Vec<_>>(), [1, 0]);
        assert!(
            len(sub(p[0].at, [0.002, 0.0, 0.005])) < 1e-9 && len(sub(p[0].force, [0.0, 0.0, -300.0])) < 1e-9,
            "{:?}",
            p[0]
        );
        assert!(
            len(sub(p[1].at, [0.01, 0.0, -0.003])) < 1e-9 && len(sub(p[1].force, [-5.0, 0.0, 0.0])) < 1e-9,
            "{:?}",
            p[1]
        );
    }
    #[test]
    fn mistakes_are_explained() {
        for (text, word) in [
            ("bal 20 mm iron", "not a shape"),
            ("ball 20 mm unobtainium", "known materials"),
            ("ball 20 iron", "unit"),
            ("ball 20 mm iron 9000 C", "4000 K"),
            ("ball 20 mm iron 100", "C or K"),
            ("tube 10 x 12 x 50 mm iron", "smaller"),
            ("rod 5 x 50 mm silica current 2 A", "metal"),
            ("ball 20 mm iron nonsense", "nonsense"),
            ("ball 20 mm iron moving 1 2", "speeds"),
            ("ball 20 mm iron spinning 2", "around"),
            ("press 300 N", "from"),
            ("press 300 N from 0 0 80 along 0 0 0", "direction"),
        ] {
            let e = World::read(text).unwrap_err();
            assert!(e.contains(word) && e.starts_with("Line 1"), "{text}: {e}");
        }
    }
    #[test]
    fn bodies_stand_on_the_bench() {
        for (s, turn, want) in [
            (Solid::ball(0.02), 0.0, -0.01),
            (Solid::rod(0.01, 0.1), 0.0, -0.005),
            (Solid::prism(0.02, 0.05), 0.0, -0.02 / (2.0 * 3f64.sqrt())),
            (Solid::block([0.02, 0.02, 0.02]), 45.0, -0.01 * 2f64.sqrt()),
        ] {
            let p = Pose::default().turned([1.0, 0.0, 0.0], f64::to_radians(turn));
            assert!((lowest(&s, &p) - want).abs() < 2e-6, "{} {}", s.name, lowest(&s, &p));
        }
    }
}
