//! What a liquid does to things in it. It carries them with the weight of what they push aside, as Archimedes found; it has
//! to go along when they get faster, which makes them heavier than they are (Lamb, Hydrodynamics, §114, for an ellipsoid
//! with the same three shadows); and it holds them back as was measured: balls after P. P. Brown and D. F. Lawler, Sphere drag
//! and settling velocity revisited, J. Environ. Eng. 129, 222 (2003), and everything else by how much harder it goes through
//! water than a ball of the same volume, after A. Hölzer and M. Sommerfeld, New simple correlation formula for the drag
//! coefficient of non-spherical particles, Powder Technol. 184, 361 (2008).
//! The liquid itself is worked out on the card, which hears from here how things move in it: see `gpu/wade.wgsl`.
use crate::{shape::Solid, vec::*};
use gnostic_matter::Liquid;
use std::f64::consts::PI;

/// Spots in a body that are looked at to find out how much of it is under water.
const SPOTS: f64 = 700.0;

/// What a liquid has to know about the form of a body.
#[derive(Clone, Debug)]
pub struct Hull {
    /// Spread evenly through the body, in its own directions, and half the size of the box that each stands for.
    spots: Vec<V>,
    half: V,
    /// Its middle, and how far it reaches from there.
    middle: V,
    pub(crate) reach: f64,
    pub volume: f64,
    /// Diameter of a ball with this volume.
    wide: f64,
    surface: f64,
    /// Along each of its axes: kilograms of liquid that have to go along, for each kilogram pushed aside.
    pub along: V,
    /// Around each of them the same, in m².
    pub around: V,
    /// What a lamp would paint of it onto a wall along each axis, in m².
    shadow: V,
    /// How hard it goes through a liquid along each axis: the three terms of the formula, for creeping, for the skin and
    /// for the wake.
    drags: [V; 3],
    /// Around each axis: what a wake holds back when it turns, in m⁵, and the radius of a ball that rubs as much.
    turns: V,
}
/// Kilograms of liquid that go along with an ellipsoid of these half axes, for each that it pushes aside, along each axis;
/// and in the same way what goes along when it turns, in units of length squared.
pub fn lamb(half: V) -> [V; 2] {
    let square = half.map(|a| a * a);
    let size = half.iter().fold(0.0f64, |m, a| m.max(*a));
    let product: f64 = half.iter().product();
    // abc ∫ dλ / ((a² + λ) √((a² + λ)(b² + λ)(c² + λ))) with λ = (size t / (1 - t))².
    const N: usize = 4000;
    let mut part = [0.0; 3];
    for i in 0..N {
        let t = (i as f64 + 0.5) / N as f64;
        let s = size * t / (1.0 - t);
        let all = square.map(|a| a + s * s);
        let step = 2.0 * s * size / ((1.0 - t) * (1.0 - t)) / N as f64;
        let root = (all[0] * all[1] * all[2]).sqrt();
        for k in 0..3 {
            part[k] += product * step / (all[k] * root);
        }
    }
    // Together they are 2; the largest, that of the shortest axis, is known worst.
    let thin = (0..3).min_by(|a, b| half[*a].total_cmp(&half[*b])).expect("three axes");
    part[thin] = 2.0 - part[(thin + 1) % 3] - part[(thin + 2) % 3];
    let along = [0, 1, 2].map(|k| part[k] / (part[(k + 1) % 3] + part[(k + 2) % 3]));
    let around = [0, 1, 2].map(|k| {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let (b, c) = (square[i], square[j]);
        let less = 2.0 * (b - c) + (b + c) * (part[i] - part[j]);
        if (b - c).abs() < 1e-6 * (b + c) {
            0.0
        } else {
            (0.2 * (b - c).powi(2) * (part[j] - part[i]) / less).max(0.0)
        }
    });
    [along, around]
}
/// The same for something at the surface that goes up and down, `deep` times as deep as half its width: half of what goes
/// along with it and its mirror image together. The frequencies of floating discs of 15 to 60 mm that this gives were
/// measured by S. Kuchly, W. Reino and others, arXiv:2501.04857 (2025), where the formula for flat ones is from.
pub fn afloat(deep: f64) -> f64 {
    let e = deep.max(1e-3);
    let k = if (e - 1.0).abs() < 1e-3 {
        0.5
    } else if e < 1.0 {
        let (root, a) = ((1.0 / (e * e) - 1.0).sqrt(), e.acos());
        (root - a) / (a - e * (1.0 - e * e).sqrt())
    } else {
        let (root, a) = ((1.0 - 1.0 / (e * e)).sqrt(), e.acosh());
        (a - root) / (e * (e * e - 1.0).sqrt() - a)
    };
    2.0 / 3.0 * k
}
/// Share of what a floating body pushes aside that it sends away as waves, per radian of its swing. With the skin of water it
/// calms down by 2 to 4 per second, as those discs did; computed for a ball that is half under it is at most 0.34 (A. Hulme,
/// J. Fluid Mech. 121, 443, 1982).
const WAVES: f64 = 0.3;
/// How hard a ball goes through a liquid: the push on it as a share of what the stream would press on its shadow.
pub fn ball(re: f64) -> f64 {
    24.0 / re * (1.0 + 0.150 * re.powf(0.681)) + 0.407 / (1.0 + 8710.0 / re)
}
/// Share of the speed that is left after a blow under water, compared to one in air. `stokes` is mass times speed over
/// 6π times viscosity times radius squared. Measured by A. Ruiz-Angulo and M. L. Hunt, Granular Matter 12, 185 (2010).
pub fn cushioned(stokes: f64) -> f64 {
    (1.0 - 8.75 / stokes.max(1e-9).powf(0.75)).max(0.0)
}
impl Hull {
    pub fn of(s: &Solid) -> Self {
        let [volume, surface] = s.size();
        let [middle, _] = s.weight();
        let size = sub(s.hi, s.lo);
        let edge = (volume / SPOTS).cbrt();
        let n = size.map(|l| ((l / edge).ceil() as usize).clamp(3, 64));
        let half = [0, 1, 2].map(|k| 0.5 * size[k] / n[k] as f64);
        let mut spots = vec![];
        for i in 0..n[0] * n[1] * n[2] {
            let q = [i % n[0], i / n[0] % n[1], i / (n[0] * n[1])];
            let p = [0, 1, 2].map(|k| s.lo[k] + (2 * q[k] + 1) as f64 * half[k]);
            if s.holds(p) {
                spots.push(p);
            }
        }
        if spots.is_empty() {
            spots.push(middle);
        }
        // Together they have their middle where the body has it.
        let all = spots.iter().fold([0.0; 3], |a, p| add(a, *p));
        let off = sub(middle, mul(all, 1.0 / spots.len() as f64));
        spots.iter_mut().for_each(|p| *p = add(*p, off));
        let shadow = [0, 1, 2].map(|k| {
            const N: usize = 64;
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let mut way = [0.0; 3];
            way[k] = 1.0;
            let hits = (0..N * N)
                .filter(|c| {
                    let mut o = [0.0; 3];
                    o[i] = s.lo[i] + size[i] * ((c % N) as f64 + 0.5) / N as f64;
                    o[j] = s.lo[j] + size[j] * ((c / N) as f64 + 0.5) / N as f64;
                    o[k] = s.lo[k] - size[k];
                    s.meet(o, way, 0.0, false).is_some()
                })
                .count();
            size[i] * size[j] * hits as f64 / (N * N) as f64
        });
        let axes = [0, 1, 2].map(|k| {
            (shadow[(k + 1) % 3] * shadow[(k + 2) % 3] / (PI * shadow[k].max(1e-12))).sqrt().max(1e-6)
        });
        let [along, around] = lamb(axes);
        let wide = (6.0 * volume / PI).cbrt();
        // How close to a ball it is, by its surface and by its shadow.
        let round = (PI * wide * wide / surface).min(1.0);
        let faces = shadow.map(|a| 0.25 * PI * wide * wide / a.max(1e-12));
        let drags = [
            faces.map(|f| 8.0 / f.sqrt() + 16.0 / round.sqrt()),
            [3.0 / round.powf(0.75); 3],
            faces.map(|f| 0.42 * 10f64.powf(0.4 * (-round.log10()).max(0.0).powf(0.2)) / f),
        ];
        // A ball turns without a wake; a plate about its diameter drags one along at both edges.
        let turns = [0, 1, 2].map(|k| {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let (a, b) = (axes[i], axes[j]);
            let uneven = ((a * a - b * b) / (a * a + b * b)).abs();
            uneven * (shadow[i] * b.powi(3) + shadow[j] * a.powi(3)) * 0.17
        });
        let reach = 0.5 * len(size) + len(sub(middle, mul(add(s.lo, s.hi), 0.5)));
        Self { spots, half, middle, reach, volume, wide, surface, along, around, shadow, drags, turns }
    }
    /// m³ under a level, where their middle is, and m² of the level that it takes up.
    pub(crate) fn under(&self, pose: &Pose, b: &Bath) -> (f64, V, f64) {
        let mid = pose.outer(self.middle);
        if mid[2] - self.reach > b.level || (mid[0] - b.mid[0]).hypot(mid[1] - b.mid[1]) > b.far + self.reach
        {
            return (0.0, mid, 0.0);
        }
        let each = self.volume / self.spots.len() as f64;
        // All of it is, and nothing stands out at the side.
        if mid[2] + self.reach < b.level && (mid[0] - b.mid[0]).hypot(mid[1] - b.mid[1]) + self.reach < b.far
        {
            return (if mid[2] - self.reach > b.low - self.reach { self.volume } else { 0.0 }, mid, 0.0);
        }
        let up: f64 = (0..3).map(|k| (pose.axes[k][2] * self.half[k]).abs()).sum::<f64>().max(1e-9);
        let (mut sum, mut at, mut cut) = (0.0, [0.0; 3], 0.0);
        for s in &self.spots {
            let p = pose.outer(*s);
            if (p[0] - b.mid[0]).hypot(p[1] - b.mid[1]) > b.far || p[2] < b.low {
                continue;
            }
            let f = 0.5 + 0.5 * (b.level - p[2]) / up;
            if f > 0.0 {
                let g = f.min(1.0);
                // The middle of the part of its box that is under.
                sum += g;
                at = mad(at, [p[0], p[1], p[2] - (1.0 - g) * up], g);
                cut += f64::from(f < 1.0) * 0.5 / up;
            }
        }
        if sum <= 0.0 { (0.0, mid, 0.0) } else { (sum * each, mul(at, 1.0 / sum), cut * each) }
    }
    /// How high the point is above the middle of its weight `at` that it swings about while it floats, in metres, for the way
    /// it tips over most easily, which comes second: an axis to turn about. Less than nothing if it does not stay as it is.
    pub(crate) fn rights(&self, pose: &Pose, at: V, b: &Bath) -> (f64, V) {
        const TILT: f64 = 0.05;
        let tipped = |u: V, by: f64| {
            let (s, c) = by.sin_cos();
            let turn = |v: V| add(add(mul(v, c), mul(cross(u, v), s)), mul(u, dot(u, v) * (1.0 - c)));
            let p = Pose { at: add(at, turn(sub(pose.at, at))), axes: pose.axes.map(turn) };
            let (volume, mid, _) = self.under(&p, b);
            if volume > 0.0 { dot(cross(sub(mid, at), [0.0, 0.0, 1.0]), u) } else { 0.0 }
        };
        (0..8)
            .map(|i| {
                let (s, c) = (PI * i as f64 / 8.0).sin_cos();
                let u = [c, s, 0.0];
                ((tipped(u, -TILT) - tipped(u, TILT)) / (2.0 * TILT), u)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("eight ways")
    }
    /// Newtons per (m/s) that hold it back along each axis at this speed, all of it under water.
    fn slows(&self, l: &Liquid, speed: f64) -> V {
        let re = (l.density * speed * self.wide / l.viscosity).max(1e-6);
        let of = |a: f64, b: f64, c: f64| a / re + b / re.sqrt() + c;
        let like = ball(re) / of(24.0, 3.0, 0.42);
        let [creep, skin, wake] = &self.drags;
        let push = 0.125 * PI * self.wide * self.wide * l.density * speed.max(1e-9);
        [0, 1, 2].map(|k| push * like * of(creep[k], skin[k], wake[k]))
    }
}

/// A liquid that holds still in something like a cup, or without an end.
#[derive(Clone, Debug)]
pub struct Bath {
    /// The body that it is.
    pub body: usize,
    pub liquid: Liquid,
    /// Middle and radius of what holds it, and how high its ground is.
    pub mid: [f64; 2],
    pub far: f64,
    pub low: f64,
    /// m³ of liquid, and how many would fit below heights that lie evenly up to the rim.
    pub volume: f64,
    fits: Vec<f64>,
    top: f64,
    /// How high it stands now.
    pub level: f64,
}
impl Bath {
    pub fn endless(liquid: Liquid, level: f64) -> Self {
        Self {
            body: usize::MAX,
            liquid,
            mid: [0.0; 2],
            far: f64::MAX,
            low: f64::MIN,
            volume: f64::MAX,
            fits: vec![],
            top: level,
            level,
        }
    }
    /// In something with this cross-section at every height, from the ground to the rim.
    pub fn within(
        body: usize,
        liquid: Liquid,
        volume: f64,
        mid: [f64; 2],
        far: f64,
        [low, top]: [f64; 2],
        wide: impl Fn(f64) -> f64,
    ) -> Self {
        const N: usize = 128;
        let mut fits = vec![0.0];
        for i in 0..N {
            let z = low + (top - low) * (i as f64 + 0.5) / N as f64;
            fits.push(fits[i] + wide(z) * (top - low) / N as f64);
        }
        let mut b = Self { body, liquid, mid, far, low, volume, fits, top, level: low };
        b.rise(0.0);
        b
    }
    /// How high it stands when things take up so many m³ below its surface.
    fn rise(&mut self, taken: f64) {
        if self.fits.is_empty() {
            return;
        }
        let all = self.volume + taken;
        let i = self.fits.partition_point(|v| *v < all).clamp(1, self.fits.len() - 1);
        let f = ((all - self.fits[i - 1]) / (self.fits[i] - self.fits[i - 1]).max(1e-15)).clamp(0.0, 1.0);
        self.level = self.low + (self.top - self.low) * (i as f64 - 1.0 + f) / (self.fits.len() - 1) as f64;
    }
    pub fn holds(&self, p: V) -> bool {
        p[2] < self.level
            && p[2] > self.low - 1e-3
            && (p[0] - self.mid[0]).hypot(p[1] - self.mid[1]) < self.far
    }
    /// Hears what lies in it now.
    pub fn settle(&mut self, things: &[(&Hull, Pose)]) {
        for _ in 0..40 {
            let taken = things.iter().map(|(h, p)| h.under(p, self).0).sum();
            self.rise(taken);
        }
    }
    pub(crate) fn take(&mut self, taken: f64) {
        self.rise(taken);
    }
    /// What it does to a body that goes on like this.
    pub(crate) fn soaks(&self, h: &Hull, pose: &Pose, at: V, speed: V, whirl: V, pull: V) -> Soaked {
        let (volume, mid, cut) = h.under(pose, self);
        if volume <= 0.0 {
            return Soaked::default();
        }
        let l = &self.liquid;
        let share = volume / h.volume;
        let arm = sub(mid, at);
        let u = add(speed, cross(whirl, arm));
        let own = pose.inner_way(u);
        let quick = len(u);
        // What goes along, seen the way that it moves; what stands still will move up or down.
        let g = len(pull).max(1e-9);
        let way = pose.inner_way(mad(u, pull, 0.01 / g));
        let l2 = dot(way, way).max(1e-30);
        let along = (0..3).map(|k| h.along[k] * way[k] * way[k]).sum::<f64>() / l2;
        let aside = l.density * volume;
        // At the surface less goes along than deep down.
        let down = pose.inner_way([0.0, 0.0, 1.0]);
        let shade = (0..3).map(|k| (h.shadow[k] * down[k]).powi(2)).sum::<f64>().sqrt();
        let tall = h.volume / shade;
        let deep = ((self.level - pose.outer(h.middle)[2] - 0.5 * tall) / h.reach).clamp(0.0, 1.0);
        let along = deep * along + (1.0 - deep) * afloat(volume / shade / (shade / PI).sqrt());
        // Swinging at the surface it rubs on a skin of water that never gets to flow along with it (Landau and Lifshitz,
        // Fluid Mechanics, §24, for a ball), and it sends waves away.
        let mut rubs = 0.0;
        if cut > 0.0 {
            let often = (l.density * g * cut / (aside * (1.0 + along))).sqrt();
            rubs = 1.5 * share * h.surface * (0.5 * l.density * l.viscosity * often).sqrt()
                + WAVES * aside * often;
        }
        let slows = h.slows(l, quick).map(|k| k * share + rubs);
        let spin = pose.inner_way(whirl);
        let fast = len(spin);
        let r = 0.5 * h.wide;
        let re = (l.density * r * r * fast / l.viscosity).max(1e-3);
        // A smooth ball that turns (Dennis, Singh and Ingham, J. Fluid Mech. 101, 257, 1980).
        let skin = 0.5 * (6.45 / re.sqrt() + 32.1 / re) * r.powi(5);
        let stops = [0, 1, 2]
            .map(|k| share * l.density * fast * (skin + 0.6 * h.turns[k]) + rubs * 2.0 / 3.0 * r * r);
        // A stream turns whatever is long until it lies across it.
        let goes = [0, 1, 2].map(|k| aside * h.along[k] * own[k]);
        let turns = mul(cross(own, goes), -1.0);
        let lifts = mul(pull, -aside);
        Soaked {
            share,
            volume,
            arm,
            aside: aside * along,
            around: h.around.map(|a| a * aside),
            lifts: (lifts, add(cross(arm, lifts), pose.outer_way(turns))),
            slows,
            stops,
            own,
            spin,
        }
    }
}
/// What a liquid does to one body.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Soaked {
    /// Share of the body that is under, m³, and from the body's middle by weight to the middle of those.
    pub share: f64,
    pub volume: f64,
    pub arm: V,
    /// Kilograms that go along, and kg m² around each axis.
    pub aside: f64,
    pub around: V,
    /// Newtons and Nm that do not depend on how fast it goes.
    pub lifts: (V, V),
    /// Along and around each axis: N per m/s and Nm per rad/s that hold it back, and how fast it goes that way.
    pub slows: V,
    pub stops: V,
    pub own: V,
    pub spin: V,
}
impl Soaked {
    /// N and Nm in a step of `h` seconds, for a body of this weight that is so easy to push and to turn. As if it went by
    /// the speed at the end of the step: a liquid stops, it never turns back.
    pub fn push(&self, axes: &[V; 3], weight: V, light: f64, easy: V, h: f64) -> (V, V) {
        let way = |v: V| (0..3).fold([0.0; 3], |s, k| mad(s, axes[k], v[k]));
        let more = mul(add(weight, self.lifts.0), h * light);
        let back = way([0, 1, 2].map(|k| {
            -self.slows[k] * (self.own[k] + dot(axes[k], more)) / (1.0 + h * light * self.slows[k])
        }));
        let turn =
            way([0, 1, 2].map(|k| -self.stops[k] * self.spin[k] / (1.0 + h * easy[k] * self.stops[k])));
        (add(self.lifts.0, back), add(add(self.lifts.1, cross(self.arm, back)), turn))
    }
}
