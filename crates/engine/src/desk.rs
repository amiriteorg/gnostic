//! A bench with things on it, a clock, tools and instruments: everything a window needs, on any system.
use crate::{
    World,
    gpu::*,
    heat::{FLAME, Grid, Torch, simple_step},
    motion::{BENCH, Bump, Motion, Pull},
    share::{Piece, Shared, Watch, conductance},
    vec::*,
    world::ZERO,
};
use gnostic_matter::Material;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering::Relaxed},
};
use web_time::Instant;

/// What is known about a body right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub least: f64,
    pub most: f64,
    pub mean: f64,
    /// Share that has melted.
    pub liquid: f64,
    /// Watts that leave it as radiation, with the air, and to what it touches or lies close to, each less what comes back
    /// the same way. The fourth is what evaporates.
    pub gives: [f64; 4],
    /// How much light it sends out, in no unit.
    pub glow: f64,
}
/// A place on a body that somebody pointed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The bench has the number after the last body.
    pub body: usize,
    /// In the body's own directions.
    pub at: V,
}
/// A body that somebody carries about.
#[derive(Clone, Debug)]
struct Carry {
    pull: Pull,
    /// Height above the bench of the plane that the pointer moves on, and how much higher the hand is.
    level: f64,
    lift: f64,
    /// Where the pointer is in the picture.
    x: f64,
    y: f64,
    /// What lies in it or on it and comes along.
    load: Vec<usize>,
}
/// Milliseconds of each picture in which the processor may work out motion.
const NIMBLE: f64 = 7.0;
/// Milliseconds of each picture in which it may look for things that lie close together.
const CLOSE: f64 = 2.5;
/// Widths and heights that a picture may have, as a share of the window's.
const SHARES: [f64; 7] = [1.0, 0.85, 0.7, 0.58, 0.48, 0.4, 0.33];
/// More pixels than this are not worth their work.
const MOST: f64 = 2.6e6;

pub struct Desk {
    pub gpu: Gpu,
    pub world: World,
    pub now: Vec<Now>,
    /// Seconds since the start, as the bodies know it.
    pub time: f64,
    pub running: bool,
    /// Seconds in the picture for one second at the screen: what was asked for, and what the card manages.
    pub speed: f64,
    pub pace: f64,
    pub band: Band,
    /// Where the lens looks from, in radians and metres.
    pub yaw: f64,
    pub pitch: f64,
    pub far: f64,
    pub target: V,
    /// Kelvin at both ends of the heat camera's scale.
    pub scale: [f64; 2],
    pub stops: f32,
    /// Milliseconds that the card may work on one picture.
    pub patience: f64,
    motion: Motion,
    /// Seconds that the processor works on one second of motion.
    pub toil: f64,
    carry: Option<Carry>,
    /// The hardest blow that each body took since the start or since a hand last held it.
    pub blows: Vec<Option<Bump>>,
    heat: HeatPrograms,
    heater: Heater,
    eye: Eye,
    fetch: Fetch,
    state: Vec<[f32; 2]>,
    /// What bodies radiate at each other, and what they share where they lie close together.
    glows: GlowPrograms,
    glow: Glow,
    watch: Watch,
    shared: Shared,
    /// What every box gets from other bodies, now and then.
    heard: Fetch,
    listened: Instant,
    taken: Vec<f64>,
    /// Whether any temperature may change.
    warm: bool,
    /// Kelvin of the warmest place of the bench.
    pub bench: f64,
    /// When `state` was true, and how fast the hottest places change, in kelvin per second at the screen.
    sent: f64,
    seen: f64,
    drift: Vec<f64>,
    /// How fast the light of all that glows changes, as a share per second.
    flicker: f64,
    looked: Instant,
    section: Option<Section>,
    torch: Option<Torch>,
    last: Option<Instant>,
    /// Pictures that the card is still working on, and the microseconds that the last one took.
    busy: Arc<AtomicU32>,
    took: Arc<AtomicU32>,
    /// Milliseconds per million samples, and per million boxes worked on.
    cost: [f64; 2],
    asked: [f64; 2],
    share: usize,
    wish: (usize, u32),
    samples: u32,
    window: [u32; 2],
    /// Seconds since the last change, and the view of the last picture.
    calm: f64,
    view: (f64, f64, f64, V),
    moved: bool,
    /// How large the world was when it was set up.
    size: f64,
    grip: Option<(usize, V, f64)>,
    /// The window that everything was made to fit into, until somebody looks another way.
    fitted: Option<[u32; 2]>,
    /// Shares of its height that something else covers, at the lower and at the upper end.
    covered: [f64; 2],
    /// Nothing changes any more and the picture is as good as it gets.
    pub done: bool,
}
impl Desk {
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat, text: &str) -> Result<Self, String> {
        let world = World::read(text)?;
        let heat = HeatPrograms::new(&gpu);
        let heater = Heater::with(&gpu, &heat, &world, &boxes(&world));
        let eye = Eye::new(&gpu, &world, &heater, format);
        let fetch = Fetch::new(&gpu, heater.state.size());
        let heard = Fetch::new(&gpu, heater.extra.size());
        let glows = GlowPrograms::new(&gpu);
        let glow = Glow::new(&gpu, &glows, &world, &heater, &eye);
        let mut me = Self {
            now: vec![],
            time: 0.0,
            running: true,
            speed: 1.0,
            pace: 0.0,
            band: Band::Light,
            yaw: 0.0,
            pitch: 0.0,
            far: 1.0,
            target: [0.0; 3],
            scale: [290.0, 400.0],
            stops: 0.0,
            patience: 12.0,
            state: vec![],
            glows,
            glow,
            watch: Watch::default(),
            shared: Shared::default(),
            heard,
            listened: Instant::now(),
            taken: vec![],
            warm: false,
            bench: world.room,
            sent: 0.0,
            seen: 0.0,
            drift: vec![],
            flicker: 0.0,
            looked: Instant::now(),
            section: None,
            torch: None,
            last: None,
            busy: Arc::default(),
            took: Arc::default(),
            cost: [9.0, 0.6],
            asked: [0.0; 2],
            share: 2,
            wish: (2, 0),
            samples: 1,
            window: [0; 2],
            calm: 0.0,
            view: (0.0, 0.0, 0.0, [0.0; 3]),
            moved: false,
            grip: None,
            fitted: None,
            covered: [0.05; 2],
            done: false,
            gpu,
            motion: Motion::new(&world),
            toil: 0.1,
            carry: None,
            blows: vec![],
            size: world.extent().1,
            heat,
            heater,
            eye,
            fetch,
            world,
        };
        me.forget();
        me.fit();
        Ok(me)
    }
    fn forget(&mut self) {
        self.now = self
            .world
            .bodies
            .iter()
            .map(|b| Now { least: b.kelvin, most: b.kelvin, mean: b.kelvin, ..Default::default() })
            .collect();
        // The last one is the bench.
        self.drift = vec![0.0; self.now.len() + 1];
        self.watch = Watch::default();
        self.shared = Shared::default();
        self.taken = vec![0.0; self.now.len()];
        self.bench = self.world.room;
        self.warm = self.heats();
        self.time = 0.0;
        self.state.clear();
        self.torch = None;
        (self.grip, self.carry) = (None, None);
        self.blows = vec![None; self.world.bodies.len()];
        self.done = false;
        let hot = self.now.iter().map(|n| n.most).fold(self.world.room + 40.0, f64::max);
        self.scale = [self.world.room - 5.0, hot];
    }
    /// Whether something is warmer or colder than the room, or becomes it.
    fn heats(&self) -> bool {
        let far = |k: f64| (k - self.world.room).abs() > 0.3;
        self.heater.boxes() > 0
            && (self.torch.is_some()
                || far(self.bench)
                || self.now.iter().any(|n| far(n.least) || far(n.most))
                || self.world.bodies.iter().any(|b| b.current != 0.0 || !b.drives.is_empty()))
    }
    /// Another world, or this one from its start.
    pub fn read(&mut self, text: &str) -> Result<(), String> {
        self.world = World::read(text)?;
        self.motion = Motion::new(&self.world);
        self.size = self.world.extent().1;
        self.heater = Heater::with(&self.gpu, &self.heat, &self.world, &boxes(&self.world));
        self.fetch = Fetch::new(&self.gpu, self.heater.state.size());
        self.heard = Fetch::new(&self.gpu, self.heater.extra.size());
        self.eye.turn_to(&self.gpu, &self.world, &self.heater);
        self.glow = Glow::new(&self.gpu, &self.glows, &self.world, &self.heater, &self.eye);
        self.forget();
        self.arrange();
        Ok(())
    }
    /// Something else covers these shares of the picture's height, at the lower and the upper end.
    pub fn cover(&mut self, low: f64, high: f64) {
        self.covered = [low.clamp(0.0, 0.4), high.clamp(0.0, 0.4)];
        if self.fitted.is_some() {
            self.fit();
        }
    }
    /// Step back until everything is in the picture, with some room around it.
    pub fn fit(&mut self) {
        let (mid, r) = self.world.extent();
        (self.target, self.far, self.yaw, self.pitch) = (mid, 3.9 * r, -0.36, 0.40);
        self.done = false;
        self.fitted = Some(self.window);
        // What must be seen: the corners of every body, and where it lands if it falls.
        let mut all: Vec<V> = vec![];
        for b in &self.world.bodies {
            let s = &b.part.solid;
            let (mid, half) = (mul(add(s.lo, s.hi), 0.5), mul(sub(s.hi, s.lo), 0.5));
            let (p, r) = (b.pose.outer(mid), len(half));
            for k in 0..14 {
                let one = |on: bool| if on { 1.0 } else { -1.0 };
                let way: V = if k < 8 {
                    [0, 1, 2].map(|a| one(k >> a & 1 == 1))
                } else {
                    [0, 1, 2].map(|a| if (k - 8) / 2 == a { one(k % 2 == 1) } else { 0.0 })
                };
                // What turns needs room all around.
                all.push(if len(b.spin) > 0.0 {
                    mad(p, unit(way), r)
                } else {
                    b.pose.outer([0, 1, 2].map(|a| mid[a] + half[a] * way[a]))
                });
                if self.world.falls(b) && p[2] > 2.0 * r {
                    all.push(mad([p[0], p[1], r], unit(way), r));
                }
            }
        }
        if all.is_empty() || self.window[0] == 0 {
            return;
        }
        let tall = self.window[1] as f64 / self.window[0] as f64;
        for _ in 0..6 {
            let c = self.camera();
            let into = unit(sub(c.target, c.eye));
            let right = unit(cross(into, [0.0, 0.0, 1.0]));
            let up = cross(right, into);
            // Left, right, bottom and top end of everything as the lens sees it.
            let mut ends = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
            for p in &all {
                let q = sub(*p, c.eye);
                let z = dot(q, into).max(0.1 * self.far);
                for (k, v) in
                    [dot(q, right) / z / c.wide, dot(q, up) / z / c.wide / tall].into_iter().enumerate()
                {
                    (ends[2 * k], ends[2 * k + 1]) = (ends[2 * k].min(v), ends[2 * k + 1].max(v));
                }
            }
            let mid = [0.5 * (ends[0] + ends[1]), 0.5 * (ends[2] + ends[3])];
            let k = c.wide * self.far;
            // The free part of the picture has its middle and half its height here.
            let [low, high] = self.covered;
            let (rise, room) = (low - high, 0.8 * (1.0 - low - high));
            self.target = add(self.target, add(mul(right, mid[0] * k), mul(up, (mid[1] - rise) * k * tall)));
            self.far *= (0.5 * (ends[1] - ends[0]) / 0.74).max(0.5 * (ends[3] - ends[2]) / room);
        }
    }
    fn arrange(&mut self) {
        let kev = if let Band::Xray(k) = self.band { k } else { 80.0 };
        self.eye.place(&self.gpu, &self.world, &self.heater, self.section, kev);
        self.done = false;
    }
    pub fn look_with(&mut self, band: Band) {
        let again = matches!((self.band, band), (Band::Xray(a), Band::Xray(b)) if a != b);
        self.band = band;
        self.arrange();
        if again {
            self.eye.forget();
        }
    }
    /// Open every body on the side that is nearer now, or close them all.
    pub fn cut(&mut self, share: Option<f64>) {
        let old = self.section.map(|s| s.normal);
        // The plane keeps its direction while it is moved.
        self.section = share
            .map(|share| Section { normal: old.unwrap_or([self.yaw.sin(), -self.yaw.cos(), 0.0]), share });
        self.arrange();
        self.eye.forget();
    }
    pub fn camera(&self) -> Camera {
        let (s, c) = self.yaw.sin_cos();
        let (z, flat) = self.pitch.sin_cos();
        // A lens of f/8 as on a small camera: near and far things are a little soft.
        let eye = mad(self.target, [s * flat, -c * flat, z], self.far);
        Camera { eye, target: self.target, wide: 0.30, lens: 0.0016 * self.far }
    }
    pub fn turn(&mut self, dx: f64, dy: f64) {
        self.yaw -= dx;
        self.fitted = None;
        self.pitch = (self.pitch + dy).clamp(if self.world.bare { -1.5 } else { 0.03 }, 1.5);
        self.done = false;
    }
    pub fn zoom(&mut self, by: f64) {
        let r = self.size;
        self.fitted = None;
        self.far = (self.far * by).clamp(0.4 * r, 40.0 * r);
        self.done = false;
    }
    /// Along the picture, in shares of its width.
    pub fn shift(&mut self, dx: f64, dy: f64) {
        let c = self.camera();
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let k = 2.0 * c.wide * self.far;
        self.fitted = None;
        self.target = add(self.target, add(mul(right, -dx * k), mul(cross(right, into), dy * k)));
        if !self.world.bare {
            self.target[2] = self.target[2].max(0.0);
        }
        self.done = false;
    }
    /// The way from the eye through a place in the picture; both numbers from 0 to 1, from the upper left.
    fn ray(&self, x: f64, y: f64) -> (V, V) {
        let c = self.camera();
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let up = cross(right, into);
        let tall = self.window[1] as f64 / self.window[0].max(1) as f64;
        (
            c.eye,
            unit(add(
                into,
                add(mul(right, c.wide * (2.0 * x - 1.0)), mul(up, c.wide * tall * (1.0 - 2.0 * y))),
            )),
        )
    }
    pub fn pick(&self, x: f64, y: f64) -> Option<Spot> {
        let (o, d) = self.ray(x, y);
        if let Some((body, at, _)) = point_at(&self.world, o, d, self.section) {
            return Some(Spot { body, at });
        }
        // Or the bench, as far as its heat is worked out.
        let at = mad(o, d, -o[2] / d[2]);
        (!self.world.bare && d[2] < 0.0 && self.heater.stone(&self.state, at).is_some())
            .then_some(Spot { body: self.world.bodies.len(), at: [at[0], at[1], 0.0] })
    }
    /// Where a place on a body is in the picture now, and whether nothing stands before it.
    pub fn find(&self, s: Spot) -> Option<(f64, f64, bool)> {
        let p = self.world.bodies.get(s.body).map_or(s.at, |b| b.pose.outer(s.at));
        let c = self.camera();
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let up = cross(right, into);
        let q = sub(p, c.eye);
        let z = dot(q, into);
        let tall = self.window[1] as f64 / self.window[0].max(1) as f64;
        let free = point_at(&self.world, c.eye, unit(q), self.section).is_none_or(|h| h.2 > len(q) * 0.998);
        (z > 0.0).then(|| {
            (0.5 + 0.5 * dot(q, right) / z / c.wide, 0.5 - 0.5 * dot(q, up) / z / c.wide / tall, free)
        })
    }
    pub fn kelvin(&self, s: Spot) -> f64 {
        if s.body == self.world.bodies.len() {
            return self.heater.stone(&self.state, s.at).unwrap_or(self.world.room);
        }
        self.heater.kelvin(&self.state, s.body, s.at).unwrap_or(self.world.bodies[s.body].kelvin)
    }
    /// What a heat camera that takes everything for black would say about a place, seen straight on.
    pub fn apparent(&self, s: Spot) -> f64 {
        let t = self.kelvin(s);
        // The bench is black to it.
        let Some(b) = self.world.bodies.get(s.body) else { return t };
        let e = b.part.face().emittance(10.0, t, if b.part.skin.is_some() { 1.0 } else { thick(b) });
        let got = e * heat_radiance(t) + (1.0 - e) * heat_radiance(self.world.room);
        let (mut lo, mut hi) = (100.0, 5000.0);
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if heat_radiance(mid) < got { lo = mid } else { hi = mid }
        }
        lo
    }
    /// Share of a black body's heat that it sends out at this temperature.
    pub fn glows(&self, body: usize, kelvin: f64) -> f64 {
        let Some(b) = self.world.bodies.get(body) else { return 1.0 };
        b.part.face().total_emittance(kelvin, kelvin, if b.part.skin.is_some() { 1.0 } else { thick(b) })
    }
    /// Heat on one spot from now on, or no more.
    pub fn heat(&mut self, spot: Option<Spot>, watts: f64) {
        self.torch = spot.map(|s| {
            let wide =
                self.world.bodies.get(s.body).map_or(0.05, |b| len(sub(b.part.solid.hi, b.part.solid.lo)));
            Torch { body: s.body, at: s.at, wide: (0.12 * wide).clamp(0.0004, 0.008), watts, flame: FLAME }
        });
        self.heater.point(self.torch);
        self.warm |= self.heats();
        self.done = false;
    }
    /// Take hold of what is there. `false` if there is nothing. While time runs a hand carries it, just above whatever is
    /// under it; while time stands still it is moved to where it starts from.
    pub fn grab(&mut self, x: f64, y: f64) -> bool {
        let (o, d) = self.ray(x, y);
        let Some((i, at, t)) = point_at(&self.world, o, d, self.section) else { return false };
        let p = mad(o, d, t);
        if self.running && !self.world.bodies[i].fixed {
            self.blows[i] = None;
            let (mid, up, wide) = self.span(i);
            let load = (0..self.world.bodies.len())
                .filter(|j| *j != i)
                .filter(|j| {
                    let q = self.span(*j);
                    (q.0[0] - mid[0]).hypot(q.0[1] - mid[1]) < wide && q.0[2] - q.1 > mid[2] - up + 1e-4
                })
                .collect();
            self.carry =
                Some(Carry { pull: Pull { body: i, at, to: p }, level: p[2], lift: 0.0, x, y, load });
        } else {
            self.grip = Some((i, sub(self.world.bodies[i].pose.at, p), p[2]));
        }
        true
    }
    /// Lift what a hand holds by this many metres, or let it down.
    pub fn lift(&mut self, by: f64) -> bool {
        if let Some(c) = &mut self.carry {
            c.lift = (c.lift + by).clamp(0.0, 1.0);
        }
        self.carry.is_some()
    }
    /// Middle of a body's box in the room, how far it reaches up from there, and how far to any side.
    fn span(&self, i: usize) -> (V, f64, f64) {
        let b = &self.world.bodies[i];
        let s = &b.part.solid;
        let half = mul(sub(s.hi, s.lo), 0.5);
        let mid = b.pose.outer(mul(add(s.lo, s.hi), 0.5));
        let up: f64 = (0..3).map(|k| (half[k] * b.pose.axes[k][2]).abs()).sum();
        (mid, up, len(half))
    }
    /// Where the hand is now: over the place that the pointer shows, and clear of what stands there.
    fn follow(&mut self) {
        let Some(mut c) = self.carry.take() else { return };
        let (o, d) = self.ray(c.x, c.y);
        let over = if d[2] < -0.02 { (c.level - o[2]) / d[2] } else { f64::MAX };
        // Not farther away than a few times the size of everything.
        let p = mad(o, d, over.clamp(0.0, 3.0 * self.far));
        let i = c.pull.body;
        let (mid, up, wide) = self.span(i);
        // What fell out or was left behind is in the way like everything else.
        c.load.retain(|j| {
            let q = self.span(*j);
            (q.0[0] - mid[0]).hypot(q.0[1] - mid[1]) < wide + q.2
        });
        let grip = self.world.bodies[i].pose.outer(c.pull.at);
        let to = add(p, sub(mid, grip));
        let below = (0..self.world.bodies.len())
            .filter(|j| *j != i && !c.load.contains(j))
            .map(|j| self.span(j))
            .filter(|q| (q.0[0] - to[0]).hypot(q.0[1] - to[1]) < 0.8 * (wide + q.2) && q.0[2] - q.1 < 0.5)
            .map(|q| q.0[2] + q.1)
            .fold(0.0, f64::max);
        // The grip's own height above the lowest point of what it holds.
        let hang = grip[2] - (mid[2] - up);
        c.pull.to = [p[0], p[1], below + 0.004 + hang + c.lift];
        self.motion.hold(Some(c.pull));
        self.carry = Some(c);
    }
    /// Move the hand, or push what is held along the bench, where it stops at whatever stands there.
    pub fn drag(&mut self, x: f64, y: f64) {
        if let Some(c) = &mut self.carry {
            (c.x, c.y) = (x, y);
            self.done = false;
            return;
        }
        let Some((i, off, z)) = self.grip else { return };
        let (o, d) = self.ray(x, y);
        if d[2] > -0.02 && o[2] > z {
            return;
        }
        let p = mad(o, d, (z - o[2]) / d[2]);
        let old = self.world.bodies[i].pose.at;
        let to = [p[0] + off[0], p[1] + off[1], old[2]];
        // As far as it goes, then along whichever way is free.
        for goal in [to, [to[0], old[1], old[2]], [old[0], to[1], old[2]]] {
            self.world.bodies[i].pose.at = goal;
            if !self.world.bodies.iter().enumerate().any(|(j, _)| j != i && touching(&self.world, i, j)) {
                self.moved = true;
                self.motion.place(i, &self.world.bodies[i].pose);
                self.arrange();
                return;
            }
        }
        self.world.bodies[i].pose.at = old;
    }
    /// Let go. Says which body has another place to start from now; what a hand carried just falls.
    pub fn drop(&mut self) -> Option<usize> {
        if self.carry.take().is_some() {
            self.motion.hold(None);
        }
        self.done = false;
        self.grip.take().map(|g| g.0)
    }
    /// How everything moves.
    pub fn motion(&self) -> &Motion {
        &self.motion
    }
    pub fn stage(&self) -> (f64, u32, f32, f32) {
        (
            if self.calm > 0.35 { 1.0 } else { SHARES[self.share] },
            self.samples,
            self.eye.held(),
            self.eye.exposure,
        )
    }
    pub fn boxes(&self) -> usize {
        self.heater.boxes()
    }
    pub fn section(&self) -> Option<Section> {
        self.section
    }

    /// What came back from the card about temperatures.
    fn listen(&mut self) {
        let Some(state) = self.fetch.take::<[f32; 2]>() else { return };
        self.state = state;
        let passed = self.looked.elapsed().as_secs_f64().max(1e-3);
        let world = self.sent - self.seen;
        self.looked = Instant::now();
        self.seen = self.sent;
        let (mut light, mut turned) = (0.0, 0.0);
        let touch = self.passed();
        if let Some(f) = self.heater.fields.last().filter(|_| self.heater.bench).and_then(Option::as_ref) {
            // Its upper layer comes first.
            let top = &self.state[f.first as usize..][..f.grid.n[0] * f.grid.n[1]];
            let was = self.bench;
            self.bench = top.iter().map(|s| s[0] as f64).fold(0.0, f64::max);
            let fast = (self.bench - was).abs() / passed;
            *self.drift.last_mut().expect("one for the bench") = if world > 0.0 { fast } else { 0.0 };
        }
        for (i, f) in self.heater.fields.iter().enumerate().take(self.world.bodies.len()) {
            let Some(f) = f else { continue };
            let b = &self.world.bodies[i];
            let melt = b.part.material.melts().unwrap_or(f64::MAX);
            let mut n = Now { least: f64::MAX, ..Default::default() };
            let mut all = 0.0;
            for (c, s) in f.grid.boxes.iter().zip(&self.state[f.first as usize..]) {
                if c.fill <= 0.0 {
                    continue;
                }
                let t = s[0] as f64;
                n.least = n.least.min(t);
                n.most = n.most.max(t);
                n.mean += c.fill * t;
                let [glow, air] = [f.law.glow(t), f.law.air(t)];
                n.gives[0] += c.bare * glow;
                n.gives[1] += c.bare * air;
                n.gives[3] += c.bare * (f.law.loss(t) - glow - air);
                n.glow += c.bare * (-14_388.0 / 0.6 / t).exp();
                // Within a melting box the thermometer stands still; count those above.
                n.liquid += c.fill * f64::from(t > melt + 0.5);
                all += c.fill;
            }
            n.gives[0] -= self.taken[i];
            n.gives[1] -= touch[i][0];
            n.gives[2] = touch[i][1];
            n.mean /= all;
            n.liquid /= all;
            let was = self.now[i];
            let fast =
                (n.most - was.most).abs().max((n.least - was.least).abs()).max((n.mean - was.mean).abs());
            self.drift[i] = if world > 0.0 { fast / passed } else { 0.0 };
            (light, turned) = (light + n.glow, turned + (n.glow - was.glow).abs());
            self.now[i] = n;
            self.motion.warm(i, n.mean, n.liquid);
            self.eye.hottest[i] = n.most;
        }
        let glows = self.now.iter().any(|n| n.most > 750.0);
        self.flicker = if glows && light > 0.0 { turned / light / passed } else { 0.0 };
        let hot = self.now.iter().map(|n| n.most).fold(self.world.room + 40.0, f64::max).max(self.bench);
        // The scale follows slowly, so that colours keep their meaning.
        let k = 1.0 - (-1.5 * passed).exp();
        self.scale[1] += (hot - self.scale[1]) * k;
        if (hot - self.scale[1]).abs() > 0.5 {
            self.done = false;
        }
    }
    /// For every body the watts that the air would take from where something covers it, and those that pass over to what
    /// lies close by.
    fn passed(&self) -> Vec<[f64; 2]> {
        let firsts: Vec<(usize, u32)> = self
            .heater
            .fields
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.as_ref().map(|f| (i, f.first)))
            .collect();
        let find = |c: u32| firsts[firsts.partition_point(|f| f.1 <= c) - 1].0;
        let law = |i: usize| &self.heater.fields[i].as_ref().expect("a body with boxes").law;
        let mut out = vec![[0.0; 2]; self.heater.fields.len()];
        for t in &self.shared.ties {
            let at = t.boxes.map(find);
            let k = t.boxes.map(|c| self.state[c as usize][0] as f64);
            let q = conductance(t, k, [law(at[0]).conducts(k[0]), law(at[1]).conducts(k[1])]) * (k[0] - k[1]);
            out[at[0]][1] += q;
            out[at[1]][1] -= q;
        }
        for c in &self.shared.covers {
            let i = find(c.cell);
            out[i][0] += (c.air + c.all) * law(i).air(self.state[c.cell as usize][0] as f64);
        }
        out
    }
    /// What every body gets from others by radiation, when the card has said so.
    fn hear(&mut self) {
        let Some(extra) = self.heard.take::<[f32; 4]>() else { return };
        for (sum, f) in self.taken.iter_mut().zip(&self.heater.fields) {
            let Some(f) = f else { continue };
            let kg = f.law.density * f.grid.volume();
            *sum = kg
                * f.grid
                    .boxes
                    .iter()
                    .zip(&extra[f.first as usize..])
                    .map(|(b, e)| b.fill * e[1] as f64)
                    .sum::<f64>();
        }
    }
    /// Find out where bodies lie close together now, within a few milliseconds.
    fn share(&mut self) {
        let n = self.world.bodies.len();
        let pieces: Vec<Option<Piece>> = self
            .heater
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let f = f.as_ref()?;
                Some(match self.world.bodies.get(i) {
                    Some(b) => Piece::of(b, &f.grid, f.first, self.now[i].mean, &self.world),
                    None => Piece::bench(&f.grid, f.first, self.bench, &self.world),
                })
            })
            .collect();
        // Without heat of its own a body takes no part.
        let known: Vec<usize> = (0..pieces.len()).filter(|i| pieces[*i].is_some()).collect();
        let all: Vec<Piece> = pieces.into_iter().flatten().collect();
        let number = |i: usize| known.iter().position(|k| *k == if i == BENCH { n } else { i });
        let rests: Vec<bool> = known.iter().map(|i| *i >= n || self.motion.rests(*i)).collect();
        let pushes: Vec<_> = self
            .motion
            .contacts()
            .into_iter()
            .filter_map(|(pair, at, _, newton)| Some(([number(pair[0])?, number(pair[1])?], at, newton)))
            .collect();
        let began = Instant::now();
        if self.watch.update(&all, &rests, &pushes, || began.elapsed().as_secs_f64() < 1e-3 * CLOSE) {
            self.shared = self.watch.all();
            self.heater.tie(&self.gpu, &self.shared, self.world.room);
        }
    }
    /// How fast the picture changes by itself, as a share of its brightness per second.
    fn change(&self) -> f64 {
        match self.band {
            Band::Light => self.flicker,
            Band::Heat => {
                self.drift.iter().map(|d| d / (self.scale[1] - self.scale[0]) * 3.0).fold(0.0, f64::max)
            }
            Band::Xray(_) => 0.0,
        }
    }
    /// The next picture. Returns `false` when the one on the screen may stay.
    pub fn frame(&mut self, target: &wgpu::TextureView, window: [u32; 2]) -> bool {
        let real = self.last.map_or(0.0, |t| t.elapsed().as_secs_f64()).min(0.1);
        self.last = Some(Instant::now());
        self.listen();
        self.hear();
        self.window = window;
        if self.fitted.is_some_and(|w| w != window) {
            self.fit();
        }
        // What the last picture cost, split by what was asked of the card.
        let took = self.took.swap(0, Relaxed) as f64 * 1e-3;
        if took > 0.0 {
            let guess = self.asked[0] * self.cost[0] + self.asked[1] * self.cost[1] + 1.0;
            // The part that cost most learns most.
            let by = (took / guess).clamp(0.5, 2.0);
            for (cost, asked) in self.cost.iter_mut().zip(self.asked) {
                *cost = (*cost * by.powf(0.2 * asked * *cost / guess)).clamp(0.01, 5000.0);
            }
        }
        // Time goes on by itself.
        let mut worked = 0.0;
        let steady = self.torch.is_none()
            && self.time > 1.0
            && self.seen > 0.0
            && self.drift.iter().all(|d| *d < 1e-3 * self.speed.min(1.0));
        self.follow();
        let moves = self.running && self.motion.moving();
        self.warm = self.heats();
        if self.running && real > 0.0 && (self.warm || moves) {
            let mut want = real * self.speed;
            if moves {
                want = want.min(1e-3 * NIMBLE / self.toil);
            }
            let room = 0.4 * self.patience / self.cost[1] * 1e6;
            let one = self.heater.reach(121).min(want).min(2.0);
            let mut gone = 0.0;
            if self.warm {
                self.share();
            } else {
                gone = want;
            }
            while gone < want * 0.999 {
                let dt = one.min(want - gone);
                let work = self.heater.work(dt) + 20_000.0 * self.world.bodies.len() as f64;
                if gone > 0.0 && worked + work > room {
                    break;
                }
                let mut e = self.gpu.device.create_command_encoder(&Default::default());
                self.heater.run(&self.gpu, &mut e, dt);
                self.gpu.queue.submit([e.finish()]);
                worked += work;
                gone += dt;
            }
            if self.warm {
                let mut e = self.gpu.device.create_command_encoder(&Default::default());
                self.glow.run(&self.gpu, &mut e, 4, 16);
                self.gpu.queue.submit([e.finish()]);
            }
            self.time += gone;
            if moves {
                let began = Instant::now();
                self.motion.go(gone, 2000);
                let toil = began.elapsed().as_secs_f64() / gone;
                // More work is believed sooner than less.
                let k = if toil > self.toil { 0.5 } else { 0.2 };
                self.toil = (self.toil + k * (toil - self.toil)).clamp(1e-4, 50.0);
                for b in self.motion.bumps.drain(..) {
                    for i in b.bodies.into_iter().filter(|i| *i != BENCH) {
                        if self.blows[i].is_none_or(|old| old.speed < b.speed) {
                            self.blows[i] = Some(b);
                        }
                    }
                }
                for (i, b) in self.world.bodies.iter_mut().enumerate() {
                    b.pose = self.motion.pose(i);
                }
                self.moved = true;
                self.arrange();
            }
            self.pace += (gone / real - self.pace) * 0.1;
        }
        let alive = self.running && !steady && self.warm || self.moved || self.carry.is_some();
        self.choose(worked);
        // Where nothing changes nobody minds a slower picture, but everybody sees a sharper one.
        let view = (self.yaw, self.pitch, self.far, self.target);
        self.calm = if alive || view != self.view { 0.0 } else { self.calm + real };
        self.view = view;
        let mut share = SHARES[self.share];
        if self.calm > 0.35 {
            share = 1.0;
            self.samples = 1;
        }
        let full = [window[0] as f64, window[1] as f64];
        let k = share * (MOST / (full[0] * full[1])).sqrt().min(1.0);
        let size = full.map(|v| (v * k).round().max(16.0) as u32);
        // A pixel remembers for as long as its light hardly changes: by a twelfth.
        let change = self.change();
        let memory = if self.moved {
            8.0
        } else if change < 1e-4 {
            1e5
        } else {
            (0.08 / change / real.max(4e-3) * self.samples as f64).clamp(8.0, 1e5)
        };
        let f = Frame {
            size,
            samples: self.samples,
            bounces: 10,
            band: self.band,
            memory: memory as f32,
            smooth: if self.band == Band::Light { 5 } else { 3 },
            moves: self.moved,
        };
        let camera = self.camera();
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        self.eye.frame(&self.gpu, &mut e, &self.heater, &camera, &f, alive);
        self.eye.paint(
            &self.gpu,
            &mut e,
            target,
            window,
            &Develop { scale: self.scale, stops: self.stops, ..Default::default() },
        );
        if self.looked.elapsed().as_secs_f64() > 0.1 && self.fetch.send(&mut e, &self.heater.state) {
            self.sent = self.time;
        }
        if self.warm
            && self.listened.elapsed().as_secs_f64() > 0.4
            && self.heard.send(&mut e, &self.heater.extra)
        {
            self.listened = Instant::now();
        }
        self.gpu.queue.submit([e.finish()]);
        self.eye.meter(real);
        self.fetch.ask();
        self.heard.ask();
        self.asked = [size[0] as f64 * size[1] as f64 * (self.samples as f64 + 0.7) * 1e-6, worked * 1e-6];
        self.busy.fetch_add(1, Relaxed);
        let (busy, took, began) = (self.busy.clone(), self.took.clone(), Instant::now());
        self.gpu.queue.on_submitted_work_done(move || {
            // Only a picture that had the card for itself tells what pictures cost.
            if busy.fetch_sub(1, Relaxed) == 1 {
                took.store((began.elapsed().as_secs_f64() * 1e6) as u32, Relaxed);
            }
        });
        self.moved = false;
        self.done = !alive && self.eye.held() > 1500.0 && self.calm > 1.0;
        true
    }
    /// Whether the card has caught up, so that another picture makes sense.
    pub fn ready(&self) -> bool {
        // In a browser this does nothing; there the answers come by themselves.
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        self.busy.load(Relaxed) < 2
    }
    /// Size and samples of the next picture: as sharp as the card can do in time, then as clean.
    fn choose(&mut self, worked: f64) {
        let full = (self.window[0] as f64 * self.window[1] as f64).min(MOST) * 1e-6;
        let left =
            (self.patience - 1.0 - worked * 1e-6 * self.cost[1]).max(0.25 * self.patience) / self.cost[0];
        let fits = |i: usize, spare: f64| full * SHARES[i] * SHARES[i] * 1.7 * spare <= left;
        let best = (0..SHARES.len()).find(|i| fits(*i, 1.0)).unwrap_or(SHARES.len() - 1);
        // A new size throws away what was learned, so it must be worth it for some time.
        if best > self.share && !fits(self.share, 0.7) || best < self.share && fits(best, 1.35) {
            self.wish = if self.wish.0 == best { (best, self.wish.1 + 1) } else { (best, 1) };
            if self.wish.1 > if best > self.share { 12 } else { 45 } {
                self.share = best;
                self.wish.1 = 0;
            }
        } else {
            self.wish.1 = 0;
        }
        let pixels = full * SHARES[self.share] * SHARES[self.share];
        self.samples = ((left / pixels - 0.7).floor()).clamp(1.0, 8.0) as u32;
    }
}
/// Mean length of a way through a body.
fn thick(b: &crate::world::Body) -> f64 {
    let [v, a] = b.part.solid.size();
    4.0 * v / a
}
/// Heat needs few boxes to be right and many to look smooth; together they fit into any card.
fn boxes(w: &World) -> Vec<usize> {
    const FEW: usize = 3000;
    let most = (110_000 / w.bodies.len().max(1)).clamp(5_000, 36_000);
    w.bodies
        .iter()
        .map(|b| {
            // Small boxes also need short steps. A body as thin as a wire gets fewer, so that it does not hold up all others.
            let g = Grid::new(b, FEW);
            let toil = g.boxes.len() as f64 / simple_step(&g, b.part.material).sqrt();
            let fair = FEW as f64 * (2e6 / toil).powf(0.75);
            if fair.is_finite() { (fair as usize).clamp(5_000, most) } else { most }
        })
        .collect()
}
/// Whether two bodies share any space, by looking at points just under the surface of each.
pub fn touching(w: &World, i: usize, j: usize) -> bool {
    let ball = |k: usize| {
        let (b, s) = (&w.bodies[k], &w.bodies[k].part.solid);
        (b.pose.outer(mul(add(s.lo, s.hi), 0.5)), 0.5 * len(sub(s.hi, s.lo)))
    };
    let (a, b) = (ball(i), ball(j));
    if len(sub(a.0, b.0)) >= a.1 + b.1 {
        return false;
    }
    let inside = |a: usize, b: usize| {
        let (p, q) = (&w.bodies[a], &w.bodies[b]);
        let s = &p.part.solid;
        const N: usize = 14;
        (0..N * N * N).any(|c| {
            let f = [c % N, c / N % N, c / N / N].map(|v| 0.002 + 0.996 * v as f64 / (N - 1) as f64);
            let x = [0, 1, 2].map(|k| s.lo[k] + (s.hi[k] - s.lo[k]) * f[k]);
            s.holds(x) && q.part.solid.holds(q.pose.inner(p.pose.outer(x)))
        })
    };
    inside(i, j) || inside(j, i) || crossing(w, i, j) || crossing(w, j, i)
}
/// Whether the long axes of one body run into the other.
fn crossing(w: &World, a: usize, b: usize) -> bool {
    let (p, q) = (&w.bodies[a], &w.bodies[b]);
    let s = &p.part.solid;
    (0..3).any(|k| {
        let mid = mul(add(s.lo, s.hi), 0.5);
        let mut d = [0.0; 3];
        d[k] = 1.0;
        let Some(first) = s.meet(mad(mid, d, -2.0 * (s.hi[k] - s.lo[k])), d, 0.0, false) else {
            return false;
        };
        let o = mad(mid, d, -2.0 * (s.hi[k] - s.lo[k]));
        let Some(last) = s.meet(o, d, first.t + 1e-9, true) else { return false };
        let (from, way) = (p.pose.outer(o), p.pose.outer_way(d));
        q.part
            .solid
            .meet(q.pose.inner(from), q.pose.inner_way(way), first.t, false)
            .is_some_and(|m| m.t < last.t)
    })
}
/// Something in words about a temperature: solid, liquid and so on.
pub fn phase(m: &Material, kelvin: f64, air: bool) -> String {
    if m.hottest().is_some_and(|t| kelvin >= t - 0.5) {
        return "hotter than it was ever measured".into();
    }
    if air && m.boils().is_some_and(|t| kelvin > t - 15.0) {
        return "boiling".into();
    }
    m.phase(kelvin).unwrap_or_default().to_owned()
}
pub fn celsius(kelvin: f64) -> f64 {
    kelvin - ZERO
}
