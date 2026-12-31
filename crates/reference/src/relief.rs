//! Shapes and textures for the eye only: round edges, solder fillets, ink, a film that follows what lies under it, and
//! noise. No solver reads any of this. `tracer.wgsl` repeats every function here in single precision.
use crate::{
    Hole, Ray, Solid,
    solid::{Kind, unit2},
};
use gnostic_frames::{Vec3, add, dot, norm, scale, sub};

/// Heights on a grid, drawn as a smooth surface (a quadratic B-spline, whose slope has no steps).
#[derive(Clone, Debug, PartialEq)]
pub struct Relief {
    /// Place of the first value.
    pub low: [f64; 2],
    pub pitch: f64,
    pub count: [u32; 2],
    /// Height that 0 stands for, and metres per step.
    pub base: f64,
    pub step: f64,
    /// No place is steeper, and none is bent upwards more: change of slope per metre in any direction.
    pub steep: f64,
    pub bent: f64,
    pub values: Vec<u16>,
    /// Share of copper around a place, as the light that wanders in the laminate meets it: 65535 is copper on all sides.
    /// One value for every second one of the film's along x and along y, or none at all.
    pub around: Vec<u16>,
}
impl Relief {
    pub fn of(low: [f64; 2], pitch: f64, count: [u32; 2], heights: &[f64]) -> Self {
        let (a, b) = heights.iter().fold((f64::MAX, f64::MIN), |m, h| (m.0.min(*h), m.1.max(*h)));
        let step = ((b - a) / 65535.0).max(1e-15);
        let values: Vec<u16> = heights.iter().map(|h| ((h - a) / step).round() as u16).collect();
        // The slope of such a surface lies between the slopes from value to value.
        let wide = count[0] as usize;
        let most = |next: usize| {
            let pairs = values.iter().zip(values.iter().skip(next)).enumerate();
            let inside = pairs.filter(|(k, _)| next > 1 || (k + 1) % wide != 0);
            inside.map(|(_, (a, b))| a.abs_diff(*b)).max().unwrap_or(0) as f64
        };
        let steep = most(1).hypot(most(wide)) * step / pitch;
        // How it is bent along x, along y and across lies between the second differences of the values.
        let (mut hollow, mut twist) = (0, 0);
        for (k, v) in values.iter().enumerate() {
            let (x, y) = (k % wide, k / wide);
            let at = |k: usize| values[k] as i64;
            let own = 2 * *v as i64;
            if x > 0 && x + 1 < wide {
                hollow = hollow.max(at(k - 1) + at(k + 1) - own);
            }
            if y > 0 && y + 1 < count[1] as usize {
                hollow = hollow.max(at(k - wide) + at(k + wide) - own);
            }
            if x > 0 && y > 0 {
                twist = twist.max((at(k) + at(k - wide - 1) - at(k - 1) - at(k - wide)).abs());
            }
        }
        // At the rim the last value goes on, which bends the surface there by no more than its slope.
        let rim = most(1).max(most(wide));
        let bent = ((hollow as f64).max(rim) + twist as f64) * step / (pitch * pitch);
        Self { low, pitch, count, base: a, step, steep, bent, values, around: vec![] }
    }
    /// How many values of [`Self::around`] there are.
    pub fn sparse(&self) -> [u32; 2] {
        self.count.map(|n| n.div_ceil(2))
    }
    pub fn top(&self) -> f64 {
        self.base + 65535.0 * self.step
    }
    /// Height and slope at a place. Beyond the edge the last value goes on.
    pub fn at(&self, p: [f64; 2]) -> (f64, [f64; 2]) {
        let (h, s) = self.smooth(&self.values, self.count, self.pitch, p);
        (self.base + self.step * h, s.map(|s| s * self.step / self.pitch))
    }
    /// The share of copper around a place.
    pub fn copper(&self, p: [f64; 2]) -> f64 {
        self.smooth(&self.around, self.sparse(), 2.0 * self.pitch, p).0 / 65535.0
    }
    fn smooth(&self, values: &[u16], count: [u32; 2], pitch: f64, p: [f64; 2]) -> (f64, [f64; 2]) {
        let q = [0, 1].map(|k| (p[k] - self.low[k]) / pitch);
        let near = q.map(f64::round);
        let f = [0, 1].map(|k| q[k] - near[k]);
        let w = f.map(|f| [0.5 * (0.5 - f).powi(2), 0.75 - f * f, 0.5 * (0.5 + f).powi(2)]);
        let d = f.map(|f| [f - 0.5, -2.0 * f, f + 0.5]);
        let (mut h, mut s) = (0.0, [0.0; 2]);
        for y in 0..3 {
            for x in 0..3 {
                let i = (near[0] as i64 + x as i64 - 1).clamp(0, count[0] as i64 - 1) as usize;
                let j = (near[1] as i64 + y as i64 - 1).clamp(0, count[1] as i64 - 1) as usize;
                let v = values[j * count[0] as usize + i] as f64;
                h += w[0][x] * w[1][y] * v;
                s[0] += d[0][x] * w[1][y] * v;
                s[1] += w[0][x] * d[1][y] * v;
            }
        }
        (h, s)
    }
}

fn hash(v: u32) -> u32 {
    let x = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
    (x >> 22) ^ x
}
/// From 0 to 1, the same for the same corner of the grid.
fn knot(i: [i32; 3], salt: u32) -> f64 {
    let h = hash((i[0] as u32) ^ hash((i[1] as u32) ^ hash((i[2] as u32) ^ hash(salt))));
    (h >> 8) as f64 / 16777216.0
}
/// Smooth random numbers in space, about -1 to 1 with a standard deviation of 0.40, and their gradient. Along any
/// plane the gradient has a root mean square of [`STEEP`].
pub fn noise(p: Vec3, salt: u32) -> (f64, Vec3) {
    let low = p.map(f64::floor);
    let f = [0, 1, 2].map(|k| p[k] - low[k]);
    let w = f.map(|f| f * f * f * (f * (f * 6.0 - 15.0) + 10.0));
    let d = f.map(|f| 30.0 * f * f * (f * (f - 2.0) + 1.0));
    let (mut v, mut g) = (0.0, [0.0; 3]);
    for c in 0..8 {
        let bit = [c & 1, c >> 1 & 1, c >> 2 & 1];
        let k = 2.0 * knot([0, 1, 2].map(|a| low[a] as i32 + bit[a]), salt) - 1.0;
        let x = [0, 1, 2].map(|a| if bit[a] == 1 { w[a] } else { 1.0 - w[a] });
        let y = [0, 1, 2].map(|a| if bit[a] == 1 { d[a] } else { -d[a] });
        v += k * x[0] * x[1] * x[2];
        g[0] += k * y[0] * x[1] * x[2];
        g[1] += k * x[0] * y[1] * x[2];
        g[2] += k * x[0] * x[1] * y[2];
    }
    (v, g)
}
pub const STEEP: f64 = 1.084;
/// How deep a place lies in a round grain, 0 outside and 1 in its middle, and a number of its own from 0 to 1. Of all
/// cells of side 1 a share of `share` holds a grain.
pub fn grain(p: Vec3, share: f64, salt: u32) -> (f64, f64) {
    let cell = p.map(|x| x.floor() as i32);
    if knot(cell, salt) >= share {
        return (0.0, 0.0);
    }
    let own = knot(cell, salt ^ 0x51);
    let r = 0.12 + 0.36 * own * own;
    let middle = [0u32, 1, 2].map(|a| r + (1.0 - 2.0 * r) * knot(cell, salt ^ (0x91 + a)));
    let d = norm([0, 1, 2].map(|a| p[a] - cell[a] as f64 - middle[a]));
    ((1.0 - d / r).max(0.0), own)
}

/// The same for flakes of uneven outline that lie on a level face: none is ever cut to a dot. Only x and y count.
pub fn flake(p: Vec3, share: f64, salt: u32) -> f64 {
    let cell = [p[0].floor() as i32, p[1].floor() as i32, 0];
    if knot(cell, salt) >= share {
        return 0.0;
    }
    let own = knot(cell, salt ^ 0x51);
    let r = 0.20 + 0.18 * own * own;
    let middle = [0u32, 1].map(|a| r + (1.0 - 2.0 * r) * knot(cell, salt ^ (0x91 + a)));
    let d = (p[0] - cell[0] as f64 - middle[0]).hypot(p[1] - cell[1] as f64 - middle[1]);
    (1.0 - d / r + 0.35 * noise([4.5 * p[0], 4.5 * p[1], 0.0], salt).0).clamp(0.0, 1.0) * f64::from(d < r)
}

/// Turns the cells of a grain so that no cut runs along their rows.
pub fn askew(p: Vec3) -> Vec3 {
    ASKEW.map(|a| dot(a, p))
}
const ASKEW: [Vec3; 3] = [[0.7364, 0.4243, -0.5270], [-0.6184, 0.7373, -0.2716], [0.2733, 0.5259, 0.8053]];

/// Steepest slope that a walk has to expect of a film and of the rim of ink.
const GENTLE: f64 = 0.7;
const SHARP: f64 = 3.0;
fn flat(steep: f64) -> f64 {
    1.0 / (1.0 + steep * steep).sqrt()
}
/// Beside a shape but above it there is air: never so little that it looks like a surface.
const AIR: f64 = 4e-8;
/// Radius of the upright edges of a block that solder climbs.
const CORNER: f64 = 85e-6;
/// How far the rim of a dipped terminal stands back at the sides, in half widths of the body.
const BOWED: f64 = 0.16;
/// Bumps bring the surface nearer than its smooth shape says, by at most this share of a step.
fn calm(steep: f64) -> f64 {
    1.0 / (1.0 + 3.0 * steep)
}
impl Kind {
    /// Met by walking along the ray rather than by formula.
    pub fn walked(self) -> bool {
        matches!(self, Self::Cushion | Self::Stroke | Self::Fillet | Self::Drape)
    }
}
impl Solid {
    /// Never more than the distance to the surface from a place outside, below zero inside.
    pub fn gap(&self, at: Vec3, holes: &[Hole], relief: Option<&Relief>) -> f64 {
        let q = self.turned(sub(at, self.centre), false);
        match self.kind {
            Kind::Cushion => {
                // `lean` tells which end wanders by `seam`: the ragged rim of a dipped terminal, which stands back at
                // the sides of the body.
                let mut q = q;
                let mut bent = 0.0;
                if self.seam > 0.0 {
                    let to = (0.5 + 0.5 * self.lean * q[0] / self.half[0]).clamp(0.0, 1.0);
                    let back = BOWED * q[1] * q[1] / self.half[1];
                    q[0] += self.lean * to * (self.seam * noise(at.map(|x| x / 90e-6), 11).0 + back);
                    bent = 2.0 * BOWED / 3.0;
                }
                let e = [0, 1, 2].map(|k| q[k].abs() - self.half[k] + self.edge);
                let out = norm(e.map(|x| x.max(0.0))) + e[0].max(e[1]).max(e[2]).min(0.0) - self.edge;
                let lumps = if self.rag > 0.0 { self.rag * noise(at.map(|x| x / 320e-6), 12).0 } else { 0.0 };
                (out + lumps) * calm(self.seam / 90e-6 + self.rag / 320e-6 + bent)
            }
            Kind::Stroke => {
                let x = q[0] - q[0].clamp(-self.half[0], self.half[0]);
                let r = self.half[1] + self.rag * noise(at.map(|x| x / 28e-6), 13).0;
                let beside = x.hypot(q[1]) - r;
                if beside >= 0.0 {
                    return (beside * calm(self.rag / 28e-6)).max(AIR);
                }
                // On a film the ink is `seam` thick and follows it. Without one it fills its box.
                let floor = self.centre[2] - self.half[2];
                let (ground, thick) = match relief.filter(|_| self.seam > 0.0) {
                    Some(r) => (r.at([at[0], at[1]]).0, self.seam),
                    None => (floor, 2.0 * self.half[2]),
                };
                let u = (-beside / self.edge).min(1.0);
                (at[2] - ground - thick * u * (2.0 - u)) * flat(SHARP)
            }
            Kind::Fillet => self.hangs(at, &holes[self.holes[0] as usize]),
            Kind::Drape => {
                let top = relief.map_or(self.centre[2] + self.half[2], |f| f.at([at[0], at[1]]).0);
                (at[2] - top) * flat(GENTLE)
            }
            _ => f64::MAX,
        }
    }
    /// The gap, and how far the ray can go before it might meet the surface: without end if it only moves away.
    fn pace(&self, ray: &Ray, t: f64, holes: &[Hole], relief: Option<&Relief>) -> (f64, f64) {
        let at = ray.at(t);
        let gap = self.gap(at, holes, relief);
        // Over a film what counts is how fast the ray nears it at worst: as steep as any place of it, or as steep as the
        // place below and bent upwards from there as much as any.
        let (r, thick) = match (self.kind, relief) {
            (Kind::Drape, Some(r)) => (r, 0.0),
            // Ink has a level top, and only its rim is steep.
            (Kind::Stroke, Some(r)) if self.seam > 0.0 => (r, self.seam),
            _ => return (gap, gap),
        };
        let (height, slope) = r.at([at[0], at[1]]);
        let over = at[2] - height - thick;
        let level = ray.along[0].hypot(ray.along[1]);
        let closing = r.steep * level - ray.along[2];
        if over < 0.0 {
            return (gap, gap);
        }
        if closing <= 0.0 {
            return (gap, f64::MAX);
        }
        let here = slope[0] * ray.along[0] + slope[1] * ray.along[1] - ray.along[2];
        let bent = 2.0 * over / (here + (here * here + 2.0 * r.bent * level * level * over).sqrt());
        (gap, gap.max(over / closing).max(bent))
    }
    /// Distance to solder that hangs between the side of a block and the pad like a quarter of an ellipse, and lies on
    /// the rest of the pad as a thin film.
    fn hangs(&self, at: Vec3, block: &Hole) -> f64 {
        let reach = [0, 1].map(|k| (at[k] - self.centre[k]).abs() - self.half[k]);
        let rim = reach[0].max(0.0).hypot(reach[1].max(0.0)) + reach[0].max(reach[1]).min(0.0);
        if rim >= 0.0 {
            return rim.max(AIR);
        }
        let x = (-rim / 25e-6).min(1.0);
        let z = at[2] - (self.centre[2] - self.half[2]) - self.edge * x * (2.0 - x);
        // Out from the block, whose corners are round, and how much room the pad leaves in that direction.
        let d = [0, 1].map(|k| at[k] - block.at[k]);
        let room = [0, 1].map(|k| {
            let side = if d[k] < 0.0 { -1.0 } else { 1.0 };
            (side * (self.centre[k] - block.at[k]) + self.half[k] - block.half[k]).max(12e-6)
        });
        let e = [0, 1].map(|k| (d[k].abs() - block.half[k] + CORNER).max(0.0));
        let far = e[0].hypot(e[1]);
        let out = (far - CORNER).max(0.0);
        let to = if far > 0.0 { [e[0] / far, e[1] / far] } else { [0.0, 1.0] };
        // Above the block the highest side counts, so that no walk steps over it.
        let wide =
            if out > 0.0 { to[0] * to[0] * room[0] + to[1] * to[1] * room[1] } else { room[0].max(room[1]) };
        let wave = 0.97 + 0.03 * noise(at.map(|x| x / 200e-6), 14).0;
        let high = (2.0 * self.half[2] - self.edge).min(self.lean * wide) * wave;
        let v = (1.0 - out / wide).max(0.0);
        // Round the corner it changes from one height to the other.
        let turns = 1.2 * self.lean * (room[0] - room[1]).abs() / (far + CORNER)
            * (0.25 + 1.5 * (to[0] * to[1]).sqrt());
        let calm = 0.8 / 1f64.hypot(turns);
        let small = wide.min(high);
        let hung = if z >= high {
            (z - high).max((1.0 - v) * small)
        } else {
            (1.0 - v.hypot(1.0 - z / high)) * small
        };
        (0.6 * z).min(calm * hung)
    }
    /// The way out of a walked surface.
    pub fn slope(&self, at: Vec3, holes: &[Hole], relief: Option<&Relief>) -> Vec3 {
        if let (Kind::Drape, Some(r)) = (self.kind, relief) {
            let (_, s) = r.at([at[0], at[1]]);
            return scale([-s[0], -s[1], 1.0], 1.0 / (1.0 + s[0] * s[0] + s[1] * s[1]).sqrt());
        }
        const NEAR: f64 = 0.8e-6;
        let g = [0, 1, 2].map(|k| {
            let mut e = [0.0; 3];
            e[k] = NEAR;
            self.gap(add(at, e), holes, relief) - self.gap(sub(at, e), holes, relief)
        });
        let l = norm(g);
        if l > 0.0 { scale(g, 1.0 / l) } else { [0.0, 0.0, 1.0] }
    }
    /// The bent normal of a rounded edge: `other` is the way out of the next face, `far` the distance to it.
    pub fn bend(&self, normal: Vec3, other: Vec3, far: f64) -> Vec3 {
        if self.edge <= 0.0 || far >= self.edge {
            return normal;
        }
        // A quarter circle that both faces share: at its middle the surface looks half way between them.
        let s = std::f64::consts::FRAC_1_SQRT_2 * (1.0 - far.max(0.0) / self.edge);
        add(scale(normal, (1.0 - s * s).sqrt()), scale(other, s))
    }
}
/// Walk along a ray until the surface is met, from `from` to `to`.
pub fn walk(
    s: &Solid,
    ray: &Ray,
    holes: &[Hole],
    relief: Option<&Relief>,
    (from, to): (f64, f64),
) -> Option<f64> {
    const CLOSE: f64 = 1e-11;
    let mut t = from;
    for _ in 0..2000 {
        let (g, step) = s.pace(ray, t, holes, relief);
        if g < CLOSE {
            return Some(t);
        }
        t += step.max(CLOSE);
        if t >= to {
            return None;
        }
    }
    Some(t)
}
/// Which way a round or straight side faces, for bending edges.
pub fn side_of(half: [f64; 2], kind: Kind, q: [f64; 2]) -> (f64, Vec3) {
    match kind {
        Kind::Rod => (half[0] - q[0].hypot(q[1]), unit2(q)),
        Kind::Track => {
            let x = q[0] - q[0].clamp(-half[0], half[0]);
            (half[1] - x.hypot(q[1]), unit2([x, q[1]]))
        }
        _ => {
            let (x, y) = (half[0] - q[0].abs(), half[1] - q[1].abs());
            if x < y { (x, [q[0].signum(), 0.0, 0.0]) } else { (y, [0.0, q[1].signum(), 0.0]) }
        }
    }
}
/// How bumpy and how speckled a surface is. Sizes in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grain {
    /// Two sizes of bumps, each with the root mean square of its slope.
    pub bumps: [[f64; 2]; 2],
    /// Size of patches, and by how much they are lighter or darker.
    pub patches: [f64; 2],
    /// Spacing of specks and the share of places that hold one.
    pub specks: [f64; 2],
    /// Colour of the specks.
    pub dust: [f64; 3],
    pub pattern: Pattern,
}
/// What a material shows inside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Pattern {
    #[default]
    None = 0,
    /// Glass cloth in resin; see [`Cloth`].
    Laminate = 1,
    /// Plated copper: lines where the foil ends and the plating begins.
    Copper = 2,
    /// Black resin full of glass balls, seen where it was cut.
    Filled = 3,
    /// Solder: dark grains between crystals of tin, and a grey layer where it met copper. Seen where it was cut.
    Solder = 4,
    /// Glass cloth in resin below a coat that hides it: seen on upright faces only.
    Covered = 5,
}
/// One layer of woven glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloth {
    /// Middle and half thickness.
    pub middle: f64,
    pub half: f64,
    /// Spacing of the yarns that run along y, and of those that run along x.
    pub pitch: [f64; 2],
    /// Width of these yarns.
    pub width: [f64; 2],
    /// Where the first one lies.
    pub shift: [f64; 2],
    /// Diameter of a filament.
    pub filament: f64,
}
/// What a place inside a laminate holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inside {
    /// 0 in resin, 1 in the middle of a yarn.
    pub glass: f64,
    /// The direction of the filaments: 0 along x, 1 along y.
    pub runs: usize,
    /// Within a filament (1) or in the resin between two (0).
    pub thread: f64,
    /// How light this filament is, 1 on average.
    pub tone: f64,
}
/// How far yarns stray from their row, as a share of the pitch, and over how many crossings.
const STRAY: f64 = 0.12;
const CROSSINGS: f64 = 2.2;
/// Which yarn a place lies in. Yarns are flat ovals in cross-section and wave over and under each other. None is quite
/// where it should be, equally thick or equally wavy, and the whole cloth sags a little under the press.
pub fn cloth(p: Vec3, all: &[Cloth]) -> Inside {
    use std::f64::consts::PI;
    let mut out = Inside { glass: 0.0, runs: 0, thread: 0.0, tone: 1.0 };
    for c in all {
        if (p[2] - c.middle).abs() > 1.2 * c.half {
            continue;
        }
        let sag = 0.16 * c.half * noise([p[0] / 0.9e-3, p[1] / 0.9e-3, c.middle * 1e5], 23).0;
        for runs in 0..2 {
            // `across` counts the yarns of this direction, `along` those of the other that they cross.
            let (across, along) = (1 - runs, runs);
            // Number 0 of `pitch` belongs to the yarns that run along y.
            let (own, other) = (c.pitch[across], c.pitch[along]);
            let (q, l) = (p[across] - c.shift[across], p[along] - c.shift[along]);
            let n = (q / own).round();
            // One call gives four numbers that change slowly along the yarn.
            let (v, g) = noise([l / (CROSSINGS * other), n * 7.3, c.middle * 1e5 + runs as f64], 21);
            let stray = STRAY * own * v;
            let stout = 1.0 + 0.16 * g[0].clamp(-1.5, 1.5);
            let x = (q - n * own - stray) / (0.5 * c.width[across] * stout);
            if x.abs() >= 1.0 {
                continue;
            }
            let sign = if (n as i64 + runs as i64).rem_euclid(2) == 0 { 1.0 } else { -1.0 };
            let high = 1.0 + 0.25 * g[1].clamp(-1.5, 1.5);
            let wave = 0.5 * c.half * sign * high * (PI * (l / other + 0.12 * g[2])).cos();
            let half = 0.5 * c.half * (1.0 - x * x * x * x).sqrt() * (1.5 - 0.5 * stout);
            let z = p[2] - c.middle - wave - sag;
            let deep = (1.0 - z.abs() / half.max(1e-9)).min(1.0 - x.abs());
            if deep > 0.0 {
                let glass = (deep / 0.18).min(1.0);
                if glass > out.glass {
                    let (thread, own) = filament([q - stray, z], c.filament);
                    // The outermost filaments lie loose.
                    let thread = if deep > 0.16 * own { thread } else { 0.0 };
                    out = Inside { glass, runs, thread, tone: 0.2 + 1.6 * own };
                }
            }
        }
    }
    out
}
/// The outermost cloth as it shines through a level face: how much glass lies there, and which way the upper yarn runs
/// (-1 along x, 1 along y).
pub fn mesh(p: [f64; 2], c: &Cloth) -> (f64, f64) {
    let q = [0, 1].map(|k| (p[k] - c.shift[k]) / c.pitch[k]);
    let n = q.map(f64::round);
    // A yarn that runs along y is one in the row along x.
    let cover = [0, 1].map(|k| {
        let stray = STRAY * noise([q[1 - k] / CROSSINGS, n[k] * 7.3, c.middle * 1e5 + 1.0 - k as f64], 21).0;
        let x = (q[k] - n[k] - stray).abs() * 2.0 * c.pitch[k] / c.width[k];
        let x = ((1.25 - x) / 0.6).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    });
    let sign = if (n[0] as i64 + n[1] as i64).rem_euclid(2) == 0 { 1.0 } else { -1.0 };
    let over = |k: usize| (std::f64::consts::PI * (q[k] - n[k])).cos().max(0.0);
    (1.0 - (1.0 - cover[0]) * (1.0 - cover[1]), sign * over(0) * over(1))
}
/// Round filaments, close to each other but not in rows: 1 inside one. Also a number of its own.
pub fn filament(p: [f64; 2], size: f64) -> (f64, f64) {
    let q = p.map(|x| x / (1.13 * size));
    let cell = q.map(|x| x.floor() as i32);
    let mut best = (f64::MAX, 0.0);
    for y in -1..=1 {
        for x in -1..=1 {
            let c = [cell[0] + x, cell[1] + y, 0];
            // Every second row is shifted, and every filament a little.
            let row = 0.5 * (c[1].rem_euclid(2)) as f64;
            let m = [0.32 + 0.36 * knot(c, 31) + row, 0.32 + 0.36 * knot(c, 32)];
            let d = (q[0] - c[0] as f64 - m[0]).hypot(q[1] - c[1] as f64 - m[1]);
            if d < best.0 {
                best = (d, knot(c, 33));
            }
        }
    }
    let r = 0.5 / 1.13;
    (((r - best.0) / 0.08 + 0.5).clamp(0.0, 1.0), best.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clip, Within, matter::unit};

    struct Seeds(u32);
    impl Seeds {
        /// From -1 to 1.
        fn next(&mut self) -> f64 {
            self.0 = hash(self.0);
            self.0 as f64 / 2f64.powi(31) - 1.0
        }
        fn ray(&mut self, reach: f64) -> Ray {
            let from = [0; 3].map(|_| 3.0 * reach * self.next());
            let to = [0; 3].map(|_| 0.8 * reach * self.next());
            Ray { from, along: unit(sub(to, from)) }
        }
    }
    #[test]
    fn noise_is_as_strong_and_as_steep_as_its_users_believe() {
        let mut r = Seeds(5);
        let (mut v2, mut g2, n) = (0.0, 0.0, 200_000);
        for _ in 0..n {
            let p = [0; 3].map(|_| 500.0 * r.next());
            let (v, g) = noise(p, 3);
            v2 += v * v / n as f64;
            g2 += (g[0] * g[0] + g[1] * g[1]) / n as f64;
            for k in 0..3 {
                let mut q = p;
                q[k] += 1e-5;
                assert!(((noise(q, 3).0 - v) / 1e-5 - g[k]).abs() < 2e-3 * (1.0 + g[k].abs()));
            }
        }
        assert!((v2.sqrt() - 0.400).abs() < 0.004 && (g2.sqrt() / STEEP - 1.0).abs() < 0.01, "{v2} {g2}");
    }
    #[test]
    fn a_relief_has_the_heights_and_slopes_of_what_it_was_made_from() {
        let (n, pitch) = ([80u32, 60], 25e-6);
        let of = |p: [f64; 2]| 20e-6 * (p[0] / 3e-4).sin() * (p[1] / 4e-4).cos();
        let all: Vec<f64> =
            (0..n[0] * n[1]).map(|k| of([(k % n[0]) as f64 * pitch, (k / n[0]) as f64 * pitch])).collect();
        let r = Relief::of([0.0; 2], pitch, n, &all);
        for k in 0..500 {
            let p = [3e-4 + 2.7e-6 * k as f64, 2e-4 + 1.9e-6 * k as f64];
            let (h, s) = r.at(p);
            assert!((h - of(p)).abs() < 3e-8, "{h} {}", of(p));
            assert!(s[0].hypot(s[1]) <= r.steep);
            // Nowhere above the tangent by more than its bend allows.
            for (dx, dy) in [(9e-6, 0.0), (-4e-6, 11e-6), (-21e-6, -30e-6), (2e-6, -70e-6)] {
                let far: f64 = dx * dx + dy * dy;
                let most = h + s[0] * dx + s[1] * dy + 0.5 * r.bent * far;
                assert!(r.at([p[0] + dx, p[1] + dy]).0 <= most + 1e-15);
            }
            for k in 0..2 {
                let mut q = p;
                q[k] += 1e-9;
                assert!(((r.at(q).0 - h) / 1e-9 - s[k]).abs() < 1e-4);
            }
        }
    }
    #[test]
    fn leaning_sides_are_met_where_they_are() {
        let mut r = Seeds(9);
        for kind in [Kind::Box, Kind::Rod, Kind::Track] {
            for lean in [0.3, -0.2] {
                let s = Solid { kind, half: [1.0, 0.7, 0.5], turn: 0.4, lean, ..Default::default() };
                let inside = |p: Vec3| {
                    let q = s.turned(p, false);
                    q[2].abs() < s.half[2] && {
                        let less = lean * q[2];
                        match kind {
                            Kind::Rod => q[0].hypot(q[1]) < 1.0 - less,
                            Kind::Track => (q[0] - q[0].clamp(-1.0, 1.0)).hypot(q[1]) < 0.7 - less,
                            _ => q[0].abs() < 1.0 - less && q[1].abs() < 0.7 - less,
                        }
                    }
                };
                let mut met = 0;
                for _ in 0..4000 {
                    let ray = r.ray(1.2);
                    let hit = s.meet(&ray, &[], &[], 0.0, Within::Free, None);
                    if inside(ray.from) {
                        continue;
                    }
                    let brute = (0..4000).map(|k| k as f64 * 2e-3).find(|t| inside(ray.at(*t)));
                    match (hit, brute) {
                        (Some(h), Some(t)) => {
                            met += 1;
                            assert!(h.t <= t + 1e-9 && t - h.t < 2.1e-3, "{kind:?} {lean}: {} {t}", h.t);
                            assert!(dot(h.normal, ray.along) < 1e-9, "{kind:?} faces away");
                            assert!(inside(sub(ray.at(h.t), scale(h.normal, 1e-6))));
                        }
                        (None, Some(t)) => {
                            // Only a corner thinner than a step can be missed.
                            assert!(!inside(ray.at(t + 4e-3)), "{kind:?} {lean}: missed at {t}");
                        }
                        _ => {}
                    }
                }
                assert!(met > 1000);
            }
        }
    }
    fn bumpy() -> Relief {
        let n = [81u32, 81];
        let heights: Vec<f64> = (0..n[0] * n[1])
            .map(|k| 12e-6 * ((k % 81) as f64 * 0.31).sin() * ((k / 81) as f64 * 0.23).cos())
            .collect();
        Relief::of([-1e-3; 2], 25e-6, n, &heights)
    }
    #[test]
    fn walks_stop_at_the_first_surface() {
        let mm = 1e-3;
        let film = bumpy();
        let holes = [
            Hole { at: [0.05 * mm, 0.0], half: [0.4 * mm, 0.4 * mm], round: false },
            Hole { at: [0.3 * mm, 0.2 * mm], half: [0.2 * mm; 2], round: true },
        ];
        let base = Solid { half: [0.8 * mm, 0.5 * mm, 0.3 * mm], ..Default::default() };
        let all = [
            Solid {
                kind: Kind::Cushion,
                edge: 0.08 * mm,
                rag: 8e-6,
                seam: 20e-6,
                lean: 1.0,
                turn: 0.3,
                ..base
            },
            Solid { kind: Kind::Fillet, holes: [0, 1], edge: 10e-6, lean: 1.8, ..base },
            Solid {
                kind: Kind::Stroke,
                half: [0.6 * mm, 0.08 * mm, 20e-6],
                edge: 18e-6,
                rag: 5e-6,
                seam: 15e-6,
                turn: 0.7,
                ..base
            },
            Solid { kind: Kind::Drape, half: [0.9 * mm, 0.9 * mm, 14e-6], holes: [1, 1], lip: 8e-6, ..base },
        ];
        let mut r = Seeds(77);
        for s in all {
            let reach = [s.half[0], s.half[1], s.half[2]];
            let (low, high) = s.bounds();
            let cut = Clip { at: [0.1 * mm, 0.0, 0.0], normal: [1.0, 0.0, 0.0] };
            for clips in [&[][..], &[cut][..]] {
                // A fillet is only defined around its block.
                let within = |p: Vec3| {
                    s.kind == Kind::Fillet && (0..2).all(|k| (p[k] - holes[0].at[k]).abs() < holes[0].half[k])
                };
                let inside = |p: Vec3| {
                    s.gap(p, &holes, Some(&film)) < 0.0
                        && (0..3).all(|k| p[k] > low[k] && p[k] < high[k])
                        && clips.iter().all(|c| p[0] < c.at[0])
                        && !(s.kind == Kind::Drape
                            && (p[0] - holes[1].at[0]).hypot(p[1] - holes[1].at[1]) < holes[1].half[0])
                };
                let (mut met, mut grazed) = (0, 0);
                for _ in 0..1500 {
                    let to = reach.map(|x| x * r.next());
                    let from = [0; 3].map(|_| 3.0 * mm * r.next());
                    let ray = Ray { from, along: unit(sub(to, from)) };
                    let step = 0.4e-6;
                    // Only the stretch near the solid.
                    let start = (norm(sub(to, from)) - 1.6 * mm).max(0.0);
                    if inside(from) || start == 0.0 {
                        continue;
                    }
                    let brute = (0..8000).map(|k| start + k as f64 * step).find(|t| inside(ray.at(*t)));
                    let hit = s.meet(&ray, &holes, clips, 0.0, Within::Free, Some(&film));
                    let Some(t) = brute else { continue };
                    if within(ray.at(t)) || hit.as_ref().is_some_and(|h| within(ray.at(h.t))) {
                        continue;
                    }
                    let Some(h) = hit else {
                        assert!(!inside(ray.at(t + 3e-6)), "{:?}: missed at {t}", s.kind);
                        continue;
                    };
                    met += 1;
                    assert!(h.t <= t + 1e-7, "{:?}: walked through: {} {t}", s.kind, h.t);
                    // It may graze a bump that the coarse steps pass over, but it must stop on the surface, or a tenth of a
                    // wavelength above it where it runs along it.
                    let there = s.gap(ray.at(h.t), &holes, Some(&film));
                    assert!(there < 5e-8, "{:?}: stopped {there} m above the surface", s.kind);
                    grazed += (t - h.t > 4e-6) as u32;
                    assert!(h.cut == (h.t - ray_cut(&ray, clips)).abs().lt(&1e-12), "{:?}", s.kind);
                }
                assert!(met > 200 && grazed < met / 50, "{:?}: {met} met, {grazed} grazed", s.kind);
            }
        }
    }
    /// A film may end in the cut, or at the side of the board. Its face there is upright, not the slope of its top.
    #[test]
    fn films_end_upright() {
        let film = bumpy();
        let mm = 1e-3;
        let mut r = Seeds(5);
        // An end that rounding moves to either side of the cut.
        for k in 0..40 {
            let end = mm * (0.1 + 0.2 * r.next());
            let half = 0.5 * (0.9 * mm + end);
            let s = Solid {
                kind: Kind::Drape,
                centre: [end - half, 0.0, 0.0],
                half: [half, 0.9 * mm, 14e-6],
                ..Solid::default()
            };
            let to = [end, 0.5 * mm * r.next(), -12e-6];
            let ray = |from: Vec3| Ray { from, along: unit(sub(to, from)) };
            let from = [2.0 * mm + end, 0.3 * mm * r.next(), 1.0 * mm * r.next()];
            let clip = Clip { at: [end, 0.0, 0.0], normal: [1.0, 0.0, 0.0] };
            let cut = s.meet(&ray(from), &[], &[clip], 0.0, Within::Free, Some(&film)).unwrap();
            assert!(cut.cut && cut.normal == [1.0, 0.0, 0.0], "{k}: {cut:?}");
            let side = s.meet(&ray(from), &[], &[], 0.0, Within::Free, Some(&film)).unwrap();
            assert!(!side.cut && side.normal == [1.0, 0.0, 0.0], "{k}: {side:?}");
        }
    }
    fn ray_cut(ray: &Ray, clips: &[Clip]) -> f64 {
        clips.first().map_or(-1.0, |c| (c.at[0] - ray.from[0]) / ray.along[0])
    }
    #[test]
    fn cloth_is_woven() {
        let c = Cloth {
            middle: 0.0,
            half: 45e-6,
            pitch: [430e-6; 2],
            width: [360e-6; 2],
            shift: [0.0; 2],
            filament: 7e-6,
        };
        let mut share = [0.0; 2];
        let n = 60;
        for k in 0..n * n * n {
            let p = [(k % n) as f64, (k / n % n) as f64].map(|x| x / n as f64 * 860e-6);
            let z = ((k / n / n) as f64 / n as f64 - 0.5) * 90e-6;
            let i = cloth([p[0], p[1], z], &[c]);
            share[i.runs] += (i.glass > 0.0) as u32 as f64 / (n * n * n) as f64;
        }
        // Half the height, 0.84 of the pitch, and 0.874 of that box, the integral of (1 - x^4)^(1/2) from 0 to 1, make
        // 0.367. Where two yarns press on each other a little of it is lost.
        assert!(share.iter().all(|s| (s - 0.35).abs() < 0.03), "{share:?}");
    }
}
