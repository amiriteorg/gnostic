//! A bench with things on it, a clock, tools and instruments: everything a window needs, on any system.
use crate::{
    World,
    blob::{Basin, Blob},
    choir::{News, Swing},
    gpu::*,
    heat::{FLAME, Grid, LIT, Torch, simple_step},
    motion::{BENCH, Bump, Motion, Press, Pull},
    shape::Solid,
    share::{Piece, Shared, Watch, conductance, squeezed},
    thaw::{Thaw, thaws},
    vec::*,
    world::{Body, Drop, Sun, ZERO, inked},
};
use gnostic_matter::{Material, colour, planck};
use std::sync::{
    Arc, Mutex, OnceLock,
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
    /// The same with what is only part of the way there, which no thermometer shows.
    pub soft: f64,
    /// Watts that leave it as radiation, with the air, and to what it touches or lies close to, each less what comes back
    /// the same way. The fourth is what evaporates.
    pub gives: [f64; 4],
    /// Watts of sunlight that end in it.
    pub basks: f64,
    /// How much light it sends out, in no unit.
    pub glow: f64,
    /// Share that its surface sends out of the heat that a black one would.
    pub shine: f64,
}
/// Where the eye is, and what window it has been fitted to.
#[derive(Clone, Copy)]
struct Seat {
    target: V,
    far: f64,
    yaw: f64,
    pitch: f64,
    fitted: Option<[u32; 2]>,
}
/// A place on a body that somebody pointed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The bench has the number after the last body.
    pub body: usize,
    /// In the body's own directions.
    pub at: V,
    /// Or in the room's, on something that had begun to melt.
    pub room: bool,
}
/// A body that somebody carries about.
#[derive(Clone, Debug)]
struct Carry {
    pull: Pull,
    /// Height above the bench of the plane that the pointer moves on, and how much higher the hand is.
    level: f64,
    lift: f64,
    /// How far it is from there, seen through water.
    off: V,
    /// Where the pointer is in the picture.
    x: f64,
    y: f64,
    /// What lies in it or on it and comes along.
    load: Vec<usize>,
}
/// A card only says that it is done when it is asked. A window that waits for its screen asks too late, and would take every
/// card for a slow one; so somebody else asks as long as there is work. In a browser the answers come by themselves.
#[cfg(not(target_arch = "wasm32"))]
struct Ear {
    ends: Arc<std::sync::atomic::AtomicBool>,
    by: Option<std::thread::JoinHandle<()>>,
}
#[cfg(not(target_arch = "wasm32"))]
impl Ear {
    fn new(device: &wgpu::Device, busy: &Arc<AtomicU32>) -> Self {
        use std::{thread, time::Duration};
        let ends = Arc::<std::sync::atomic::AtomicBool>::default();
        let (device, busy, end) = (device.clone(), busy.clone(), ends.clone());
        let by = thread::spawn(move || {
            while !end.load(Relaxed) {
                if busy.load(Relaxed) == 0 {
                    thread::park_timeout(Duration::from_millis(50));
                } else {
                    let _ = device.poll(wgpu::PollType::Poll);
                    thread::sleep(Duration::from_micros(400));
                }
            }
        });
        Self { ends, by: Some(by) }
    }
    fn wake(&self) {
        if let Some(by) = &self.by {
            by.thread().unpark();
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl std::ops::Drop for Ear {
    fn drop(&mut self) {
        self.ends.store(true, Relaxed);
        self.wake();
        if let Some(by) = self.by.take() {
            let _ = by.join();
        }
    }
}
/// Milliseconds of each picture in which the processor may work out motion, and the share of a picture that takes longer.
const NIMBLE: f64 = 7.0;
const PART: f64 = 0.65;
/// Milliseconds of each picture in which it may look for things that lie close together.
const CLOSE: f64 = 2.5;
/// Seconds after which it is looked for again at the latest, on however slow a computer.
const LATELY: f64 = 0.1;
/// Steps of slow currents in one picture at most: how fast they are is heard of only some pictures later.
const AHEAD: f64 = 24.0;
/// Widths and heights that a picture may have, as a share of the window's.
const SHARES: [f64; 7] = [1.0, 0.85, 0.7, 0.58, 0.48, 0.4, 0.33];
/// Parts into which one may fall where nothing changes.
const PARTS: [u32; 4] = [1, 2, 4, 8];
/// More pixels than this are not worth their work.
const MOST: f64 = 2.6e6;
/// Seconds without any change after which the picture is at rest.
const CALM: f64 = 0.35;
/// Milliseconds that the card may work on a picture in which nothing changes that anybody could see.
const LATE: f64 = 40.0;
/// Share of a picture's time for the air when nobody looks at it: most of it until it has got from one thing to the other, for
/// so many of its own seconds, and little from then on.
const BREATHES: [(f64, f64); 3] = [(0.6, 0.9), (1.5, 0.45), (f64::MAX, 0.12)];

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
    /// Seconds from one picture to the next, if that is not to follow the clock: for films and tests. Then nothing that is worked
    /// out depends on how fast the card is.
    pub beat: Option<f64>,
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
    /// The air, where it carries warmth from one thing to another or somebody looks at it, and what works it out, made when it
    /// is first wanted.
    air: Option<Air>,
    /// What it may still cost, in boxes; whether something has moved since it was last heard of; and when that was.
    breath: f64,
    stirred: bool,
    aired: f64,
    airing: OnceLock<AirPrograms>,
    /// Stress in clear things, from when somebody first looks at it, and what works it out.
    strains: Option<Strains>,
    straining: OnceLock<StrainPrograms>,
    /// What presses on the bench all the time, and what share of that by now.
    vice: Vec<Press>,
    tight: f64,
    /// A finger that presses: on what, how hard it is to get, and what share of that by now.
    finger: Option<(Press, f64)>,
    /// Seconds on the bench when that was looked at last.
    leant: f64,
    /// Where somebody wants to know the stress.
    felt: Option<Spot>,
    fetch: Fetch,
    state: Vec<[f32; 4]>,
    /// What bodies radiate at each other, and what they share where they lie close together.
    glows: GlowPrograms,
    glow: Glow,
    watch: Watch,
    shared: Shared,
    /// Not before then does it look for them again.
    shares: f64,
    melting: MeltPrograms,
    /// What has begun to melt, in the order of the bodies; where every body was when it began, and whether it is too thin or
    /// too tightly held to flow.
    melts: Vec<Melt>,
    before: Vec<Option<Pose>>,
    stiff: Vec<bool>,
    /// What a melt lies on or in, and therefore stays where it is.
    fast: Vec<bool>,
    /// What melts away in its own liquid, and what was in it before its boxes were asked for the last time.
    thawing: ThawPrograms,
    thaws: Vec<Option<Thawing>>,
    /// How often all boxes were asked for, and which of these questions `state` answers.
    asks: [u32; 2],
    /// When the form of the melts was asked for last.
    asked_form: f64,
    /// What every box gets from other bodies, now and then.
    heard: Fetch,
    /// The same for what the sun brings: watts for every body, and last what goes on into the sky.
    basks: Fetch,
    sunny: [f32; SUMS],
    /// When that was asked for last, in seconds of pictures.
    basked: f64,
    /// The sun behind a closed shutter.
    shutter: Option<Sun>,
    listened: f64,
    taken: Vec<f64>,
    /// Whether any temperature may change.
    warm: bool,
    /// Kelvin of the warmest place of the bench.
    pub bench: f64,
    /// When `state` was true, and how fast the hottest places change, in kelvin per second at the screen.
    sent: f64,
    seen: f64,
    drift: Vec<f64>,
    /// Metres by which the melts seemed to have gone on in the picture before.
    crept: f64,
    /// How fast the light of all that glows changes, as a share per second.
    flicker: f64,
    /// The same for the colours of oxide.
    tint: f64,
    looked: f64,
    section: Option<Section>,
    torch: Option<Torch>,
    last: Option<Instant>,
    /// Seconds that have gone by at the screen while pictures were made.
    shown: f64,
    /// Pictures that the card is still working on, and the microseconds that the last one took.
    busy: Arc<AtomicU32>,
    #[cfg(not(target_arch = "wasm32"))]
    ear: Ear,
    took: Arc<AtomicU32>,
    /// When the card was done with the last one.
    ended: Arc<Mutex<Option<Instant>>>,
    /// Milliseconds per million samples, per million boxes worked on, and for every picture whatever is in it: where others
    /// keep the card busy, most of that is waiting.
    price: Price,
    /// Pictures since the card was given something new.
    young: u32,
    asked: [f64; 4],
    share: usize,
    wish: ((usize, u32), u32),
    /// The same while nobody sees anything change, and whether that is so now.
    rest: usize,
    rests: bool,
    /// Then a picture may come in parts: see [`Frame`].
    parts: u32,
    samples: u32,
    window: [u32; 2],
    /// Seconds since the last change, and the view of the last picture.
    calm: f64,
    view: (f64, f64, f64, V),
    /// Seconds that have to pass without a change until the picture is at rest.
    waits: f64,
    moved: bool,
    /// Something swings another way than in the last picture.
    swung: bool,
    /// How large the world was when it was set up.
    size: f64,
    grip: Option<(usize, V, f64)>,
    /// How far what is held that way has been turned, in radians.
    spun: f64,
    /// How far around the things, from where one looks at them otherwise, in radians.
    round: f64,
    /// The window that everything was made to fit into, until somebody looks another way.
    fitted: Option<[u32; 2]>,
    /// Where the eye was before it looked at the air.
    seat: Option<Seat>,
    /// Shares of its height that something else covers, at the lower and at the upper end.
    covered: [f64; 2],
    /// Nothing changes any more and the picture is as good as it gets.
    pub done: bool,
}
/// Something that melts away in its own liquid.
struct Thawing {
    shape: Thaw,
    /// The liquid.
    into: usize,
    /// Radius of its edges at the start.
    edge: f64,
    /// Questions about its boxes that were asked before it got others.
    asks: u32,
    /// Joules that the liquid still has to lose for what came into it.
    owes: f64,
    /// Metres by which its surface drew back in every picture, and how many pictures it has had its form.
    creeps: f64,
    shown: u32,
    /// Milligrams of dye that came off it and have not reached the liquid yet; how many do so in a second; how many are due;
    /// and when the last came off.
    dye: f64,
    drips: f64,
    due: f64,
    since: f64,
}
/// Everything that is worked out on the card, translated for it. That takes most of the time until the first picture.
pub struct Laws {
    heat: HeatPrograms,
    eye: EyePrograms,
    glow: GlowPrograms,
    melt: MeltPrograms,
    thaw: ThawPrograms,
}
impl Laws {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        Self {
            heat: HeatPrograms::new(gpu),
            eye: EyePrograms::new(gpu, format),
            glow: GlowPrograms::new(gpu),
            melt: MeltPrograms::new(gpu),
            thaw: ThawPrograms::new(gpu),
        }
    }
}
impl Desk {
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat, text: &str) -> Result<Self, String> {
        let laws = Laws::new(&gpu, format);
        Self::with(gpu, laws, text)
    }
    pub fn with(gpu: Gpu, laws: Laws, text: &str) -> Result<Self, String> {
        let world = World::read(text)?;
        let Laws { heat, eye, glow: glows, melt: melting, thaw: thawing } = laws;
        let busy = Arc::default();
        let heater = Heater::with(&gpu, &heat, &world, &boxes(&world));
        let eye = Eye::with(&gpu, eye, &world, &heater);
        let fetch = Fetch::new(&gpu, heater.state.size());
        let heard = Fetch::new(&gpu, heater.extra.size());
        let basks = Fetch::new(&gpu, 4 * SUMS as u64);
        let glow = Glow::new(&gpu, &glows, &world, &heater, &eye);
        let mut me = Self {
            now: vec![],
            time: 0.0,
            running: true,
            speed: 1.0,
            beat: None,
            pace: 0.0,
            crept: 0.0,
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
            shares: 0.0,
            melting,
            melts: vec![],
            before: vec![],
            fast: vec![],
            thawing,
            thaws: vec![],
            asks: [0; 2],
            stiff: vec![],
            asked_form: 0.0,
            heard,
            basks,
            sunny: [0.0; SUMS],
            basked: 0.0,
            shutter: None,
            listened: 0.0,
            taken: vec![],
            warm: false,
            bench: world.room,
            sent: 0.0,
            seen: 0.0,
            drift: vec![],
            flicker: 0.0,
            tint: 0.0,
            looked: 0.0,
            shown: 0.0,
            section: None,
            torch: None,
            last: None,
            #[cfg(not(target_arch = "wasm32"))]
            ear: Ear::new(&gpu.device, &busy),
            busy,
            took: Arc::default(),
            ended: Arc::default(),
            price: Price::new([9.0, 0.6, 1.0, 6.0]),
            young: 0,
            asked: [0.0; 4],
            share: 2,
            wish: ((2, 1), 0),
            rest: 2,
            rests: false,
            parts: 1,
            samples: 1,
            window: [0; 2],
            calm: 0.0,
            view: (0.0, 0.0, 0.0, [0.0; 3]),
            waits: CALM,
            moved: false,
            swung: false,
            grip: None,
            spun: 0.0,
            round: 0.0,
            fitted: None,
            seat: None,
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
            air: None,
            breath: 0.0,
            stirred: false,
            aired: 0.0,
            airing: OnceLock::new(),
            strains: None,
            straining: OnceLock::new(),
            vice: vec![],
            tight: 0.0,
            finger: None,
            leant: 0.0,
            felt: None,
            fetch,
            world,
        };
        me.forget();
        me.fit();
        me.breathe(true);
        me.expect_ink();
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
        self.shares = 0.0;
        self.taken = vec![0.0; self.now.len()];
        self.sunny = [0.0; SUMS];
        self.melts.clear();
        self.before = vec![None; self.now.len()];
        self.fast = vec![false; self.now.len()];
        self.thaws = (0..self.now.len()).map(|_| None).collect();
        self.stiff = self.world.bodies.iter().map(|b| !flows(&self.world, b)).collect();
        // What starts as a liquid is one from the first picture on, before anything can fall into it.
        for (n, b) in self.now.iter_mut().zip(&self.world.bodies) {
            n.liquid = f64::from(b.part.material.melts().is_some_and(|t| b.kelvin > t));
        }
        self.bench = self.world.room;
        self.warm = self.heats();
        self.time = 0.0;
        self.state.clear();
        self.torch = None;
        (self.grip, self.carry, self.finger, self.felt, self.strains) = (None, None, None, None, None);
        (self.vice, self.tight, self.leant) = (self.world.presses(), 0.0, 0.0);
        self.motion.press_on(vec![]);
        self.blows = vec![None; self.world.bodies.len()];
        self.done = false;
        self.scale = self.colours();
    }
    /// Kelvin at both ends of a scale for what the heat camera sees. Next to something hot the room is dark; next to something
    /// cold it is bright, and the less there is to see, the finer the scale.
    fn colours(&self) -> [f64; 2] {
        let room = self.world.room;
        // Bare metal mirrors the room and seems hardly warmer, but for hollows and corners that see themselves.
        let black = |kelvin: f64| 1.0 / (1438.8 / kelvin).exp_m1();
        let seems = |kelvin: f64, n: &Now| {
            let shine = (2.0 * n.shine).min(1.0);
            1438.8 / (1.0 / (shine * black(kelvin) + (1.0 - shine) * black(room))).ln_1p()
        };
        let cold = room - self.now.iter().map(|n| seems(n.least, n)).fold(room, f64::min);
        let hot = self.now.iter().map(|n| seems(n.most, n)).fold(self.bench, f64::max) - room;
        let top = hot.max(0.25 * cold).max(12.0 / (1.0 + cold));
        [room - (1.05 * cold).max((0.12 * top).min(5.0)), room + top]
    }
    /// Whether something is warmer or colder than the room, or becomes it.
    fn heats(&self) -> bool {
        let far = |k: f64| (k - self.world.room).abs() > 0.3;
        self.heater.boxes() > 0
            && (self.torch.is_some()
                || far(self.bench)
                || self.now.iter().any(|n| far(n.least) || far(n.most))
                || self.world.sun.is_some()
                || self.world.bodies.iter().any(|b| b.current != 0.0 || !b.drives.is_empty()))
    }
    /// Another world, or this one from its start.
    pub fn read(&mut self, text: &str) -> Result<(), String> {
        self.world = World::read(text)?;
        self.shutter = None;
        self.motion = Motion::new(&self.world);
        self.size = self.world.extent().1;
        self.melts.clear();
        self.heater = Heater::with(&self.gpu, &self.heat, &self.world, &boxes(&self.world));
        self.fetch = Fetch::new(&self.gpu, self.heater.state.size());
        self.heard = Fetch::new(&self.gpu, self.heater.extra.size());
        self.eye.turn_to(&self.gpu, &self.world, &self.heater);
        self.glow = Glow::new(&self.gpu, &self.glows, &self.world, &self.heater, &self.eye);
        self.forget();
        (self.seat, self.young) = (None, 0);
        self.breathe(true);
        self.strain();
        self.arrange();
        self.expect_ink();
        Ok(())
    }
    /// Close a shutter before the sun, or open it again.
    pub fn shut(&mut self, closed: bool) {
        let sun = if closed { self.world.sun.take() } else { self.shutter.take() };
        if closed {
            self.shutter = sun.or(self.shutter);
        } else if sun.is_some() {
            self.world.sun = sun;
        }
        self.sunny = [0.0; SUMS];
        self.heater.calm(&self.gpu);
        (self.stirred, self.breath) = (true, 0.0);
        self.eye.shut(&self.gpu, &self.world);
        self.arrange();
        self.done = false;
    }
    /// Whether there is a sun to be shut out, and whether it is.
    pub fn shutter(&self) -> Option<bool> {
        (self.world.sun.is_some() || self.shutter.is_some()).then_some(self.shutter.is_some())
    }
    /// Something else covers these shares of the picture's height, at the lower and the upper end.
    pub fn cover(&mut self, low: f64, high: f64) {
        self.covered = [low.clamp(0.0, 0.4), high.clamp(0.0, 0.4)];
        if self.fitted.is_some() {
            self.fit();
        }
    }
    /// The picture is this large. Whoever has not turned or moved anything gets everything into it again.
    pub fn resize(&mut self, window: [u32; 2]) {
        self.window = window;
        if self.fitted.is_some_and(|w| w != window) {
            self.fit();
        }
    }
    /// Look from farther round from now on, by this angle.
    pub fn go_round(&mut self, by: f64) {
        self.round = by;
        self.fit();
    }
    /// What the sun has sent to the bench, as `Sunlight::on_bench` has it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn sun_on_bench(&self) -> Result<(Vec<[f32; 4]>, [f64; 3]), String> {
        self.eye.sun.on_bench(&self.gpu)
    }
    /// Step back until everything is in the picture, with some room around it.
    pub fn fit(&mut self) {
        let (mid, r) = self.world.extent();
        (self.target, self.far, self.yaw, self.pitch) = (mid, 3.9 * r, self.round - 0.36, 0.40);
        if self.band == Band::Air {
            self.yaw = 0.0;
        }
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
        // And what light goes through or around it.
        for (p, r) in self.world.sunlit() {
            all.extend(
                [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].map(|[x, y]| mad(p, [x, y, 0.0], r)),
            );
        }
        if self.band == Band::Air {
            // And what rises from it.
            let [lo, hi] = Air::space(&self.world);
            let [x, y] = [0, 1].map(|k| 0.5 * (lo[k] + hi[k]));
            // Cold air sinks, and nothing of it needs to be looked for high up.
            let room = self.world.room;
            let rises = self.world.bare || self.world.bodies.iter().any(|b| b.kelvin > room + 1.0);
            // How much of the picture there is above what has to be in it: the air must not end there.
            let [low, high] = self.covered;
            let free = 0.8 * (1.0 - low - high);
            let over = (1.0 - low + high - free) / (2.0 * free);
            let part = if rises { 0.88 / (1.0 + over) } else { 0.45 };
            all.push([x, y, lo[2] + part * (hi[2] - lo[2])]);
            if self.world.bodies.iter().any(|b| b.kelvin < room - 1.0) {
                all.push([x, y, lo[2]]);
            }
            if self.world.bare {
                all.push([x, y, hi[2] - part * (hi[2] - lo[2])]);
            }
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
                let z = self.depth(dot(q, into)).max(0.1 * self.far);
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
        // Nobody sees into things against the light.
        let section = self.section.filter(|_| !matches!(self.band, Band::Air | Band::Stress));
        self.eye.place(&self.gpu, &self.world, &self.heater, section, kev);
        self.done = false;
    }
    /// What swings now, for the laser.
    pub fn swing(&mut self, now: Vec<Swing>) {
        if self.eye.swings.now != now {
            self.eye.swings.now = now;
            if self.band == Band::Laser {
                self.swung = true;
                self.done = false;
            }
        }
    }
    /// How a tone of a body swings: see [`crate::chime::Chime::pattern`].
    pub fn shape(&mut self, body: usize, tone: usize, shape: Vec<[f32; 4]>) {
        self.eye.swings.shapes.insert((body, tone), shape);
        self.swung = true;
        self.done = false;
    }
    /// How far a place goes to each side, in metres.
    pub fn swings(&self, s: Spot) -> f64 {
        self.eye.swings.far(s.body, s.at)
    }
    pub fn look_with(&mut self, band: Band) {
        let again = matches!((self.band, band), (Band::Xray(a), Band::Xray(b)) if a != b);
        let other = (self.band == Band::Air) != (band == Band::Air);
        self.band = band;
        if other {
            self.breathe(false);
            let Self { target, far, yaw, pitch, fitted, .. } = *self;
            // The camera that sees air stands elsewhere; whoever comes back finds the eye where it was.
            if let (Some(s), false) = (self.seat.take(), band == Band::Air) {
                (self.target, self.far, self.yaw, self.pitch, self.fitted) =
                    (s.target, s.far, s.yaw, s.pitch, s.fitted);
            } else {
                self.fit();
                self.seat = (band == Band::Air).then_some(Seat { target, far, yaw, pitch, fitted });
            }
        }
        if band == Band::Laser {
            self.eye.warm_up(&self.gpu);
        }
        self.strain();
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
    /// Whether warm or cold air may come from one thing to another.
    fn airs(&self) -> bool {
        let far = |k: f64| (k - self.world.room).abs() > 3.0;
        self.world.air
            && self.world.gravity > 0.1
            && self.world.bodies.len() > 1
            && self.now.iter().any(|n| far(n.least) || far(n.most))
    }
    /// How finely the air can be cut here: a step must not take too much of a picture's time.
    fn cubes(&self) -> f64 {
        let most = 0.3 * self.patience / self.price.cost[1] * 1e6;
        (most / Air::TOIL).clamp(3e4, Air::CUBES)
    }
    /// The air goes on as long as it matters, whatever somebody looks at. It is still at first, or when it has to begin anew.
    fn breathe(&mut self, anew: bool) {
        let looks = self.band == Band::Air;
        if !looks && !self.airs() {
            if self.air.take().is_some() {
                self.heater.calm(&self.gpu);
            }
            return;
        }
        if anew || self.air.is_none() {
            let programs = self.airing.get_or_init(|| AirPrograms::new(&self.gpu));
            self.air = Some(Air::with(&self.gpu, programs, &self.world, &self.heater, self.cubes()));
            (self.breath, self.stirred, self.aired) = (0.0, true, self.time);
        }
        if looks {
            self.eye.breathe(&self.gpu, self.air.as_ref());
            self.eye.keen = self.keen();
        }
    }
    /// Stress is worked out as long as somebody looks at it.
    fn strain(&mut self) {
        if self.band != Band::Stress {
            return;
        }
        if self.strains.is_none() {
            let programs = self.straining.get_or_init(|| StrainPrograms::new(&self.gpu));
            let boxes = if self.gpu.basic() { Strains::BOXES / 8 } else { Strains::BOXES };
            self.strains = Some(Strains::new(&self.gpu, programs, &self.world, &self.heater, boxes));
        }
        self.eye.strain(&self.gpu, self.strains.as_ref());
    }
    /// The stress in clear things, if somebody has looked at it.
    pub fn strains(&self) -> Option<&Strains> {
        self.strains.as_ref()
    }
    /// From now on, tell the stress here.
    pub fn feel(&mut self, at: Option<Spot>) {
        self.felt = at;
        self.done &= self.band != Band::Stress;
    }
    /// A finger presses with so many newtons where the pointer shows something, or no more. Straight into it on what looks
    /// up. What is seen from the side is pressed down from above, or it would only slide away. `false` if there is nothing
    /// that it could press on.
    pub fn press(&mut self, at: Option<(f64, f64)>, newton: f64) -> bool {
        let found = at.and_then(|(x, y)| {
            let (o, d) = self.ray(x, y);
            let (i, at, _) = point_at(&self.world, o, d, None)?;
            let b = self.world.bodies.get(i).filter(|b| b.blob.is_none())?;
            let (solid, p) = (&b.part.solid, &b.pose);
            let (from, along) = (p.inner(o), p.inner_way(d));
            let m = solid.meet(from, along, 0.0, false)?;
            let out = p.outer_way(m.normal);
            let (at, way) = if out[2] > 0.5 {
                (at, mul(out, -1.0))
            } else {
                let far = solid.meet(from, along, m.t, true)?.t;
                let middle = p.outer(mad(from, along, 0.5 * (m.t + far)));
                let (high, down) = ([middle[0], middle[1], middle[2] + 1.0], [0.0, 0.0, -1.0]);
                let (from, along) = (p.inner(high), p.inner_way(down));
                (mad(from, along, solid.meet(from, along, 0.0, false)?.t), down)
            };
            // Who slides along with a finger goes on pressing.
            let now = self.finger.filter(|f| f.0.body == i).map_or(0.0, |f| f.1);
            Some((Press { body: i, at, force: mul(way, newton) }, now))
        });
        self.finger = found;
        self.done = false;
        found.is_some()
    }
    /// Whatever presses does so harder and harder until it is as hard as it is to be, like a vice that somebody tightens, and
    /// gives in as soon as something slips away.
    fn lean_on(&mut self) {
        let seconds = (self.time - self.leant).clamp(0.0, 0.05);
        self.leant = self.time;
        let lean = |presses: &[Press], share: f64| {
            let (mut goal, mut first, mut fast) = (0.0, 0.0, 0.0f64);
            for p in presses {
                let [mid, v, w] = self.motion.goes(p.body);
                let at = self.world.bodies[p.body].pose.outer(p.at);
                fast = fast.max(len(add(v, cross(w, sub(at, mid)))));
                goal += len(p.force);
                first += (3.0 * self.motion.mass(p.body)).min(0.3 * len(p.force));
            }
            let first = first / goal.max(1e-9);
            let next = if fast > 0.03 {
                share * (-60.0 * seconds).exp()
            } else {
                share * (18.0 * seconds).exp() + 30.0 * seconds * first
            };
            next.clamp(first, 1.0)
        };
        let share = lean(&self.vice, self.tight);
        let finger = self.finger.map(|(p, now)| (p, lean(&[p], now)));
        (self.tight, self.finger) = (share, finger);
        let press = |p: &Press, share: f64| Press { force: mul(p.force, share), ..*p };
        let all =
            self.vice.iter().map(|p| press(p, share)).chain(finger.iter().map(|(p, now)| press(p, *now)));
        self.motion.press_on(all.collect());
    }
    /// How finely the blade has to stand for the hottest or coldest thing to show well: whoever photographs air sets it so.
    fn keen(&self) -> f64 {
        let room = self.world.room;
        let all = self
            .world
            .bodies
            .iter()
            .zip(&self.now)
            .flat_map(|(b, n)| if n.most > 0.0 { [n.least, n.most] } else { [b.kelvin; 2] });
        (0.4 / all.map(|t| (1.0 - room / t).abs()).fold(1e-3, f64::max)).clamp(0.5, 6.0)
    }
    /// The air, where there is any that matters.
    pub fn air(&self) -> Option<&Air> {
        self.air.as_ref()
    }
    /// How much smaller a picture shows something at this distance from the eye. Level light shows everything as large as in
    /// the middle.
    fn depth(&self, z: f64) -> f64 {
        if self.band == Band::Air { self.far } else { z }
    }
    pub fn camera(&self) -> Camera {
        let (s, c) = self.yaw.sin_cos();
        // The light that shows the air runs level, whatever the eye did before.
        let (z, flat) = if self.band == Band::Air { (0.0, 1.0) } else { self.pitch.sin_cos() };
        // A lens of f/8 as on a small camera: near and far things are a little soft.
        let eye = mad(self.target, [s * flat, -c * flat, z], self.far);
        Camera { eye, target: self.target, wide: 0.30, lens: 0.0016 * self.far }
    }
    pub fn turn(&mut self, dx: f64, dy: f64) {
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.yaw -= dx;
        self.fitted = None;
        let dy = if self.band == Band::Air { 0.0 } else { dy };
        self.pitch = (self.pitch + dy).clamp(if self.world.bare { -1.5 } else { 0.03 }, 1.5);
        self.done = false;
    }
    pub fn zoom(&mut self, by: f64) {
        let r = self.size;
        self.fitted = None;
        self.far = (self.far * by).clamp(0.4 * r, 40.0 * r);
        self.done = false;
    }
    /// Look at this place from now on, from where the view comes now.
    pub fn aim(&mut self, at: V) {
        (self.target, self.fitted, self.done) = (at, None, false);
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
        let aside = add(mul(right, c.wide * (2.0 * x - 1.0)), mul(up, c.wide * tall * (1.0 - 2.0 * y)));
        if self.band == Band::Air {
            return (mad(c.eye, aside, self.far), into);
        }
        (c.eye, unit(add(into, aside)))
    }
    pub fn pick(&self, x: f64, y: f64) -> Option<Spot> {
        let (o, d) = self.ray(x, y);
        if let Some((body, at, _)) = self.behind(o, d) {
            return Some(Spot { body, at, room: false });
        }
        if let Some((body, at, _)) = point_at(&self.world, o, d, self.section) {
            return Some(Spot { body, at, room: self.world.bodies[body].blob.is_some() });
        }
        // Or the bench, as far as its heat is worked out.
        let at = mad(o, d, -o[2] / d[2]);
        (!self.world.bare && d[2] < 0.0 && self.heater.stone(&self.state, at).is_some()).then_some(Spot {
            body: self.world.bodies.len(),
            at: [at[0], at[1], 0.0],
            room: true,
        })
    }
    /// What stands in clear water or behind the glass that holds it, if the pointer shows that: the body, the place on it in
    /// its own directions, and in the room.
    fn behind(&self, o: V, d: V) -> Option<(usize, V, V)> {
        let clear = match self.band {
            Band::Light => self.eye.clear()[0],
            Band::Heat => self.eye.clear()[1],
            Band::Xray(_) | Band::Laser | Band::Air | Band::Stress => 0,
        };
        let through =
            |i: usize| clear >> (i + 1) & 1 == 1 && (self.world.bodies[i].blob.is_some() || self.fast[i]);
        let (first, ..) = point_at(&self.world, o, d, None).filter(|_| self.section.is_none())?;
        through(first).then(|| point_through(&self.world, o, d, through, |_, _, _| ())).flatten()
    }
    /// Lets a drop of ink fall where the pointer shows water: so many metres wide, with so many milligrams of dye in a litre.
    /// On the surface it stays there, and through the side of a glass it gets to the middle. `false` if there is no water.
    pub fn ink(&mut self, x: f64, y: f64, wide: f64, strength: f64) -> bool {
        let (o, d) = self.ray(x, y);
        let clear = self.eye.clear()[0];
        let through =
            |i: usize| clear >> (i + 1) & 1 == 1 && (self.world.bodies[i].blob.is_some() || self.fast[i]);
        let mut way = None;
        if self.section.is_some() {
            let first = point_at(&self.world, o, d, self.section);
            way = first.filter(|f| self.world.bodies[f.0].blob.is_some()).map(|(i, p, _)| (i, p, d));
        } else {
            point_through(&self.world, o, d, through, |i, p, d| way = way.or(Some((i, p, d))));
        }
        let Some((i, p, d)) = way.filter(|w| inked(self.world.bodies[w.0].part.material)) else {
            return false;
        };
        let Some(blob) = &self.world.bodies[i].blob else { return false };
        // How far it goes on in there.
        let h = blob.basin.step;
        let mut far = (1..400).map(|k| 0.5 * h * k as f64).find(|t| *t > h && !blob.holds(mad(p, d, *t)));
        for b in self.world.bodies.iter().filter(|b| b.blob.is_none() && !b.ghost) {
            if let Some(m) = b.part.solid.meet(b.pose.inner(p), b.pose.inner_way(d), 1e-5, false) {
                far = Some(far.unwrap_or(f64::MAX).min(m.t));
            }
        }
        let far = far.unwrap_or(200.0 * h);
        let r = (0.5 * wide).min(0.5 * far);
        let falls = self.section.is_none() && blob.slope(p)[2] > 0.7;
        let t = if falls || self.section.is_some() {
            r
        } else {
            let c = self.camera();
            let n = sub(c.target, c.eye);
            let n = unit([n[0], n[1], 1e-9]);
            dot(sub(mul(add(blob.low, blob.high), 0.5), p), n) / dot(d, n).max(1e-3)
        };
        self.drip(i, Drop { at: mad(p, d, t.clamp(r, (far - r).max(r))), wide, strength })
    }
    /// A drop of ink in this liquid, just where it says.
    pub fn drip(&mut self, body: usize, drop: Drop) -> bool {
        self.colour(&[body]);
        let Some(ink) = self.melts.iter_mut().find(|m| m.body == body).and_then(|m| m.ink.as_mut()) else {
            return false;
        };
        ink.drops.push(drop);
        ink.stir();
        self.done = false;
        true
    }
    /// A browser translates programs in the background, if it hears of them before they are needed.
    fn expect_ink(&self) {
        if !self.world.inks.is_empty() || self.world.bodies.iter().any(|b| b.part.dyed > 0.0) {
            self.open_ink();
        }
    }
    /// Somebody may put ink in something soon.
    pub fn open_ink(&self) {
        self.melting.ink(&self.gpu);
        self.eye.open_ink(&self.gpu);
    }
    /// Where the ink in a liquid is: the middle of every cube of it and the milligrams of dye there. Waits, so only for
    /// programs without a screen.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn dye(&self, body: usize) -> Vec<(V, f64)> {
        let Some(m) = self.melts.iter().find(|m| m.body == body) else { return vec![] };
        let (Some(ink), Some(blob)) = (&m.ink, &self.world.bodies[body].blob) else { return vec![] };
        let (buffer, cube) = ink.now();
        let Ok(all) = wait_for::<f32>(&self.gpu, buffer) else { return vec![] };
        let (n, r, b) = (ink.size(), ink.fine, &blob.basin);
        let spot = |c: usize| [c % n[0], c / n[0] % n[1], c / n[0] / n[1]];
        let home = |q: [usize; 3]| q[0] / r + b.n[0] * (q[1] / r + b.n[1] * (q[2] / r));
        let some = all.iter().enumerate().map(|(c, v)| (spot(c), *v));
        some.filter(|(q, _)| blob.phi[home(*q)] < 0.0 && blob.walls[home(*q)] <= 0.0)
            .map(|(q, v)| {
                let at = [0, 1, 2].map(|k| b.lo[k] + (q[k] as f64 + 0.5) * cube);
                // 1 mg/L is one gram in a cubic metre.
                (at, v as f64 * cube.powi(3) * 1e3)
            })
            .collect()
    }
    /// Mean light in every pixel of the last pictures: see [`Eye::light`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn light(&self) -> Result<Vec<[f32; 4]>, String> {
        self.eye.light(&self.gpu)
    }
    /// From now on there may be ink in these, if they are liquids.
    fn colour(&mut self, bodies: &[usize]) {
        let mut any = false;
        for m in self.melts.iter_mut().filter(|m| m.ink.is_none() && bodies.contains(&m.body)) {
            let b = &self.world.bodies[m.body];
            if let Some(blob) = &b.blob {
                m.ink = Some(Ink::new(&self.gpu, &m.flow, blob.basin.lo, b.part.dyed));
                any = true;
            }
        }
        if !any {
            return;
        }
        let sizes: Vec<_> = self.melts.iter().filter_map(|m| Some(m.ink.as_ref()?.size())).collect();
        let (atlas, high) = Atlas::fit(&self.gpu, &sizes);
        let mut layers = vec![[0.0; 2]; self.world.bodies.len()];
        for (m, high) in self.melts.iter_mut().filter(|m| m.ink.is_some()).zip(high) {
            let Some(ink) = &mut m.ink else { continue };
            ink.bind(&self.gpu, self.melting.ink(&self.gpu), &mut m.flow, &atlas, high);
            layers[m.body] = [1.0 + high as f32, ink.fine as f32];
        }
        self.eye.ink(atlas, layers);
        self.arrange();
    }
    /// Where a place on a body is in the room. What melts takes it along: it stays on the surface.
    pub fn place(&self, s: Spot) -> V {
        let Some(b) = self.world.bodies.get(s.body) else { return s.at };
        let Some(blob) = &b.blob else { return b.pose.outer(s.at) };
        let mut p = if s.room { s.at } else { self.before[s.body].map_or(s.at, |q| q.outer(s.at)) };
        for _ in 0..4 {
            let away = blob.away(p);
            // A place inside stays inside.
            if away > 0.0 {
                p = mad(p, blob.slope(p), -away);
            }
        }
        p
    }
    /// Where a place on a body is in the picture now, and whether nothing stands before it.
    pub fn find(&self, s: Spot) -> Option<(f64, f64, bool)> {
        let p = self.place(s);
        let c = self.camera();
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let up = cross(right, into);
        let q = sub(p, c.eye);
        let z = dot(q, into);
        let tall = self.window[1] as f64 / self.window[0].max(1) as f64;
        let level = self.band == Band::Air;
        let (from, way, far) = if level { (mad(p, into, -z), into, z) } else { (c.eye, unit(q), len(q)) };
        let free = point_at(&self.world, from, way, self.section).is_none_or(|h| h.2 > far * 0.998);
        (z > 0.0).then(|| {
            let z = self.depth(z);
            (0.5 + 0.5 * dot(q, right) / z / c.wide, 0.5 - 0.5 * dot(q, up) / z / c.wide / tall, free)
        })
    }
    pub fn kelvin(&self, s: Spot) -> f64 {
        if s.body == self.world.bodies.len() {
            return self.heater.stone(&self.state, s.at).unwrap_or(self.world.room);
        }
        let b = &self.world.bodies[s.body];
        let at = if b.blob.is_some() { self.place(s) } else { s.at };
        self.heater
            .read(&self.state, s.body, at)
            .map_or(if b.blob.is_some() { self.now[s.body].mean } else { b.kelvin }, |r| r[0])
    }
    /// Nanometres of its own oxide on a body at a place.
    pub fn oxide(&self, s: Spot) -> f64 {
        let Some(b) = self.world.bodies.get(s.body) else { return 0.0 };
        let at = if b.blob.is_some() { self.place(s) } else { s.at };
        self.heater.read(&self.state, s.body, at).map_or(b.part.film(), |r| r[1])
    }
    /// Flux density at a place in tesla, if there are magnets and the place is on none and not on iron, where it would jump.
    pub fn tesla(&self, s: Spot) -> Option<f64> {
        let field = self.motion.field.as_ref()?;
        if field.strength(s.body).is_some() || field.filled(s.body).is_some() {
            return None;
        }
        let poses: Vec<Pose> = self.world.bodies.iter().map(|b| b.pose).collect();
        Some(len(field.at(self.place(s), &poses)))
    }
    /// What a heat camera that takes everything for black would say about a place, seen straight on.
    pub fn apparent(&self, s: Spot) -> f64 {
        let t = self.kelvin(s);
        // The bench is black to it.
        let Some(b) = self.world.bodies.get(s.body) else { return t };
        let nm = self.oxide(s);
        let e = if nm > 0.0 {
            b.part.material.emittance_under(nm, 10.0, t)
        } else {
            b.part.face().emittance(10.0, t, if b.part.skin.is_some() { 1.0 } else { thick(b) })
        };
        let got = e * heat_radiance(t) + (1.0 - e) * heat_radiance(self.world.room);
        let (mut lo, mut hi) = (100.0, 5000.0);
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if heat_radiance(mid) < got { lo = mid } else { hi = mid }
        }
        lo
    }
    /// Share of a black body's heat that it sends out at this temperature.
    pub fn glows(&self, s: Spot, kelvin: f64) -> f64 {
        let Some(b) = self.world.bodies.get(s.body) else { return 1.0 };
        let nm = self.oxide(s);
        if nm > 0.0 {
            return b.part.material.total_emittance_under(nm, kelvin, kelvin);
        }
        b.part.face().total_emittance(kelvin, kelvin, if b.part.skin.is_some() { 1.0 } else { thick(b) })
    }
    /// Heat on one spot from now on, or no more.
    pub fn heat(&mut self, spot: Option<Spot>, watts: f64) {
        self.torch = spot.map(|s| {
            let wide =
                self.world.bodies.get(s.body).map_or(0.05, |b| len(sub(b.part.solid.hi, b.part.solid.lo)));
            let at = if s.room || s.body >= self.before.len() || self.before[s.body].is_none() {
                s.at
            } else {
                self.place(s)
            };
            Torch { body: s.body, at, wide: (0.12 * wide).clamp(0.0004, 0.008), watts, flame: FLAME }
        });
        self.heater.point(self.torch);
        self.warm |= self.heats();
        self.done = false;
    }
    /// Take hold of what is there. `false` if there is nothing. While time runs a hand carries it, just above whatever is
    /// under it; while time stands still it is moved to where it starts from.
    pub fn grab(&mut self, x: f64, y: f64) -> bool {
        let (o, d) = self.ray(x, y);
        let seen = self.behind(o, d);
        let Some((i, at, p)) = seen
            .or_else(|| point_at(&self.world, o, d, self.section).map(|(i, at, t)| (i, at, mad(o, d, t))))
        else {
            return false;
        };
        // A puddle cannot be carried, nor what it lies in.
        if self.world.bodies[i].blob.is_some() || self.fast[i] {
            return false;
        }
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
            // Under water it is not where it seems to be. From there it follows the pointer.
            let off = if seen.is_some() && d[2] < -0.02 {
                sub(p, mad(o, d, (p[2] - o[2]) / d[2]))
            } else {
                [0.0; 3]
            };
            self.carry =
                Some(Carry { pull: Pull { body: i, at, to: p }, level: p[2], off, lift: 0.0, x, y, load });
        } else {
            self.grip = Some((i, sub(self.world.bodies[i].pose.at, p), p[2]));
            self.spun = 0.0;
        }
        true
    }
    /// Lift what a hand holds by this many metres, or let it down. What only slides along the bench is turned instead, a
    /// degree for a millimetre.
    pub fn lift(&mut self, by: f64) -> bool {
        if let Some(c) = &mut self.carry {
            c.lift = (c.lift + by).clamp(0.0, 1.0);
            return true;
        }
        let Some((i, ..)) = self.grip else { return false };
        let old = self.world.bodies[i].pose;
        let by = (1e3 * by).to_radians();
        self.world.bodies[i].pose = old.turned([0.0, 0.0, 1.0], by);
        if (0..self.world.bodies.len()).any(|j| j != i && touching(&self.world, i, j)) {
            self.world.bodies[i].pose = old;
        } else {
            self.spun += by;
            self.moved = true;
            self.motion.place(i, &self.world.bodies[i].pose);
            self.arrange();
        }
        true
    }
    /// How far what was held last has been turned, in degrees.
    pub fn spun(&self) -> f64 {
        self.spun.to_degrees()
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
        let p = add(mad(o, d, over.clamp(0.0, 3.0 * self.far)), c.off);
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
    /// Knock on what is there with a light hammer.
    pub fn rap(&mut self, x: f64, y: f64) -> Option<usize> {
        let s = self.pick(x, y).filter(|s| s.body < self.world.bodies.len() && !s.room)?;
        self.motion.rap(s.body, s.at);
        self.done = false;
        Some(s.body)
    }
    pub fn tap(&mut self, body: usize) {
        self.motion.tap(body);
        self.done = false;
    }
    /// What there is to tell to somebody who listens where the eye is, since the last time.
    pub fn news(&mut self) -> News {
        let c = self.camera();
        let right = unit(cross(sub(c.target, c.eye), [0.0, 0.0, 1.0]));
        let speed = if self.running { self.speed } else { 0.0 };
        let now = &self.now;
        News::of(&self.world, &mut self.motion, c.eye, right, speed, |i| [now[i].mean, now[i].liquid])
    }
    pub fn motion(&self) -> &Motion {
        &self.motion
    }
    /// Into how many parts a picture falls now, of which one gets new samples.
    pub fn parts(&self) -> u32 {
        self.eye.parts()
    }
    pub fn stage(&self) -> (f64, u32, f32, f32) {
        (self.shares(), self.samples, self.eye.held(), self.eye.exposure)
    }
    pub fn boxes(&self) -> usize {
        self.heater.boxes()
    }
    pub fn section(&self) -> Option<Section> {
        self.section
    }

    /// What came back from the card about temperatures.
    fn listen(&mut self) {
        let Some(state) = self.fetch.take::<[f32; 4]>() else { return };
        self.asks[1] = self.asks[0];
        let passed = (self.shown - self.looked).max(1e-3);
        // How fast the colours of oxide change, as a share of the light per second: some 12 nm make a new one, until the
        // film is too thick for light to cross it twice.
        // Where boxes have changed, nothing can be said.
        let before = if state.len() == self.state.len() { &self.state[..] } else { &[] };
        let thicker = state
            .iter()
            .zip(before)
            .filter(|(_, was)| was[2] < 500.0)
            .map(|(s, was)| (s[2] - was[2]).abs())
            .fold(0.0, f32::max);
        self.tint = thicker.min(500.0) as f64 / 12.0 / passed;
        self.state = state;
        let world = self.sent - self.seen;
        self.looked = self.shown;
        self.seen = self.sent;
        let (mut light, mut turned) = (0.0, 0.0);
        let touch = self.passed();
        let before = self.now.clone();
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
            let (mut all, mut bare) = (0.0, 0.0);
            let torch = self.torch.as_ref().filter(|t| t.body == i).map(|t| (t, f.grid.lit(t)));
            for (at, (c, s)) in f.grid.boxes.iter().zip(&self.state[f.first as usize..]).enumerate() {
                // What flows may have left a box since its form was heard of.
                if c.fill <= 0.0 || s[0] <= 0.0 {
                    continue;
                }
                let t = s[0] as f64;
                n.least = n.least.min(t);
                n.most = n.most.max(t);
                n.mean += c.fill * t;
                if c.bare > 0.0 {
                    let nm = s[2] as f64;
                    let way = 0.5 * c.fill * f.grid.volume() / c.bare;
                    let loss = |t: f64| f.law.loss_under(nm, t);
                    let (t, part) = match &torch {
                        Some((torch, lit)) if lit[at] > LIT => {
                            (f.law.under(loss, |t| lit[at] * torch.fading(t), t, way), c.bare)
                        }
                        _ => (t, c.bare * f.law.cooler(loss, t, way)),
                    };
                    let [all, glow, air] = [loss(t), f.law.glow_under(nm, t), f.law.warmth(t)];
                    n.gives[0] += part * glow;
                    n.gives[1] += part * air;
                    n.gives[3] += part * (all - glow - air);
                    n.glow += c.bare * (-14_388.0 / 0.6 / t).exp();
                    n.shine += c.bare * f.law.takes_under(nm, t, 290.0);
                    bare += c.bare;
                }
                // Within a melting box the thermometer stands still; count those above.
                n.liquid += c.fill * f64::from(t > melt + 0.5);
                n.soft += if b.part.grows().is_none() { c.fill * s[3] as f64 } else { 0.0 };
                all += c.fill;
            }
            if all <= 0.0 {
                continue;
            }
            n.basks = self.sunny[i] as f64;
            n.gives[0] -= self.taken[i];
            n.gives[1] -= touch[i][0];
            n.gives[1] += self.air.as_ref().map_or(0.0, |a| a.takes[i]);
            n.gives[2] = touch[i][1];
            n.gives[3] -= touch[i][2];
            n.mean /= all;
            n.liquid /= all;
            n.soft /= all;
            n.shine = if bare > 0.0 { n.shine / bare } else { 1.0 };
            // What flows says itself how much of it is molten, border and all.
            if let Some(m) = self.melts.iter().find(|m| m.body == i && m.told != Told::default()) {
                n.liquid = m.told.molten;
            }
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
        // Against sunlight nobody sees it: as a share of what looks white now.
        let bright = |k: f64| 1e-3 * self.eye.exposure as f64 * colour(|m| planck(m, k))[1];
        let sees = before.iter().zip(&self.now).map(|(was, n)| (bright(n.most) - bright(was.most)).abs());
        self.flicker = self.flicker.min(sees.fold(0.0, f64::max) / passed);
        // The blade and the scale follow slowly, so that greys and colours keep their meaning.
        self.eye.keen += (self.keen() - self.eye.keen) * (1.0 - (-2.0 * passed).exp());
        let ends = self.colours();
        let wide = ends[1] - ends[0];
        for ((end, to), out) in self.scale.iter_mut().zip(ends).zip([-1.0, 1.0]) {
            // What gets too hot for it cannot wait. Becoming finer can, or everything would change colour at once.
            let haste = if (to - *end) * out > 0.0 { 1.5 } else { 0.4 };
            *end += (to - *end) * (1.0 - (-haste * passed).exp());
            if (to - *end).abs() > 0.01 * wide {
                self.done = false;
            }
        }
    }
    /// For every body the watts that the air would take from where something covers it, those that pass over to what lies close
    /// by, and those that vapour would take from where something covers it.
    fn passed(&self) -> Vec<[f64; 3]> {
        let find = |c: u32| self.heater.whose(c).expect("a box of some body");
        let law = |i: usize| &self.heater.fields[i].as_ref().expect("a body with boxes").law;
        let mut out = vec![[0.0; 3]; self.heater.fields.len()];
        for t in &self.shared.ties {
            let at = t.boxes.map(find);
            let k = t.boxes.map(|c| self.state[c as usize][0] as f64);
            if k[0] <= 0.0 || k[1] <= 0.0 {
                continue;
            }
            let q = conductance(t, k, [law(at[0]).conducts(k[0]), law(at[1]).conducts(k[1])]) * (k[0] - k[1]);
            out[at[0]][1] += q;
            out[at[1]][1] -= q;
        }
        for c in self.shared.covers.iter().filter(|c| self.state[c.cell as usize][0] > 0.0) {
            let i = find(c.cell);
            let f = self.heater.fields[i].as_ref().expect("a body with boxes");
            let b = &f.grid.boxes[(c.cell - f.first) as usize];
            if b.bare <= 0.0 {
                continue;
            }
            let [t, _, nm, _] = self.state[c.cell as usize].map(f64::from);
            let way = 0.5 * b.fill * f.grid.volume() / b.bare;
            let part = (c.air + c.all).min(b.bare) * f.law.cooler(|t| f.law.loss_under(nm, t), t, way);
            let warmth = f.law.warmth(t);
            out[i][0] += part * warmth;
            out[i][2] += part * (f.law.air(t) - warmth);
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
        if self.shown < self.shares {
            return;
        }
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
        // By a fixed beat every computer has to find the same, however long it takes.
        let (beat, took) = (self.beat.is_some(), || began.elapsed().as_secs_f64());
        if self.watch.update(&all, &rests, &pushes, || beat || took() < 1e-3 * CLOSE) {
            self.shared = self.watch.all();
            self.heater.tie(&self.gpu, &self.shared, self.world.room);
        }
        // One body can take longer than that: something that bobs in water has it on all sides. Then not in every picture.
        let took = took();
        let wait = if took > 2e-3 * CLOSE && !beat { (6.0 * took).min(LATELY) } else { 0.0 };
        self.shares = self.shown + wait;
    }
    /// Whatever has begun to melt loses its formula and becomes a form on a grid, which can flow.
    fn soften(&mut self) {
        let mut new: Vec<usize> = (0..self.now.len())
            .filter(|i| self.now[*i].liquid > 0.0 && !self.stiff[*i] && self.before[*i].is_none())
            .collect();
        if new.is_empty() {
            return;
        }
        // First what was liquid from the start: something else may lie in it.
        new.sort_by_key(|i| {
            let b = &self.world.bodies[*i];
            b.part.material.melts().is_none_or(|t| b.kelvin <= t)
        });
        // The more may melt at the same time, the coarser each has to be.
        let all = self.stiff.iter().filter(|s| !**s).count().max(1);
        let fine = (6600.0 / all as f64).clamp(1700.0, 4100.0);
        let mut poured = vec![];
        for i in new {
            let b = &self.world.bodies[i];
            let m = b.part.material;
            // What lies in a liquid never becomes one of its own: see `thaw`.
            let wet = self.motion.bath(i).is_some();
            let Some(basin) = m
                .liquid(m.melts().unwrap_or(0.0))
                .filter(|_| !wet)
                .and_then(|liquid| Basin::around(&self.world, b, &liquid, fine))
            else {
                self.stiff[i] = true;
                continue;
            };
            let mut still = basin.holders(&self.world, i);
            let blob = Blob::cast(&self.world, i, basin);
            self.world.bodies[i].speed = self.motion.speed(i).0;
            self.young = 0;
            let mut melt = Melt::new(&self.gpu, &self.melting, &self.world, &mut self.heater, i, &blob);
            let swims: Vec<usize> = (0..self.now.len()).filter(|j| basin.swims(&self.world, i, *j)).collect();
            if !swims.is_empty() {
                melt.wades(&self.gpu, &self.melting, &self.world, swims, &basin, &blob.walls);
                let b = &self.world.bodies[i];
                let [volume, _] = b.part.solid.size();
                if let Some(bath) = m
                    .liquid(b.kelvin)
                    .and_then(|l| basin.bath(&self.world, i, l, volume * m.density / l.density))
                {
                    self.motion.pour(&self.world, bath);
                }
            }
            let b = &mut self.world.bodies[i];
            self.before[i] = Some(b.pose);
            if let Some(t) = self.torch.as_mut().filter(|t| t.body == i) {
                t.at = b.pose.outer(t.at);
            }
            b.part.solid = Solid::around(blob.low, blob.high, b.part.solid.size());
            b.pose = Pose::default();
            b.blob = Some(Arc::new(blob));
            // What was a liquid from the start never carried anything.
            self.motion.melt(i, &b.part.solid, b.ghost);
            for j in &still {
                self.fast[*j] = true;
                self.motion.fasten(*j);
            }
            still.push(i);
            if self.grip.is_some_and(|g| still.contains(&g.0))
                || self.carry.as_ref().is_some_and(|c| still.contains(&c.pull.body))
            {
                (self.grip, self.carry) = (None, None);
                self.motion.hold(None);
            }
            poured.push(i);
            self.melts.push(melt);
        }
        if poured.is_empty() {
            return;
        }
        self.melts.sort_by_key(|m| m.body);
        let sizes: Vec<_> = self.melts.iter().map(|m| m.flow.pool.n).collect();
        let (atlas, high) = Atlas::fit(&self.gpu, &sizes);
        self.heater.atlas = atlas;
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        for (m, high) in self.melts.iter_mut().zip(high) {
            m.bind(&self.gpu, &self.melting, &self.heater, high);
            if poured.contains(&m.body) {
                m.pour(&self.melting, &mut e);
            } else {
                m.run(&self.gpu, &self.melting, &mut e, 0, false, None);
            }
        }
        // How warm the new boxes are.
        self.heater.run(&self.gpu, &mut e, 0.0);
        self.gpu.queue.submit([e.finish()]);
        self.fetch = Fetch::new(&self.gpu, self.heater.state.size());
        self.heard = Fetch::new(&self.gpu, self.heater.extra.size());
        self.state.clear();
        (self.watch, self.shared) = (Watch::default(), Shared::default());
        self.heater.tie(&self.gpu, &self.shared, self.world.room);
        self.heater.point(self.torch);
        self.glow.renew(&self.gpu, &self.world, &self.heater, &self.eye);
        self.arrange();
        // Whatever is dyed, or has ink in it from the start, or something in it that will give some off.
        let bodies = &self.world.bodies;
        let drops = |i: usize| {
            let blob = bodies[i].blob.as_ref().filter(|_| poured.contains(&i));
            self.world.inks.iter().filter(move |d| blob.is_some_and(|b| b.holds(d.at)))
        };
        let want: Vec<(usize, Vec<Drop>)> = self
            .melts
            .iter()
            .filter(|m| inked(bodies[m.body].part.material))
            .filter(|m| {
                m.swims.iter().chain([&m.body]).any(|j| bodies[*j].part.dyed > 0.0)
                    || drops(m.body).count() > 0
            })
            .map(|m| (m.body, drops(m.body).copied().collect()))
            .collect();
        self.colour(&want.iter().map(|w| w.0).collect::<Vec<_>>());
        for (i, drops) in want.into_iter().filter(|w| !w.1.is_empty()) {
            drops.into_iter().for_each(|d| {
                self.drip(i, d);
            });
        }
        self.moved = true;
    }
    /// How much of a body there is still, and of something that melts away in its own liquid how much less that is than at the
    /// start.
    pub fn left(&self, body: usize) -> f64 {
        self.thaws[body]
            .as_ref()
            .map_or(1.0, |t| if self.world.bodies[body].ghost { 0.0 } else { t.shape.left / t.shape.first })
    }
    /// What melts in its own liquid becomes smaller, and the liquid becomes more.
    fn thaw(&mut self) {
        /// Share of it that melts before it gets another form: nobody sees it jump.
        const PART: f64 = 0.012;
        /// Less than so many of the cubes of the liquid has no form that the liquid could know.
        const LAST: f64 = 4.0;
        if self.state.is_empty() || !self.warm {
            return;
        }
        let mut next: Option<(f64, usize, usize, Vec<f64>)> = None;
        for (i, b) in self.world.bodies.iter().enumerate() {
            let Some(f) = self.heater.fields[i].as_ref().filter(|_| b.blob.is_none() && !b.ghost) else {
                continue;
            };
            let old = self.thaws[i].as_ref();
            let into = old.map(|t| t.into).or_else(|| {
                let bath = self.motion.bath(i)?.body;
                thaws(b, self.world.bodies.get(bath)?.part.material).then_some(bath)
            });
            let Some(into) = into.filter(|_| old.is_none_or(|t| self.asks[1] > t.asks)) else { continue };
            let state = &self.state[f.first as usize..][..f.grid.boxes.len()];
            let (mut sum, mut all) = (0.0, 0.0);
            for (c, s) in f.grid.boxes.iter().zip(state) {
                (sum, all) = (sum + c.fill * s[3] as f64, all + c.fill);
            }
            let share = sum / all.max(1e-30);
            if share > PART && next.as_ref().is_none_or(|n| n.0 < share) {
                next = Some((share, i, into, state.iter().map(|s| s[3] as f64).collect()));
            }
        }
        let Some((share, i, into, molten)) = next else { return };
        if self.thaws[i].is_none() {
            let b = &self.world.bodies[i];
            let (shape, edge) = (Thaw::new(&b.part.solid), b.part.edge);
            self.stiff[i] = true;
            self.thaws[i] = Some(Thawing {
                shape,
                into,
                edge,
                asks: 0,
                owes: 0.0,
                creeps: 0.0,
                shown: 0,
                dye: 0.0,
                drips: 0.0,
                due: 0.0,
                since: self.time - 1.0,
            });
        }
        let Some(t) = &mut self.thaws[i] else { return };
        t.asks = self.asks[0];
        let cube = self.melts.iter().find(|m| m.body == into).map_or(0.0, |m| m.flow.pool.step.powi(3));
        if t.shape.left * (1.0 - share) < LAST * cube {
            return self.dissolve(i, &molten);
        }
        let b = &mut self.world.bodies[i];
        let m = b.part.material;
        let (Some([start, latent]), Some(f)) = (m.fusion(), &self.heater.fields[i]) else { return };
        t.shape.melt(&f.grid, &molten, t.shape.left * (1.0 - share));
        b.part.edge = t.shape.edge(t.edge);
        b.part.solid = t.shape.solid();
        b.worn += 1;
        let kilograms = self.heater.thaw(&self.gpu, &self.thawing, i, b, &molten);
        // Nobody sees this one step, so the picture goes on. It only remembers no longer than it takes for an edge to get
        // blurred by a few points: by a quarter of the way, then.
        t.creeps = 0.25 * kilograms / m.density / b.part.solid.size()[1] / t.shown.max(4) as f64;
        t.shown = 0;
        // Its dye goes into the liquid bit by bit until the next time.
        t.dye += b.part.dyed * 1e3 * kilograms / m.density;
        t.drips = t.dye / (self.time - t.since).max(0.05);
        t.since = self.time;
        // It takes room in the liquid, as warm as that is on average; what it is colder comes from what touches it.
        let (mean, of) = (self.now[into].mean, self.world.bodies[into].part.material);
        let owes = t.owes + kilograms * (of.enthalpy(mean).unwrap_or(0.0) - start - latent);
        let owes = self.chill(into, i, owes);
        let t = self.thaws[i].as_mut().expect("made above");
        t.owes = owes;
        self.motion.reshape(i, &self.world.bodies[i].part.solid);
        self.gain(into, kilograms);
        self.shares = 0.0;
        self.glow.renew(&self.gpu, &self.world, &self.heater, &self.eye);
        self.arrange();
    }
    /// The last bit of something that melts away in its own liquid is gone.
    fn dissolve(&mut self, body: usize, molten: &[f64]) {
        let (Some(t), Some(f)) = (&self.thaws[body], &self.heater.fields[body]) else { return };
        let (into, b) = (t.into, &self.world.bodies[body]);
        let Some([start, latent]) = b.part.material.fusion() else { return };
        let kg = |fill: f64| fill * f.grid.volume() * f.law.density;
        let mut sums = [0.0; 2];
        for (c, part) in f.grid.boxes.iter().zip(molten) {
            sums = [sums[0] + kg(c.fill), sums[1] + kg(c.fill) * (start + latent * part)];
        }
        let (mean, of) = (self.now[into].mean, self.world.bodies[into].part.material);
        let owes = t.owes + sums[0] * of.enthalpy(mean).unwrap_or(0.0) - sums[1];
        let owes = self.chill(into, body, owes);
        self.chill_all(into, owes);
        self.heater.forget(body);
        let dye = self.thaws[body].as_mut().map_or(0.0, |t| std::mem::take(&mut t.dye));
        let b = &mut self.world.bodies[body];
        let dye = dye + b.part.dyed * 1e3 * sums[0] / b.part.material.density;
        if let Some(m) = self.melts.iter_mut().find(|m| m.body == into)
            && let Some(ink) = m.ink.as_mut().filter(|_| dye > 0.0)
        {
            let wide = 3.0 * m.flow.pool.step;
            let strength = -1e-3 * dye / (std::f64::consts::PI / 6.0 * wide.powi(3));
            ink.drops.push(Drop { at: b.pose.at, wide, strength });
            ink.stir();
        }
        (b.ghost, b.worn) = (true, b.worn + 1);
        b.part.solid = Solid::ball(1e-6);
        self.now[body] = Now { least: mean, most: mean, mean, liquid: 1.0, ..Default::default() };
        self.drift[body] = 0.0;
        if self.grip.is_some_and(|g| g.0 == body) || self.carry.as_ref().is_some_and(|c| c.pull.body == body)
        {
            (self.grip, self.carry) = (None, None);
        }
        if self.torch.is_some_and(|t| t.body == body) {
            self.torch = None;
            self.heater.point(None);
        }
        self.motion.vanish(body);
        self.gain(into, sums[0]);
        (self.watch, self.shared) = (Watch::default(), Shared::default());
        self.heater.tie(&self.gpu, &self.shared, self.world.room);
        self.shares = 0.0;
        self.glow.renew(&self.gpu, &self.world, &self.heater, &self.eye);
        self.arrange();
        self.moved = true;
    }
    /// All of a liquid loses so many joules, evenly.
    fn chill_all(&self, body: usize, joules: f64) {
        let Some(f) = &self.heater.fields[body] else { return };
        let full: f64 = f.grid.boxes.iter().map(|c| c.fill).sum();
        let less = joules / (full * f.grid.volume() * f.law.density).max(1e-30);
        let mut hands = Hands::default();
        for (c, _) in f.grid.boxes.iter().enumerate().filter(|c| c.1.fill > 0.0) {
            let c = f.first + c as u32;
            hands.on(c, [(c, 1.0)], -less);
        }
        self.heater.hand(&self.gpu, &self.thawing, &hands);
    }
    /// So much of its own liquid has come into one that things melt away in.
    fn gain(&mut self, body: usize, kilograms: f64) {
        let b = &mut self.world.bodies[body];
        let of = b.part.material;
        let [volume, area] = b.part.solid.size();
        b.part.solid =
            Solid::around(b.part.solid.lo, b.part.solid.hi, [volume + kilograms / of.density, area]);
        let density = of.liquid(self.now[body].mean).map_or(of.density, |l| l.density);
        self.motion.gain(body, kilograms / density);
        if let Some(m) = self.melts.iter_mut().find(|m| m.body == body) {
            m.gain(&self.gpu, kilograms);
            m.reform(&self.gpu, &self.world);
        }
    }
    /// The liquid `body` loses so many joules where it touches `cold`, more where it is warmer and nowhere more than half of
    /// what it is above its freezing point. Says how many joules are left over.
    fn chill(&self, body: usize, cold: usize, joules: f64) -> f64 {
        let (Some(f), Some(o)) = (&self.heater.fields[body], &self.heater.fields[cold]) else {
            return joules;
        };
        let of = f.material;
        let Some(ends) = of.fusion().map(|f| f[0] + f[1]) else { return joules };
        let has = |f: &Field, c: u32| {
            (c >= f.first).then(|| (c - f.first) as usize).filter(|c| *c < f.grid.boxes.len())
        };
        let mut near: std::collections::BTreeMap<u32, f64> = Default::default();
        for t in &self.shared.ties {
            for (a, b) in [(0, 1), (1, 0)] {
                if has(f, t.boxes[a]).is_some() && has(o, t.boxes[b]).is_some() {
                    *near.entry(t.boxes[a]).or_default() += t.area;
                }
            }
        }
        // Of each its kilograms, how much warmer it is in J/kg, and what touches it.
        let all: Vec<(u32, [f64; 3])> = near
            .into_iter()
            .filter_map(|(c, area)| {
                let kg = f.law.density * f.grid.volume() * f.grid.boxes[has(f, c)?].fill;
                let warm = of.enthalpy(self.state[c as usize][0] as f64)? - ends;
                (kg > 0.0 && warm > 0.0).then_some((c, [kg, warm, area]))
            })
            .collect();
        let takes = |k: f64, [kg, warm, area]: [f64; 3]| (k * area * warm / kg).min(0.5 * warm);
        let sum = |k: f64| all.iter().map(|(_, a)| a[0] * takes(k, *a)).sum::<f64>();
        let most: f64 = all.iter().map(|(_, a)| 0.5 * a[0] * a[1]).sum();
        if joules <= 0.0 || most <= 0.0 {
            return joules;
        }
        let want = joules.min(0.999 * most);
        let (mut low, mut high) = (0.0, 1e-3);
        while sum(high) < want {
            high *= 4.0;
        }
        for _ in 0..40 {
            let k = 0.5 * (low + high);
            *if sum(k) < want { &mut low } else { &mut high } = k;
        }
        let mut hands = Hands::default();
        for (c, a) in &all {
            let share = takes(high, *a) / a[1];
            hands.on(*c, [(*c, 1.0 - share)], share * ends);
        }
        self.heater.hand(&self.gpu, &self.thawing, &hands);
        joules - want
    }
    /// How thick the film is that stays under what is still solid of a melt, if that lies on something warmer: too thin for
    /// the cubes to know of it. How fast the solid sinks, and which share of its speed the film takes in a second.
    fn film(&self, m: &Melt) -> Option<[f64; 3]> {
        let b = &self.world.bodies[m.body];
        let (blob, of) = (b.blob.as_ref()?, b.part.material);
        let (melts, _) = (of.melts()?, of.wets()?);
        let f = self.heater.fields[m.body].as_ref()?;
        let state = self.state.get(f.first as usize..)?;
        let (n, h) = (blob.basin.n, blob.basin.step);
        let layer = n[0] * n[1];
        let full = |c: usize| {
            if blob.walls[c] > 0.0 { 0.0 } else { (0.5 - blob.phi[c] as f64).clamp(0.0, 1.0) }
        };
        let solid = |c: usize| full(c) > 0.0 && state[c][0] > 0.0 && state[c][3] < 0.5;
        let ground = |c: usize| {
            blob.walls[c] <= 0.0 && if c < layer { blob.basin.floor } else { blob.walls[c - layer] > 0.0 }
        };
        let column = |i: usize| (0..n[2]).map(move |k| i + k * layer);
        let stands: Vec<bool> = (0..layer).map(|i| column(i).any(solid)).collect();
        // What is solid, where it lies, and how high the liquid stands around it, which carries a part of it.
        let ice: f64 = (0..n[2] * layer).filter(|c| solid(*c)).map(full).sum();
        // It lies on up to two layers of cubes that have melted already.
        let foot =
            (0..(n[2] - 2) * layer).filter(|c| ground(*c) && (0..3).any(|k| solid(*c + k * layer))).count();
        let shore: Vec<f64> = (0..layer)
            .filter(|i| !stands[*i])
            .filter(|i| {
                let (x, y) = (i % n[0], i / n[0]);
                x > 0 && stands[i - 1]
                    || x + 1 < n[0] && stands[i + 1]
                    || y > 0 && stands[i - n[0]]
                    || y + 1 < n[1] && stands[i + n[0]]
            })
            .map(|i| column(i).map(full).sum())
            .collect();
        let level = shore.iter().sum::<f64>() / shore.len().max(1) as f64;
        let (mut hot, mut all) = (0.0, 0.0);
        for t in &self.shared.ties {
            let own = |c: u32| c >= f.first && ((c - f.first) as usize) < n[2] * layer;
            let Some(i) = (0..2).find(|i| own(t.boxes[*i])) else { continue };
            let kelvin = self.state[t.boxes[1 - i] as usize][0] as f64;
            if kelvin > 0.0 && ground((t.boxes[i] - f.first) as usize) {
                (hot, all) = (hot + t.area * kelvin, all + t.area);
            }
        }
        let liquid = of.liquid(melts)?.density;
        let (area, mass) = (foot as f64 * h * h, of.density * ice * h.powi(3));
        let lifts = self.world.gravity * liquid * area;
        let film = squeezed(
            of,
            area,
            self.world.gravity * mass - lifts * level * h,
            lifts,
            hot / all.max(1e-12) - melts,
        )?;
        // Once it floats as high as one cube, the cubes know all about it.
        (film[0] < h).then(|| [film[0], film[1], film[2] / mass])
    }
    /// What the card says about the form of all melts.
    fn reform(&mut self) {
        let mut any = false;
        let films: Vec<Option<[f64; 3]>> = self.melts.iter().map(|m| self.film(m)).collect();
        for (m, film) in self.melts.iter_mut().zip(films) {
            m.hear();
            let Some(phi) = m.surface.take::<f32>() else { continue };
            let i = m.body;
            let things: Vec<Body> = m.swims.iter().map(|j| self.world.bodies[*j].clone()).collect();
            let b = &mut self.world.bodies[i];
            let Some(blob) = b.blob.as_mut().map(Arc::make_mut) else { continue };
            if !things.is_empty() {
                blob.mind(&things.iter().collect::<Vec<_>>());
            }
            m.settle(&phi, &blob.walls);
            blob.renew(phi);
            blob.film = film.map_or(0.0, |f| f[0]);
            m.lies(&self.gpu, film.is_some());
            (m.sinks, m.drags) = film.map_or((0.0, 0.0), |f| (f[1], f[2]));
            let size = b.part.solid.size();
            if let Some(f) = self.heater.fields[i].as_mut() {
                f.grid = blob.grid(size[0] * b.part.material.density, b.part.material.density);
            }
            let old = [b.part.solid.lo, b.part.solid.hi];
            b.part.solid = Solid::around(blob.low, blob.high, size);
            // Others stand on it as long as more than half is solid.
            let ghost = m.told.molten > 0.5;
            let far = len(sub(old[0], blob.low)).max(len(sub(old[1], blob.high)));
            if far > 0.4 * blob.basin.step || ghost != b.ghost {
                b.ghost = ghost;
                self.motion.melt(i, &b.part.solid, ghost);
            }
            let kelvin = self.now[i].mean;
            if let Some(l) = b.part.material.liquid(kelvin) {
                m.flow.change(&self.gpu, l);
            }
            any = true;
        }
        if !any {
            return;
        }
        if let Some(mut t) = self.torch {
            if self.before.get(t.body).is_some_and(Option::is_some) {
                t.at = self.place(Spot { body: t.body, at: t.at, room: true });
                self.torch = Some(t);
            }
            self.heater.point(self.torch);
        }
        self.glow.renew(&self.gpu, &self.world, &self.heater, &self.eye);
        self.arrange();
    }
    /// Whether a melt is worth following: something in it is liquid, and has not come to rest or may melt or freeze.
    fn flowing(&self, m: &Melt) -> bool {
        let (melts, now) =
            (self.world.bodies[m.body].part.material.melts().unwrap_or(f64::MAX), &self.now[m.body]);
        let changes =
            m.told.molten < 0.9999 || now.least < melts + if m.swims.is_empty() { 2.0 } else { 0.0 };
        (now.most > melts + 0.5 || m.told.molten > 0.0 || m.told == Told::default())
            && (m.still < 1.0 || m.due > 0.0 || self.warm && changes)
    }
    /// Whether something moves in a melt, or so close above it that it may be there in the next picture.
    fn dips(&self, m: &Melt) -> bool {
        let Some(blob) = &self.world.bodies[m.body].blob else { return false };
        m.swims.iter().any(|j| {
            let close = 5.0 * blob.basin.step + 0.1 * len(self.motion.speed(*j).0);
            !self.motion.rests(*j) && blob.basin.near(&self.world.bodies[*j], close)
        })
    }
    /// How fast the fastest of them may get within so many seconds, in m/s.
    fn hurry(&self, m: &Melt, seconds: f64) -> f64 {
        let moves = m.swims.iter().filter(|j| !self.motion.rests(**j));
        moves.map(|j| len(self.motion.speed(*j).0) + self.world.gravity * seconds).fold(0.0, f64::max)
    }
    /// The longest step for the currents that warmth sets up in a melt, in seconds, if there are any worth following.
    fn stride(&self, m: &Melt) -> Option<f64> {
        let (b, now) = (&self.world.bodies[m.body], &self.now[m.body]);
        let inks = m.ink.as_ref().is_some_and(Ink::stirs);
        let warm = self.warm && m.told.molten > 0.0 && now.most > now.least;
        let blob = b.blob.as_ref().filter(|_| warm || inks)?;
        m.stride(b.part.material, [now.least, now.most], sub(blob.high, blob.low))
    }
    /// Ink goes along with whatever has flowed for so many seconds. Says how many metres, as far as one can see that, and what
    /// that cost, in boxes of the heater.
    fn tint(&mut self, flowed: &[f64]) -> [f64; 2] {
        /// Most of it is not as fast as the fastest.
        const SEEN: f64 = 0.4;
        let (mut creep, mut worked) = (0.0f64, 0.0);
        for (m, seconds) in self.melts.iter_mut().zip(flowed) {
            if !m.ink.as_ref().is_some_and(|i| *seconds > 0.0 || i.waits()) {
                continue;
            }
            let mut gives = None;
            let mut most = 0.0;
            for (i, t) in self.thaws.iter_mut().enumerate().filter_map(|(i, t)| Some((i, t.as_mut()?))) {
                if t.into == m.body && t.dye > 0.0 && *seconds > 0.0 && !self.world.bodies[i].ghost {
                    t.due = (t.due + t.drips * seconds).min(t.dye);
                    if t.due > most {
                        (gives, most) = (Some(i), t.due);
                    }
                }
            }
            let gives = gives.map(|i| {
                let (b, t) = (&self.world.bodies[i], self.thaws[i].as_mut().expect("found above"));
                t.dye -= t.due;
                let milligrams = std::mem::take(&mut t.due);
                Giver { pose: b.pose, lo: b.part.solid.lo, hi: b.part.solid.hi, milligrams }
            });
            let drops = m.ink.as_ref().is_some_and(|i| !i.drops.is_empty());
            let mut e = self.gpu.device.create_command_encoder(&Default::default());
            let [far, work] = m.tint(&self.gpu, &self.melting, &mut e, *seconds, gives);
            (creep, worked) = (creep.max(SEEN * far), worked + work);
            self.gpu.queue.submit([e.finish()]);
            if drops {
                creep = creep.max(0.5 * m.flow.pool.step);
            }
        }
        [creep, worked]
    }
    /// Which part of the picture the melts take up that are in motion.
    fn stirring(&self) -> [f32; 4] {
        let c = self.camera();
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let up = cross(right, into);
        let tall = self.window[1] as f64 / self.window[0].max(1) as f64;
        let mut ends = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let tints = |m: &Melt| m.ink.is_some() && self.stride(m).is_some();
        for m in self.melts.iter().filter(|m| self.flowing(m) || tints(m)) {
            let Some(b) = &self.world.bodies[m.body].blob else { continue };
            for k in 0..8 {
                // It may have gone a little farther than was heard.
                let p = [0, 1, 2].map(|a| {
                    if k >> a & 1 == 1 {
                        b.high[a] + 3.0 * b.basin.step
                    } else {
                        b.low[a] - 3.0 * b.basin.step
                    }
                });
                let q = sub(p, c.eye);
                let z = dot(q, into).max(0.1 * self.far) * c.wide;
                let at = [0.5 + 0.5 * dot(q, right) / z, 0.5 - 0.5 * dot(q, up) / z / tall];
                for a in 0..2 {
                    (ends[a], ends[a + 2]) = (ends[a].min(at[a]), ends[a + 2].max(at[a]));
                }
            }
        }
        if ends[0] < ends[2] { ends.map(|v| v as f32) } else { [0.0; 4] }
    }
    /// How fast the picture changes by itself, as a share of its brightness per second.
    fn change(&self) -> f64 {
        match self.band {
            Band::Light => self.flicker.max(self.tint),
            Band::Heat => {
                self.drift.iter().map(|d| d / (self.scale[1] - self.scale[0]) * 3.0).fold(0.0, f64::max)
            }
            Band::Xray(_) | Band::Laser | Band::Air | Band::Stress => 0.0,
        }
    }
    /// The next picture. Returns `false` when the one on the screen may stay.
    pub fn frame(&mut self, target: &wgpu::TextureView, window: [u32; 2]) -> bool {
        let clock = self.last.map_or(0.0, |t| t.elapsed().as_secs_f64()).min(0.1);
        let real = self.beat.unwrap_or(clock);
        self.shown += real;
        self.last = Some(Instant::now());
        self.listen();
        self.hear();
        if let Some(all) = self.basks.take::<f32>().filter(|_| self.eye.sun.shines()) {
            self.sunny.copy_from_slice(&all[..SUMS]);
        }
        self.reform();
        self.soften();
        self.thaw();
        self.resize(window);
        // What the last picture cost, split by what was asked of the card.
        let took = self.took.swap(0, Relaxed) as f64 * 1e-3;
        // By a fixed beat every card has to work out the same, however long it takes.
        if took > 0.0 && self.beat.is_none() && self.young >= YOUNG {
            self.price.learn(self.asked, took);
        }
        self.young = self.young.saturating_add(1);
        // Time goes on by itself.
        let mut worked = 0.0;
        // Metres that a melt has gone on since the last picture.
        let mut creep = 0.0f64;
        let steady = self.torch.is_none()
            && self.time > 1.0
            && self.seen > 0.0
            && self.tint < 1e-3 * self.speed.min(1.0)
            && self.drift.iter().all(|d| *d < 1e-3 * self.speed.min(1.0));
        self.follow();
        if self.running {
            self.lean_on();
        }
        let moves = self.running && self.motion.moving();
        self.warm = self.heats();
        let before = self.time;
        // Where something moves in it or close to it, a liquid cannot rest.
        let dips: Vec<bool> = self.melts.iter().map(|m| moves && self.dips(m)).collect();
        for (m, _) in self.melts.iter_mut().zip(&dips).filter(|d| *d.1) {
            m.still = 0.0;
        }
        let inks = |m: &Melt| m.ink.as_ref().is_some_and(Ink::stirs);
        let airy = self.band == Band::Air;
        let flows = self.melts.iter().any(|m| self.flowing(m) || inks(m)) || airy;
        if self.air.is_none() && self.airs() {
            self.breathe(true);
        }
        // What goes too far takes the air with it.
        // So does a card that turns out to be much slower than was thought, and so do numbers that have run away.
        let slow = |a: &Air| a.age > 0.2 && a.toil() > 2.5 * Air::TOIL * self.cubes();
        if self.air.as_ref().is_some_and(|a| {
            slow(a)
                || a.lost()
                || self.world.bodies.iter().any(|b| b.blob.is_none() && !b.ghost && !a.holds(b.pose.at))
        }) {
            self.breathe(true);
        }
        if let Some(a) = &mut self.air {
            a.hear();
        }
        // Seconds that each of them has flowed on.
        let mut flowed = vec![0.0; self.melts.len()];
        if self.running && real > 0.0 && (self.warm || moves || flows) {
            let mut want = real * self.speed;
            let leave = (1e-3 * NIMBLE).max(PART * real);
            if moves {
                want = want.min(leave / self.toil);
            }
            // What a picture of two samples leaves; a cleaner one can wait until nothing is late any more.
            let (size, samples) =
                if self.rests { (self.rest, 1.0 / self.parts as f64) } else { (self.share, 2.0) };
            let picture = self.draws(size, samples) + self.price.cost[2];
            let patience = self.bears();
            // As long as nobody sees anything change, time goes first and the picture takes the rest.
            let least = if self.rests { 0.75 } else { 0.4 } * patience;
            let room = (patience - picture).clamp(least, 0.75 * patience) / self.price.cost[1] * 1e6;
            // A melt in motion sets the pace. One that hardly stirs may fall behind: it is at rest in any case.
            let busy: Vec<bool> = self.melts.iter().map(|m| self.flowing(m)).collect();
            let beat = |m: &Melt| if m.swims.is_empty() { m.flow.beat } else { m.next(self.hurry(m, want)) };
            let toil: f64 =
                self.melts.iter().zip(&busy).filter(|b| *b.1).map(|(m, _)| m.work() / beat(m)).sum();
            if self.melts.iter().zip(&busy).any(|(m, b)| *b && m.lively(want)) || dips.contains(&true) {
                want = want.min(1.2 * room / toil);
            }
            // Nor do currents fall behind: they carry most of the heat in water.
            let strides: Vec<Option<f64>> = self.melts.iter().map(|m| self.stride(m)).collect();
            let slow = self.melts.iter().zip(&strides).filter_map(|(m, s)| s.map(|s| (s, m.toil() / s)));
            let (stride, toil) = slow.fold((f64::MAX, 0.0), |a, b| (a.0.min(b.0), a.1 + b.1));
            want = want.min(AHEAD * stride).min(room / toil.max(1e-9));
            if let Some(a) = self.air.as_ref().filter(|_| airy) {
                want = want.min(8.0 * a.stride()).min((room * a.stride() / a.toil()).max(a.stride()));
            }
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
            for (((m, busy), stride), flowed) in
                self.melts.iter_mut().zip(&busy).zip(&strides).zip(&mut flowed)
            {
                if *busy || stride.is_some() {
                    *flowed = gone;
                }
                if !busy {
                    if let Some(slow) = m.slow(gone, *stride, gone) {
                        let mut e = self.gpu.device.create_command_encoder(&Default::default());
                        m.run(&self.gpu, &self.melting, &mut e, 0, false, Some(slow));
                        self.gpu.queue.submit([e.finish()]);
                        worked += slow.steps as f64 * m.toil();
                    }
                    continue;
                }
                if !m.swims.is_empty() {
                    continue;
                }
                let lively = m.lively(gone);
                m.late += gone;
                let mut steps = (m.late / m.flow.beat) as usize;
                m.late -= steps as f64 * m.flow.beat;
                let few = m.few(stride.is_some());
                if !lively && steps > few {
                    (steps, m.late) = (few, 0.0);
                }
                let beat = gone / steps.max(1) as f64;
                m.flow.sink(&self.gpu, m.sinks * beat / m.flow.pool.step, m.drags * beat);
                let mut e = self.gpu.device.create_command_encoder(&Default::default());
                let left = gone - steps as f64 * m.flow.beat;
                let slow = m.slow(left.max(0.0), stride.filter(|_| !lively), gone);
                m.run(&self.gpu, &self.melting, &mut e, steps, stride.is_some(), slow);
                self.gpu.queue.submit([e.finish()]);
                worked += steps as f64 * m.work() + slow.map_or(0.0, |s| s.steps as f64 * m.toil());
                m.age(gone, real);
                creep = creep.max(m.creep() * steps as f64 * m.flow.pool.step);
            }
            if self.warm {
                let mut e = self.gpu.device.create_command_encoder(&Default::default());
                self.glow.run(&self.gpu, &mut e, 4, 16);
                self.gpu.queue.submit([e.finish()]);
            }
            self.time += gone;
            // Where everything was that moves in a liquid, and after how many seconds.
            let mut trails: Vec<Vec<(f64, Vec<Pose>)>> = self
                .melts
                .iter()
                .map(|m| vec![(0.0, m.swims.iter().map(|j| self.world.bodies[*j].pose).collect())])
                .collect();
            let mut went = 0.0;
            if moves {
                let began = Instant::now();
                // Step by step, as nobody knows beforehand what a step costs here: a new bench may need a hundred times
                // as long for one as the last. What does not fit into this picture is left out, and time runs slower.
                let mut steps = 0;
                while went < 0.999_999 * gone && steps < 2000 {
                    went += self.motion.go(gone - went, 1);
                    steps += 1;
                    for ((m, trail), _) in self.melts.iter().zip(&mut trails).zip(&dips).filter(|d| *d.1) {
                        trail.push((went, m.swims.iter().map(|j| self.motion.pose(*j)).collect()));
                    }
                    if began.elapsed().as_secs_f64() > 2.0 * leave {
                        break;
                    }
                }
                let toil = began.elapsed().as_secs_f64() / went.max(1e-9);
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
            // The liquid makes room for what has moved in it, at just the same times.
            for (i, m) in self.melts.iter_mut().enumerate().filter(|m| busy[m.0] && !m.1.swims.is_empty()) {
                let seconds = if dips[i] { went } else { gone };
                flowed[i] = seconds;
                let lively = dips[i] || m.lively(gone);
                let mut e = self.gpu.device.create_command_encoder(&Default::default());
                let ahead = Ahead { seconds, lively, stride: strides[i] };
                let [steps, slow] = m.swim(&self.gpu, &self.melting, &mut e, &trails[i], ahead);
                self.gpu.queue.submit([e.finish()]);
                worked += steps as f64 * m.work() + slow as f64 * m.toil();
                m.age(seconds, real);
                creep = creep.max(m.creep() * steps as f64 * m.flow.pool.step);
            }
            self.pace += (gone / real - self.pace) * 0.1;
            // A wave is still there in the next picture. What is not was a shiver at some rim, and no reason to forget.
            (creep, self.crept) = (creep.min(self.crept), creep);
            for (i, t) in self.thaws.iter_mut().enumerate().filter_map(|(i, t)| Some((i, t.as_mut()?))) {
                t.shown += 1;
                creep = creep.max(if self.world.bodies[i].ghost { 0.0 } else { t.creeps });
            }
        }
        let [inks, work] = self.tint(&flowed);
        worked += work;
        let feeds = self.airs();
        let bears = self.bears();
        if let Some(a) = self.air.as_mut().filter(|_| self.time > before) {
            self.stirred |= self.moved || flowed.iter().any(|f| *f > 0.0);
            // Who does not look at it gets it a little later: what is warm changes more slowly than the air.
            let allowed = (!airy).then(|| {
                let share = BREATHES.iter().find(|(until, _)| a.age < *until).map_or(0.0, |s| s.1);
                let more = share * bears / self.price.cost[1] * 1e6;
                self.breath = (self.breath + more).min(2.0 * a.toil().max(more));
                self.breath
            });
            let around = Around {
                world: &self.world,
                heater: &self.heater,
                glow: &self.glow,
                eye: &self.eye,
                moves: self
                    .stirred
                    .then(|| (0..self.world.bodies.len()).map(|i| self.motion.goes(i)).collect()),
                span: self.time - self.aired,
                feeds,
            };
            let mut e = self.gpu.device.create_command_encoder(&Default::default());
            let work = a.run(&self.gpu, &mut e, self.time - before, allowed, &around);
            if work > 0.0 {
                self.gpu.queue.submit([e.finish()]);
                a.ask();
                worked += work;
                self.breath -= work;
                (self.stirred, self.aired) = (false, self.time);
            }
        }
        let mut strained = false;
        if let Some(s) = self.strains.as_mut().filter(|_| self.band == Band::Stress) {
            let room = 0.6 * self.patience / self.price.cost[1] * 1e6;
            let steps = (room / s.toil().max(1.0)).clamp(8.0, 200.0) as u32;
            let warm = self.warm && !steady && self.time > before;
            let mut e = self.gpu.device.create_command_encoder(&Default::default());
            s.feel(self.felt.map(|f| (f.body, f.at)));
            let work = s.run(&self.gpu, &mut e, &self.world, &self.motion, &self.heater, real, warm, steps);
            self.gpu.queue.submit([e.finish()]);
            let work = work.unwrap_or(0.0);
            worked += work;
            strained = work > 0.0;
            s.ask();
        }
        // Where nothing moves and nothing cools time still goes on: what hangs there can be knocked on.
        if self.running && real > 0.0 && !moves {
            if !self.warm && !flows {
                self.time += real * self.speed;
                self.pace += (self.speed - self.pace) * 0.1;
            }
            self.motion.time += self.time - before;
        }
        self.moved |= self.eye.films.develop(&self.gpu, &self.world, self.motion.field.as_ref());
        // The laser does not care for heat.
        let alive = if self.band == Band::Laser { self.swung } else { self.running && !steady && self.warm };
        let alive = alive || self.moved || creep.max(inks) > 0.0 || self.carry.is_some();
        let alive = alive || airy && self.time > before || strained;
        // Where nothing changes nobody minds a slower picture, but everybody sees a sharper one.
        let view = (self.yaw, self.pitch, self.far, self.target);
        // Nor does anybody see that something goes on to get warm, as long as it does not glow.
        let still = !self.moved && self.carry.is_none() && creep.max(inks) <= 0.0;
        let quiet = self.band == Band::Light && still && self.change() < 0.02;
        self.calm = if alive && !quiet || view != self.view { 0.0 } else { self.calm + real };
        let touched = self.moved || self.carry.is_some() || view != self.view;
        self.view = view;
        let rested = std::mem::replace(&mut self.rests, self.calm > self.waits);
        // Water that settles stirs now and then. Coarse and fine by turns is worse than coarse for a little longer.
        if touched {
            self.waits = CALM;
        } else if rested && !self.rests {
            self.waits = (2.0 * self.waits).min(8.0 * CALM);
        }
        if self.rests && !rested {
            // There will be as much more to do for a picture as it takes longer.
            let longer = (self.bears() / self.patience).max(1.0);
            let more = (1e-3 * self.bears() / real.max(1e-3)).clamp(1.0, longer);
            ((self.rest, self.parts), self.wish.1) = (self.sharpest(worked * more, 1.0), 0);
        }
        self.choose(worked, real);
        let share = self.shares();
        if self.rests {
            self.samples = 1;
        }
        if airy || self.band == Band::Stress {
            self.samples = 1;
        }
        let full = [window[0] as f64, window[1] as f64];
        let k = share * (MOST / (full[0] * full[1])).sqrt().min(1.0);
        let size = full.map(|v| (v * k).round().max(16.0) as u32);
        // Samples that a pixel gets in a picture, and after how many pictures something that flows has gone on by a pixel.
        let samples = self.samples as f64 / if self.rests { self.parts as f64 } else { 1.0 };
        let pixel = 2.0 * self.far * self.camera().wide / size[0] as f64;
        let [runs, tints] = [creep, inks].map(|c| pixel / c.max(1e-12));
        // A pixel remembers for as long as its light hardly changes: by a twelfth.
        let change = self.change();
        let mut memory = if strained {
            // Its noise is small, and colours that run must not smear.
            if self.moved { 2.0 } else { 5.0 }
        } else if self.moved || self.band == Band::Laser {
            8.0
        } else if change < 1e-4 {
            1e5
        } else {
            (0.08 / change / real.max(4e-3) * samples).clamp(8.0, 1e5)
        };
        // Nor longer than something takes to flow on by a pixel. Around it only its reflections change.
        let brief = (runs * samples).clamp(8.0, 1e5);
        // Ink has soft edges, and would rather be a little late than full of grain.
        let brief = brief.min((tints * samples).max(24.0));
        memory = memory.min(4.0 * brief);
        let (brief, stirs) = if !airy {
            (brief, self.stirring())
        } else if self.time > before {
            // An outline that moves must not stay behind, not even for one picture.
            memory = if self.moved { 0.0 } else { 3.0 };
            (memory, [0.0, 0.0, 1.0, 1.0])
        } else {
            (1e5, [0.0; 4])
        };
        let f = Frame {
            size,
            samples: self.samples,
            bounces: 10,
            band: self.band,
            memory: memory as f32,
            smooth: match self.band {
                Band::Light => 5,
                Band::Laser | Band::Air | Band::Stress => 0,
                _ => 3,
            },
            moves: self.moved || brief < 200.0,
            stirs,
            brief: brief as f32,
            parts: if self.rests { self.parts } else { 1 },
        };
        let camera = self.camera();
        if self.band == Band::Laser {
            self.eye.drifts = (0..self.world.bodies.len()).map(|i| self.motion.goes(i)).collect();
        }
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        self.eye.frame(&self.gpu, &mut e, &self.heater, &camera, &f, alive);
        self.eye.paint(
            &self.gpu,
            &mut e,
            target,
            window,
            &Develop { scale: self.scale, stops: self.stops, ..Default::default() },
        );
        if self.running && self.warm && self.eye.sun.shines() {
            // How much a surface takes changes little from one degree to the next.
            let changes = [self.moved || creep.max(inks) > 0.0, self.drift.iter().any(|d| *d > 5.0)];
            self.eye.warm(&self.gpu, &mut e, &self.heater, changes);
            if self.shown - self.basked > 0.25 && self.basks.send(&mut e, &self.eye.bask.watts) {
                self.basked = self.shown;
            }
        }
        if self.shown - self.looked > 0.099 && self.fetch.send(&mut e, &self.heater.state) {
            self.sent = self.time;
            self.asks[0] += 1;
        }
        let form = self.running && self.shown - self.asked_form > 0.099;
        for m in &mut self.melts {
            m.ask(&mut e);
            // What rests keeps its form, and the picture may stay.
            if form && m.fresh && (self.now[m.body].liquid > 0.0 || m.told.molten > 0.0) {
                m.fresh = !m.surface.send(&mut e, m.flow.surface());
            }
        }
        if form {
            self.asked_form = self.shown;
        }
        if self.warm && self.shown - self.listened > 0.4 && self.heard.send(&mut e, &self.heater.extra) {
            self.listened = self.shown;
        }
        self.gpu.queue.submit([e.finish()]);
        self.eye.meter(real);
        self.fetch.ask();
        self.heard.ask();
        self.basks.ask();
        for m in &self.melts {
            m.news.ask();
            m.surface.ask();
        }
        let pixels = size[0] as f64 * size[1] as f64 * 1e-6;
        let samples = self.samples as f64 / self.eye.parts() as f64;
        self.asked = [pixels * samples, worked * 1e-6, 1.0, pixels];
        self.busy.fetch_add(1, Relaxed);
        let (busy, took, began) = (self.busy.clone(), self.took.clone(), Instant::now());
        let ended = self.ended.clone();
        self.gpu.queue.on_submitted_work_done(move || {
            busy.fetch_sub(1, Relaxed);
            // The card begins with a picture when it is done with the one before.
            let now = Instant::now();
            let before = ended.lock().unwrap().replace(now);
            let from = before.map_or(began, |b| b.max(began));
            took.store((now.duration_since(from).as_secs_f64() * 1e6) as u32, Relaxed);
        });
        #[cfg(not(target_arch = "wasm32"))]
        self.ear.wake();
        (self.moved, self.swung) = (false, false);
        self.done = !alive && self.eye.held() > 1500.0 && self.calm > 1.0 && self.eye.films.sharp();
        true
    }
    /// Whether the card has caught up, so that another picture makes sense.
    pub fn ready(&self) -> bool {
        // In a browser this does nothing; there the answers come by themselves.
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        self.busy.load(Relaxed) < 2
    }
    /// Milliseconds that the card may work on a picture now.
    fn bears(&self) -> f64 {
        if self.rests { self.patience.max(LATE) } else { self.patience }
    }
    /// Width and height of a picture now, as a share of the window's.
    fn shares(&self) -> f64 {
        SHARES[if self.rests { self.rest } else { self.share }]
    }
    /// Millions of pixels in the sharpest picture.
    fn whole(&self) -> f64 {
        (self.window[0] as f64 * self.window[1] as f64).min(MOST) * 1e-6
    }
    /// Milliseconds for a picture of this size with so many samples for each pixel.
    fn draws(&self, size: usize, samples: f64) -> f64 {
        self.whole() * SHARES[size].powi(2) * (self.price.cost[0] * samples + self.price.cost[3])
    }
    /// Milliseconds that there are for a picture next to so much other work.
    fn time_for(&self, worked: f64) -> f64 {
        // Where nothing changes, it is above all to be sharp.
        let least = if self.rests { 0.7 } else { 0.25 } * self.bears();
        (self.bears() - self.price.cost[2] - worked * 1e-6 * self.price.cost[1]).max(least)
    }
    /// Whether a picture of this size in so many parts is worth its time, even if it takes longer than it should: the light in
    /// it takes more than half of that time anyway only as long as this holds, and smaller parts would hardly be quicker.
    fn worth(&self, size: usize, parts: u32, worked: f64, times: f64) -> bool {
        let pixels = self.whole() * SHARES[size].powi(2);
        let light = pixels * self.price.cost[0] / parts as f64 * times;
        let rest = self.price.cost[2] + worked * 1e-6 * self.price.cost[1] + pixels * self.price.cost[3];
        light < 2.0 * rest && light + rest < 2.0 * self.bears()
    }
    /// The sharpest size that the card can do in time next to so much other work, so many times over, and in how many parts.
    fn sharpest(&self, worked: f64, times: f64) -> (usize, u32) {
        let left = self.time_for(worked) / times;
        let split = self.rests && matches!(self.band, Band::Light | Band::Heat);
        let parts = if split { &PARTS[..] } else { &PARTS[..1] };
        let all = (0..SHARES.len()).flat_map(|i| parts.iter().map(move |n| (i, *n)));
        let last = (SHARES.len() - 1, parts[parts.len() - 1]);
        let fits = |(i, n): &(usize, u32)| {
            self.draws(*i, 1.0 / *n as f64) <= left || split && *n > 1 && self.worth(*i, *n, worked, times)
        };
        all.into_iter().find(fits).unwrap_or(last)
    }
    /// Size and samples of the next picture: as sharp as the card can do in time, then as clean. The last one took so long.
    fn choose(&mut self, worked: f64, real: f64) {
        let left = self.time_for(worked);
        let now = if self.rests { (self.rest, self.parts) } else { (self.share, 1) };
        // A new size throws away what was learned, so it must be worth it for some time.
        let (less, more) = (self.sharpest(worked, 1.0), self.sharpest(worked, 1.35));
        let best =
            if 0.7 * self.draws(now.0, 1.0 / now.1 as f64) > left { less.max(now) } else { more.min(now) };
        if best != now {
            // Nobody wants to wait for a dozen pictures that take long.
            let votes = if self.beat.is_some() { 1 } else { (40.0 * real).clamp(1.0, 5.0) as u32 };
            self.wish = (best, votes + if self.wish.0 == best { self.wish.1 } else { 0 });
            if self.wish.1 > if best > now { 12 } else { 45 } {
                if self.rests {
                    (self.rest, self.parts) = best
                } else {
                    self.share = best.0
                }
                self.wish.1 = 0;
            }
        } else {
            self.wish.1 = 0;
        }
        let pixels = self.whole() * self.shares().powi(2);
        self.samples =
            ((left / pixels - self.price.cost[3]) / self.price.cost[0]).floor().clamp(1.0, 8.0) as u32;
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
    /// Something that melts away in a liquid gets new ones again and again.
    const AGAIN: usize = 9000;
    let most = (110_000 / w.bodies.len().max(1)).clamp(5_000, 36_000);
    Grid::all(&w.bodies, &vec![FEW; w.bodies.len()])
        .iter()
        .zip(&w.bodies)
        .map(|(g, b)| {
            // Small boxes also need short steps. A body as thin as a wire gets fewer, so that it does not hold up all others.
            let toil = g.boxes.len() as f64 / simple_step(g, b.part.material).sqrt();
            let fair = FEW as f64 * (2e6 / toil).powf(0.75);
            let away = w.bodies.iter().any(|o| thaws(b, o.part.material));
            let most = if away { most.min(AGAIN) } else { most };
            if fair.is_finite() { (fair as usize).clamp(5_000, most) } else { most }
        })
        .collect()
}
/// What pictures cost, learned from how long they take: a Kalman filter. What one picture cannot tell apart, because it asked
/// for a bit of everything, it leaves as uncertain as it was, until others tell.
#[derive(Clone, Copy, Debug)]
struct Price {
    /// Milliseconds for a million samples, for a million steps of a box, for every picture, and for a million pixels of it.
    cost: [f64; COSTS],
    doubt: [[f64; COSTS]; COSTS],
}
const COSTS: usize = 4;
/// Pictures in which the card still unpacks what is new: they say little about what the next ones will cost.
const YOUNG: u32 = 3;
/// The least that each may cost, and shares of itself by which it may be off at most, and may change from one picture to the
/// next. A step of a box costs about the same in all worlds, and so does what is done for every pixel in every picture,
const LEAST: [f64; COSTS] = [0.05, 0.005, 0.3, 0.03];
const LOOSE: [f64; COSTS] = [1.0, 0.5, 1.0, 0.5];
const DRIFTS: [f64; COSTS] = [0.05, 0.015, 0.05, 0.01];
/// which comes to these shares of a sample where those cost most, through much glass, and where they are cheapest.
const SMOOTH: [f64; 2] = [0.04, 0.7];
/// However little something seems to cost, these shares are of at least so much: what has sunk to nothing by mistake would
/// never rise again.
const DOUBT: [f64; COSTS] = [3.0, 0.3, 0.5, 2.0];
/// A million steps of a box, or what comes with every picture, cost no more than this many million samples on any card that was
/// measured, mostly far less. A bench that always asks for the same learns only the sum, and the parts wander. If one of them
/// seems to cost more than this, it goes back in every picture by this share of the way, and samples half as far towards it:
/// where steps seem to cost everything, time stands still.
const FAIR: [(usize, f64); 2] = [(1, 0.1), (2, 0.5)];
const BACK: f64 = 0.1;
impl Price {
    fn new(cost: [f64; COSTS]) -> Self {
        let mut doubt = [[0.0; COSTS]; COSTS];
        (0..COSTS).for_each(|i| doubt[i][i] = (LOOSE[i] * cost[i]).powi(2));
        Self { cost, doubt }
    }
    fn learn(&mut self, asked: [f64; COSTS], took: f64) {
        for (i, (loose, drift)) in LOOSE.into_iter().zip(DRIFTS).enumerate() {
            // It may have changed a little since the last picture, but is never quite unknown.
            let size = self.cost[i].max(DOUBT[i]);
            self.doubt[i][i] += (drift * size).powi(2);
            let k = (loose * size / self.doubt[i][i].sqrt()).min(1.0);
            for j in 0..COSTS {
                self.doubt[i][j] *= k;
                self.doubt[j][i] *= k;
            }
        }
        let guess: f64 = (0..COSTS).map(|i| asked[i] * self.cost[i]).sum();
        let along = self.doubt.map(|row| (0..COSTS).map(|j| row[j] * asked[j]).sum::<f64>());
        let spread = (0..COSTS).map(|i| asked[i] * along[i]).sum::<f64>() + (0.3 * guess).powi(2);
        // One that took far too long had to wait for something else.
        let off = (took - guess).clamp(-0.5 * guess, guess);
        for i in 0..COSTS {
            self.cost[i] = (self.cost[i] + along[i] / spread * off).max(LEAST[i]);
        }
        for (i, most) in FAIR {
            let over = (self.cost[i] / (most * self.cost[0])).max(1.0).powf(BACK);
            (self.cost[i], self.cost[0]) = (self.cost[i] / over, self.cost[0] * over.sqrt());
        }
        self.cost[3] = self.cost[3].clamp(SMOOTH[0] * self.cost[0], SMOOTH[1] * self.cost[0]);
        for i in 0..COSTS {
            for j in 0..COSTS {
                self.doubt[i][j] -= along[i] * along[j] / spread;
            }
        }
    }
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
#[cfg(test)]
mod tests {
    use super::*;

    /// Cards whose prices are known, and a bench that asks them for as much as it believes them to be able to do.
    #[test]
    fn a_price_is_learned_and_never_lost() {
        let cards = [
            ("quick", [3.0, 0.15, 0.5, 1.0]),
            ("usual", [12.0, 0.5, 2.0, 4.0]),
            ("slow", [43.0, 0.5, 6.0, 14.0]),
            ("slow, with glass", [141.0, 3.6, 22.0, 10.7]),
        ];
        let starts = [
            [9.0, 0.6, 1.0, 6.0],
            // What a bench came to believe after its water had been put back a few times, and never got away from.
            [0.07, 3.5, 56.0, 0.04],
            [14.0, 250.0, 10.0, 4.0],
        ];
        for ((name, card), start) in cards.iter().flat_map(|c| starts.iter().map(move |s| (c, *s))) {
            let (mut p, mut seed) = (Price::new(start), 1u64);
            let mut dice = || {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                (seed >> 33) as f64 / (1u64 << 31) as f64
            };
            let (mut sum, mut steps) = ([0.0; COSTS], 0.0);
            for n in 0..1200 {
                // As `frame` has it: the steps get 40 to 75 % of 12 ms, the picture what is left, in one of few sizes.
                let few =
                    (12.0 - p.cost[2] - 0.1 * (2.0 * p.cost[0] + p.cost[3])).clamp(4.8, 9.0) / p.cost[1];
                let boxes = (few / 0.19).floor().clamp(1.0, 5.0) * 0.19;
                let left = (12.0 - p.cost[2] - boxes * p.cost[1]).max(3.0);
                let fits = |s: &f64| 0.9 * s * s * (2.0 * p.cost[0] + p.cost[3]) < left;
                let share = SHARES.into_iter().find(fits).unwrap_or(SHARES[SHARES.len() - 1]);
                let pixels = 0.9 * share * share;
                let asked = [2.0 * pixels, boxes, 1.0, pixels];
                let real: f64 = (0..COSTS).map(|i| asked[i] * card[i]).sum();
                // Others want the card as well, now and then for long.
                let late = if dice() < 0.05 { 3.0 } else { 0.8 + 0.5 * dice() };
                p.learn(asked, real * late);
                if n >= 600 {
                    (0..COSTS).for_each(|i| sum[i] += p.cost[i] / 600.0);
                    steps += boxes / 600.0;
                }
            }
            println!("{name}: {sum:.2?} for {card:?}, {steps:.2} million boxes in a picture");
            assert!(sum[1] < 0.11 * sum[0] && steps > 0.5, "{name}: {sum:?}");
            assert!(sum[0] > 0.5 * card[0] && sum[0] < 2.0 * card[0], "{name}: {sum:?}");
            assert!(sum[2] < 3.0 * card[2] + 3.0, "{name}: {sum:?}");
        }
    }
}
