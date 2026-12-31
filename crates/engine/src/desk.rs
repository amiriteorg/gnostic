//! A bench with things on it, a clock, tools and instruments: everything a window needs, on any system.
use crate::{
    World,
    gpu::*,
    heat::{FLAME, Torch},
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
    /// Watts that leave through its bare surface, less what comes back from the room.
    pub lost: f64,
    /// How much light it sends out, in no unit.
    pub glow: f64,
}
/// A place on a body that somebody pointed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub body: usize,
    /// In the body's own directions.
    pub at: V,
}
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
    heat: HeatPrograms,
    heater: Heater,
    eye: Eye,
    fetch: Fetch,
    state: Vec<[f32; 2]>,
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
    grip: Option<(usize, V, f64)>,
    /// Nothing changes any more and the picture is as good as it gets.
    pub done: bool,
}
impl Desk {
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat, text: &str) -> Result<Self, String> {
        let world = World::read(text)?;
        let heat = HeatPrograms::new(&gpu);
        let heater = Heater::with(&gpu, &heat, &world, boxes(&world));
        let eye = Eye::new(&gpu, &world, &heater, format);
        let fetch = Fetch::new(&gpu, heater.state.size());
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
            done: false,
            gpu,
            world,
            heat,
            heater,
            eye,
            fetch,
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
        self.drift = vec![0.0; self.now.len()];
        self.time = 0.0;
        self.state.clear();
        self.torch = None;
        self.grip = None;
        self.done = false;
        let hot = self.now.iter().map(|n| n.most).fold(self.world.room + 40.0, f64::max);
        self.scale = [self.world.room - 5.0, hot];
    }
    /// Another world, or this one from its start.
    pub fn read(&mut self, text: &str) -> Result<(), String> {
        self.world = World::read(text)?;
        self.heater = Heater::with(&self.gpu, &self.heat, &self.world, boxes(&self.world));
        self.fetch = Fetch::new(&self.gpu, self.heater.state.size());
        self.eye.turn_to(&self.gpu, &self.world, &self.heater);
        self.forget();
        self.arrange();
        Ok(())
    }
    /// Step back until everything is in the picture.
    pub fn fit(&mut self) {
        let (mid, r) = self.world.extent();
        (self.target, self.far, self.yaw, self.pitch) = (mid, 3.9 * r, -0.36, 0.40);
        self.done = false;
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
        self.pitch = (self.pitch + dy).clamp(if self.world.bare { -1.5 } else { 0.03 }, 1.5);
        self.done = false;
    }
    pub fn zoom(&mut self, by: f64) {
        let r = self.world.extent().1;
        self.far = (self.far * by).clamp(0.4 * r, 40.0 * r);
        self.done = false;
    }
    /// Along the picture, in shares of its width.
    pub fn shift(&mut self, dx: f64, dy: f64) {
        let c = self.camera();
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let k = 2.0 * c.wide * self.far;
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
        point_at(&self.world, o, d, self.section).map(|(body, at, _)| Spot { body, at })
    }
    /// Where a place on a body is in the picture now, and whether nothing stands before it.
    pub fn find(&self, s: Spot) -> Option<(f64, f64, bool)> {
        let p = self.world.bodies.get(s.body)?.pose.outer(s.at);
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
        self.heater.kelvin(&self.state, s.body, s.at).unwrap_or(self.world.bodies[s.body].kelvin)
    }
    /// What a heat camera that takes everything for black would say about a place, seen straight on.
    pub fn apparent(&self, s: Spot) -> f64 {
        let b = &self.world.bodies[s.body];
        let t = self.kelvin(s);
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
        let b = &self.world.bodies[body];
        b.part.face().total_emittance(kelvin, kelvin, if b.part.skin.is_some() { 1.0 } else { thick(b) })
    }
    /// Heat on one spot from now on, or no more.
    pub fn heat(&mut self, spot: Option<Spot>, watts: f64) {
        self.torch = spot.map(|s| {
            let b = &self.world.bodies[s.body].part.solid;
            Torch {
                body: s.body,
                at: s.at,
                wide: (0.12 * len(sub(b.hi, b.lo))).clamp(0.0004, 0.008),
                watts,
                flame: FLAME,
            }
        });
        self.heater.point(self.torch);
        self.done = false;
    }
    /// Take hold of what is there. `false` if there is nothing.
    pub fn grab(&mut self, x: f64, y: f64) -> bool {
        let (o, d) = self.ray(x, y);
        self.grip = point_at(&self.world, o, d, self.section).map(|(i, _, t)| {
            let p = mad(o, d, t);
            (i, sub(self.world.bodies[i].pose.at, p), p[2])
        });
        self.grip.is_some()
    }
    /// Push what is held along the bench. It stops where something else stands.
    pub fn drag(&mut self, x: f64, y: f64) {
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
                self.arrange();
                return;
            }
        }
        self.world.bodies[i].pose.at = old;
    }
    pub fn drop(&mut self) -> Option<usize> {
        self.grip.take().map(|g| g.0)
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
        for (i, f) in self.heater.fields.iter().enumerate() {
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
                n.lost += c.bare * f.law.loss(t);
                n.glow += c.bare * (-14_388.0 / 0.6 / t).exp();
                // Within a melting box the thermometer stands still; count those above.
                n.liquid += c.fill * f64::from(t > melt + 0.5);
                all += c.fill;
            }
            n.mean /= all;
            n.liquid /= all;
            let was = self.now[i];
            let fast =
                (n.most - was.most).abs().max((n.least - was.least).abs()).max((n.mean - was.mean).abs());
            self.drift[i] = if world > 0.0 { fast / passed } else { 0.0 };
            (light, turned) = (light + n.glow, turned + (n.glow - was.glow).abs());
            self.now[i] = n;
            self.eye.hottest[i] = n.most;
        }
        let glows = self.now.iter().any(|n| n.most > 750.0);
        self.flicker = if glows && light > 0.0 { turned / light / passed } else { 0.0 };
        let hot = self.now.iter().map(|n| n.most).fold(self.world.room + 40.0, f64::max);
        // The scale follows slowly, so that colours keep their meaning.
        let k = 1.0 - (-1.5 * passed).exp();
        self.scale[1] += (hot - self.scale[1]) * k;
        if (hot - self.scale[1]).abs() > 0.5 {
            self.done = false;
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
        self.window = window;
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
            && self.drift.iter().zip(&self.now).all(|(d, _)| *d < 1e-3 * self.speed.min(1.0));
        if self.running && real > 0.0 && self.heater.boxes() > 0 {
            let want = real * self.speed;
            let room = 0.4 * self.patience / self.cost[1] * 1e6;
            let one = self.heater.reach(121).min(want).min(2.0);
            let mut gone = 0.0;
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
            self.time += gone;
            self.pace += (gone / real - self.pace) * 0.1;
        }
        let alive = self.running && !steady && self.heater.boxes() > 0 || self.moved;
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
            6.0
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
        self.gpu.queue.submit([e.finish()]);
        self.eye.meter(real);
        self.fetch.ask();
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
fn boxes(w: &World) -> usize {
    (110_000 / w.bodies.len().max(1)).clamp(5_000, 36_000)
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
