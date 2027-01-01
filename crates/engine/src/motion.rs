//! Things fall, bounce, roll, slide, topple and come to rest.
//!
//! Between two impacts a free body moves exactly as Newton and Euler wrote it down: its middle on a parabola, its turning
//! with a constant angular momentum. Steps end where two bodies meet. How fast they part again follows from how stiff, how
//! hard, how round and how heavy they are, as Thornton worked out for bodies that dent each other; nobody enters a number
//! for it. Resting, sliding and rolling bodies push on each other just as hard as it takes to keep them apart, with dry
//! friction after Coulomb.
use crate::{
    bath::{Bath, Hull, cushioned},
    form::*,
    magnet::{Field, Mover, Push},
    shape::{Side, Solid},
    vec::*,
    world::World,
};
use gnostic_matter::Material;
use std::collections::HashMap;

/// Pull of the Earth in m/s², by definition.
pub const EARTH: f64 = 9.806_65;
/// Honed granite: stiffness as [`Material::stiffness`] counts it, from 57 to 89 GPa in the laboratory, and hardness, which
/// is assumed to be that of its feldspar. Only sapphire, diamond and the like are harder.
const STONE: [f64; 2] = [75e9, 8e9];
/// Share of the speed that is left after an impact too soft to dent anything. The rest goes into the stone, the air and
/// sound; 0.92 to 0.955 was measured for brass and plastic balls on granite (King et al. 2011).
const RING: f64 = 0.94;
/// How far ahead of its middle a rolling body presses on what it rolls on, as a share of its radius. Assumed; hard balls on
/// hard ground have between a fifth of this and twice as much.
const ROLL: f64 = 1e-3;
/// Slower than this in m/s, nothing bounces any more.
const SOFT: f64 = 0.01;
/// Longest step in seconds.
const STEP: f64 = 1e-3;
const TOUCH: f64 = 1e-6;
/// A light hammer with a round steel head: its weight in kilograms, radius, speed, stiffness and hardness.
const HAMMER: [f64; 5] = [0.004, 0.004, 0.5, 230e9, 4e9];
const NONE: Push = ([0.0; 3], [0.0; 3]);
/// Contacts between two bodies that are kept.
/// How many steps ahead the search for contacts looks, so that not every step needs one.
const WIDER: f64 = 3.0;
const KEPT: usize = 8;
/// Number of the bench among the bodies.
pub const BENCH: usize = usize::MAX;

struct Thing {
    form: Form,
    /// Middle by weight in the body's own directions, and where it is in the room.
    middle: V,
    at: V,
    axes: [V; 3],
    speed: V,
    /// Angular momentum.
    turn: V,
    /// One over mass and moments of inertia; nothing for what does not move.
    light: f64,
    easy: V,
    /// Stiffness and hardness now, in Pa.
    stiff: f64,
    hard: f64,
    worked: bool,
    material: &'static Material,
    /// Radius of its edges.
    edge: f64,
    /// Touches nothing: a liquid, or something nobody measured.
    ghost: bool,
    /// Seconds since it last moved, and whether it is left alone until something touches it.
    quiet: f64,
    asleep: bool,
    /// What magnets do to it in this step, and what everything it touches did in the last one, in N and Nm.
    push: Push,
    leans: Push,
    /// Kilograms and moments of inertia of the body alone, without any water that goes along.
    mass: f64,
    lazy: V,
    /// What a liquid does to it in this step; the share of it that is under, m³ of that, and how high the liquid stood
    /// when it came to rest.
    float: Push,
    under: f64,
    aside: f64,
    level: f64,
}
impl Thing {
    fn pose(&self) -> Pose {
        let p = Pose { at: [0.0; 3], axes: self.axes };
        Pose { at: sub(self.at, p.outer_way(self.middle)), axes: self.axes }
    }
    /// Angular velocity that belongs to an angular momentum.
    fn whirl(&self, l: V) -> V {
        (0..3).fold([0.0; 3], |w, k| mad(w, self.axes[k], dot(self.axes[k], l) * self.easy[k]))
    }
    /// Turned on for `h` seconds while its angular momentum goes evenly from `a` to `b`.
    fn turned(&self, a: V, b: V, h: f64) -> [V; 3] {
        let rate = |axes: &[V; 3], f: f64| {
            let l = add(mul(a, 1.0 - f), mul(b, f));
            let w = (0..3).fold([0.0; 3], |w, k| mad(w, axes[k], dot(axes[k], l) * self.easy[k]));
            axes.map(|x| cross(w, x))
        };
        let on = |r: &[V; 3], f: f64| [0, 1, 2].map(|k| mad(self.axes[k], r[k], f * h));
        let r1 = rate(&self.axes, 0.0);
        let r2 = rate(&on(&r1, 0.5), 0.5);
        let r3 = rate(&on(&r2, 0.5), 0.5);
        let r4 = rate(&on(&r3, 1.0), 1.0);
        let sum = [0, 1, 2].map(|k| {
            mad(self.axes[k], add(add(r1[k], mul(r2[k], 2.0)), add(mul(r3[k], 2.0), r4[k])), h / 6.0)
        });
        let x = unit(sum[0]);
        let y = unit(mad(sum[1], x, -dot(sum[1], x)));
        [x, y, cross(x, y)]
    }
    fn energy(&self) -> f64 {
        if self.light == 0.0 {
            return 0.0;
        }
        0.5 * dot(self.speed, self.speed) / self.light + 0.5 * dot(self.turn, self.whirl(self.turn))
    }
}

/// One place where two bodies touch or are about to.
#[derive(Clone, Copy, Debug)]
struct Touch {
    /// The body whose corner, edge or round face it is, and the other one.
    a: usize,
    b: usize,
    near: Near,
    /// In the room; the direction leads from `b` to `a`.
    at: V,
    n: V,
    gap: f64,
    /// How much faster the gap opens by itself every second, because of how round things are and how they turn.
    bend: f64,
    /// Speed along the surface that half a step brings by itself, for the same reasons.
    skew: V,
    /// One over the radius of both together.
    round: f64,
    /// How far ahead of its middle a body that rolls here presses.
    lever: f64,
    push: f64,
    rub: [f64; 2],
    roll: [f64; 2],
    twist: f64,
    /// Bodies that hang together carry the same number.
    group: usize,
}
/// Something that hit something else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bump {
    pub bodies: [usize; 2],
    pub at: V,
    /// Speed at which they met, share of it with which they parted, and the push in Ns.
    pub speed: f64,
    pub back: f64,
    pub push: f64,
    pub time: f64,
}
/// A place where something presses on a body.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lean {
    pub body: usize,
    pub at: V,
    pub n: V,
    /// N/m under this load, as Hertz worked out, and the load in N.
    pub stiff: f64,
    pub load: f64,
    /// How easily the other one is pushed away as a whole, along `n` at this place: one over kg.
    pub gives: f64,
}
/// One place where two bodies hit each other, for somebody who wants to look closer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knock {
    /// The first is pushed along `n`, the other one against it.
    pub bodies: [usize; 2],
    pub at: V,
    pub n: V,
    /// Speed at which they met there, and the kilograms that this place had to turn around.
    pub speed: f64,
    pub mass: f64,
    /// Stiffness of both together and hardness of the softer one in Pa, and their common radius.
    pub stiff: f64,
    pub hard: f64,
    pub radius: f64,
    pub time: f64,
}
/// A hand that holds one place of a body and moves it towards another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub body: usize,
    /// In the body's own directions, and in the room.
    pub at: V,
    pub to: V,
}

/// What two bodies could touch each other with, as long as they have not moved much since somebody looked.
struct Look {
    poses: [Pose; 2],
    /// Everything closer than this is listed; `true` if it belongs to the second body.
    margin: f64,
    list: Vec<(bool, Near)>,
}

pub struct Motion {
    things: Vec<Thing>,
    looks: HashMap<(usize, usize), Look>,
    bench: Option<Form>,
    pull: V,
    rubs: f64,
    hand: Option<Pull>,
    /// How much harder the hand pulls by now than the weight of what it holds asks for, in m/s².
    strain: V,
    /// How the held body was turned when the hand took it.
    level: [V; 3],
    touches: Vec<Touch>,
    old: HashMap<(usize, usize, Kind, usize), Touch>,
    /// What pressed on which side of what in the last step.
    held: HashMap<(usize, usize), Vec<usize>>,
    /// Longest step in seconds, and how far ahead of its middle a rolling body presses, as a share of its radius.
    pub step: f64,
    pub roll: f64,
    /// Length of the last step.
    last: f64,
    /// Seconds since the start.
    pub time: f64,
    /// Steps done so far, for keeping track of the work.
    pub steps: u64,
    pub bumps: Vec<Bump>,
    /// The same as the bodies themselves feel it, wherever they touched.
    pub knocks: Vec<Knock>,
    /// Magnets, and what feels them.
    pub field: Option<Field>,
    /// Liquids that things may fall into, and what those have to know about every body.
    pub baths: Vec<Bath>,
    hulls: Vec<Option<Hull>>,
}

/// Share of its speed with which a body leaves after hitting another one: `v` in m/s, `stiff` that of both together in Pa,
/// `hard` that of the softer one, their common radius in metres and mass in kilograms. After C. Thornton, Coefficient of
/// restitution for collinear collisions of elastic-perfectly plastic spheres, J. Appl. Mech. 64, 383 (1997).
pub fn rebound(v: f64, stiff: f64, hard: f64, radius: f64, mass: f64) -> f64 {
    if hard <= 0.0 {
        return 0.0;
    }
    // Slower than this it dents nothing.
    let limit = 3.194 * (hard.powi(5) * radius.powi(3) / (stiff.powi(4) * mass)).sqrt();
    let q = limit / v;
    if q >= 1.0 {
        return 1.0;
    }
    let s = (1.0 - q * q / 6.0).sqrt() * (6.0 * 3f64.sqrt() / 5.0).sqrt();
    s * (q / (q + 2.0 * (1.2 - 0.2 * q * q).sqrt())).powf(0.25)
}

impl Motion {
    pub fn new(w: &World) -> Self {
        let things = w
            .bodies
            .iter()
            .map(|b| {
                let s: &Solid = &b.part.solid;
                let m = b.part.material;
                let [middle, spread] = s.weight();
                let mass = s.size()[0] * m.density;
                let known = m.stiffness(b.kelvin).zip(m.hardness(b.kelvin, true));
                let held = b.fixed || known.is_none();
                let easy = spread.map(|r| if held { 0.0 } else { 1.0 / (r * mass) });
                let axes = b.pose.axes;
                // Angular momentum of the wanted turning.
                let turn = if held {
                    [0.0; 3]
                } else {
                    (0..3).fold([0.0; 3], |l, k| mad(l, axes[k], dot(axes[k], b.spin) * spread[k] * mass))
                };
                let mut t = Thing {
                    form: Form::of(s),
                    middle,
                    at: b.pose.outer(middle),
                    axes,
                    speed: if held { [0.0; 3] } else { b.speed },
                    turn,
                    light: if held { 0.0 } else { 1.0 / mass },
                    easy,
                    stiff: 1.0,
                    hard: 0.0,
                    worked: true,
                    material: m,
                    edge: b.part.edge.max(2e-5),
                    ghost: known.is_none(),
                    quiet: 0.0,
                    asleep: held,
                    push: NONE,
                    leans: NONE,
                    mass,
                    lazy: mul(spread, mass),
                    float: NONE,
                    under: 0.0,
                    aside: 0.0,
                    level: 0.0,
                };
                t.warm(b.kelvin, 0.0);
                t
            })
            .collect();
        let mut me = Self {
            things,
            looks: HashMap::new(),
            bench: (!w.bare).then(Form::bench),
            pull: [0.0, 0.0, -w.gravity],
            rubs: w.friction,
            hand: None,
            strain: [0.0; 3],
            level: [[0.0; 3]; 3],
            touches: vec![],
            old: HashMap::new(),
            held: HashMap::new(),
            step: STEP,
            roll: ROLL,
            last: STEP,
            time: 0.0,
            steps: 0,
            bumps: vec![],
            knocks: vec![],
            field: Field::new(w),
            baths: vec![],
            hulls: vec![],
        };
        me.lead();
        me
    }
    /// Whether anything moves.
    pub fn moving(&self) -> bool {
        self.things.iter().any(|t| !t.asleep)
    }
    pub fn wake(&mut self) {
        for t in &mut self.things {
            (t.asleep, t.quiet) = (t.light == 0.0, 0.0);
        }
    }
    /// Let everything be pulled another way, as on a bench that leans.
    pub fn pulled(&mut self, pull: V) {
        self.pull = pull;
        self.wake();
    }
    /// Knock on a body with a light hammer, at a place of its surface in its own directions.
    pub fn rap(&mut self, body: usize, at: V) {
        let [weight, r, v, stiff, hard] = HAMMER;
        let Some(q) = self.things.get(body).filter(|q| !q.ghost) else { return };
        let (_, side) = outside(&q.form.sides, &q.form.groups, at);
        let pose = q.pose();
        let n = mul(pose.outer_way(unit(out(&q.form.sides, &q.form.groups, side, at))), -1.0);
        let at = pose.outer(at);
        let arm = cross(sub(at, q.at), n);
        let mass = 1.0 / (1.0 / weight + q.light + dot(arm, q.whirl(arm)));
        let (stiff, hard) = (1.0 / (1.0 / stiff + 1.0 / q.stiff), hard.min(q.hard));
        let push = mass * v * (1.0 + RING * rebound(v, stiff, hard, r, mass));
        if q.light > 0.0 {
            self.wake();
            let q = &mut self.things[body];
            q.speed = mad(q.speed, n, push * q.light);
            q.turn = mad(q.turn, arm, push);
        }
        let bodies = [body, BENCH];
        self.knocks.push(Knock { bodies, at, n, speed: v, mass, stiff, hard, radius: r, time: self.time });
    }
    /// The same on whatever of a body lies under a place above its middle. What is open at the top is struck on its wall
    /// instead, near the rim: in the middle of its bottom hardly any tone moves.
    pub fn tap(&mut self, body: usize) {
        let Some(q) = self.things.get(body).filter(|q| !q.ghost) else { return };
        let (pose, f) = (q.pose(), &q.form);
        let middle = pose.outer(f.middle);
        let meet = |mut at: V, way: V| {
            for _ in 0..200 {
                let far = outside(&f.sides, &f.groups, pose.inner(at)).0;
                if far < 1e-6 {
                    return Some(at);
                }
                at = mad(at, way, 0.7 * far);
            }
            None
        };
        let side = |up: f64| meet(add(middle, [1.2 * f.reach, 0.0, up * f.reach]), [-1.0, 0.0, 0.0]);
        let top = meet(add(middle, [0.0, 0.0, 1.2 * f.reach]), [0.0, 0.0, -1.0]);
        let at = top.filter(|p| p[2] >= middle[2]);
        let at = at.or_else(|| [0.7, 0.5, 0.3, 0.0].into_iter().find_map(side)).or(top);
        if let Some(at) = at.map(|at| pose.inner(at)) {
            self.rap(body, at);
        }
    }
    /// Take hold of a body, move the hand, or let go.
    pub fn hold(&mut self, hand: Option<Pull>) {
        if hand != self.hand {
            self.wake();
        }
        if hand.map(|h| h.body) != self.hand.map(|h| h.body) {
            self.strain = [0.0; 3];
            self.level = hand.and_then(|h| self.things.get(h.body)).map_or([[0.0; 3]; 3], |t| t.axes);
        }
        self.hand = hand.filter(|h| self.things.get(h.body).is_some_and(|t| t.light > 0.0));
    }
    /// A body has another temperature now, and this share of it has melted.
    pub fn warm(&mut self, body: usize, kelvin: f64, liquid: f64) {
        self.things[body].warm(kelvin, liquid);
        // A magnet that grows weaker may let go of something at rest.
        if self.field.as_mut().is_some_and(|f| f.warm(body, kelvin)) {
            self.stir();
        }
    }
    /// Magnets are not what they were or where they were: whatever feels them may have to move.
    fn stir(&mut self) {
        let Some(field) = &self.field else { return };
        for (i, t) in self.things.iter_mut().enumerate() {
            if t.light > 0.0 && field.feels(i) {
                (t.asleep, t.quiet) = (false, 0.0);
            }
        }
        self.lead();
    }
    /// A body has begun to melt and has another form from now on, given in the room's own directions. It stays where it is;
    /// others lie on it, or sink through it if it is a `ghost`.
    pub fn melt(&mut self, body: usize, s: &Solid, ghost: bool) {
        let t = &mut self.things[body];
        let [middle, _] = s.weight();
        (t.form, t.middle, t.at, t.axes) = (Form::of(s), middle, middle, Pose::default().axes);
        (t.speed, t.turn, t.light, t.easy) = ([0.0; 3], [0.0; 3], 0.0, [0.0; 3]);
        (t.asleep, t.ghost) = (true, ghost);
        self.looks.retain(|pair, _| pair.0 != body && pair.1 != body);
        if let Some(f) = &mut self.field {
            f.melt(body);
        }
        self.wake();
    }
    /// A body has lost some of its surface, and goes on as it did. What floats at rest may stay so and only sinks or rises a
    /// little, as long as nothing pulls it over.
    pub fn reshape(&mut self, body: usize, s: &Solid) {
        /// Metres that nobody sees it go at once.
        const LITTLE: f64 = 2e-4;
        let t = &mut self.things[body];
        let whirl = t.whirl(t.turn);
        let [middle, spread] = s.weight();
        let at = t.pose().outer(middle);
        t.speed = add(t.speed, cross(whirl, sub(at, t.at)));
        (t.form, t.middle, t.at) = (Form::of(s), middle, at);
        let (was, lazy, mass) = (t.mass, t.lazy, s.size()[0] * t.material.density);
        (t.mass, t.lazy) = (mass, mul(spread, mass));
        if t.light > 0.0 {
            // As much of a liquid goes along with it as before, until the next step.
            t.light = 1.0 / (mass + (1.0 / t.light - was).max(0.0));
            t.easy = [0, 1, 2].map(|k| 1.0 / (t.lazy[k] + (1.0 / t.easy[k] - lazy[k]).max(0.0)));
            t.turn = (0..3).fold([0.0; 3], |l, k| mad(l, t.axes[k], dot(t.axes[k], whirl) / t.easy[k]));
        }
        self.looks.retain(|pair, _| pair.0 != body && pair.1 != body);
        let Some(h) = self.hulls.get_mut(body) else { return };
        let hull = h.insert(Hull::of(s));
        let leans = self.touches.iter().any(|q| q.push > 0.0 && (q.a == body || q.b == body));
        let rests = t.asleep && !leans;
        let mut over = None;
        let goes = self.baths.iter().filter(|_| rests).find_map(|b| {
            let (volume, _, cut) = hull.under(&t.pose(), b);
            let need = mass / b.liquid.density;
            let goes = (volume - need) / cut.max(1e-12);
            let (rights, about) = hull.rights(&t.pose(), t.at, b);
            over = (volume > 0.0 && rights < 0.0).then_some(about);
            (volume > 0.0 && goes.abs() < LITTLE && over.is_none()).then_some((goes, need))
        });
        if let Some((goes, need)) = goes {
            t.at[2] += goes;
            (t.aside, t.under) = (need, need / hull.volume);
            return;
        }
        // Nothing stands on its head for long: the smallest push is enough.
        if let Some(u) = over {
            let about = [0, 1, 2].map(|k| dot(t.axes[k], u) / t.easy[k].max(1e-30));
            t.turn = (0..3).fold(t.turn, |l, k| mad(l, t.axes[k], 0.2 * about[k]));
        }
        if t.asleep {
            self.wake();
        }
    }
    /// There is nothing left of a body.
    pub fn vanish(&mut self, body: usize) {
        self.fasten(body);
        self.things[body].ghost = true;
        (self.things[body].under, self.things[body].aside) = (0.0, 0.0);
        self.looks.retain(|pair, _| pair.0 != body && pair.1 != body);
        if let Some(h) = self.hulls.get_mut(body) {
            *h = None;
        }
        if self.hand.is_some_and(|h| h.body == body) {
            self.hold(None);
        }
        self.wake();
    }
    /// A liquid has become more by so many m³.
    pub fn gain(&mut self, body: usize, volume: f64) {
        self.baths.iter_mut().filter(|b| b.body == body).for_each(|b| b.volume += volume);
    }
    /// Which liquid something lies in, more than in any other.
    pub fn bath(&self, body: usize) -> Option<&Bath> {
        let hull = self.hulls.get(body)?.as_ref()?;
        let pose = self.things[body].pose();
        let under = |b: &Bath| hull.under(&pose, b).0;
        self.baths
            .iter()
            .map(|b| (b, under(b)))
            .filter(|b| b.1 > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|b| b.0)
    }
    /// A body holds a melt, which knows its walls only where they are now: it stays there.
    pub fn fasten(&mut self, body: usize) {
        let t = &mut self.things[body];
        (t.speed, t.turn, t.light, t.easy, t.asleep) = ([0.0; 3], [0.0; 3], 0.0, [0.0; 3], true);
    }
    /// There is a liquid that things may fall into, or float on.
    pub fn pour(&mut self, w: &World, mut bath: Bath) {
        if self.hulls.is_empty() {
            self.hulls = w.bodies.iter().map(|b| b.blob.is_none().then(|| Hull::of(&b.part.solid))).collect();
        }
        if let Some(h) = self.hulls.get_mut(bath.body) {
            *h = None;
        }
        let things: Vec<(&Hull, Pose)> =
            self.hulls.iter().zip(&self.things).filter_map(|(h, t)| Some((h.as_ref()?, t.pose()))).collect();
        bath.settle(&things);
        self.baths.push(bath);
        self.wake();
    }
    /// Share of a body that is under water.
    pub fn under(&self, body: usize) -> f64 {
        self.things[body].under
    }
    /// What liquids do to everything in the coming step.
    fn soak(&mut self, h: f64) {
        let mut wet = vec![false; self.things.len()];
        for b in &mut self.baths {
            let mut taken = 0.0;
            for (i, t) in self.things.iter_mut().enumerate() {
                let Some(hull) = self.hulls[i].as_ref().filter(|_| !t.ghost && !wet[i]) else { continue };
                if t.asleep && t.level == b.level {
                    (wet[i], taken) = (t.under > 0.0, taken + t.aside);
                    continue;
                }
                let s = b.soaks(hull, &t.pose(), t.at, t.speed, t.whirl(t.turn), self.pull);
                taken += s.volume;
                wet[i] = s.share > 0.0;
                if t.light == 0.0 {
                    (t.under, t.aside, t.level) = (s.share, s.volume, b.level);
                    continue;
                }
                if t.asleep {
                    // What floats goes up and down with the liquid.
                    if wet[i] && (b.level - t.level).abs() > 3e-5 {
                        (t.asleep, t.quiet) = (false, 0.0);
                    } else {
                        continue;
                    }
                }
                // Whatever dips in shares its speed with what it pushes along. What comes out leaves that behind.
                let whirl = t.whirl(t.turn);
                let (light, easy) =
                    (1.0 / (t.mass + s.aside), [0, 1, 2].map(|k| 1.0 / (t.lazy[k] + s.around[k])));
                if s.share > t.under {
                    let before = t.mass + s.aside * t.under / s.share;
                    t.speed = mul(t.speed, before * light);
                } else {
                    t.turn = (0..3).fold([0.0; 3], |l, k| mad(l, t.axes[k], dot(t.axes[k], whirl) / easy[k]));
                }
                (t.light, t.easy, t.under, t.aside) = (light, easy, s.share, s.volume);
                let (push, turn) = s.push(&t.axes, mul(self.pull, t.mass), light, easy, h);
                // Its weight is counted with what goes along, which has none.
                t.float = (mad(push, self.pull, -s.aside), turn);
                t.level = b.level;
            }
            b.take(taken);
        }
        for (t, wet) in self.things.iter_mut().zip(wet) {
            if !wet && t.under > 0.0 && t.light > 0.0 {
                let whirl = t.whirl(t.turn);
                (t.light, t.easy) = (1.0 / t.mass, t.lazy.map(|j| 1.0 / j));
                t.turn = (0..3).fold([0.0; 3], |l, k| mad(l, t.axes[k], dot(t.axes[k], whirl) * t.lazy[k]));
                (t.float, t.under, t.aside) = (NONE, 0.0, 0.0);
            }
        }
    }
    /// Put a body somewhere else, at rest.
    pub fn place(&mut self, body: usize, pose: &Pose) {
        let t = &mut self.things[body];
        (t.at, t.axes, t.speed, t.turn) = (pose.outer(t.middle), pose.axes, [0.0; 3], [0.0; 3]);
        self.wake();
        self.lead();
    }
    /// Newtons with which magnets pull a body, or push it.
    pub fn tugged(&self, body: usize) -> f64 {
        len(self.things[body].push.0)
    }
    /// Whether a hand has got hold of it.
    pub fn holds(&self, body: usize) -> bool {
        self.hand.is_some_and(|h| h.body == body)
    }
    /// Whether a body has come to rest.
    pub fn rests(&self, body: usize) -> bool {
        self.things[body].asleep
    }
    pub fn pose(&self, body: usize) -> Pose {
        self.things[body].pose()
    }
    /// Speed of the middle, and angular velocity.
    pub fn speed(&self, body: usize) -> (V, V) {
        let t = &self.things[body];
        (t.speed, t.whirl(t.turn))
    }
    /// Its middle by weight, how fast that goes, and its angular velocity.
    pub fn goes(&self, body: usize) -> [V; 3] {
        let t = &self.things[body];
        [t.at, t.speed, t.whirl(t.turn)]
    }
    /// Kilograms; endless for what is held.
    pub fn mass(&self, body: usize) -> f64 {
        let t = &self.things[body];
        if t.light > 0.0 { t.mass } else { f64::INFINITY }
    }
    pub fn angular_momentum(&self, body: usize) -> V {
        self.things[body].turn
    }
    /// Where bodies touch: which two, where in the room, which way the first is pushed, and how hard in N.
    pub fn contacts(&self) -> Vec<([usize; 2], V, V, f64)> {
        self.touches
            .iter()
            .filter(|t| t.push > 0.0)
            .map(|t| ([t.a, t.b], t.at, t.n, t.push / self.last))
            .collect()
    }
    /// Whatever presses on a body at rest or in motion.
    pub fn leans(&self) -> Vec<Lean> {
        let stiff = |i: usize| if i == BENCH { STONE[0] } else { self.things[i].stiff };
        let gives = |i: usize, at: V, n: V| {
            if i == BENCH {
                return 0.0;
            }
            let q = &self.things[i];
            let r = cross(sub(at, q.at), n);
            q.light + dot(r, q.whirl(r))
        };
        let of = |body: usize, other: usize, t: &Touch| {
            let (e, load) = (1.0 / (1.0 / stiff(t.a) + 1.0 / stiff(t.b)), t.push / self.last);
            // Nothing is perfectly flat. Rough flat steel is as stiff as if a ball of 1 cm radius lay on it: 7.3 MN/m
            // were measured under 0.5 N (X. Shi and A. A. Polycarpou, J. Vib. Acoust. 127, 52, 2005).
            let stiff = (6.0 * e * e * load / t.round.max(100.0)).cbrt();
            Lean { body, at: t.at, n: t.n, stiff, load, gives: gives(other, t.at, t.n) }
        };
        let pressed = self.touches.iter().filter(|t| t.push > 0.0);
        pressed.flat_map(|t| [of(t.a, t.b, t), of(t.b, t.a, t)]).filter(|l| l.body != BENCH).collect()
    }
    /// Joules of all bodies together, above the bench.
    pub fn energy(&self) -> f64 {
        self.things.iter().filter(|t| t.light > 0.0).map(|t| t.energy() - dot(self.pull, t.at) * t.mass).sum()
    }
    /// Go on for this many seconds, but for no more than `most` steps. Returns how far it got.
    pub fn go(&mut self, seconds: f64, most: u64) -> f64 {
        let (mut gone, first) = (0.0, self.steps);
        while gone < seconds {
            if !self.moving() {
                self.time += seconds - gone;
                gone = seconds;
                break;
            }
            if self.steps - first >= most {
                break;
            }
            let h = self.advance(seconds - gone);
            self.time += h;
            gone += h;
        }
        gone
    }

    fn form(&self, i: usize) -> &Form {
        if i == BENCH { self.bench.as_ref().expect("a bench") } else { &self.things[i].form }
    }
    fn place_of(&self, i: usize) -> Pose {
        if i == BENCH { Pose::default() } else { self.things[i].pose() }
    }
    /// Speed of a place on a body.
    fn drift(&self, i: usize, at: V) -> V {
        if i == BENCH {
            return [0.0; 3];
        }
        let t = &self.things[i];
        add(t.speed, cross(t.whirl(t.turn), sub(at, t.at)))
    }
    /// No place on a body is faster than this.
    fn quick(&self, i: usize) -> f64 {
        if i == BENCH {
            return 0.0;
        }
        let t = &self.things[i];
        len(t.speed) + len(t.whirl(t.turn)) * (t.form.reach + len(sub(t.form.middle, t.middle)))
    }
    fn opening(&self, t: &Touch) -> f64 {
        dot(t.n, sub(self.drift(t.a, t.at), self.drift(t.b, t.at)))
    }
    /// How much faster a push of 1 Ns along `d` parts the two.
    fn ease(&self, t: &Touch, d: V) -> f64 {
        [t.a, t.b]
            .into_iter()
            .filter(|i| *i != BENCH)
            .map(|i| {
                let q = &self.things[i];
                let r = cross(sub(t.at, q.at), d);
                q.light + dot(r, q.whirl(r))
            })
            .sum()
    }
    fn kick(&mut self, t: &Touch, push: V) {
        for (i, s) in [(t.a, 1.0), (t.b, -1.0)] {
            if i != BENCH && self.things[i].light > 0.0 {
                let q = &mut self.things[i];
                q.speed = mad(q.speed, push, s * q.light);
                q.turn = mad(q.turn, cross(sub(t.at, q.at), push), s);
            }
        }
    }
    fn wring(&mut self, t: &Touch, push: V) {
        for (i, s) in [(t.a, 1.0), (t.b, -1.0)] {
            if i != BENCH && self.things[i].light > 0.0 {
                self.things[i].turn = mad(self.things[i].turn, push, s);
            }
        }
    }

    /// Find everything that touches or could touch within `h` seconds.
    fn feel(&mut self, h: f64) {
        self.touches.clear();
        let n = self.things.len();
        let poses: Vec<Pose> = self.things.iter().map(Thing::pose).collect();
        let quick: Vec<f64> = (0..n).map(|i| self.quick(i)).collect();
        let g = len(self.pull);
        let mut found = vec![];
        for i in 0..n {
            for j in (i + 1..n).chain([BENCH]) {
                let (a, bench) = (&self.things[i], j == BENCH);
                if a.ghost || bench && self.bench.is_none() || !bench && self.things[j].ghost {
                    continue;
                }
                if a.asleep && (bench || self.things[j].asleep) {
                    continue;
                }
                let margin = 2e-4 + 1.5 * h * (quick[i] + if bench { 0.0 } else { quick[j] } + g * h);
                let mid = poses[i].outer(a.form.middle);
                if bench {
                    if mid[2] - a.form.reach > margin {
                        continue;
                    }
                } else {
                    let b = &self.things[j];
                    if len(sub(mid, poses[j].outer(b.form.middle))) > a.form.reach + b.form.reach + margin {
                        continue;
                    }
                }
                let first = self.touches.len();
                let pose = |i: usize| if i == BENCH { Pose::default() } else { poses[i] };
                let (now, balls) =
                    ([pose(i), pose(j)], [i, j].map(|i| (self.form(i).middle, self.form(i).reach)));
                // How far any place on a body went since then, at most.
                let gone = |k: usize, was: &Pose| {
                    if k == 1 && bench {
                        return 0.0;
                    }
                    let (m, r) = balls[k];
                    let turned: f64 = (0..3).map(|c| len(sub(now[k].axes[c], was.axes[c])).powi(2)).sum();
                    len(sub(now[k].outer(m), was.outer(m))) + r * (0.5 * turned).sqrt()
                };
                let mut look = self.looks.remove(&(i, j)).filter(|l| {
                    let d = gone(0, &l.poses[0]) + gone(1, &l.poses[1]);
                    d + margin < l.margin && d < 0.05 * a.form.reach
                });
                let fresh = look.is_none();
                let mut look = look.take().unwrap_or_else(|| Look {
                    poses: now,
                    margin: margin + WIDER * (margin - 2e-4) + 3e-4,
                    list: vec![],
                });
                for (turn, x, y) in [(false, i, j), (true, j, i)] {
                    if x == BENCH || !fresh && look.list.iter().all(|l| l.0 != turn) {
                        continue;
                    }
                    let (p, q) = (pose(x), pose(y));
                    let (f, o) = (self.form(x), self.form(y));
                    let sides = as_seen(o, &p, &q);
                    let held = self.held.get(&(x, y)).map_or(&[][..], |h| h);
                    let other = Other { sides: &sides, groups: &o.groups, held };
                    found.clear();
                    if fresh {
                        f.near(&other, (p.inner(q.outer(o.middle)), o.reach), look.margin, &mut found);
                        look.list.extend(found.drain(..).map(|n| (turn, n)));
                    }
                    for (_, was) in look.list.iter().filter(|l| l.0 == turn) {
                        f.still(was, &other, margin, &mut found);
                    }
                    for near in &found {
                        let (n, r) = (p.outer_way(near.n), self.round(x, y, near, &sides));
                        self.touches.push(Touch {
                            a: x,
                            b: y,
                            near: *near,
                            at: mad(p.outer(near.p), n, -0.5 * near.gap),
                            n,
                            gap: near.gap,
                            bend: 0.0,
                            skew: [0.0; 3],
                            round: r,
                            lever: self.lever(x, y, near, &sides),
                            push: 0.0,
                            rub: [0.0; 2],
                            roll: [0.0; 2],
                            twist: 0.0,
                            group: 0,
                        });
                    }
                }
                self.looks.insert((i, j), look);
                self.thin(first);
            }
        }
        for t in &mut self.touches {
            if let Some(o) = self.old.get(&(t.a, t.b, t.near.kind, t.near.side)) {
                (t.push, t.rub, t.roll, t.twist) = (o.push, o.rub, o.roll, o.twist);
            }
        }
    }
    /// One over the common radius where two bodies touch.
    fn round(&self, a: usize, b: usize, t: &Near, sides: &[Side]) -> f64 {
        // Mean of both bends of a surface.
        let bend = |s: &Side, p: V| {
            let g = s.gradient(p);
            let l = len(g).max(1e-6);
            let n = mul(g, 1.0 / l);
            let all: f64 =
                [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].iter().map(|d| dot(s.bend(*d), *d)).sum();
            0.5 * (all - dot(s.bend(n), n)) / l
        };
        let edge = |i: usize| if i == BENCH { 0.0 } else { 1.0 / self.things[i].edge };
        let f = self.form(a);
        let own = match t.kind {
            Kind::Corner(_) => edge(a),
            Kind::Face(i) => {
                let i = f.faces[i].side;
                bend(&f.sides[i], t.p) * if f.groups[i] == 0 { 1.0 } else { -1.0 }
            }
            _ => 0.5 * edge(a),
        };
        let other = match t.kind {
            Kind::Cross(..) => 0.5 * edge(b),
            _ => bend(&sides[t.side], t.p) * if self.form(b).groups[t.side] == 0 { 1.0 } else { -1.0 },
        };
        (own + other).max(0.05 / f.reach)
    }
    /// How far off its middle a rolling contact carries: a share of the tightest circle it can roll on.
    fn lever(&self, a: usize, b: usize, t: &Near, sides: &[Side]) -> f64 {
        let f = self.form(a);
        let tight = |s: &Side, turned: bool, p: V| {
            let g = s.gradient(p);
            let l = len(g).max(1e-6);
            let (u, v) = frame(mul(g, 1.0 / l));
            let (uu, vv, uv) = (dot(s.bend(u), u), dot(s.bend(v), v), dot(s.bend(u), v));
            let (mean, off) = (0.5 * (uu + vv), (0.25 * (uu - vv).powi(2) + uv * uv).sqrt());
            if turned { -(mean + off) / l } else { (mean + off) / l }
        };
        let side = |i: usize| tight(&f.sides[i], f.groups[i] != 0, t.p);
        let own = match t.kind {
            Kind::Face(i) => side(f.faces[i].side),
            Kind::Edge(i) => {
                let [x, y] = f.edges[i].sides.map(side);
                if x.abs() > y.abs() { x } else { y }
            }
            _ => return 0.0,
        };
        let all = own + tight(&sides[t.side], self.form(b).groups[t.side] != 0, t.p);
        if all > 0.2 / f.reach { self.roll / all } else { 0.0 }
    }
    /// Keep the few contacts of one pair that matter: the deepest, then those that lie farthest apart.
    fn thin(&mut self, first: usize) {
        let all: Vec<Touch> = self.touches.drain(first..).collect();
        let Some(low) = all.iter().map(|t| t.gap).reduce(f64::min) else { return };
        let size = self.things.iter().map(|t| t.form.reach).fold(0.0, f64::max);
        // How far each is from those that were chosen; at first the deepest counts most.
        let mut worth: Vec<f64> = vec![f64::MAX; all.len()];
        for round in 0..KEPT {
            let score =
                |k: usize| if round == 0 { -all[k].gap } else { worth[k] - 20.0 * (all[k].gap - low) };
            let Some(best) = (0..all.len()).max_by(|a, b| score(*a).total_cmp(&score(*b))) else { return };
            // The same place found twice.
            if worth[best] < 1e-4 * size {
                return;
            }
            let c = all[best];
            self.touches.push(c);
            for (w, t) in worth.iter_mut().zip(&all) {
                // Another direction counts as another place.
                *w = w.min(len(sub(c.at, t.at)) + size * (1.0 - dot(c.n, t.n)));
            }
        }
    }

    /// Bodies that run into each other part again, one pair after the other, as a push runs through a row of balls.
    fn collide(&mut self) {
        for _ in 0..200 {
            let worst = self
                .touches
                .iter()
                .filter(|t| t.gap <= TOUCH)
                .map(|t| (self.opening(t), t.a.min(t.b), t.a.max(t.b)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((v, i, j)) = worst.filter(|w| w.0 < -SOFT) else { break };
            let pair: Vec<Touch> = self
                .touches
                .iter()
                .filter(|t| t.gap <= TOUCH && t.a.min(t.b) == i && t.a.max(t.b) == j)
                .copied()
                .collect();
            let before: Vec<(usize, V, V)> = [i, j]
                .into_iter()
                .filter(|k| *k != BENCH)
                .map(|k| (k, self.things[k].speed, self.things[k].turn))
                .collect();
            let energy = |me: &Self| before.iter().map(|b| me.things[b.0].energy()).sum::<f64>();
            let had = energy(self);
            let mut share = 1.0;
            loop {
                let (back, push, knocks) = self.part(&pair, share);
                // With friction, several contacts at once may return more than came in.
                if energy(self) <= had * (1.0 + 1e-12) || share < 0.01 {
                    let hit = pair.iter().min_by(|a, b| a.gap.total_cmp(&b.gap)).expect("a pair");
                    if self.knocks.len() < 512 {
                        self.knocks.extend(knocks);
                    }
                    if self.bumps.len() < 64 {
                        self.bumps.push(Bump {
                            bodies: [i, j],
                            at: hit.at,
                            speed: -v,
                            back,
                            push,
                            time: self.time,
                        });
                    }
                    break;
                }
                for (k, v, l) in &before {
                    (self.things[*k].speed, self.things[*k].turn) = (*v, *l);
                }
                share *= if share > 0.3 { 0.8 } else { 0.0 };
            }
            for k in [i, j].into_iter().filter(|k| *k != BENCH) {
                let t = &mut self.things[k];
                (t.asleep, t.quiet) = (t.light == 0.0, 0.0);
            }
        }
    }
    /// Solve one impact with all contacts of a pair at once.
    fn part(&mut self, pair: &[Touch], share: f64) -> (f64, f64, Vec<Knock>) {
        struct Row {
            t: Touch,
            ways: [V; 3],
            ease: V,
            want: f64,
            push: V,
            /// Speed, stiffness, hardness and radius of a blow.
            blow: Option<[f64; 4]>,
        }
        let mut back = 0.0f64;
        let mut rows: Vec<Row> = pair
            .iter()
            .map(|t| {
                let (u, v) = frame(t.n);
                let ways = [t.n, u, v];
                let ease = ways.map(|d| self.ease(t, d));
                let came = self.opening(t);
                let (mut want, mut blow) = (0.0, None);
                if came < -SOFT {
                    let q = [t.a, t.b].map(|i| {
                        if i == BENCH { STONE } else { [self.things[i].stiff, self.things[i].hard] }
                    });
                    let stiff = 1.0 / (1.0 / q[0][0] + 1.0 / q[1][0]);
                    let (hard, r, m) = (q[0][1].min(q[1][1]), 1.0 / t.round, 1.0 / ease[0]);
                    let mut e = RING * share * rebound(-came, stiff, hard, r, m);
                    // Under water it has to squeeze that out first.
                    if let Some(b) = self.baths.iter().find(|b| b.holds(t.at)) {
                        let slow = 6.0 * std::f64::consts::PI * b.liquid.viscosity * r * r;
                        e *= cushioned(-came * m / slow);
                    }
                    back = back.max(e);
                    want = -e * came;
                    blow = Some([-came, stiff, hard, r]);
                }
                Row { t: *t, ways, ease, want, push: [0.0; 3], blow }
            })
            .collect();
        for _ in 0..if rows.len() == 1 { 12 } else { 40 } {
            for r in &mut rows {
                let v = sub(self.drift(r.t.a, r.t.at), self.drift(r.t.b, r.t.at));
                let most = self.rubs * r.push[0];
                let mut new = [0, 1, 2].map(|k| r.push[k] - dot(v, r.ways[k]) / r.ease[k]);
                let l = new[1].hypot(new[2]);
                if l > most {
                    let f = if l > 0.0 { most / l } else { 0.0 };
                    (new[1], new[2]) = (new[1] * f, new[2] * f);
                }
                new[0] = r.push[0];
                let d = sub(new, r.push);
                r.push = new;
                self.kick(&r.t, add(mul(r.ways[1], d[1]), mul(r.ways[2], d[2])));
                let v = self.opening(&r.t);
                let new = (r.push[0] + (r.want - v) / r.ease[0]).max(0.0);
                let d = new - r.push[0];
                r.push[0] = new;
                self.kick(&r.t, mul(r.t.n, d));
            }
        }
        let knocks = rows
            .iter()
            .filter(|r| r.push[0] > 0.0)
            .filter_map(|r| {
                let [speed, stiff, hard, radius] = r.blow?;
                // Several places share the weight of a body between them.
                let mass = r.push[0] / (speed + r.want);
                let bodies = [r.t.a, r.t.b];
                Some(Knock {
                    bodies,
                    at: r.t.at,
                    n: r.t.n,
                    speed,
                    mass,
                    stiff,
                    hard,
                    radius,
                    time: self.time,
                })
            })
            .collect();
        (back, rows.iter().map(|r| r.push[0]).sum(), knocks)
    }

    /// One step of at most `most` seconds.
    fn advance(&mut self, most: f64) -> f64 {
        self.steps += 1;
        let mut h = most.min(self.step);
        for t in &self.things {
            h = h.min(0.15 / len(t.whirl(t.turn)).max(1.0));
        }
        // A contact that runs round a bend fast needs shorter steps.
        for t in self.old.values().filter(|t| t.push > 0.0 && !matches!(t.near.kind, Kind::Along(..))) {
            h = h.min((0.01 / t.bend.abs()).max(1e-4));
        }
        // What a magnet tugs at must not get far before the tug is worked out again.
        if self.field.is_some() {
            for t in self.things.iter().filter(|t| !t.asleep && t.light > 0.0) {
                let (v, a) = (len(t.speed), len(t.push.0) * t.light);
                if v > 1e-3 {
                    h = h
                        .min((0.03 * t.form.reach / v).max(2e-5))
                        .min((0.03 * t.form.reach / a.max(1.0)).sqrt().max(2e-5));
                }
            }
        }
        // Equal steps up to the end, and no sliver of one at last.
        if h < most && most < 1e3 * h {
            h = most / (most / h).ceil();
        }
        // Who is touched by something that moves wakes up, and then whatever that one touches.
        loop {
            self.feel(h);
            let mut woken = false;
            for t in &self.touches {
                if t.b != BENCH && t.gap <= 1e-5 {
                    for (i, j) in [(t.a, t.b), (t.b, t.a)] {
                        if !self.things[i].asleep && self.things[j].asleep && self.things[j].light > 0.0 {
                            (self.things[j].asleep, self.things[j].quiet, woken) = (false, 0.0, true);
                        }
                    }
                }
            }
            if !woken {
                break;
            }
        }
        self.collide();
        // Not farther than to the next impact.
        for t in &self.touches {
            let v = self.opening(t);
            if v >= -SOFT || t.gap <= TOUCH {
                continue;
            }
            let free = |i: usize| i != BENCH && self.things[i].light > 0.0;
            let g = dot(t.n, self.pull) * (f64::from(free(t.a)) - f64::from(free(t.b)));
            // gap + v t + g t²/2 = 0
            let root = (v * v - 2.0 * g * t.gap).max(0.0).sqrt();
            h = h.min((2.0 * t.gap / (root - v)).max(1e-7));
        }
        // Contacts half a step on, as if nothing pushed, and how far they bend away or towards each other by then.
        let half = 0.5 * h;
        let start: Vec<(V, [V; 3])> = self.things.iter().map(|t| (t.at, t.axes)).collect();
        for t in &mut self.things {
            if !t.asleep {
                t.axes = t.turned(t.turn, t.turn, half);
                t.at = mad(t.at, t.speed, half);
            }
        }
        let mut touches = std::mem::take(&mut self.touches);
        let mut last = None;
        let mut sides = vec![];
        for t in &mut touches {
            let slip = self.speed_at(t, &start);
            let was = (t.gap, dot(t.n, slip));
            let (p, q) = (self.place_of(t.a), self.place_of(t.b));
            let (f, o) = (self.form(t.a), self.form(t.b));
            let pair = match t.near.kind {
                Kind::Cross(_, pair) => pair,
                _ => [t.near.side; 2],
            };
            if last != Some((t.a, t.b)) {
                (last, sides) = (Some((t.a, t.b)), as_seen(o, &p, &q));
            }
            let held = [t.near.side];
            let other = Other { sides: &sides, groups: &o.groups, held: &held };
            if let Some(near) = f.again(t.near.kind, pair, t.near.p, &other, 5, 0.0) {
                t.n = p.outer_way(near.n);
                t.at = mad(p.outer(near.p), t.n, -0.5 * near.gap);
                t.bend = (near.gap - was.0 - was.1 * half) * 2.0 / (half * half);
                // A corner that jumps to another side is no bend.
                let now = sub(self.drift(t.a, t.at), self.drift(t.b, t.at));
                let quick = self.quick(t.a) + self.quick(t.b);
                let skew = sub(now, slip);
                t.skew = mad(skew, t.n, -dot(skew, t.n));
                let limit =
                    quick * quick * (t.round.min(2.0 / self.edge_of(t)) + 4.0 / self.size_of(t)) + 1.0;
                t.bend = t.bend.clamp(-limit, limit);
            }
        }
        let group = self.groups(&touches);
        for t in &mut touches {
            t.group = if self.things[t.a].light > 0.0 { group[t.a] } else { group[t.b] };
        }
        touches.sort_by_key(|t| t.group);
        if !self.baths.is_empty() {
            self.soak(h);
        }
        let before: Vec<(V, V)> = self.things.iter().map(|t| (t.speed, t.turn)).collect();
        self.tug(h);
        self.press(&mut touches, h);
        if self.field.is_some() {
            for (t, (v, l)) in self.things.iter_mut().zip(&before).filter(|t| t.0.light > 0.0) {
                let f = mul(sub(sub(t.speed, *v), mul(self.pull, h)), 1.0 / (t.light * h));
                let given = (add(t.push.0, t.float.0), add(t.push.1, t.float.1));
                t.leans = (sub(f, given.0), sub(mul(sub(t.turn, *l), 1.0 / h), given.1));
            }
        }
        // Everybody moves with the mean of the old and the new speed.
        for (i, t) in self.things.iter_mut().enumerate() {
            if t.asleep {
                continue;
            }
            t.axes = start[i].1;
            t.axes = t.turned(before[i].1, t.turn, h);
            t.at = mad(start[i].0, add(before[i].0, t.speed), half);
        }
        self.last = h;
        self.separate(&touches, h);
        self.old = touches.iter().map(|t| ((t.a, t.b, t.near.kind, t.near.side), *t)).collect();
        self.held.clear();
        for t in touches.iter().filter(|t| t.push > 0.0) {
            self.held.entry((t.a, t.b)).or_default().push(t.near.side);
            let own = self.form(t.a).against(t.near.kind, t.near.p, t.near.n);
            if let Some(own) = own.filter(|_| t.b != BENCH) {
                self.held.entry((t.b, t.a)).or_default().push(own);
            }
        }
        self.touches = touches;
        // Rest is when nothing has moved for a while, in everything that hangs together.
        let mut carried = vec![self.pull == [0.0; 3]; group.len()];
        for t in self.touches.iter().filter(|t| t.push > 0.0) {
            carried[t.a] = true;
            if t.b != BENCH {
                carried[t.b] = true;
            }
        }
        let hand = self.hand.map(|h| h.body);
        let mut rest = vec![true; group.len()];
        for (i, t) in self.things.iter_mut().enumerate() {
            let slow = len(t.speed) + len(t.whirl(t.turn)) * t.form.reach < 1e-3;
            t.quiet =
                if slow && (carried[i] || t.under > 0.0) && hand != Some(i) { t.quiet + h } else { 0.0 };
            rest[group[i]] &= t.quiet > 0.25 || t.light == 0.0;
        }
        for (i, t) in self.things.iter_mut().enumerate() {
            if t.light > 0.0 && rest[group[i]] {
                (t.asleep, t.speed, t.turn) = (true, [0.0; 3], [0.0; 3]);
            }
        }
        h
    }
    /// Every body as magnets know it.
    fn movers(&self) -> Vec<Mover> {
        let one = |t: &Thing| {
            let (light, easy) = if t.asleep { (0.0, [0.0; 3]) } else { (t.light, t.easy) };
            Mover { pose: t.pose(), at: t.at, speed: t.speed, whirl: t.whirl(t.turn), light, easy }
        };
        self.things.iter().map(one).collect()
    }
    /// Let iron follow the magnets where everything is now, although nothing may move.
    fn lead(&mut self) {
        let movers = self.movers();
        if let Some(field) = &mut self.field {
            field.pushes(&movers, f64::INFINITY);
        }
    }
    /// What magnets do to everything in the coming step, from where all are in the middle of it.
    fn tug(&mut self, h: f64) {
        let movers = self.movers();
        let Some(field) = &mut self.field else { return };
        let tugs = field.pushes(&movers, h);
        let given: Vec<Push> = self
            .things
            .iter()
            .zip(&tugs)
            .map(|(t, p)| {
                let weight = if t.light > 0.0 { mul(self.pull, 1.0 / t.light) } else { [0.0; 3] };
                (add(add(add(weight, t.leans.0), t.float.0), p.0), add(add(t.leans.1, t.float.1), p.1))
            })
            .collect();
        let brakes = field.brakes(&movers, &given, h);
        for ((t, a), b) in self.things.iter_mut().zip(tugs).zip(brakes) {
            let push = (add(a.0, b.0), add(a.1, b.1));
            // Something at rest wakes when a magnet comes near or goes away.
            if t.asleep && t.light > 0.0 {
                let more = len(sub(push.0, t.push.0)) * t.light;
                if more > 0.02 * len(self.pull).max(1.0) {
                    (t.asleep, t.quiet) = (false, 0.0);
                } else {
                    continue;
                }
            }
            t.push = push;
        }
    }
    /// Which bodies touch each other, directly or through others, as one number for each.
    fn groups(&self, touches: &[Touch]) -> Vec<usize> {
        let mut to: Vec<usize> = (0..self.things.len()).collect();
        fn root(to: &[usize], mut i: usize) -> usize {
            while to[i] != i {
                i = to[i];
            }
            i
        }
        for t in touches {
            if t.b != BENCH && self.things[t.a].light > 0.0 && self.things[t.b].light > 0.0 {
                let (a, b) = (root(&to, t.a), root(&to, t.b));
                to[a] = b;
            }
        }
        (0..to.len()).map(|i| root(&to, i)).collect()
    }
    fn edge_of(&self, t: &Touch) -> f64 {
        self.things[t.a].edge
    }
    fn size_of(&self, t: &Touch) -> f64 {
        self.things[t.a].form.reach
    }
    /// Speed of one body against the other at a contact, when they stood where they started.
    fn speed_at(&self, t: &Touch, start: &[(V, [V; 3])]) -> V {
        let v = |i: usize| {
            if i == BENCH {
                return [0.0; 3];
            }
            let q = &self.things[i];
            let (at, axes) = start[i];
            let w = (0..3).fold([0.0; 3], |w, k| mad(w, axes[k], dot(axes[k], q.turn) * q.easy[k]));
            add(q.speed, cross(w, sub(t.at, at)))
        };
        sub(v(t.a), v(t.b))
    }
    /// Weight, the hand, and the pushes that keep bodies apart and rub on them during one step.
    fn press(&mut self, touches: &mut [Touch], h: f64) {
        // They start from the forces of the last step, which may have been longer or shorter.
        let k = if self.last > 0.0 { h / self.last } else { 0.0 };
        for t in touches.iter_mut() {
            (t.push, t.twist) = (k * t.push, k * t.twist);
            (t.rub, t.roll) = (t.rub.map(|x| k * x), t.roll.map(|x| k * x));
        }
        let came: Vec<f64> = touches.iter().map(|t| self.opening(t)).collect();
        let pull = self.pull;
        for t in &mut self.things {
            if !t.asleep {
                t.speed = mad(mad(t.speed, pull, h), add(t.push.0, t.float.0), h * t.light);
                t.turn = mad(t.turn, add(t.push.1, t.float.1), h);
            }
        }
        if let Some(hand) = self.hand {
            let v = {
                let q = &self.things[hand.body];
                let p = q.pose().outer(hand.at);
                (p, add(q.speed, cross(q.whirl(q.turn), sub(p, q.at))))
            };
            let q = &mut self.things[hand.body];
            // As stiff as an arm, damped so that it does not swing, and pulling harder until it is where it wants to be:
            // what is held may be full of other things.
            const FAST: f64 = 25.0;
            let mut off = sub(hand.to, v.0);
            // Out of water and into it a hand moves slowly, or that would splash over the rim: at 0.2 m/s.
            let wet = |b: &Bath| {
                let low = q.at[2] - q.form.reach;
                low < b.level + 0.01 && (q.at[0] - b.mid[0]).hypot(q.at[1] - b.mid[1]) < b.far
            };
            let far = if self.baths.iter().any(wet) { 0.2 / FAST } else { f64::MAX };
            off = mul(off, (far / len(off).max(1e-12)).min(1.0));
            let mut a = add(sub(mul(off, 3.0 * FAST * FAST), mul(v.1, 3.0 * FAST)), self.strain);
            // And not faster off than somebody who is careful.
            let l = len(a);
            if l > 25.0 {
                a = mul(a, 25.0 / l);
            } else {
                self.strain = mad(self.strain, off, FAST.powi(3) * h);
            }
            // The arm carries the weight.
            let push = mul(sub(a, pull), h / q.light);
            q.speed = mad(q.speed, push, q.light);
            // It holds the body level, or however it was, against whatever leans on it.
            q.turn = mad(q.turn, cross(sub(v.0, q.at), push), 1.0);
            let lean = (0..3).fold([0.0; 3], |l, k| mad(l, cross(q.axes[k], self.level[k]), 0.5));
            let mut a = sub(mul(lean, 4.0 * FAST * FAST), mul(q.whirl(q.turn), 4.0 * FAST));
            let l = len(a);
            if l > 1500.0 {
                a = mul(a, 1500.0 / l);
            }
            q.turn = (0..3).fold(q.turn, |t, k| mad(t, q.axes[k], h * dot(q.axes[k], a) / q.easy[k]));
        }
        // Speeds of all bodies and what one push does to them; the last one is the bench.
        #[derive(Clone, Copy, Default)]
        struct Flow {
            v: V,
            w: V,
            light: f64,
            easy: [V; 3],
        }
        let n = self.things.len();
        let index = |i: usize| i.min(n);
        let mut flows: Vec<Flow> = self
            .things
            .iter()
            .map(|t| Flow {
                v: t.speed,
                w: t.whirl(t.turn),
                light: t.light,
                easy: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|d| t.whirl(d)),
            })
            .collect();
        flows.push(Flow::default());
        struct Row {
            a: usize,
            b: usize,
            /// Out of the other body, then along its surface.
            ways: [V; 3],
            /// Leverage on both bodies, and how fast it turns them.
            lever: [[V; 3]; 2],
            spin: [[V; 3]; 2],
            ease: V,
            want: V,
            /// How fast 1 Nms around each way turns both.
            whirl: [[V; 3]; 2],
            roll: V,
            /// Radius of the disc where a round contact touches, per cube root of the push.
            disc: f64,
            wide: f64,
        }
        let mut rows: Vec<Row> = touches
            .iter()
            .zip(came)
            .map(|(t, came)| {
                let (u, v) = frame(t.n);
                let ways = [t.n, u, v];
                let (a, b) = (index(t.a), index(t.b));
                let arm =
                    [t.a, t.b].map(|i| if i == BENCH { [0.0; 3] } else { sub(t.at, self.things[i].at) });
                let lever = arm.map(|r| ways.map(|d| cross(r, d)));
                let spin = [leaned(&flows[a].easy, &lever[0]), leaned(&flows[b].easy, &lever[1])];
                let whirl = [leaned(&flows[a].easy, &ways), leaned(&flows[b].easy, &ways)];
                let light = flows[a].light + flows[b].light;
                let ease = [0, 1, 2].map(|k| {
                    (light + dot(lever[0][k], spin[0][k]) + dot(lever[1][k], spin[1][k])).max(1e-30)
                });
                let roll =
                    [0, 1, 2].map(|k| (dot(ways[k], whirl[0][k]) + dot(ways[k], whirl[1][k])).max(1e-30));
                let q = [t.a, t.b].map(|i| if i == BENCH { STONE[0] } else { self.things[i].stiff });
                let stiff = 1.0 / (1.0 / q[0] + 1.0 / q[1]);
                Row {
                    a,
                    b,
                    ways,
                    lever,
                    spin,
                    ease,
                    want: [
                        (-2.0 * t.gap / h - came).min(0.0) - t.bend * 0.5 * h,
                        -dot(t.skew, u),
                        -dot(t.skew, v),
                    ],
                    whirl,
                    roll,
                    disc: (0.75 / h / t.round / stiff).cbrt(),
                    wide: 0.0,
                }
            })
            .collect();
        let speed = |f: &[Flow], r: &Row, k: usize| {
            let (a, b) = (&f[r.a], &f[r.b]);
            dot(r.ways[k], sub(a.v, b.v)) + dot(r.lever[0][k], a.w) - dot(r.lever[1][k], b.w)
        };
        let kick = |f: &mut [Flow], r: &Row, k: usize, push: f64| {
            let a = &mut f[r.a];
            a.v = mad(a.v, r.ways[k], push * a.light);
            a.w = mad(a.w, r.spin[0][k], push);
            let b = &mut f[r.b];
            b.v = mad(b.v, r.ways[k], -push * b.light);
            b.w = mad(b.w, r.spin[1][k], -push);
        };
        let wring = |f: &mut [Flow], r: &Row, k: usize, push: f64| {
            f[r.a].w = mad(f[r.a].w, r.whirl[0][k], push);
            f[r.b].w = mad(f[r.b].w, r.whirl[1][k], -push);
        };
        for (t, r) in touches.iter().zip(&rows) {
            for (k, p) in [t.push, t.rub[0], t.rub[1]].into_iter().enumerate() {
                kick(&mut flows, r, k, p);
            }
            for (k, p) in [t.twist, t.roll[0], t.roll[1]].into_iter().enumerate() {
                wring(&mut flows, r, k, p);
            }
        }
        // Everything that hangs together is solved together; `advance` put it side by side.
        let mut first = 0;
        while first < touches.len() {
            let group = touches[first].group;
            let last = first + touches[first..].iter().take_while(|t| t.group == group).count();
            let part = first..last;
            first = last;
            for round in 0..if part.len() < 3 { 12 } else { 40 } {
                let mut most = 0.0f64;
                for (t, r) in touches[part.clone()].iter_mut().zip(&mut rows[part.clone()]) {
                    let new = (t.push + (r.want[0] - speed(&flows, r, 0)) / r.ease[0]).max(0.0);
                    let d = new - t.push;
                    t.push = new;
                    kick(&mut flows, r, 0, d);
                    most = most.max((d * r.ease[0]).abs());
                    let v = [1, 2].map(|k| (r.want[k] - speed(&flows, r, k)) / r.ease[k]);
                    let new = held([t.rub[0] + v[0], t.rub[1] + v[1]], self.rubs * t.push);
                    for (k, new) in new.into_iter().enumerate() {
                        let d = new - t.rub[k];
                        kick(&mut flows, r, k + 1, d);
                        most = most.max((d * r.ease[k + 1]).abs());
                    }
                    t.rub = new;
                    if t.lever > 0.0 {
                        let turn = sub(flows[r.a].w, flows[r.b].w);
                        let new = held(
                            [0, 1].map(|k| t.roll[k] - dot(turn, r.ways[k + 1]) / r.roll[k + 1]),
                            t.lever * t.push,
                        );
                        // A round contact presses on a small disc, which rubs against being twisted.
                        if round % 8 == 0 {
                            r.wide = r.disc * t.push.cbrt();
                        }
                        let limit = 3.0 * std::f64::consts::PI / 16.0 * self.rubs * r.wide * t.push;
                        let twist = (t.twist - dot(turn, t.n) / r.roll[0]).clamp(-limit, limit);
                        wring(&mut flows, r, 0, twist - t.twist);
                        wring(&mut flows, r, 1, new[0] - t.roll[0]);
                        wring(&mut flows, r, 2, new[1] - t.roll[1]);
                        (t.roll, t.twist) = (new, twist);
                    }
                }
                if most < 3e-6 {
                    break;
                }
            }
        }
        // The pushes themselves, so that momentum is kept to the last digit.
        for (t, r) in touches.iter().zip(&rows) {
            self.kick(t, add(mul(t.n, t.push), add(mul(r.ways[1], t.rub[0]), mul(r.ways[2], t.rub[1]))));
            self.wring(t, add(mul(t.n, t.twist), add(mul(r.ways[1], t.roll[0]), mul(r.ways[2], t.roll[1]))));
        }
    }
    /// Move bodies apart that sank into each other, without making them faster.
    fn separate(&mut self, touches: &[Touch], h: f64) {
        let deep: Vec<&Touch> = touches.iter().filter(|t| t.gap < -TOUCH).collect();
        if deep.is_empty() {
            return;
        }
        let kept: Vec<(V, V)> = self.things.iter().map(|t| (t.speed, t.turn)).collect();
        for t in &mut self.things {
            (t.speed, t.turn) = ([0.0; 3], [0.0; 3]);
        }
        let mut push = vec![0.0; deep.len()];
        for _ in 0..12 {
            for (t, p) in deep.iter().zip(&mut push) {
                let want = (0.2 * (-t.gap - TOUCH) / h).min(0.3);
                let new = (*p + (want - self.opening(t)) / self.ease(t, t.n)).max(0.0);
                self.kick(t, mul(t.n, new - *p));
                *p = new;
            }
        }
        for (t, (v, l)) in self.things.iter_mut().zip(kept) {
            if !t.asleep {
                t.at = mad(t.at, t.speed, h);
                t.axes = t.turned(t.turn, t.turn, h);
            }
            (t.speed, t.turn) = (v, l);
        }
    }
}
impl Thing {
    fn warm(&mut self, kelvin: f64, liquid: f64) {
        let m = self.material;
        self.worked &= m.anneals().is_none_or(|t| kelvin < t);
        self.stiff = m.stiffness(kelvin).unwrap_or(1e9);
        self.hard = m.hardness(kelvin, self.worked).unwrap_or(0.0) * (1.0 - liquid).max(0.0);
    }
}
/// Three directions turned by a symmetric table.
fn leaned(table: &[V; 3], ways: &[V; 3]) -> [V; 3] {
    ways.map(|d| table.map(|r| dot(r, d)))
}
/// Not more than this in any direction.
fn held(v: [f64; 2], most: f64) -> [f64; 2] {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if l <= most { v } else { v.map(|x| x * most / l) }
}
/// The sides of a body at `q` as another at `p` sees them.
fn as_seen(o: &Form, p: &Pose, q: &Pose) -> Vec<Side> {
    let way = Pose { at: q.inner(p.at), axes: p.axes.map(|a| q.inner_way(a)) };
    o.sides.iter().map(|s| s.seen(&way)).collect()
}
