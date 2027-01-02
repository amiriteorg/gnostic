//! Everything in a world that can be heard. It runs beside the world, on its own clock: the world tells it where things are
//! and what hit them, and it answers with what arrives at two ears.
//!
//! A blow does two things. It throws the whole body one way within some millionths of a second, and the air snaps: that is
//! the click. And it wakes the body's own tones. Every blow is followed step by step, from the first touch to the last:
//! how the two bodies dent each other and give way in all their tones. The tones fade by what the material swallows, what goes into the air, and what leaks away wherever
//! the body touches something.
use crate::{
    chime::{Chime, Spot},
    motion::{BENCH, Knock, Lean, Motion},
    shape::Solid,
    sound::{C, Heard, Skin, air},
    vec::*,
    world::World,
};
use gnostic_matter::Material;
use std::{collections::HashMap, f64::consts::PI};

/// The highest pitch that people hear, in Hz.
pub const HIGHEST: f64 = 20e3;
/// Panels that differ, at most.
const PANELS: usize = 220;
/// Places that press on a body and are counted, the most loaded first.
const LEANS: usize = 8;
/// How fast a tone fades between two fingers, per second. Assumed.
const FINGERS: f64 = 150.0;
/// Nobody hears less than this, in Pa.
const FAINT: f64 = 5e-6;
/// Half the way from one ear to the other, in metres.
const EAR: f64 = 0.09;
/// Forms and materials that are kept in mind when the bench changes.
const KINDS: usize = 40;
/// A push that takes longer, in seconds, is not heard.
const SLOW: f64 = 0.05;
/// Seconds by which the ear is behind the picture, so that a blow is known before its time has come.
const BEHIND: f64 = 0.03;

/// How one body is at the moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub pose: Pose,
    pub kelvin: f64,
    /// Between somebody's fingers.
    pub held: bool,
    /// Begins to melt, and does not ring.
    pub mute: bool,
}
/// What the world tells.
#[derive(Clone, Debug, Default)]
pub struct News {
    pub time: f64,
    /// Seconds that go by in the world within one second.
    pub speed: f64,
    pub ears: [V; 2],
    pub bodies: Vec<State>,
    /// See [`crate::motion::Motion::leans`].
    pub leans: Vec<Lean>,
    pub knocks: Vec<Knock>,
}
impl News {
    /// What there is to tell of a world, for ears on both sides of an eye; `knocks` go with it. `kelvin` says how warm a
    /// body is and which part of it is liquid.
    pub fn of(
        w: &World,
        m: &mut Motion,
        eye: V,
        right: V,
        speed: f64,
        kelvin: impl Fn(usize) -> [f64; 2],
    ) -> Self {
        let bodies = (0..w.bodies.len())
            .map(|i| {
                let [k, liquid] = kelvin(i);
                let mute = liquid > 0.0 || w.bodies[i].blob.is_some();
                State { pose: m.pose(i), kelvin: k, held: m.holds(i), mute }
            })
            .collect();
        let ears = [-EAR, EAR].map(|e| mad(eye, right, e));
        Self { time: m.time, speed, ears, bodies, leans: m.leans(), knocks: std::mem::take(&mut m.knocks) }
    }
    /// All of it as one row of numbers, for the way to somebody who runs beside us.
    pub fn pack(&self) -> Vec<f64> {
        let count = [self.bodies.len(), self.leans.len(), self.knocks.len()].map(|n| n as f64);
        let mut o = vec![self.time, self.speed];
        o.extend(self.ears.iter().flatten());
        o.extend(count);
        for b in &self.bodies {
            o.extend(b.pose.at);
            o.extend(b.pose.axes.iter().flatten());
            o.extend([b.kelvin, f64::from(b.held), f64::from(b.mute)]);
        }
        for l in &self.leans {
            o.push(l.body as f64);
            o.extend(l.at.iter().chain(&l.n));
            o.extend([l.stiff, l.load, l.gives]);
        }
        for k in &self.knocks {
            // The bench has the highest number of all.
            o.extend(k.bodies.map(|b| if b == BENCH { -1.0 } else { b as f64 }));
            o.extend(k.at.iter().chain(&k.n));
            o.extend([k.speed, k.mass, k.stiff, k.hard, k.radius, k.time]);
        }
        o
    }
    pub fn unpack(row: &[f64]) -> Option<Self> {
        let mut rest = row.iter().copied();
        let mut one = || rest.next();
        let three = |one: &mut dyn FnMut() -> Option<f64>| Some([one()?, one()?, one()?]);
        let (time, speed) = (one()?, one()?);
        let ears = [three(&mut one)?, three(&mut one)?];
        let count = three(&mut one)?.map(|n| n as usize);
        let mut me = Self { time, speed, ears, ..Self::default() };
        for _ in 0..count[0] {
            let at = three(&mut one)?;
            let axes = [three(&mut one)?, three(&mut one)?, three(&mut one)?];
            let [kelvin, held, mute] = three(&mut one)?;
            me.bodies.push(State { pose: Pose { at, axes }, kelvin, held: held > 0.0, mute: mute > 0.0 });
        }
        for _ in 0..count[1] {
            let (body, at, n) = (one()? as usize, three(&mut one)?, three(&mut one)?);
            let [stiff, load, gives] = three(&mut one)?;
            me.leans.push(Lean { body, at, n, stiff, load, gives });
        }
        for _ in 0..count[2] {
            let mut who = || Some(one()?).map(|b| if b < 0.0 { BENCH } else { b as usize });
            let bodies = [who()?, who()?];
            let (at, n) = (three(&mut one)?, three(&mut one)?);
            let ([speed, mass, stiff], [hard, radius, time]) = (three(&mut one)?, three(&mut one)?);
            me.knocks.push(Knock { bodies, at, n, speed, mass, stiff, hard, radius, time });
        }
        Some(me)
    }
}

/// All bodies of one form and one material.
struct Kind {
    solid: Solid,
    material: &'static Material,
    /// Speed of sound along a thin rod of it when the tones were worked out, in m/s, and Poisson's ratio.
    quick: f64,
    poisson: f64,
    chime: Option<Chime>,
    heard: Vec<Option<Heard>>,
    /// See [`Chime::far`]; worked out when somebody asks.
    far: HashMap<usize, f64>,
    /// Radius of a ball of the same volume.
    ball: f64,
}
#[derive(Clone, Default)]
struct Voice {
    /// Speed of the movement now, as [`Chime::at`] counts it.
    z: C,
    /// Pa at both ears for each unit of it, as they were last.
    gains: [C; 2],
}
/// One tone of a body that swings: how far, as a complex number for each of its two halves, so that times
/// [`Chime::at`] it is metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swing {
    pub body: usize,
    pub tone: usize,
    pub ways: [C; 2],
}
/// A tone that something outside keeps going, so that the place that moves most goes this many metres to each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub body: usize,
    pub tone: usize,
    pub far: f64,
}
struct Player {
    kind: Option<usize>,
    mass: f64,
    /// It cannot be thrown.
    fixed: bool,
    /// One for each tone, and one more for its other half.
    voices: Vec<Voice>,
    /// What touches it, seen from the body, and how fast each voice fades because of that.
    leans: Vec<Lean>,
    leaks: Vec<f64>,
}

pub struct Choir {
    kinds: Vec<Kind>,
    players: Vec<Player>,
    /// Speed of sound and density of the air; nothing where there is none.
    air: Option<[f64; 2]>,
    bench: bool,
    news: News,
    /// Blows that are yet to sound.
    waiting: Vec<Knock>,
    /// The world's time for the next sample.
    clock: f64,
    rate: f64,
    /// Clicks that still go on.
    tail: Vec<[f64; 2]>,
    drive: Option<Drive>,
    /// The loudest pressure in Pa within the last tenth of a second or so.
    pub loud: f64,
}

/// One tone of a body that takes part in a blow.
struct Part {
    player: usize,
    voice: usize,
    turn: f64,
    /// How far the struck place moves along the blow, over the density.
    gives: f64,
    along: f64,
    /// Place and speed.
    q: f64,
    v: f64,
}

impl Choir {
    pub fn new(w: &World, rate: f64) -> Self {
        let mut me = Self {
            kinds: vec![],
            players: vec![],
            air: None,
            bench: false,
            news: News::default(),
            waiting: vec![],
            clock: 0.0,
            rate,
            tail: vec![],
            drive: None,
            loud: 0.0,
        };
        me.again(w);
        me
    }
    /// Listen to another bench. What is known of forms and materials that are there again stays known.
    pub fn again(&mut self, w: &World) {
        let air = w.air.then(|| air(w.room));
        if self.kinds.len() > KINDS {
            self.kinds.clear();
        }
        if air != self.air {
            for k in &mut self.kinds {
                k.heard.fill(None);
            }
        }
        let kinds = &mut self.kinds;
        let one = |b: &crate::world::Body| {
            let (solid, material) = (&b.part.solid, b.part.material);
            let mass = solid.size()[0] * material.density;
            let mut me =
                Player { kind: None, mass, fixed: b.fixed, voices: vec![], leans: vec![], leaks: vec![] };
            let Some([e, poisson]) = material.springs(b.kelvin).filter(|_| !b.ghost && b.blob.is_none())
            else {
                return me;
            };
            let same = |k: &Kind| {
                k.solid == *solid && std::ptr::eq(k.material, material) && (k.poisson - poisson).abs() < 0.01
            };
            let i = kinds.iter().position(same).unwrap_or_else(|| {
                kinds.push(Kind {
                    solid: solid.clone(),
                    material,
                    quick: (e / material.density).sqrt(),
                    poisson,
                    chime: None,
                    heard: vec![],
                    far: HashMap::new(),
                    ball: (0.75 / PI * solid.size()[0]).cbrt(),
                });
                kinds.len() - 1
            });
            me.voices = vec![Voice::default(); 2 * kinds[i].heard.len()];
            me.kind = Some(i);
            me
        };
        self.players = w.bodies.iter().map(one).collect();
        (self.air, self.bench) = (air, !w.bare);
        (self.news, self.clock, self.loud) = (News::default(), 0.0, 0.0);
        self.waiting.clear();
        self.tail.clear();
        self.drive = None;
    }
    /// Play this many samples a second from now on.
    pub fn rate(&mut self, rate: f64) {
        self.rate = rate;
    }
    /// One piece of the work that has to be done once: the tones of a body, or how one of them is heard. Returns whether
    /// there is more to do.
    pub fn work(&mut self) -> bool {
        let used: Vec<_> =
            (0..self.kinds.len()).map(|i| self.players.iter().any(|p| p.kind == Some(i))).collect();
        for (i, k) in self.kinds.iter_mut().enumerate().filter(|(i, _)| used[*i]) {
            if k.chime.is_none() {
                let c = Chime::of(&k.solid, k.poisson, HIGHEST / k.quick);
                let c = c.unwrap_or_else(Chime::silent);
                k.heard = vec![None; c.tones.len()];
                for p in self.players.iter_mut().filter(|p| p.kind == Some(i)) {
                    p.voices = vec![Voice::default(); 2 * c.tones.len()];
                }
                k.chime = Some(c);
                return true;
            }
        }
        // Without air there is nothing to be heard of them.
        let Some(air) = self.air else { return false };
        // First what already sounds.
        let mut best: Option<(f64, usize, usize)> = None;
        for (i, k) in self.kinds.iter().enumerate().filter(|(i, _)| used[*i]) {
            for t in (0..k.heard.len()).filter(|t| k.heard[*t].is_none()) {
                let moved =
                    |p: &Player| p.voices[2 * t..2 * t + 2].iter().map(|v| v.z[0].hypot(v.z[1])).sum::<f64>();
                let most = self.players.iter().filter(|p| p.kind == Some(i)).map(moved).fold(0.0, f64::max);
                if best.is_none_or(|b| most > b.0) {
                    best = Some((most, i, t));
                }
            }
        }
        let Some((_, i, t)) = best else { return false };
        let k = &mut self.kinds[i];
        let Some(c) = &k.chime else { return false };
        let (tone, pitch) = (&c.tones[t], c.tones[t].pitch * k.quick);
        // A deep tone has long waves and needs fewer panels.
        let Some(skin) = Skin::of(&k.solid, (1.15 * pitch).max(0.5 * HIGHEST), air[0], PANELS) else {
            return false;
        };
        k.heard[t] = Some(skin.heard(c, tone, 2.0 * PI * pitch, air));
        true
    }
    /// Bodies that are listened to.
    pub fn count(&self) -> usize {
        self.players.len()
    }
    /// The tones of one body in Hz, with the waves around its axis and Pa in the loudest direction, 1 m away, for each m/s
    /// with which a kilogram of it moves on average; nothing for what is not known yet.
    pub fn tones(&self, body: usize) -> Vec<(f64, usize, Option<f64>)> {
        let Some(k) = self.players.get(body).and_then(|p| p.kind).map(|k| &self.kinds[k]) else {
            return vec![];
        };
        let all = k.chime.iter().flat_map(|c| &c.tones);
        all.zip(&k.heard)
            .map(|(t, h)| {
                (t.pitch * k.quick, t.waves, h.as_ref().map(|h| h.most() * k.solid.size()[0].sqrt()))
            })
            .collect()
    }
    /// Keep a tone going from now on, or none.
    pub fn drive(&mut self, to: Option<Drive>) {
        // Another tone begins on a body at rest, or what swung before would shine through it for half a minute.
        if let Some(d) = to
            && self.drive.is_none_or(|o| (o.body, o.tone) != (d.body, d.tone))
            && let Some(p) = self.players.get_mut(d.body)
        {
            p.voices.iter_mut().for_each(|v| v.z = [0.0; 2]);
        }
        self.drive = to;
    }
    fn chime(&self, body: usize) -> Option<(&Kind, &Chime)> {
        let kind = self.players.get(body)?.kind.map(|k| &self.kinds[k])?;
        Some((kind, kind.chime.as_ref()?))
    }
    /// Radians per second of the tone that is kept going, and how large that makes its voice.
    fn driven(&mut self) -> Option<(Drive, f64, f64)> {
        let d = self.drive?;
        let kelvin = self.news.bodies.get(d.body).map(|s| s.kelvin);
        let i = self.players.get(d.body)?.kind?;
        let kind = &mut self.kinds[i];
        let chime = kind.chime.as_ref()?;
        let tone = chime.tones.get(d.tone)?;
        let far = *kind.far.entry(d.tone).or_insert_with(|| chime.far(&kind.solid, tone));
        let turn = 2.0 * PI * tone.pitch * kelvin.map_or(kind.quick, |k| kind.quick_at(k));
        Some((d, turn, d.far * turn / far.max(1e-30)))
    }
    /// The tones that move their bodies farthest just now, at most so many.
    pub fn swings(&mut self, most: usize) -> Vec<Swing> {
        let mut all: Vec<(f64, Swing)> = vec![];
        for body in 0..self.players.len() {
            let Some((kind, chime)) = self.chime(body) else { continue };
            let kelvin = self.news.bodies.get(body).map_or(293.0, |s| s.kelvin);
            // About how far a place moves for each unit.
            let unit = kind.solid.size()[0].powf(-0.5);
            for (tone, (t, v)) in
                chime.tones.iter().zip(self.players[body].voices.as_chunks::<2>().0).enumerate()
            {
                let turn = 2.0 * PI * t.pitch * kind.quick_at(kelvin);
                let ways = [0, 1].map(|k| v[k].z.map(|z| z / turn));
                let far = ways.iter().flatten().map(|x| x * x).sum::<f64>().sqrt() * unit;
                if far > 1e-10 {
                    all.push((far, Swing { body, tone, ways }));
                }
            }
        }
        if let Some((d, turn, size)) = self.driven() {
            all.retain(|(_, s)| (s.body, s.tone) != (d.body, d.tone));
            all.push((f64::MAX, Swing { body: d.body, tone: d.tone, ways: [[size / turn, 0.0], [0.0; 2]] }));
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.truncate(most);
        all.into_iter().map(|s| s.1).collect()
    }
    /// See [`Chime::pattern`].
    pub fn pattern(&self, body: usize, tone: usize) -> Option<Vec<[f32; 4]>> {
        let (kind, chime) = self.chime(body)?;
        Some(chime.pattern(&kind.solid, chime.tones.get(tone)?))
    }
    /// Joules in all tones of a body.
    pub fn stored(&self, body: usize) -> f64 {
        let p = &self.players[body];
        let density = p.kind.map_or(0.0, |k| self.kinds[k].material.density);
        p.voices.iter().map(|v| 0.5 * density * (v.z[0].powi(2) + v.z[1].powi(2))).sum()
    }
    pub fn hear(&mut self, news: News) {
        // From somebody who still speaks of another bench.
        if news.bodies.len() != self.players.len() {
            return;
        }
        // After a jump both clocks start together.
        let behind = BEHIND * news.speed;
        if news.time < self.news.time || (news.time - behind - self.clock).abs() > 0.25 * news.speed.max(1e-6)
        {
            self.clock = news.time - behind;
        }
        // What happened long before anybody listened is over.
        let start = self.clock - behind;
        self.waiting.extend(news.knocks.iter().filter(|k| k.time > start).copied());
        self.news = news;
    }
    /// Stop everything at once.
    pub fn hush(&mut self) {
        self.waiting.clear();
        self.tail.clear();
        self.players.iter_mut().flat_map(|p| &mut p.voices).for_each(|v| v.z = [0.0; 2]);
    }
    /// The next samples in Pa, for the left ear and the right one.
    pub fn play(&mut self, out: &mut [[f32; 2]]) {
        out.fill([0.0; 2]);
        let n = out.len();
        let speed = self.news.speed;
        // Nobody can hear a film that runs faster than life, or one that stands still.
        if speed <= 0.0 || speed > 1.5 || n == 0 || self.news.bodies.len() != self.players.len() {
            self.waiting.clear();
            self.clock = self.news.time - BEHIND * speed;
            return;
        }
        let dt = speed / self.rate;
        let end = self.clock + n as f64 * dt;
        // What keeps a tone going lets it grow within a tenth of a second or so.
        let driven = self.driven().filter(|d| !self.news.bodies[d.0.body].mute);
        let grows = driven.map(|(d, _, want)| {
            let z = &mut self.players[d.body].voices[2 * d.tone].z;
            let have = z[0].hypot(z[1]);
            if have < 1e-3 * want {
                *z = [1e-3 * want, 0.0];
            }
            let (have, long) = (have.max(1e-3 * want), n as f64 * dt);
            let next = have + (want - have) * (1.0 - (-long / 0.05).exp());
            (d.body, 2 * d.tone, -(next / have).ln() / long)
        });
        // Before the blows of this stretch leave the list: who is about to be struck has to be ready for it.
        (0..self.players.len())
            .filter(|i| self.rings(*i))
            .collect::<Vec<_>>()
            .into_iter()
            .for_each(|i| self.feel(i));
        let mut gains: Vec<_> = (0..self.players.len()).map(|i| self.tune(i)).collect();
        if let Some((body, voice, fade)) = grows
            && let Some(t) = gains[body].get_mut(voice)
        {
            t.fade = fade;
        }
        // Blows of this stretch, by the sample in which they come.
        let mut now: Vec<(usize, Knock)> = vec![];
        self.waiting.retain(|k| {
            let due = k.time < end;
            if due {
                now.push((((k.time - self.clock).max(0.0) / dt) as usize, *k));
            }
            !due
        });
        now.sort_by_key(|k| k.0);
        let mut from = 0;
        for (at, k) in &now {
            let at = (*at).min(n);
            self.sing(&gains, &mut out[from..at], n - from, dt);
            from = at;
            self.strike(at, k, dt);
        }
        self.sing(&gains, &mut out[from..], n - from, dt);
        self.rest(&gains);
        // Clicks go on beyond this stretch.
        let some = n.min(self.tail.len());
        for (o, t) in out.iter_mut().zip(self.tail.drain(..some)) {
            *o = [o[0] + t[0] as f32, o[1] + t[1] as f32];
        }
        let top = out.iter().flatten().fold(0.0f32, |a, x| a.max(x.abs()));
        self.loud = f64::from(top).max(self.loud * (-(n as f64) / self.rate / 0.1).exp());
        // The clock waits for a world that is late.
        self.clock = end.min(self.news.time);
    }
    /// Where a sound from `at` to each ear sets out, once directly and once over the bench: direction and distance.
    fn paths(&self, at: V) -> [[(V, f64); 2]; 2] {
        self.news.ears.map(|e| {
            [1.0, -1.0].map(|s| {
                let d = sub([e[0], e[1], s * e[2]], at);
                (d, len(d).max(0.05))
            })
        })
    }
    /// Tones of one body that a push at this place along `n` would wake, as they are now.
    fn parts(&self, i: usize, at: V, n: V) -> Vec<Part> {
        let (Some(p), Some(state)) = (self.players.get(i), self.news.bodies.get(i)) else { return vec![] };
        let Some(kind) = p.kind.map(|k| &self.kinds[k]).filter(|_| !state.mute) else { return vec![] };
        let Some(chime) = kind.chime.as_ref().filter(|c| !c.tones.is_empty()) else { return vec![] };
        let (spot, n) = (chime.spot(state.pose.inner(at)), state.pose.inner_way(n));
        let (quick, density) = (kind.quick_at(state.kelvin), kind.material.density);
        let mut all = vec![];
        for (t, tone) in chime.tones.iter().enumerate() {
            let turn = 2.0 * PI * tone.pitch * quick;
            for half in 0..if tone.waves > 0 { 2 } else { 1 } {
                let along = dot(chime.at(tone, &spot, half == 1), n);
                let voice = 2 * t + half;
                // Time runs as e^-iωt: the place is the speed a quarter of a swing before.
                let z = p.voices[voice].z;
                all.push(Part {
                    player: i,
                    voice,
                    turn,
                    gives: along / density,
                    along,
                    q: -z[1] / turn,
                    v: z[0],
                });
            }
        }
        all
    }
    /// One blow from the first touch to the last. Both bodies dent each other as Thornton worked it out: they spring as
    /// Hertz found, flow where the pressure gets too high, and spring back with a flatter dent.
    fn strike(&mut self, at: usize, k: &Knock, dt: f64) {
        let mut parts = self.parts(k.bodies[0], k.at, k.n);
        parts.extend(self.parts(k.bodies[1], k.at, mul(k.n, -1.0)));
        let hertz = 4.0 / 3.0 * k.stiff;
        // As deep as it gets, if nothing flows.
        let deep = (15.0 * k.mass * k.speed.powi(2) / (16.0 * k.radius.sqrt() * k.stiff)).powf(0.4);
        let limit = k.radius * (0.5 * PI * k.hard / k.stiff).powi(2);
        let (most, slope) = (hertz * k.radius.sqrt() * limit.powf(1.5), PI * k.radius * k.hard);
        // A soft contact takes as long as a weight on a spring of that stiffness.
        let long = (2.94 * deep / k.speed).max(if deep > limit { PI * (k.mass / slope).sqrt() } else { 0.0 });
        // What gives way for longer than the deepest tone swings once makes no sound. On something that is about to melt and
        // has no hardness left, a blow would never end.
        if !(long > 0.0 && long < SLOW) {
            return;
        }
        let quick = parts.iter().map(|p| p.turn).fold(0.0, f64::max);
        let h = (long / 120.0).min(if quick > 0.0 { 0.12 / quick } else { f64::MAX });
        let (mut x, mut v, mut top) = (0.0f64, k.speed, (0.0f64, 0.0f64));
        let mut force = vec![];
        while (force.len() as f64) * h < 8.0 * long {
            let f = if x > top.0 {
                if x < limit { hertz * k.radius.sqrt() * x.powf(1.5) } else { most + slope * (x - limit) }
            } else if top.0 <= limit {
                hertz * k.radius.sqrt() * x.max(0.0).powf(1.5)
            } else {
                // What is left of the dent, seen from the deepest point, and its flatter radius.
                let flat = k.radius * hertz * k.radius.sqrt() * top.0.powf(1.5) / top.1;
                let left = top.0 - (top.1 / (hertz * flat.sqrt())).powf(2.0 / 3.0);
                hertz * flat.sqrt() * (x - left).max(0.0).powf(1.5)
            };
            if x > top.0 {
                top = (x, f);
            }
            if f <= 0.0 && !force.is_empty() && v < 0.0 {
                break;
            }
            force.push(f);
            v -= h * f / k.mass;
            let mut gives = 0.0;
            for p in &mut parts {
                p.v += h * (f * p.gives - p.turn * p.turn * p.q);
                p.q += h * p.v;
                gives += p.along * p.v;
            }
            x += h * (v - gives);
        }
        for p in &parts {
            self.players[p.player].voices[p.voice].z = [p.v, -p.turn * p.q];
        }
        for (i, way) in k.bodies.into_iter().zip([1.0, -1.0]) {
            if i != BENCH {
                self.click(at, i, mul(k.n, way), &force, h, dt);
            }
        }
    }
    /// The air snaps when a force throws a body: worked out for a ball of the same volume, whose own equations have a
    /// solution in time (L. L. Koss and R. J. Alfredson, Transient sound radiated by spheres undergoing an elastic
    /// collision, J. Sound Vib. 27, 59, 1973). `force` comes in steps of `h` seconds.
    fn click(&mut self, at: usize, i: usize, way: V, force: &[f64], h: f64, dt: f64) {
        let (Some([c, heavy]), Some(p)) = (self.air, self.players.get(i)) else { return };
        let Some(kind) = p.kind.filter(|_| !p.fixed) else { return };
        let (r, state) = (self.kinds[kind].ball, self.news.bodies[i]);
        let throw = mul(way, 1.0 / p.mass);
        let paths = self.paths(state.pose.at);
        let near = paths.iter().flatten().map(|p| p.1).fold(f64::MAX, f64::min);
        let w = c / r;
        let parts = (h / dt.min(0.1 / w)).ceil().max(1.0);
        let step = h / parts;
        let (mut g, mut v) = (0.0f64, 0.0f64);
        let ways = [0, 1].map(|ear| {
            [0, 1].map(|m| {
                let (d, far) = paths[ear][m];
                let share = if m == 1 && !self.bench { 0.0 } else { dot(throw, d) / far };
                (heavy * share / (c * far) * step / dt, (far - near) / c)
            })
        });
        let steps = ((force.len() as f64 * h + 9.0 / w) / step) as usize;
        for i in 0..steps {
            let t = (i as f64 + 0.5) * step;
            let push = force.get((t / h) as usize).copied().unwrap_or(0.0);
            v += step * (c * c * r * push - 2.0 * w * v - 2.0 * w * w * g);
            g += step * v;
            for (ear, both) in ways.iter().enumerate() {
                for (share, late) in both {
                    let x = at as f64 + (t + late) / dt;
                    let (j, f) = (x as usize, x.fract());
                    if self.tail.len() < j + 2 {
                        self.tail.resize(j + 2, [0.0; 2]);
                    }
                    self.tail[j][ear] += share * v * (1.0 - f);
                    self.tail[j + 1][ear] += share * v * f;
                }
            }
        }
    }
    /// Whether a body sounds, or is about to.
    fn rings(&self, i: usize) -> bool {
        let sounds = self.players[i].voices.iter().any(|v| v.z != [0.0; 2]);
        sounds || self.waiting.iter().any(|k| k.bodies.contains(&i))
    }
    /// Work out again how fast voices fade because of what touches the body, if that is no longer the same.
    fn feel(&mut self, i: usize) {
        let state = self.news.bodies[i];
        let mut leans: Vec<Lean> = self.news.leans.iter().filter(|l| l.body == i).copied().collect();
        leans.sort_by(|a, b| b.load.total_cmp(&a.load));
        leans.truncate(LEANS);
        for l in &mut leans {
            (l.at, l.n) = (state.pose.inner(l.at), state.pose.inner_way(l.n));
        }
        let p = &mut self.players[i];
        let same = |a: &Lean, b: &Lean| {
            len(sub(a.at, b.at)) < 1e-5
                && dot(a.n, b.n) > 0.999
                && (a.load / b.load - 1.0).abs() < 0.1
                && a.gives == b.gives
        };
        if p.leaks.len() == p.voices.len()
            && leans.len() == p.leans.len()
            && leans.iter().all(|a| p.leans.iter().any(|b| same(a, b)))
        {
            return;
        }
        let kind = p.kind.map(|k| &self.kinds[k]);
        p.leaks = match kind.and_then(|k| Some((k, k.chime.as_ref()?))) {
            Some((kind, chime)) if !leans.is_empty() => {
                let free = if p.fixed { 0.0 } else { 1.0 / p.mass };
                leaks(
                    chime,
                    &leans,
                    free,
                    kind.solid.weight(),
                    kind.material.density,
                    kind.quick_at(state.kelvin),
                )
            }
            _ => vec![0.0; p.voices.len()],
        };
        p.leans = leans;
    }
    /// How each voice of a body is heard and fades from now on.
    fn tune(&self, i: usize) -> Vec<Tuned> {
        let (state, p) = (self.news.bodies[i], &self.players[i]);
        let Some(kind) = p.kind.map(|k| &self.kinds[k]).filter(|_| !state.mute) else { return vec![] };
        let Some(chime) = kind.chime.as_ref().filter(|c| !c.tones.is_empty()) else { return vec![] };
        if !self.rings(i) {
            return vec![];
        }
        let (quick, density) = (kind.quick_at(state.kelvin), kind.material.density);
        let loss = kind.material.ringing().map_or(1e-3, |l| l.loss);
        let paths = self.paths(state.pose.at);
        let mut all = vec![Tuned::default(); p.voices.len()];
        for (t, tone) in chime.tones.iter().enumerate() {
            let turn = 2.0 * PI * tone.pitch * quick;
            let heard = kind.heard[t].as_ref();
            for half in 0..if tone.waves > 0 { 2 } else { 1 } {
                let turned = half == 1;
                let fade = 0.5 * loss * turn
                    + p.leaks.get(2 * t + half).copied().unwrap_or(0.0)
                    + heard.map_or(0.0, |h| h.fades / density)
                    + if state.held { FINGERS } else { 0.0 };
                let gains = [0, 1].map(|ear| {
                    let mut sum = [0.0; 2];
                    let (Some(h), Some([c, _])) = (heard, self.air) else { return sum };
                    for (d, far) in &paths[ear][..if self.bench { 2 } else { 1 }] {
                        let p = h.towards(state.pose.inner_way(*d), turned);
                        let (s, co) = (turn / c * far).sin_cos();
                        sum[0] += (p[0] * co - p[1] * s) / far;
                        sum[1] += (p[0] * s + p[1] * co) / far;
                    }
                    sum
                });
                all[2 * t + half] = Tuned { turn, fade, gains, known: heard.is_some() };
            }
        }
        all
    }
    /// All voices over a stretch without a blow, the first part of `whole` samples over which what is heard of them changes
    /// evenly.
    fn sing(&mut self, tuned: &[Vec<Tuned>], out: &mut [[f32; 2]], whole: usize, dt: f64) {
        if out.is_empty() {
            return;
        }
        for (p, tuned) in self.players.iter_mut().zip(tuned) {
            for (voice, t) in p.voices.iter_mut().zip(tuned) {
                if voice.z == [0.0; 2] {
                    voice.gains = t.gains;
                    continue;
                }
                // What the sound card cannot play goes on in silence.
                let step = [0, 1].map(|e| [0, 1].map(|k| (t.gains[e][k] - voice.gains[e][k]) / whole as f64));
                let (s, co) = (t.turn * dt).sin_cos();
                let shrink = (-t.fade * dt).exp();
                let on = [shrink * co, -shrink * s];
                let audible = t.turn * dt < 0.92 * PI;
                let (mut z, mut g) = (voice.z, voice.gains);
                for o in out.iter_mut() {
                    if audible {
                        o[0] += (z[0] * g[0][0] - z[1] * g[0][1]) as f32;
                        o[1] += (z[0] * g[1][0] - z[1] * g[1][1]) as f32;
                    }
                    z = [z[0] * on[0] - z[1] * on[1], z[0] * on[1] + z[1] * on[0]];
                    for e in 0..2 {
                        g[e] = [g[e][0] + step[e][0], g[e][1] + step[e][1]];
                    }
                }
                (voice.z, voice.gains) = (z, g);
            }
        }
    }
    /// Let go of what nobody hears any more.
    fn rest(&mut self, tuned: &[Vec<Tuned>]) {
        for (p, tuned) in self.players.iter_mut().zip(tuned) {
            if tuned.is_empty() {
                p.voices.iter_mut().for_each(|v| v.z = [0.0; 2]);
            }
            for (v, t) in p.voices.iter_mut().zip(tuned) {
                let size = v.z[0].hypot(v.z[1]);
                let loud = t.gains.iter().map(|g| g[0].hypot(g[1])).fold(0.0, f64::max);
                // One that nobody has worked out yet may still turn out to be loud, and a laser sees what nobody hears.
                let far = size / t.turn;
                if t.known && size * loud < FAINT && far < 1e-12 || far < 1e-15 {
                    v.z = [0.0; 2];
                }
            }
        }
    }
}
/// How a voice goes on for now: radians per second, how fast it fades, and what of it reaches both ears.
#[derive(Clone, Copy, Default)]
struct Tuned {
    turn: f64,
    fade: f64,
    gains: [C; 2],
    known: bool,
}
/// How fast each voice fades because the places that touch the body swallow what moves them. The body is a set of springs
/// and weights there: all its other tones, and itself as a whole. A place that is stiffer than that is hardly moved, and so
/// takes little. What runs off into the bench as waves is a thousandth of that and left out.
fn leaks(
    chime: &Chime,
    leans: &[Lean],
    free: f64,
    [middle, spread]: [V; 2],
    density: f64,
    quick: f64,
) -> Vec<f64> {
    // How far every voice moves each place.
    let spots: Vec<_> = leans.iter().map(|l| (chime.spot(l.at), l.n)).collect();
    let moves: Vec<Vec<f64>> = (0..2 * chime.tones.len())
        .map(|v| {
            let (tone, turned) = (&chime.tones[v / 2], v % 2 == 1);
            // Without waves around the axis there is no other half.
            let one = |(s, n): &(Spot, V)| {
                if turned && tone.waves == 0 { 0.0 } else { dot(chime.at(tone, s, turned), *n) }
            };
            spots.iter().map(one).collect()
        })
        .collect();
    let whole = |a: &Lean, b: &Lean| {
        let (r, s) = (cross(sub(a.at, middle), a.n), cross(sub(b.at, middle), b.n));
        free * (dot(a.n, b.n) + (0..3).map(|k| r[k] * s[k] / spread[k]).sum::<f64>())
    };
    let turns: Vec<f64> = chime.tones.iter().map(|t| 2.0 * PI * t.pitch * quick).collect();
    let n = leans.len();
    let mut all = vec![0.0; moves.len()];
    for (v, me) in moves.iter().enumerate() {
        let turn = turns[v / 2];
        if me.iter().all(|m| *m == 0.0) {
            continue;
        }
        // How far a push at one place moves each of the others, in m/N.
        let mut a = vec![vec![[0.0; 2]; n + 1]; n];
        for i in 0..n {
            for j in 0..n {
                let rest = moves.iter().enumerate().filter(|(w, _)| (turns[w / 2] / turn - 1.0).abs() > 0.01);
                let bends: f64 = rest.map(|(w, m)| m[i] * m[j] / (turns[w / 2].powi(2) - turn * turn)).sum();
                a[i][j][0] = bends / density - whole(&leans[i], &leans[j]) / (turn * turn);
            }
            let l = &leans[i];
            a[i][i][0] += 1.0 / l.stiff - l.gives / (turn * turn);
            a[i][i][1] -= swallows(l.load) / l.stiff;
            a[i][n] = [me[i], 0.0];
        }
        let push = solve(a);
        let holds: f64 = push.iter().zip(me).map(|(p, m)| p[1] * m).sum();
        // The part of the energy that swings in the places themselves counts too, so that they never swallow more than they
        // would if all of it were there.
        let inside: f64 = push.iter().zip(leans).map(|(p, l)| (p[0] * p[0] + p[1] * p[1]) / l.stiff).sum();
        all[v] = 0.5 * holds.max(0.0) / (density * turn) / (1.0 + inside / (density * turn * turn));
    }
    all
}
/// Share of its energy that a dry place of touch loses within one radian under a load in N. Twice the damping ratio of a
/// small steel ball on steel: 17 % at 0.1 N, 3 % from 1 N on (X. Shi and A. A. Polycarpou, J. Vib. Acoust. 127, 52, 2005).
fn swallows(load: f64) -> f64 {
    2.0 * (0.03 * load.powf(-0.75)).clamp(0.03, 0.25)
}
/// Complex equations; the last column holds what they are equal to.
fn solve(mut a: Vec<Vec<C>>) -> Vec<C> {
    let n = a.len();
    let times = |x: C, y: C| [x[0] * y[0] - x[1] * y[1], x[0] * y[1] + x[1] * y[0]];
    let size = |x: C| x[0] * x[0] + x[1] * x[1];
    for i in 0..n {
        let top = (i..n).max_by(|p, q| size(a[*p][i]).total_cmp(&size(a[*q][i]))).unwrap_or(i);
        a.swap(i, top);
        let one = size(a[i][i]).max(1e-300);
        let over = [a[i][i][0] / one, -a[i][i][1] / one];
        let row: Vec<C> = a[i].iter().map(|x| times(*x, over)).collect();
        for (_, other) in a.iter_mut().enumerate().filter(|(k, _)| *k != i) {
            let by = other[i];
            for (x, y) in other.iter_mut().zip(&row) {
                let t = times(by, *y);
                *x = [x[0] - t[0], x[1] - t[1]];
            }
        }
        a[i] = row;
    }
    a.iter().map(|r| r[n]).collect()
}
impl Kind {
    /// Speed of sound along a thin rod of it when it is this warm.
    fn quick_at(&self, kelvin: f64) -> f64 {
        self.material.springs(kelvin).map_or(self.quick, |s| (s[0] / self.material.density).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A soft place takes what the tone alone would do to it; one that is stiffer than the body hardly moves and takes less.
    #[test]
    fn what_touches_a_body_takes_its_tones() {
        let (solid, m) = (
            Solid::block([0.12, 0.025, 0.005]),
            Material::all().iter().find(|m| m.id == "aluminium").unwrap(),
        );
        let [e, poisson] = m.springs(293.0).unwrap();
        let quick = (e / m.density).sqrt();
        let c = Chime::of(&solid, poisson, HIGHEST / quick).unwrap();
        let at = [0.06, 0.0, -0.0025];
        let tone = &c.tones[0];
        let turn = 2.0 * PI * tone.pitch * quick;
        let lean = |stiff: f64| Lean { body: 0, at, n: [0.0, 0.0, 1.0], stiff, load: 1.0, gives: 0.0 };
        let fade = |stiff: f64| {
            leaks(&c, &[lean(stiff)], 1.0 / (solid.size()[0] * m.density), solid.weight(), m.density, quick)
                [0]
        };
        let alone =
            |stiff: f64| 0.5 * 0.06 * stiff * c.at(tone, &c.spot(at), false)[2].powi(2) / (m.density * turn);
        assert!((fade(1e2) / alone(1e2) - 1.0).abs() < 0.01);
        assert!(fade(1e8) < 0.1 * alone(1e8) && fade(1e8) < fade(1e6));
        for k in 0..60 {
            assert!(fade(10f64.powf(0.2 * k as f64)) < 0.5 * 0.06 * turn);
        }
    }
}
