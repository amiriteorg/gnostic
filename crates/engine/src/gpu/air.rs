//! The air around things, and how it rises from what is warm: see `air.wgsl`.
use super::{Atlas, Eye, Fetch, Glow, Gpu, Heater, Slab};
use crate::{
    MOST, World,
    heat::{STEPS, air},
    vec::*,
};
use bytemuck::{Pod, Zeroable};

/// Cubes that the air is cut into, about.
const CUBES: f64 = 300_000.0;
/// How often the cubes of the pressure become twice as wide.
const LEVELS: usize = 4;
/// How often it goes through all of them in one step.
const ROUNDS: usize = 1;
/// Cubes that the fastest air may go in one step, and in one part of it.
const FAR: f64 = 5.0;
const NEAR: f64 = 0.8;
/// Joules that a cubic metre of any air takes for getting twice as warm as it is, at one atmosphere.
const SWELLS: f64 = 101_325.0 * 1006.0 / 287.05;
/// How much lighter than air the vapour of water makes a place for each joule that it took with it, against what a joule of
/// warmth does.
const VAPOUR: f64 = 0.073;
/// How much slower light is in the air of a room at 20 °C than in a vacuum, in the middle of the spectrum (Ciddor 1996).
pub const SLOWS: f64 = 2.72e-4;
/// Metres per second by which the air of a closed, quiet room wanders about, and how often: radians per second.
const WANDERS: [(f64, [f64; 2]); 3] = [(0.014, [0.83, -0.61]), (0.008, [-1.91, 1.57]), (0.004, [4.3, 3.7])];
/// Bytes between two uniforms.
const APART: u64 = 256;

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Uniform {
    n: [u32; 3],
    colour: u32,
    grid: [u32; 3],
    moves: u32,
    from: [u32; 2],
    next: [u32; 2],
    all: u32,
    base: u32,
    dt: f32,
    part: f32,
    carry: f32,
    carry_part: f32,
    warm: f32,
    rub: f32,
    lo: [f32; 3],
    h: f32,
    room: f32,
    falls: f32,
    edge: f32,
    scale: f32,
    wind: [f32; 2],
    gust: [f32; 2],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Hull {
    lo: [f32; 3],
    h: f32,
    grid: [u32; 3],
    bodies: u32,
    slab: Slab,
    room: f32,
    bare: u32,
    patches: u32,
    each: f32,
    dt: f32,
    pad: [f32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Move {
    mid: [f32; 4],
    speed: [f32; 4],
    turn: [f32; 4],
}
/// The same for every world.
#[derive(Clone)]
pub struct AirPrograms {
    layouts: [wgpu::BindGroupLayout; 2],
    all: [wgpu::ComputePipeline; 11],
    hull_layout: wgpu::BindGroupLayout,
    hull: [wgpu::ComputePipeline; 2],
}
impl AirPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let stage = wgpu::ShaderStages::COMPUTE;
        let layouts = [gpu.group("drwrwwwrwu", stage), gpu.group("ttso", stage)];
        let shader = gpu.shader("air", include_str!("air.wgsl"));
        let names = ["carry", "guess", "mend", "aim", "merge", "relax", "ask", "hear", "push", "show", "rub"];
        let all = names.map(|n| gpu.program_in(&[&layouts[0], &layouts[1]], &shader, n, &[]));
        let hull_layout = gpu.group("urrrrrwwrts", stage);
        let text = concat!(include_str!("solid.wgsl"), include_str!("hull.wgsl"));
        let shader = gpu.shader("hull", text);
        let hull = ["stand", "give"].map(|n| gpu.program(&hull_layout, &shader, n));
        Self { layouts, all, hull_layout, hull }
    }
}
/// One round of the pressure: how many cubes, and where they begin among all cubes and all faces.
#[derive(Clone, Copy)]
struct Level {
    n: [usize; 3],
    cubes: usize,
    faces: usize,
}
pub struct Air {
    programs: AirPrograms,
    /// The lower corner in metres, the width of a cube, and how many there are.
    pub lo: V,
    pub step: f64,
    pub n: [usize; 3],
    levels: Vec<Level>,
    uniform: wgpu::Buffer,
    hull: wgpu::Buffer,
    moves: wgpu::Buffer,
    warms: wgpu::Buffer,
    #[cfg(not(target_arch = "wasm32"))]
    went: [wgpu::Buffer; 2],
    thin: [wgpu::Buffer; 2],
    open: wgpu::Buffer,
    heats: wgpu::Buffer,
    /// By turns of the speeds and of the warmth.
    bound: [[wgpu::BindGroup; 2]; 2],
    /// For friction, for the first guess, for what corrects it, and for the picture at the end.
    pictures: [wgpu::BindGroup; 4],
    now: Atlas,
    turns: [usize; 2],
    base: Uniform,
    room: f64,
    gravity: f64,
    /// The fastest air, in m/s, as far as was heard; the last step in seconds.
    fast: f64,
    last: f64,
    news: Fetch,
    /// Nobody knows yet where the bodies are.
    fresh: bool,
    /// Seconds since it was still.
    pub age: f64,
    /// How much the air of the room wanders, against a quiet one.
    pub draught: f64,
}
/// What the air has to know about the things in it.
pub struct Around<'a> {
    pub world: &'a World,
    pub heater: &'a Heater,
    pub glow: &'a Glow,
    pub eye: &'a Eye,
    /// The middle of every body, its speed and how it turns, if any moves.
    pub moves: Option<Vec<[V; 3]>>,
}
impl Air {
    /// The corners of the room that is worth looking at: things, and above them what rises from them.
    pub fn space(w: &World) -> [V; 2] {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for b in &w.bodies {
            let s = &b.part.solid;
            for i in 0..8 {
                let p = b.pose.outer([0, 1, 2].map(|k| if i >> k & 1 == 0 { s.lo[k] } else { s.hi[k] }));
                for k in 0..3 {
                    (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
                }
            }
        }
        if w.bodies.is_empty() {
            (lo, hi) = ([-0.02, -0.02, 0.0], [0.02, 0.02, 0.02]);
        }
        let wide = 0.5 * (hi[0] - lo[0] + hi[1] - lo[1]);
        // Warm air goes up in a thread; cold air falls down and spreads on the bench.
        let than = |by: f64| w.bodies.iter().any(|b| by * (b.kelvin - w.room) > 1.0);
        let (warm, cold) = (than(1.0), than(-1.0));
        let side = if cold { (1.5 * wide).max(0.045) } else { (0.4 * wide).max(0.02) };
        let high = if warm || !cold { (1.7 * wide).max(0.11) } else { (1.0 * wide).max(0.06) };
        let floor = if w.bare { lo[2] - high } else { 0.0 };
        ([lo[0] - side, lo[1] - side, floor], [hi[0] + side, hi[1] + side, hi[2] + high]).into()
    }
    pub fn new(gpu: &Gpu, programs: &AirPrograms, w: &World, heater: &Heater) -> Self {
        Self::with(gpu, programs, w, heater, CUBES)
    }
    /// In about so many cubes.
    pub fn with(gpu: &Gpu, programs: &AirPrograms, w: &World, heater: &Heater, cubes: f64) -> Self {
        let [lo, hi] = Self::space(w);
        let size = sub(hi, lo);
        let step = (size.iter().product::<f64>() / cubes).cbrt();
        let whole = 1 << (LEVELS - 1);
        let n = size.map(|s| ((s / step / whole as f64).round() as usize).max(4) * whole);
        let lo = [
            0.5 * (lo[0] + hi[0]) - 0.5 * step * n[0] as f64,
            0.5 * (lo[1] + hi[1]) - 0.5 * step * n[1] as f64,
            lo[2],
        ];
        let (mut levels, mut cubes, mut faces) = (vec![], 0, 0);
        for l in 0..LEVELS {
            let n = n.map(|n| n >> l);
            levels.push(Level { n, cubes, faces });
            cubes += n.iter().product::<usize>();
            faces += n.iter().map(|n| n + 1).product::<usize>();
        }
        use wgpu::BufferUsages as U;
        let places = (n[0] + 1) * (n[1] + 1) * (n[2] + 1);
        let first: usize = n.iter().product();
        let empty = |label, floats: usize, more| gpu.filled(label, &vec![0f32; floats], U::STORAGE | more);
        let went = [0, 1].map(|_| empty("air speed", 4 * places, U::COPY_SRC));
        let thin = [0, 1].map(|_| empty("air lightness", first, U::COPY_SRC));
        let press = empty("air pressure", 2 * cubes, U::COPY_SRC);
        let face = gpu.room("air faces", 16 * faces as u64, U::STORAGE);
        let open = gpu.room("air open", 16 * places as u64, U::STORAGE | U::COPY_SRC);
        let heats = empty("air heats", first + 1, U::COPY_SRC);
        let uniform = gpu.room("air", APART * 2 * LEVELS as u64, U::UNIFORM);
        let hull = gpu.room("hull", size_of::<Hull>() as u64, U::UNIFORM);
        let moves = gpu.room("air moves", size_of::<Move>() as u64 * (MOST as u64 + 1), U::UNIFORM);
        let mut warms = vec![0f32; STEPS * (w.bodies.len() + 1)];
        for (i, f) in heater.fields.iter().enumerate().filter_map(|(i, f)| Some((i, f.as_ref()?))) {
            for (to, (warm, all)) in warms[i * STEPS..].iter_mut().zip(f.law.warmth.iter().zip(&f.law.air)) {
                *to = (warm + VAPOUR * (all - warm)) as f32;
            }
        }
        let warms = gpu.filled("air warms", &warms, U::STORAGE);
        let [now, then, none, aside] =
            [n.map(|n| n + 1), n.map(|n| n + 1), [1; 3], [1; 3]].map(|n| Atlas::new(gpu, n));
        let bound = [0, 1].map(|i| {
            [0, 1].map(|k| {
                let one = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform,
                    offset: 0,
                    size: wgpu::BufferSize::new(size_of::<Uniform>() as u64),
                });
                let all =
                    [&went[i], &went[1 - i], &thin[k], &thin[1 - k], &press, &face, &open, &heats, &moves]
                        .map(|b| b.as_entire_binding());
                gpu.bind(&programs.layouts[0], &[&[one][..], &all[..]].concat())
            })
        });
        let pictures =
            [(&now, &none, &then), (&then, &none, &now), (&then, &now, &aside), (&none, &none, &now)].map(
                |(a, b, to)| {
                    let view = |t: &'_ Atlas| t.view.clone();
                    let [a, b, to] = [view(a), view(b), view(to)];
                    gpu.bind(
                        &programs.layouts[1],
                        &[
                            wgpu::BindingResource::TextureView(&a),
                            wgpu::BindingResource::TextureView(&b),
                            wgpu::BindingResource::Sampler(&now.soft),
                            wgpu::BindingResource::TextureView(&to),
                        ],
                    )
                },
            );
        let base = Uniform {
            grid: n.map(|n| n as u32),
            all: cubes as u32,
            base: u32::from(!w.bare),
            lo: lo.map(|v| v as f32),
            h: step as f32,
            room: w.room as f32,
            ..Default::default()
        };
        Self {
            programs: programs.clone(),
            lo,
            step,
            n,
            levels,
            uniform,
            hull,
            moves,
            warms,
            #[cfg(not(target_arch = "wasm32"))]
            went,
            thin,
            open,
            heats,
            bound,
            pictures,
            now,
            turns: [0; 2],
            base,
            room: w.room,
            gravity: if w.air { w.gravity } else { 0.0 },
            fast: 0.0,
            last: 1.0,
            news: Fetch::new(gpu, 64),
            fresh: true,
            age: 0.0,
            draught: 1.0,
        }
    }
    /// Whether this place lies in it.
    pub fn holds(&self, p: V) -> bool {
        (0..3).all(|k| p[k] >= self.lo[k] - 1e-3 && p[k] <= self.lo[k] + self.n[k] as f64 * self.step + 1e-3)
    }
    /// Speeds and how much lighter it is than in the room, for those who look.
    pub fn picture(&self) -> &Atlas {
        &self.now
    }
    /// What the card said about its speed.
    pub fn hear(&mut self) {
        if let Some(v) = self.news.take::<i32>() {
            self.fast = 1e-4 * f64::from(v[0]);
        }
    }
    pub fn ask(&self) {
        self.news.ask();
    }
    /// How the air of the room goes after so many seconds: no room is quite still.
    fn wind(&self, seconds: f64) -> [f64; 2] {
        [0, 1].map(|k| self.draught * WANDERS.iter().map(|(v, w)| v * (w[k] * seconds).sin()).sum::<f64>())
    }
    /// How fast it may be by now: what was heard is some pictures old, and something hot may have begun to lift it since.
    fn quick(&self) -> f64 {
        1.25 * self.fast + 0.03 + if self.age < 0.3 { 0.5 * self.gravity * 0.1 } else { 0.0 }
    }
    /// The longest step in which it can be followed, in seconds.
    pub fn stride(&self) -> f64 {
        (FAR * self.step / self.quick()).min(0.22 * self.step.powi(2) / air(self.room).1)
    }
    /// What a step costs, in boxes of the heater.
    pub fn toil(&self) -> f64 {
        4.0 * self.n.iter().product::<usize>() as f64
    }
    /// Goes on for so many seconds. Says what that cost, in boxes of the heater.
    pub fn run(&mut self, gpu: &Gpu, e: &mut wgpu::CommandEncoder, seconds: f64, around: &Around) -> f64 {
        let steps = ((seconds / self.stride()).ceil() as usize).clamp(1, 8);
        let (dt, h) = (seconds / steps as f64, self.step);
        let w = around.world;
        let (k, nu) = air(self.room);
        let warm = k * self.room / SWELLS * dt / (h * h);
        let parts = ((self.quick() * dt / h / NEAR).max(warm / 0.07).ceil() as usize).clamp(1, 12);
        let part = dt / parts as f64;
        let [from, to] = [self.age, self.age + seconds].map(|t| self.wind(t));
        let base = Uniform {
            dt: dt as f32,
            part: part as f32,
            carry: (dt / h) as f32,
            carry_part: (part / h) as f32,
            warm: (warm / parts as f64) as f32,
            rub: (nu * dt / (h * h)) as f32,
            falls: (self.gravity * dt) as f32,
            scale: (dt / self.last) as f32,
            wind: self.wind(self.age + 0.5 * seconds).map(|v| v as f32),
            gust: [0, 1].map(|k| ((to[k] - from[k]) / steps as f64) as f32),
            moves: u32::from(around.moves.is_some()),
            ..self.base
        };
        self.last = dt;
        for (i, l) in self.levels.iter().enumerate() {
            // A wall of cubes that are 2, 4, 8 times as wide is not that much farther from what lies outside.
            let far = |l: usize| (1 << l) as f64 / (0.5 * (1 << l) as f64 + 0.5);
            let next = self.levels.get(i + 1).unwrap_or(l);
            for colour in 0..2 {
                let all = Uniform {
                    n: l.n.map(|n| n as u32),
                    colour,
                    from: [l.cubes as u32, l.faces as u32],
                    next: [next.cubes as u32, next.faces as u32],
                    edge: (far(i + 1) / far(i)) as f32,
                    ..base
                };
                let place = APART * (2 * i as u64 + u64::from(colour));
                gpu.queue.write_buffer(&self.uniform, place, bytemuck::bytes_of(&all));
            }
        }
        if let Some(m) = &around.moves {
            let f4 = |v: V| [v[0] as f32, v[1] as f32, v[2] as f32, 0.0];
            let all: Vec<Move> =
                m.iter().map(|[a, b, c]| Move { mid: f4(*a), speed: f4(*b), turn: f4(*c) }).collect();
            gpu.queue.write_buffer(&self.moves, 0, bytemuck::cast_slice(&all));
        }
        let hull = Hull {
            lo: self.lo.map(|v| (100.0 * v) as f32),
            h: (100.0 * h) as f32,
            grid: self.base.grid,
            bodies: w.bodies.len() as u32,
            slab: Slab::of(around.heater),
            room: self.room as f32,
            bare: u32::from(w.bare),
            patches: around.glow.pieces(),
            each: (1.0 / (SWELLS * h.powi(3))) as f32,
            dt: dt as f32,
            pad: [0.0; 3],
        };
        gpu.queue.write_buffer(&self.hull, 0, bytemuck::bytes_of(&hull));
        let [sides, bodies] = around.eye.solids();
        let heater = around.heater;
        let all = [
            &self.hull,
            sides,
            bodies,
            &heater.state,
            around.glow.patches(),
            &self.warms,
            &self.open,
            &self.heats,
        ]
        .map(|b| b.as_entire_binding());
        let melts = [
            wgpu::BindingResource::TextureView(&heater.atlas.view),
            wgpu::BindingResource::Sampler(&heater.atlas.soft),
        ];
        let hulls = [0, 1].map(|k| {
            let all = [&all[..], &[self.thin[k].as_entire_binding()], &melts[..]].concat();
            gpu.bind(&self.programs.hull_layout, &all)
        });
        let fours = |n: [usize; 3]| n.map(|n| (n as u32).div_ceil(4));
        let (cubes, places) = (fours(self.n), fours(self.n.map(|n| n + 1)));
        let [carry, guess, mend, aim, merge, relax, ask, hear, push, show, rub] = &self.programs.all;
        let bound = &self.bound;
        let pictures = &self.pictures;
        let last = self.levels.len() - 1;
        for i in 0..steps {
            // What is warm gives less to air that has become warm.
            e.clear_buffer(&self.heats, 0, None);
            let mut pass = e.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &hulls[self.turns[1]], &[]);
            if self.fresh || around.moves.is_some() && i == 0 {
                pass.set_pipeline(&self.programs.hull[0]);
                pass.dispatch_workgroups(places[0], places[1], places[2]);
                self.fresh = false;
            }
            if w.air && hull.patches > 0 {
                pass.set_pipeline(&self.programs.hull[1]);
                pass.dispatch_workgroups(hull.patches.div_ceil(64), 1, 1);
            }
            let mut go =
                |p: &wgpu::ComputePipeline, [i, k]: [usize; 2], picture: usize, which: usize, n: [u32; 3]| {
                    pass.set_pipeline(p);
                    pass.set_bind_group(0, &bound[i][k], &[(APART as usize * which) as u32]);
                    pass.set_bind_group(1, &pictures[picture], &[]);
                    pass.dispatch_workgroups(n[0], n[1], n[2]);
                };
            for _ in 0..parts {
                go(carry, self.turns, 2, 0, cubes);
                self.turns[1] = 1 - self.turns[1];
            }
            go(rub, self.turns, 0, 0, places);
            self.turns[0] = 1 - self.turns[0];
            let t = self.turns;
            go(guess, t, 1, 0, places);
            go(mend, t, 2, 0, places);
            go(aim, t, 2, 0, places);
            for (l, next) in self.levels[1..].iter().enumerate() {
                go(merge, t, 2, 2 * l, fours(next.n.map(|n| n + 1)));
            }
            let halves = |l: usize| {
                let [x, y, z] = self.levels[l].n;
                fours([x / 2, y, z])
            };
            for _ in 0..ROUNDS {
                for l in 0..last {
                    go(relax, t, 2, 2 * l, halves(l));
                    go(relax, t, 2, 2 * l + 1, halves(l));
                    go(ask, t, 2, 2 * l, fours(self.levels[l + 1].n));
                }
                for i in 0..20 {
                    go(relax, t, 2, 2 * last + i % 2, halves(last));
                }
                for l in (0..last).rev() {
                    go(hear, t, 2, 2 * l, fours(self.levels[l].n));
                    go(relax, t, 2, 2 * l, halves(l));
                    go(relax, t, 2, 2 * l + 1, halves(l));
                }
            }
            go(push, t, 2, 0, places);
            self.turns[0] = 1 - self.turns[0];
            go(show, self.turns, 3, 0, places);
        }
        let end = 4 * self.n.iter().product::<usize>() as u64;
        self.news.send_from(e, &self.heats, end);
        self.age += seconds;
        steps as f64 * self.toil()
    }
    /// Metres per second on the lower faces of every cube, one more each way than there are cubes, and how much lighter the
    /// air is in each, 0 in what is solid. Waits, so only for programs without a screen.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn all(&self, gpu: &Gpu) -> Result<(Vec<[f32; 4]>, Vec<f32>), String> {
        let [i, k] = self.turns;
        let mut thin: Vec<f32> = super::wait_for(gpu, &self.thin[k])?;
        let open: Vec<[f32; 4]> = super::wait_for(gpu, &self.open)?;
        let [nx, ny, _] = self.n;
        let more = [1, nx + 1, (nx + 1) * (ny + 1)];
        for (c, v) in thin.iter_mut().enumerate() {
            let at = c % nx + more[1] * (c / nx % ny) + more[2] * (c / nx / ny);
            if (0..3).all(|k| open[at][k] == 0.0 && open[at + more[k]][k] == 0.0) {
                *v = 0.0;
            }
        }
        Ok((super::wait_for(gpu, &self.went[i])?, thin))
    }
    /// Watts that went into it in the last step.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn watts(&self, gpu: &Gpu) -> Result<f64, String> {
        let all: Vec<i32> = super::wait_for(gpu, &self.heats)?;
        let n: usize = self.n.iter().product();
        let sum: f64 = all[..n].iter().map(|v| f64::from(*v)).sum();
        Ok(sum / 1_048_576.0 * SWELLS * self.step.powi(3))
    }
}
