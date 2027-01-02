//! Instruments on the card: an eye behind a lens, a heat camera and X-rays, all looking at the same bodies.
use super::{
    Air, Atlas, Bask, Drift, Fetch, Films, Gpu, Heater, Holds, Laser, SLOWS, Scene, Slab, Strains, Sunlight,
    Swings,
};
use crate::{
    MOST, World,
    blob::Blob,
    room::Room,
    shape::{Meet, Side},
    vec::*,
    world::Body,
};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::{Dye, Material, daylight, observer, planck};
use std::sync::OnceLock;

/// Lengths on the card are centimetres.
const CM: f64 = 100.0;
const SEEN: usize = 81;
const WARM: usize = 61;
const LEVELS: usize = 12;
/// What the heat camera receives, in micrometres.
pub const HEAT_BAND: [f64; 2] = [7.5, 13.5];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Band {
    Light,
    /// 7.5 to 13.5 µm, where common heat cameras see.
    Heat,
    /// Photons of this many keV.
    Xray(f64),
    /// Green light in step with itself, averaged over many swings: see [`super::LASER`].
    Laser,
    /// Level light past a blade, which shows how air bends it.
    Air,
    /// Daylight between two filters that let nothing through both, unless stress turns it.
    Stress,
}
/// How much brighter a schlieren camera gets where air bends its light by one radian: how many times as far its second mirror
/// is from the blade as the image of its lamp is high above it.
const BLADE: f64 = 2500.0;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: V,
    pub target: V,
    /// Half the picture's width at a distance of one.
    pub wide: f64,
    /// Radius of the lens in metres; 0 shows everything sharp.
    pub lens: f64,
}
impl Camera {
    /// From the front and a little above, so that everything fits.
    pub fn of(w: &World) -> Self {
        let (mid, r) = w.extent();
        Self { eye: mad(mid, unit([-0.35, -1.0, 0.42]), 5.2 * r), target: mid, wide: 0.26, lens: 0.0 }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Lamp {
    mid: [f32; 3],
    area: f32,
    u: [f32; 3],
    bright: f32,
    v: [f32; 3],
    p0: f32,
    out: [f32; 3],
    p1: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewData {
    eye: [f32; 3],
    lens: f32,
    into: [f32; 3],
    focus: f32,
    right: [f32; 3],
    room: f32,
    up: [f32; 3],
    ambient: f32,
    size: [u32; 2],
    frame: u32,
    samples: u32,
    bodies: u32,
    band: u32,
    bounces: u32,
    lamps: u32,
    low: f32,
    high: f32,
    bench: f32,
    bare: u32,
    lamp: [Lamp; 3],
    hot: u32,
    hots: u32,
    liquid: u32,
    hurry: u32,
    slab: Slab,
    dye: u32,
    parts: u32,
    part: u32,
    late: u32,
    air: [f32; 4],
    air_n: [u32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct SideData {
    a: [f32; 3],
    c: f32,
    m: [f32; 3],
    kind: u32,
    b: [f32; 3],
    p0: f32,
    tip: [f32; 3],
    p1: f32,
    way: [f32; 3],
    p2: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct BodyData {
    x: [f32; 3],
    first: u32,
    y: [f32; 3],
    keep: u32,
    z: [f32; 3],
    sides: u32,
    at: [f32; 3],
    reach: f32,
    lo: [f32; 3],
    cell: u32,
    step: [f32; 3],
    kelvin: f32,
    n: [u32; 3],
    face: u32,
    rough: f32,
    edge: f32,
    clear: u32,
    xray: f32,
    mid: [f32; 3],
    melt: u32,
    span: [f32; 3],
    bare: u32,
    ink: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Pod, Zeroable)]
struct Seat {
    eye: [f32; 4],
    into: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Settings {
    now: Seat,
    was: Seat,
    size: [u32; 2],
    step: u32,
    still: u32,
    most: f32,
    cap: f32,
    fresh: f32,
    brief: f32,
    before: [u32; 2],
    forget: u32,
    clear: u32,
    stirs: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Show {
    out: [f32; 2],
    size: [f32; 2],
    exposure: f32,
    band: u32,
    low: f32,
    high: f32,
    body: f32,
    glare: f32,
    speckle: u32,
    p: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Halo {
    size: [u32; 2],
    small: [u32; 2],
    way: [i32; 2],
    p: [u32; 2],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Back([[f32; 4]; 3]);
impl Back {
    /// From where a body is now to where it was.
    fn of([now, was]: &[Pose; 2]) -> Self {
        let row = |k: usize| {
            let r: V = std::array::from_fn(|j| (0..3).map(|i| was.axes[i][k] * now.axes[i][j]).sum());
            let shift = (was.at[k] - dot(r, now.at)) * CM;
            [r[0] as f32, r[1] as f32, r[2] as f32, shift as f32]
        };
        Self([row(0), row(1), row(2)])
    }
}
fn f3(v: V) -> [f32; 3] {
    v.map(|x| x as f32)
}
fn f4(v: V) -> [f32; 4] {
    [v[0] as f32, v[1] as f32, v[2] as f32, 0.0]
}

/// The pictures of one size.
struct Canvas {
    size: [u32; 2],
    fresh: wgpu::Buffer,
    seen: [wgpu::Buffer; 2],
    light: [wgpu::Buffer; 2],
    square: [wgpu::Buffer; 2],
    work: [wgpu::Buffer; 2],
    small: [wgpu::Buffer; 3],
    /// Three numbers for each pixel, if the sun shines.
    specks: wgpu::Buffer,
    sunny: bool,
    fetch: Fetch,
}
/// How a frame is to be made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub size: [u32; 2],
    pub samples: u32,
    pub bounces: u32,
    pub band: Band,
    /// Samples that a pixel may remember while temperatures or bodies change.
    pub memory: f32,
    /// Rounds of smoothing; 0 leaves the samples as they are.
    pub smooth: u32,
    /// Bodies moved since the last picture.
    pub moves: bool,
    /// What moves, as left, upper, right and lower end in shares of the picture. If it only now turns out to move, the last
    /// pictures may have mixed old and new there, and that is forgotten.
    pub stirs: [f32; 4],
    /// Samples that a pixel in there remembers at most.
    pub brief: f32,
    /// By light and heat, and as long as nothing moves, only one of so many parts of the picture gets new samples: 1, 2, 4 or 8.
    /// So a picture that takes long can be as sharp as any other, and new things still show at once.
    pub parts: u32,
}
/// Colours of the last step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Develop {
    /// Kelvin at the dark and the bright end of the heat camera's scale.
    pub scale: [f64; 2],
    /// Share of the light that the lens scatters.
    pub glare: f32,
    /// Over what the camera chose by itself.
    pub stops: f32,
}
impl Default for Develop {
    fn default() -> Self {
        Self { scale: [290.0, 500.0], glare: 0.04, stops: 0.0 }
    }
}
/// A cut that opens every body: what lies on the side the normal points to is taken away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Level, towards who looks at it.
    pub normal: V,
    /// Where each body is cut: 0 through its middle, 1 at its near end.
    pub share: f64,
}
impl Section {
    /// Place and direction of the cut through one body. Something long is cut lengthwise.
    pub fn plane(&self, b: &Body) -> (V, V) {
        let s = &b.part.solid;
        let size = sub(s.hi, s.lo);
        let long = (0..3).max_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(0);
        let next = (0..3).filter(|k| *k != long).map(|k| size[k]).fold(0.0, f64::max);
        let axis = b.pose.axes[long];
        let mut n = self.normal;
        if size[long] > 1.4 * next && axis[2].abs() < 0.7 {
            let across = mad(n, axis, -dot(n, axis));
            if len(across) > 0.2 {
                n = unit([across[0], across[1], 0.0]);
            }
        }
        let half: f64 = (0..3).map(|k| 0.5 * size[k] * dot(n, b.pose.axes[k]).abs()).sum();
        // A liquid a hair farther back than what floats in it, or the two would flicker through each other.
        let back = if b.blob.is_some() { 2e-5 } else { 0.0 };
        (mad(b.pose.outer(mul(add(s.lo, s.hi), 0.5)), n, self.share * half - back), n)
    }
}

/// What draws, translated for this card.
pub struct EyePrograms {
    /// One for every kind of world, all of these for viewing films, too, and all of that with the sun, made when they are
    /// needed.
    looks: [OnceLock<wgpu::ComputePipeline>; 4 * Holds::KINDS],
    eye: wgpu::ShaderModule,
    expose: wgpu::ComputePipeline,
    /// Made when somebody switches the laser on.
    shine: OnceLock<wgpu::ComputePipeline>,
    /// Made when somebody wants to see the air.
    bend: OnceLock<wgpu::ComputePipeline>,
    /// Made when somebody wants to see stress.
    cross: OnceLock<wgpu::ComputePipeline>,
    look_group: wgpu::BindGroupLayout,
    blend: wgpu::ComputePipeline,
    blend_group: wgpu::BindGroupLayout,
    smooth: wgpu::ComputePipeline,
    shrink: wgpu::ComputePipeline,
    blur: wgpu::ComputePipeline,
    halo_group: wgpu::BindGroupLayout,
    paint: wgpu::RenderPipeline,
    paint_group: wgpu::BindGroupLayout,
}
pub struct Eye {
    programs: EyePrograms,
    sides: wgpu::Buffer,
    bodies: wgpu::Buffer,
    optic: wgpu::Buffer,
    /// What magnetic viewing films show.
    pub films: Films,
    /// What sunlight does that comes in through an opening, and what it leaves behind as heat.
    pub sun: Sunlight,
    pub bask: Bask,
    /// Whether anything here is or may become a clear liquid, and whether something is dyed.
    water: bool,
    dyed: bool,
    /// Whether anything has begun to melt or is a liquid.
    melts: bool,
    /// Ink in liquids, one above the other, and for every body that has some one more than the layer where its begins, and
    /// how many cubes of it lie along one of the liquid's.
    inks: Option<Atlas>,
    layers: Vec<[f32; 2]>,
    /// The air in a picture, its corner and how many cubes lie along a centimetre, and how many there are.
    air: Option<(wgpu::TextureView, [f32; 4], [u32; 4])>,
    /// Pulls in clear things, and where in them each of these lies.
    stress: Option<([wgpu::TextureView; 2], wgpu::Buffer)>,
    /// Which bodies light goes through, and which heat, one bit for each; the lowest is the bench's.
    clear: [u32; 2],
    /// What the laser lights, how that moves as a whole, and what swings.
    pub swings: Swings,
    pub drifts: Vec<Drift>,
    laser: Laser,
    /// How far everything reaches, in metres.
    wide: f64,
    /// Another number is another pattern of speckles.
    speckle: u32,
    scale: wgpu::Buffer,
    view: wgpu::Buffer,
    settings: wgpu::Buffer,
    show: wgpu::Buffer,
    halo: wgpu::Buffer,
    /// Where every body went since the last picture.
    back: wgpu::Buffer,
    poses: Vec<[Pose; 2]>,
    canvas: Option<Canvas>,
    base: ViewData,
    count: u32,
    /// Which of the two pictures is the newest.
    turn: usize,
    /// Which of the two lists says what every pixel shows. It stays the same while the picture comes in parts.
    sight: usize,
    /// Parts of the picture, as in [`Frame`], and pictures since all of them got new samples at once.
    parts: u32,
    round: u32,
    shown: usize,
    seat: Seat,
    /// Whether the last picture was simply added to the one before.
    still: bool,
    band: Option<Band>,
    stale: bool,
    held: f32,
    /// The same since the eye or anything before it moved last. What is older was carried along and is less sharp.
    own: f32,
    pub exposure: f32,
    metered: bool,
    /// Through which instrument that was seen which is on its way to the light meter.
    sent: Option<Band>,
    lux: f64,
    /// Kelvin.
    room: f64,
    /// Lux of sunlight on white stone: see `World::sun_on_white`.
    pale: f64,
    /// Kelvin of the hottest place of every body, as far as known: what glows is looked for on purpose.
    pub hottest: Vec<f64>,
    /// How many times more finely the blade stands that shows the air than it can where something glows.
    pub keen: f64,
}
/// The bench is dark stone. Where the sun falls on it, it may look as bright as white paper does in the light of the room.
const SUNNY: f64 = 0.15;
/// Bytes between two uniforms.
const APART: u64 = 256;
const ROUNDS: u32 = 6;
/// Samples of its own after which a picture at rest need not forget any more what was there before.
const OWN: f32 = 64.0;

impl Eye {
    pub fn new(gpu: &Gpu, w: &World, heater: &Heater, format: wgpu::TextureFormat) -> Self {
        Self::with(gpu, EyePrograms::new(gpu, format), w, heater)
    }
    pub fn with(gpu: &Gpu, programs: EyePrograms, w: &World, heater: &Heater) -> Self {
        use wgpu::BufferUsages as U;
        let mut me = Self {
            programs,
            sides: gpu.room("sides", size_of::<SideData>() as u64 * 32 * MOST as u64, U::STORAGE),
            bodies: gpu.room("bodies", size_of::<BodyData>() as u64 * MOST as u64, U::STORAGE),
            optic: optics(gpu, w),
            films: Films::new(gpu, w),
            sun: Sunlight::new(gpu, w),
            bask: Bask::new(gpu, sunny(gpu, w)),
            water: watery(w),
            melts: molten(w),
            dyed: dyed(w),
            inks: None,
            layers: vec![],
            air: None,
            stress: None,
            clear: [0; 2],
            swings: Swings::default(),
            drifts: vec![],
            laser: Laser::new(gpu),
            wide: w.extent().1,
            speckle: 0,
            scale: gpu.filled("scale", &heat_scale(), U::STORAGE),
            view: gpu.room("view", size_of::<ViewData>() as u64, U::UNIFORM),
            settings: gpu.room("settings", APART * (ROUNDS as u64 + 1), U::UNIFORM),
            show: gpu.room("show", size_of::<Show>() as u64, U::UNIFORM),
            halo: gpu.room("halo", APART * 3, U::UNIFORM),
            back: gpu.room("back", size_of::<Back>() as u64 * (MOST as u64 + 1), U::UNIFORM),
            poses: vec![],
            canvas: None,
            base: base(w),
            count: 0,
            turn: 0,
            sight: 0,
            parts: 1,
            round: 0,
            shown: 0,
            seat: Seat::default(),
            still: false,
            band: None,
            stale: true,
            held: 0.0,
            own: OWN,
            exposure: 0.0,
            metered: false,
            sent: None,
            lux: w.lux,
            room: w.room,
            pale: 0.0,
            hottest: w.bodies.iter().map(|b| b.kelvin).collect(),
            keen: 1.0,
        };
        me.prepare(gpu);
        me.place(gpu, w, heater, None, 80.0);
        me
    }
    /// Ask for the program with films as soon as there is one: a browser translates it in the background.
    fn prepare(&self, gpu: &Gpu) {
        self.ask(gpu, self.dyed);
    }
    /// Ink will be wanted.
    pub fn open_ink(&self, gpu: &Gpu) {
        self.ask(gpu, true);
    }
    /// The heat camera does not see the sun, and needs the program without it.
    fn ask(&self, gpu: &Gpu, ink: bool) {
        let now = self.holds(ink);
        // In a browser also for the time when something melts: until then there is a faster one without all that.
        let later = Holds { melts: true, ..now };
        for (holds, spare) in [(now, false), (later, true)] {
            if spare && (holds == now || !cfg!(target_arch = "wasm32")) {
                continue;
            }
            for sun in [false, true] {
                if self.sun.shines() || !sun {
                    self.programs.look(gpu, self.films.any(), holds, sun, spare);
                }
            }
            self.sun.prepare(gpu, holds, spare);
            if self.sun.shines() {
                self.bask.program(gpu, holds, spare);
            }
        }
    }
    fn holds(&self, ink: bool) -> Holds {
        Holds { melts: self.melts || self.water || ink, water: self.water || ink, ink }
    }
    /// From now on this is the ink in the bodies; `layers` has one more than where its begins for every body that has some,
    /// and how much finer it is.
    pub fn ink(&mut self, inks: Atlas, layers: Vec<[f32; 2]>) {
        (self.inks, self.layers) = (Some(inks), layers);
    }
    /// This is the air now, or nobody wants to see it any more.
    pub fn breathe(&mut self, gpu: &Gpu, air: Option<&Air>) {
        self.programs.bend(gpu);
        self.air = air.map(|a| {
            let [x, y, z] = a.lo.map(|v| (v * CM) as f32);
            let n = a.n.map(|n| n as u32);
            (a.picture().view.clone(), [x, y, z, (0.01 / a.step) as f32], [n[0], n[1], n[2], 1])
        });
        self.stale = true;
    }
    /// These are the pulls in everything clear, or nobody wants to see them any more.
    pub fn strain(&mut self, gpu: &Gpu, strains: Option<&Strains>) {
        self.programs.cross(gpu);
        self.stress = strains.map(|s| ([0, 1].map(|i| s.pictures[i].view.clone()), s.table.clone()));
        self.stale = true;
    }
    /// The laser will be wanted.
    pub fn warm_up(&self, gpu: &Gpu) {
        self.programs.shine(gpu);
    }
    /// Look at another world from now on.
    pub fn turn_to(&mut self, gpu: &Gpu, w: &World, heater: &Heater) {
        self.optic = optics(gpu, w);
        self.films = Films::new(gpu, w);
        self.sun.turn_to(gpu, w);
        self.bask.turn_to(sunny(gpu, w));
        (self.water, self.melts) = (watery(w), molten(w));
        (self.dyed, self.inks, self.layers) = (dyed(w), None, vec![]);
        (self.swings, self.drifts) = (Swings::default(), vec![]);
        self.laser.forget();
        self.wide = w.extent().1;
        self.prepare(gpu);
        self.base = base(w);
        (self.lux, self.room) = (w.lux, w.room);
        (self.air, self.stress) = (None, None);
        self.hottest = w.bodies.iter().map(|b| b.kelvin).collect();
        (self.metered, self.sent) = (false, None);
        self.stale = true;
        self.poses.clear();
        self.place(gpu, w, heater, None, 80.0);
    }
    /// The sun has come or gone; everything else is as it was.
    pub fn shut(&mut self, gpu: &Gpu, w: &World) {
        self.sun.turn_to(gpu, w);
        self.bask.begin();
        self.prepare(gpu);
        self.stale = true;
    }
    /// Tell the card where all bodies are.
    pub fn place(&mut self, gpu: &Gpu, w: &World, heater: &Heater, section: Option<Section>, kev: f64) {
        self.poses.resize_with(w.bodies.len(), Default::default);
        self.pale = w.sun_on_white();
        self.melts |= molten(w);
        for (p, b) in self.poses.iter_mut().zip(&w.bodies) {
            // One that was never seen before was always there.
            *p = [b.pose, if p[1] == Pose::default() { b.pose } else { p[1] }];
        }
        let faces = faces(w);
        let face = |m: &'static Material| {
            faces.iter().position(|q| std::ptr::eq(*q, m)).expect("a face of this world") as u32
        };
        let (mut sides, mut bodies) = (vec![], vec![]);
        // Melts lie one above the other in their picture.
        let mut high = 0;
        let mut liquid = u32::MAX;
        self.clear = [0; 2];
        for (i, (b, f)) in w.bodies.iter().zip(&heater.fields).enumerate() {
            let m = b.part.face();
            let first = sides.len() as u32;
            let s = &b.part.solid;
            let formula = b.blob.is_none();
            sides.extend(s.keep.iter().filter(|_| formula).map(|q| side(q, 0)));
            for c in s.cut.iter().filter(|_| formula) {
                sides.extend(
                    c.iter().enumerate().map(|(i, q)| side(q, 1 | (u32::from(i + 1 == c.len()) << 1))),
                );
            }
            if let Some(c) = section {
                let (at, n) = c.plane(b);
                // The piece that is taken away lies beyond the plane.
                sides.push(side(&Side::plane(mul(b.pose.inner_way(n), -1.0), b.pose.inner(at)), 1 | 2 | 8));
            }
            let mid = mul(add(s.lo, s.hi), 0.5);
            let least = [0, 1, 2].map(|k| s.hi[k] - s.lo[k]).into_iter().fold(f64::MAX, f64::min);
            let clear =
                |um: f64| b.part.skin.is_none() && !m.opaque() && m.absorption(um, b.kelvin) * least < 25.0;
            let mut d = BodyData {
                x: f3(b.pose.axes[0]),
                y: f3(b.pose.axes[1]),
                z: f3(b.pose.axes[2]),
                at: f3(mul(b.pose.at, CM)),
                first,
                keep: if formula { s.keep.len() as u32 } else { 0 },
                sides: sides.len() as u32 - first,
                reach: (0.5 * len(sub(s.hi, s.lo)) * CM * 1.0001) as f32,
                mid: f3(mul(b.pose.outer(mid), CM)),
                span: f3(mul(sub(s.hi, s.lo), CM * 1.0002)),
                cell: u32::MAX,
                kelvin: b.kelvin as f32,
                face: face(m),
                bare: face(b.part.material.melted()),
                rough: b.part.rough as f32,
                edge: (b.part.edge * CM) as f32,
                clear: u32::from(clear(0.55)) | u32::from(clear(10.0)) << 1 | self.films.layer(i) << 4,
                xray: (b.part.material.xray(kev) / CM) as f32,
                ..Default::default()
            };
            d.ink[0] = b.part.dyed as f32;
            if let Some([layer, fine]) = self.layers.get(i) {
                (d.ink[1], d.ink[2]) = (*layer, *fine);
            }
            if b.part.film {
                d.lo = f3(mul(s.lo, CM));
            }
            if let Some(f) = f {
                d.cell = f.first;
                d.lo = f3(mul(f.grid.lo, CM));
                d.step = f3(mul(f.grid.step, CM));
                d.n = f.grid.n.map(|n| n as u32);
            }
            if let Some(blob) = &b.blob {
                let g = &blob.basin;
                high += g.n[2] as u32;
                d.melt = 1 + high - g.n[2] as u32;
                // It may have flowed on since the processor heard of it: anywhere in its cubes.
                let far = [0, 1, 2].map(|k| {
                    let end = g.lo[k] + g.n[k] as f64 * g.step;
                    (mid[k] - g.lo[k]).max(end - mid[k])
                });
                d.reach = (len(far) * CM * 1.0001) as f32;
                d.span = f3(mul(sub(s.hi, s.lo), CM * 1.05));
                d.clear &= u32::from(self.water);
                d.keep = lean(blob);
                if d.clear != 0 {
                    liquid = liquid.min(i as u32);
                }
            }
            (0..2).for_each(|k| self.clear[k] |= (d.clear >> k & 1) << (i + 1));
            bodies.push(d);
        }
        assert!(sides.len() <= 32 * MOST);
        self.base.liquid = liquid;
        gpu.queue.write_buffer(&self.sides, 0, bytemuck::cast_slice(&sides));
        gpu.queue.write_buffer(&self.bodies, 0, bytemuck::cast_slice(&bodies));
    }
    /// Where the card keeps the sides of all bodies, and the bodies.
    pub(super) fn solids(&self) -> [&wgpu::Buffer; 2] {
        [&self.sides, &self.bodies]
    }
    /// Which bodies light goes through, and which heat, one bit for each; the lowest is the bench's.
    pub fn clear(&self) -> [u32; 2] {
        self.clear
    }
    /// Something in the scene changed for good: forget all samples.
    pub fn forget(&mut self) {
        self.stale = true;
    }
    /// Samples behind every pixel of the last picture, at most.
    pub fn held(&self) -> f32 {
        self.held
    }
    /// One more picture. `alive` says that temperatures or bodies have changed since the last one.
    pub fn frame(
        &mut self,
        gpu: &Gpu,
        e: &mut wgpu::CommandEncoder,
        heater: &Heater,
        c: &Camera,
        f: &Frame,
        alive: bool,
    ) {
        let [w, h] = f.size;
        // A picture of another size still knows most of what this one needs.
        let mut past = None;
        let sunny = self.sun.shines();
        if self.canvas.as_ref().is_none_or(|c| c.size != f.size || c.sunny != sunny) {
            past = self.canvas.replace(Canvas::new(gpu, f.size, sunny));
            self.stale |= past.is_none();
        }
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let up = cross(right, into);
        let (right, up) = (mul(right, c.wide), mul(up, c.wide * h as f64 / w as f64));
        let seat = Seat { eye: f4(mul(c.eye, CM)), into: f4(into), right: f4(right), up: f4(up) };
        let fresh_band = self.band != Some(f.band);
        let same = |a: &Seat, b: &Seat| a.eye == b.eye && a.into == b.into && a.right == b.right;
        let still = same(&seat, &self.seat) && past.is_none();
        let most = if self.stale || fresh_band {
            0.0
        } else if past.is_some() {
            f.memory.min(12.0)
        } else if !still {
            // Every time a picture is carried along it gets a little less sharp.
            f.memory.min(24.0)
        } else if alive {
            f.memory
        } else {
            1e7
        };
        // What was carried along until here has to go: each new sample counts for so much more than the ones before that
        // little is left of it after a dozen, and next to nothing after fifty.
        let most =
            if still && !f.moves && self.own < OWN { most.min((0.5 * self.own).max(7.0)) } else { most };
        let forget = u32::from(f.moves && self.still);
        self.still = still && !f.moves;
        let whole = !self.still || most == 0.0 || !matches!(f.band, Band::Light | Band::Heat);
        let parts = if whole { 1 } else { f.parts.max(1) };
        // The first time all of them: every pixel has to know what it shows, and no light may be waiting from before.
        let before = std::mem::replace(&mut self.parts, parts);
        self.round = if parts == before && parts > 1 { self.round + 1 } else { 0 };
        let parts = if self.round > 0 { parts } else { 1 };
        if before > 1
            && parts == 1
            && let Some(k) = &self.canvas
        {
            e.clear_buffer(&k.specks, 0, None);
        }
        let samples = f.samples as f32 / parts as f32;
        self.own = if most == 0.0 { OWN } else { samples + if self.still { self.own } else { 0.0 } };
        self.held = self.held.min(most) + samples;
        self.count = self.count.wrapping_add(1);
        let (band, low, high) = match f.band {
            Band::Light => (0, 0.0, 0.0),
            Band::Heat => (1, HEAT_BAND[0], HEAT_BAND[1]),
            Band::Xray(_) => (2, 0.0, 0.0),
            Band::Laser => (3, 0.0, 0.0),
            Band::Stress => (5, 0.0, 0.0),
            Band::Air => (4, self.keen * BLADE * SLOWS * 293.15 / self.room, 0.0),
        };
        // From 500 °C on a body can light others.
        let hot =
            self.hottest.iter().enumerate().filter(|(_, t)| **t > 770.0).fold(0, |m, (i, _)| m | 1u32 << i);
        let view = ViewData {
            eye: f3(mul(c.eye, CM)),
            lens: (c.lens * CM) as f32,
            into: f3(into),
            focus: (len(sub(c.target, c.eye)) * CM) as f32,
            right: f3(right),
            up: f3(up),
            size: f.size,
            frame: self.count,
            samples: f.samples,
            bodies: self.poses.len() as u32,
            band,
            bounces: f.bounces,
            low: low as f32,
            high: high as f32,
            hot,
            hots: hot.count_ones(),
            hurry: u32::from(f.brief < 400.0),
            parts,
            // Neighbours do not follow each other.
            part: (self.round % parts).reverse_bits().checked_shr(parts.leading_zeros() + 1).unwrap_or(0),
            late: self.round.clamp(1, parts),
            slab: Slab::of(heater),
            air: self.air.as_ref().map_or([0.0; 4], |a| a.1),
            air_n: self.air.as_ref().map_or([0; 4], |a| a.2),
            ..self.base
        };
        gpu.queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&view));
        if f.band == Band::Laser {
            self.laser.set(gpu, [c.eye, c.target, right, up], self.wide, &self.drifts, &self.swings);
        }
        if !self.still {
            self.speckle = self.count;
        }
        let settings = Settings {
            now: seat,
            was: self.seat,
            size: f.size,
            still: u32::from(self.still),
            forget,
            stirs: f.stirs,
            most,
            brief: most.min(f.brief),
            // A lucky way that finds a lamp in a mirror of a mirror would leave a white dot for long.
            cap: if f.smooth > 0 && band == 0 && self.exposure > 0.0 { 40.0 / self.exposure } else { 0.0 },
            fresh: f.samples as f32,
            before: past.as_ref().map_or(f.size, |p| p.size),
            clear: if f.moves { self.clear[usize::from(f.band != Band::Light)] } else { 0 },
            ..Default::default()
        };
        let mut back = [Back::of(&[Pose::default(); 2]); MOST + 1];
        for (b, p) in back.iter_mut().zip(&mut self.poses) {
            *b = Back::of(p);
            p[1] = p[0];
        }
        gpu.queue.write_buffer(&self.back, 0, bytemuck::cast_slice(&back));
        for i in 0..=ROUNDS {
            let s = Settings { step: 1 << i.saturating_sub(1), ..settings };
            gpu.queue.write_buffer(&self.settings, APART * i as u64, bytemuck::bytes_of(&s));
        }
        let small = [w.div_ceil(8), h.div_ceil(8)];
        for (i, way) in [[0, 0], [1, 0], [0, 1]].into_iter().enumerate() {
            let s = Halo { size: f.size, small, way, p: [0; 2] };
            gpu.queue.write_buffer(&self.halo, APART * i as u64, bytemuck::bytes_of(&s));
        }
        let (new, old) = (1 - self.turn, self.turn);
        let (now, was) = (if parts > 1 { self.sight } else { 1 - self.sight }, self.sight);
        let k = self.canvas.as_ref().expect("made above");
        let from = past.as_ref().unwrap_or(k);
        let slice = |buffer, i: u64, size: usize| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: APART * i,
                size: wgpu::BufferSize::new(size as u64),
            })
        };
        let p = &self.programs;
        let mut inks = &self.inks.as_ref().unwrap_or(&heater.atlas).view;
        let ink = self.dyed || self.inks.is_some();
        if f.band == Band::Light {
            let scene = Scene {
                view: &self.view,
                solids: [&self.sides, &self.bodies],
                state: &heater.state,
                optic: &self.optic,
                melts: &heater.atlas.view,
                soft: &heater.atlas.soft,
                inks,
                specks: &k.specks,
            };
            let photons = 0.25 * (w * h * f.samples / parts) as f64;
            // Where its light lands does not depend on where somebody looks from.
            let anew = most == 0.0 && past.is_none();
            let long = (f.brief / samples) as f64;
            self.sun.shine(gpu, e, &scene, self.holds(ink), photons, if anew { 0.0 } else { long }, f.moves);
        }
        let mut air = self.air.as_ref().map_or(&heater.atlas.view, |a| &a.0);
        let mut table = &self.laser.room;
        if let (Band::Stress, Some(([pulls, shears], all))) = (f.band, &self.stress) {
            (inks, air, table) = (pulls, shears, all);
        }
        let look = gpu.bind(
            &p.look_group,
            &[
                &[&self.view, &self.sides, &self.bodies, &heater.state, &self.optic, &k.fresh, &k.seen[now]]
                    .map(|b| b.as_entire_binding())[..],
                &[
                    wgpu::BindingResource::TextureView(&heater.atlas.view),
                    wgpu::BindingResource::Sampler(&heater.atlas.soft),
                    wgpu::BindingResource::TextureView(&self.films.view),
                    table.as_entire_binding(),
                    wgpu::BindingResource::TextureView(inks),
                    wgpu::BindingResource::TextureView(air),
                    self.sun.settings.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&self.sun.plate),
                    wgpu::BindingResource::TextureView(&self.sun.mist),
                    wgpu::BindingResource::TextureView(&self.sun.around),
                    k.specks.as_entire_binding(),
                ],
            ]
            .concat(),
        );
        let first = slice(&self.settings, 0, size_of::<Settings>());
        let rest = [
            &k.fresh,
            &k.seen[now],
            &from.light[old],
            &from.seen[was],
            &k.light[new],
            &k.work[0],
            &k.square[new],
            &from.square[old],
            &self.back,
        ]
        .map(|b| b.as_entire_binding());
        let blend = gpu.bind(&p.blend_group, &[&[first][..], &rest[..]].concat());
        let mut pass = e.begin_compute_pass(&Default::default());
        let tiles = [w.div_ceil(8), h.div_ceil(8)];
        let mut go = |p: &wgpu::ComputePipeline, g: &wgpu::BindGroup, [x, y]: [u32; 2]| {
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(x, y, 1);
        };
        let program = match f.band {
            Band::Xray(_) => &p.expose,
            Band::Laser => p.shine(gpu),
            Band::Air => p.bend(gpu),
            Band::Stress => p.cross(gpu),
            _ => {
                let sun = self.sun.shines() && f.band == Band::Light;
                p.look(gpu, self.films.any(), self.holds(ink), sun, false)
            }
        };
        go(program, &look, tiles);
        go(&p.blend, &blend, tiles);
        let group = p.smooth.get_bind_group_layout(0);
        let rounds = f.smooth.min(ROUNDS);
        for i in 0..rounds {
            let (from, to) = (&k.work[i as usize % 2], &k.work[1 - i as usize % 2]);
            let entries = [
                (0, slice(&self.settings, i as u64 + 1, size_of::<Settings>())),
                (1, from.as_entire_binding()),
                (2, k.seen[now].as_entire_binding()),
                (5, to.as_entire_binding()),
            ]
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
            let g = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &group,
                entries: &entries,
            });
            go(&p.smooth, &g, tiles);
        }
        self.shown = rounds as usize % 2;
        let less = small.map(|v| v.div_ceil(8));
        let round =
            [(&k.work[self.shown], &k.small[0]), (&k.small[0], &k.small[1]), (&k.small[1], &k.small[2])];
        for (i, (from, to)) in round.into_iter().enumerate() {
            let g = gpu.bind(
                &p.halo_group,
                &[
                    slice(&self.halo, i as u64, size_of::<Halo>()),
                    from.as_entire_binding(),
                    to.as_entire_binding(),
                ],
            );
            go(if i == 0 { &p.shrink } else { &p.blur }, &g, less);
        }
        drop(pass);
        if k.fetch.send(e, &k.small[0]) {
            self.sent = Some(f.band);
        }
        (self.turn, self.sight) = (new, now);
        self.seat = seat;
        self.band = Some(f.band);
        self.stale = false;
        self.metered &= !fresh_band;
    }
    /// What the sun brings as heat to everything that stands as the last picture shows it: whether anything has moved since the
    /// time before, and whether anything gets warmer or colder fast.
    pub fn warm(&mut self, gpu: &Gpu, e: &mut wgpu::CommandEncoder, heater: &Heater, changes: [bool; 2]) {
        // The colours of the eye are of no use here, nor what it writes to; the sun's own numbers are.
        let scene = Scene {
            view: &self.view,
            solids: [&self.sides, &self.bodies],
            state: &heater.state,
            optic: &self.optic,
            melts: &heater.atlas.view,
            soft: &heater.atlas.soft,
            inks: &self.inks.as_ref().unwrap_or(&heater.atlas).view,
            specks: &self.scale,
        };
        let ink = self.dyed || self.inks.is_some();
        self.bask.run(gpu, e, &self.sun, heater, &scene, self.holds(ink), changes);
    }
    /// Into how many parts the last picture fell, of which one got new samples.
    pub fn parts(&self) -> u32 {
        if self.round > 0 { self.parts } else { 1 }
    }
    /// After the commands of [`Self::frame`] were handed over: ask for what the light meter needs, and use what came.
    pub fn meter(&mut self, seconds: f64) {
        let Some(k) = &self.canvas else { return };
        // What is on its way from a look through something else says nothing about light.
        if let Some(mut light) = k.fetch.take::<[f32; 4]>()
            && [self.band, self.sent] == [Some(Band::Light); 2]
        {
            light.truncate(k.size[0].div_ceil(8) as usize * k.size[1].div_ceil(8) as usize);
            let mut y: Vec<f32> = light.iter().map(|l| l[1]).filter(|y| y.is_finite()).collect();
            y.sort_by(f32::total_cmp);
            if !y.is_empty() {
                let mean = (y.iter().map(|v| (v.max(1e-9)).ln()).sum::<f32>() / y.len() as f32).exp();
                let top = y[(y.len() - 1) * 985 / 1000];
                // As a photographer measures it: by the light that falls on the bench, so that dark things stay dark. Without
                // much light, by the picture itself. And whatever is large and glows may be twice as bright as white.
                let sun = (SUNNY * self.sun.lux()).min(self.sun.glow().unwrap_or(f64::MAX)).max(self.pale);
                let falls = std::f32::consts::PI / self.lux.max(sun).max(1e-6) as f32;
                let want = falls.min(0.12 / mean.max(1e-9)).min(2.0 / top.max(1e-9)).clamp(1e-9, 1e6);
                if self.metered {
                    let k = 1.0 - (-seconds * 3.0).exp() as f32;
                    self.exposure *= (want / self.exposure).powf(k);
                } else {
                    self.exposure = want;
                    self.metered = true;
                }
            }
        }
        k.fetch.ask();
    }
    pub fn paint(
        &self,
        gpu: &Gpu,
        e: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        out: [u32; 2],
        d: &Develop,
    ) {
        let Some(k) = &self.canvas else { return };
        let (band, high) = match self.band {
            Some(Band::Heat) => (1, d.scale[1]),
            Some(Band::Xray(_)) => (2, 6.0),
            Some(Band::Laser) => (3, 1.0),
            Some(Band::Air) => (4, 1.0),
            _ => (0, 0.0),
        };
        let show = Show {
            out: out.map(|v| v as f32),
            size: k.size.map(|v| v as f32),
            exposure: match self.band {
                Some(Band::Laser) => 1.7,
                // All the light that comes from the lamp is as bright as white paper.
                Some(Band::Stress) => 1.0,
                _ => self.exposure,
            } * 2f32.powf(d.stops),
            band,
            low: d.scale[0] as f32,
            high: high as f32,
            glare: d.glare,
            speckle: self.speckle,
            ..Default::default()
        };
        gpu.queue.write_buffer(&self.show, 0, bytemuck::bytes_of(&show));
        let g = gpu.bind(
            &self.programs.paint_group,
            &[&self.show, &k.work[self.shown], &k.seen[self.sight], &self.scale, &k.small[2]]
                .map(|b| b.as_entire_binding()),
        );
        let colour = wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        };
        let mut pass = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(colour)],
            ..Default::default()
        });
        pass.set_pipeline(&self.programs.paint);
        pass.set_bind_group(0, &g, &[]);
        pass.draw(0..3, 0..1);
    }
    /// Mean of all samples in every pixel, unsmoothed: X, Y, Z, or band radiance in W/m²/sr, or the share of X-rays that
    /// arrive. Waits, so only for programs without a screen.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn light(&self, gpu: &Gpu) -> Result<Vec<[f32; 4]>, String> {
        super::wait_for(gpu, &self.canvas.as_ref().ok_or("nothing was drawn")?.light[self.turn])
    }
}
fn side(s: &Side, kind: u32) -> SideData {
    let (tip, way) = s.tip.unwrap_or_default();
    SideData {
        a: [s.a[0], s.a[1], s.a[2]].map(|v| (v / CM) as f32),
        m: [s.a[3], s.a[4], s.a[5]].map(|v| (v / CM) as f32),
        b: f3(s.b),
        c: (s.c * CM) as f32,
        kind: kind | if s.tip.is_some() { 4 } else { 0 },
        tip: f3(mul(tip, CM)),
        way: f3(way),
        ..Default::default()
    }
}
/// Whether anything in here is a clear liquid, or could become one.
fn watery(w: &World) -> bool {
    w.bodies
        .iter()
        .any(|b| !b.part.material.opaque() && b.part.skin.is_none() && b.part.material.wets().is_some())
}
/// Whether something has begun to melt, or is so hot that it will at once.
fn molten(w: &World) -> bool {
    w.bodies.iter().any(|b| b.blob.is_some() || b.part.material.melts().is_some_and(|t| b.kelvin >= t))
}
/// Whether there is dye in here from the start.
fn dyed(w: &World) -> bool {
    !w.inks.is_empty() || w.bodies.iter().any(|b| b.part.dyed > 0.0)
}
/// The cosines of the angles at which a melt meets what it lies on, in one number: creeping on, drawing back.
fn lean(b: &Blob) -> u32 {
    let [back, on] = b.lean.map(|c| (c * 32767.0).round() as i16 as u16 as u32);
    on | back << 16
}
/// What meets the light in this world, everything once. Where something covered by a skin melts, the skin is gone. Right after
/// every metal that gets a film of oxide comes that oxide.
fn faces(w: &World) -> Vec<&'static Material> {
    let mut faces: Vec<&'static Material> = vec![];
    for m in w.bodies.iter().flat_map(|b| [b.part.face(), b.part.material.melted()]) {
        if !faces.iter().any(|f| std::ptr::eq(*f, m)) {
            faces.push(m);
            faces.extend(m.oxide().map(|o| o.matter()));
        }
    }
    faces
}
/// The index of refraction of every surface in this world, by wavelength and temperature; then the eye and the daylight.
fn optics(gpu: &Gpu, w: &World) -> wgpu::Buffer {
    let seen = |i: usize| if i < SEEN { 0.38 + 0.005 * i as f64 } else { 7.5 + 0.1 * (i - SEEN) as f64 };
    let mut optic = indices(w, &seen);
    for i in 0..SEEN {
        let nm = 380.0 + 5.0 * i as f64;
        let [x, y, z] = observer(nm);
        optic.extend([[x as f32, y as f32], [z as f32, daylight(nm) as f32]]);
    }
    gpu.filled("optic", &optic, wgpu::BufferUsages::STORAGE)
}
/// The same for everything that the sun sends, as `slot` in optics.wgsl has it with `SUNNY`.
fn sunny(gpu: &Gpu, w: &World) -> wgpu::Buffer {
    const ROW: usize = SEEN + WARM;
    let um = |i: usize| 0.3 * (4.0f64 / 0.3).powf(i as f64 / (ROW - 1) as f64);
    gpu.filled("sunny optic", &indices(w, &um), wgpu::BufferUsages::STORAGE)
}
/// What every face does with light of `um(i)` micrometres, at every level of temperature.
fn indices(w: &World, um: &dyn Fn(usize) -> f64) -> Vec<[f32; 2]> {
    let row = (0..SEEN + WARM).map(um);
    let mut all = vec![];
    for m in faces(w) {
        for l in 0..LEVELS {
            let t = 250.0 + 300.0 * l as f64;
            all.extend(row.clone().map(|um| {
                let i = m.index(um, t);
                // Light that comes back from below the surface stands here as less than none that dies there.
                [i.n as f32, if m.opaque() && !m.metal { -m.white(um) as f32 } else { i.k as f32 }]
            }));
        }
    }
    // As if it were one more surface: what one milligram of dye in a litre adds to the index.
    let dye = |um: f64| [0.0, (Dye::blue().fades(um) * um * 1e-6 / (4.0 * std::f64::consts::PI)) as f32];
    (0..LEVELS).for_each(|_| all.extend(row.clone().map(dye)));
    all
}
fn base(w: &World) -> ViewData {
    let room = Room::of(w);
    ViewData {
        room: w.room as f32,
        ambient: room.walls as f32,
        lamps: if w.lux > 0.0 { 3 } else { 0 },
        liquid: u32::MAX,
        bench: room.bench as f32,
        bare: u32::from(w.bare),
        dye: faces(w).len() as u32,
        parts: 1,
        late: 1,
        lamp: room.lamps.map(|l| Lamp {
            mid: f3(mul(l.mid, CM)),
            area: (l.area() * CM * CM) as f32,
            u: f3(mul(l.u, CM)),
            v: f3(mul(l.v, CM)),
            out: f3(l.out),
            bright: l.bright as f32,
            ..Default::default()
        }),
        ..Zeroable::zeroed()
    }
}
/// What a black body sends into the heat camera, W/m²/sr.
pub fn heat_radiance(kelvin: f64) -> f64 {
    let [lo, hi] = HEAT_BAND;
    let n = 120;
    (0..n).map(|i| planck((lo + (hi - lo) * (i as f64 + 0.5) / n as f64) * 1e-6, kelvin) * 1e-6).sum::<f64>()
        * (hi - lo)
        / n as f64
}
/// Kelvin of a black body at even steps of the root of the radiance.
fn heat_scale() -> Vec<[f32; 4]> {
    let kelvin: Vec<f64> = (0..600).map(|i| 120.0 * (4300.0f64 / 120.0).powf(i as f64 / 599.0)).collect();
    let root: Vec<f64> = kelvin.iter().map(|k| heat_radiance(*k).sqrt()).collect();
    let most = root[599];
    (0..1024)
        .map(|i| {
            let x = most * i as f64 / 1023.0;
            let j = root.partition_point(|r| *r <= x).clamp(1, 599);
            let f = ((x - root[j - 1]) / (root[j] - root[j - 1])).clamp(0.0, 1.0);
            [(kelvin[j - 1] + (kelvin[j] - kelvin[j - 1]) * f) as f32, most as f32, 0.0, 0.0]
        })
        .collect()
}
impl Canvas {
    fn new(gpu: &Gpu, size: [u32; 2], sunny: bool) -> Self {
        use wgpu::BufferUsages as U;
        let n = size[0] as u64 * size[1] as u64;
        let small = 16 * size[0].div_ceil(8) as u64 * size[1].div_ceil(8) as u64;
        let make = |label, bytes| gpu.room(label, bytes, U::STORAGE | U::COPY_SRC);
        Self {
            size,
            fresh: make("fresh", 16 * n),
            seen: [0, 1].map(|_| make("seen", 16 * n)),
            light: [0, 1].map(|_| make("light", 16 * n)),
            square: [0, 1].map(|_| make("square", 4 * n)),
            work: [0, 1].map(|_| make("work", 16 * n)),
            small: [0, 1, 2].map(|_| make("small", small)),
            specks: make("specks", if sunny { 12 * n } else { 0 }),
            sunny,
            fetch: Fetch::new(gpu, small),
        }
    }
}
impl EyePrograms {
    /// Ask for this one early, too: a browser translates it in the background.
    pub fn shine(&self, gpu: &Gpu) -> &wgpu::ComputePipeline {
        self.shine.get_or_init(|| gpu.program(&self.look_group, &self.eye, "shine"))
    }
    /// And this one.
    pub fn bend(&self, gpu: &Gpu) -> &wgpu::ComputePipeline {
        self.bend.get_or_init(|| gpu.program(&self.look_group, &self.eye, "bend"))
    }
    /// And this one.
    pub fn cross(&self, gpu: &Gpu) -> &wgpu::ComputePipeline {
        self.cross.get_or_init(|| gpu.program(&self.look_group, &self.eye, "cross_"))
    }
    fn look(&self, gpu: &Gpu, film: bool, holds: Holds, sun: bool, spare: bool) -> &wgpu::ComputePipeline {
        let which = holds.kind() + Holds::KINDS * (usize::from(film) + 2 * usize::from(sun));
        self.looks[which].get_or_init(|| {
            let [melts, water, ink] = holds.constants();
            let with = [("FILM", f64::from(film)), melts, water, ink, ("SUN", f64::from(sun))];
            let make = if spare { Gpu::spare } else { Gpu::program_with };
            make(gpu, &self.look_group, &self.eye, "look", &with)
        })
    }
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        use wgpu::ShaderStages as At;
        let eye = gpu.shader(
            "eye",
            concat!(
                include_str!("beam.wgsl"),
                include_str!("solid.wgsl"),
                include_str!("optics.wgsl"),
                include_str!("eye.wgsl")
            ),
        );
        let develop = gpu.shader("develop", include_str!("develop.wgsl"));
        let halo = gpu.shader("halo", include_str!("halo.wgsl"));
        let paint = gpu.shader("paint", include_str!("paint.wgsl"));
        let look_group = gpu.group("urrrrwwtstrttutttw", At::COMPUTE);
        let blend_group = gpu.group("urrrrwwwru", At::COMPUTE);
        let halo_group = gpu.group("urw", At::COMPUTE);
        let paint_group = gpu.group("urrrr", At::FRAGMENT);
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&paint_group)],
            immediate_size: 0,
        });
        let me = Self {
            looks: Default::default(),
            expose: gpu.program(&look_group, &eye, "expose"),
            shine: OnceLock::new(),
            bend: OnceLock::new(),
            cross: OnceLock::new(),
            blend: gpu.program(&blend_group, &develop, "blend"),
            smooth: gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("smooth"),
                layout: None,
                module: &develop,
                entry_point: Some("smooth_"),
                compilation_options: Default::default(),
                cache: None,
            }),
            shrink: gpu.program(&halo_group, &halo, "shrink"),
            blur: gpu.program(&halo_group, &halo, "blur"),
            paint: gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("paint"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &paint,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &paint,
                    entry_point: Some("paint"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            }),
            eye,
            look_group,
            blend_group,
            halo_group,
            paint_group,
        };
        // The one that the first bench begins with.
        me.look(gpu, false, Holds::default(), false, false);
        me
    }
}
/// Which body a way from the camera meets first, where, and in the body's own coordinates.
pub fn point_at(w: &World, o: V, d: V, section: Option<Section>) -> Option<(usize, V, f64)> {
    let mut best: Option<(usize, V, f64)> = None;
    for (i, b) in w.bodies.iter().enumerate() {
        let cut = section.map(|c| c.plane(b));
        if let Some(blob) = &b.blob {
            if let Some(m) = blob.meet(o, d, 0.0, cut)
                && best.is_none_or(|b| m.t < b.2)
            {
                best = Some((i, mad(o, d, m.t), m.t));
            }
            continue;
        }
        let mut s = b.part.solid.clone();
        if let Some((at, n)) = cut {
            s.cut.push(vec![Side::plane(mul(b.pose.inner_way(n), -1.0), b.pose.inner(at))]);
        }
        let (p, q) = (b.pose.inner(o), b.pose.inner_way(d));
        if let Some(m) = s.meet(p, q, 0.0, false)
            && best.is_none_or(|b| m.t < b.2)
        {
            best = Some((i, mad(p, q, m.t), m.t));
        }
    }
    best
}
/// What is seen through clear bodies, `through` says which: the body, the place on it in its own coordinates, and in the
/// room. Light bends on its way there, so that things under water are not where they seem to be. `wets` is told every time
/// that the way goes on in a liquid: in which, from where, and in which direction.
pub fn point_through(
    w: &World,
    o: V,
    d: V,
    through: impl Fn(usize) -> bool,
    mut wets: impl FnMut(usize, V, V),
) -> Option<(usize, V, V)> {
    let index =
        |i: Option<usize>| i.map_or(1.0, |i| w.bodies[i].part.face().index(0.55, w.bodies[i].kelvin).n);
    let liquid = |p: V| {
        let holds = |i: &usize| {
            // Beside a wall its form is known to a part of a cube.
            w.bodies[*i].blob.as_ref().is_some_and(|b| b.away(p) < 0.5 * b.basin.step)
        };
        (0..w.bodies.len()).filter(|i| through(*i)).find(holds)
    };
    let (mut o, mut d) = (o, d);
    // The solid that it is in, and the liquid around that.
    let (mut inside, mut wet) = (None, None);
    for _ in 0..12 {
        // Only right after it has gone in or out, the same border may not be met again.
        let from = 1e-7;
        let (p, n, next, soaked) = if let Some(i) = inside {
            let b: &crate::world::Body = &w.bodies[i];
            let m = b.part.solid.meet(b.pose.inner(o), b.pose.inner_way(d), from, true)?;
            let p = mad(o, d, m.t);
            (p, b.pose.outer_way(m.normal), None, liquid(mad(p, d, 1e-4)))
        } else {
            let mut best: Option<(usize, Meet)> = None;
            for (i, b) in w.bodies.iter().enumerate().filter(|(i, _)| Some(*i) != wet) {
                let hit = match &b.blob {
                    Some(blob) => blob.meet(o, d, from, None),
                    None => b.part.solid.meet(b.pose.inner(o), b.pose.inner_way(d), from, false),
                };
                if let Some(m) = hit.filter(|m| best.is_none_or(|b| m.t < b.1.t)) {
                    best = Some((i, m));
                }
            }
            let (i, m) = best?;
            let (b, p) = (&w.bodies[i], mad(o, d, m.t));
            if !through(i) {
                return b.blob.is_none().then(|| (i, b.pose.inner(p), p));
            }
            if b.blob.is_some() {
                (p, m.normal, None, Some(i))
            } else {
                (p, mul(b.pose.outer_way(m.normal), -1.0), Some(i), wet)
            }
        };
        let was = index(inside.or(wet));
        let is = index(next.or(soaked));
        // Snell, with the normal on the side that the light goes to.
        let n = if dot(n, d) < 0.0 { mul(n, -1.0) } else { n };
        let (e, c) = (was / is, dot(n, d));
        let rest = 1.0 - e * e * (1.0 - c * c);
        if rest < 0.0 {
            return None;
        }
        d = unit(add(mul(d, e), mul(n, rest.sqrt() - e * c)));
        (o, inside, wet) = (p, next, soaked);
        if let (None, Some(i)) = (inside, wet) {
            wets(i, o, d);
        }
    }
    None
}
