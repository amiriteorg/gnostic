//! Melts that flow, on the card: see `flow.wgsl`.
use super::{DriftPrograms, Gpu, Load, Stride, Wade, WadePrograms, drift::Lid};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::Liquid;
use std::f64::consts::PI;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    n: [u32; 3],
    count: u32,
    pull: f32,
    weight: f32,
    thick: f32,
    on: f32,
    back: f32,
    full: f32,
    swell: f32,
    heavy: f32,
    base: u32,
    rub: f32,
    sinks: f32,
    drags: f32,
}
/// Where a melt may flow, and how.
#[derive(Clone, Copy, Debug)]
pub struct Pool {
    pub n: [usize; 3],
    /// Metres from cube to cube.
    pub step: f64,
    pub liquid: Liquid,
    /// kg/m³ of what has not melted, and what it had as it was put onto the grid.
    pub solid: f64,
    pub cast: f64,
    /// m/s².
    pub gravity: f64,
    /// The fastest that it is expected to get, in m/s: what falls far needs shorter steps.
    pub speed: f64,
    /// The angles inside the melt, in degrees, at which its surface meets what it lies on: while its edge draws back, and
    /// while it creeps on. In between the edge clings to its place.
    pub angles: [f64; 2],
    /// Whether the lowest layer of cubes stands on the bench.
    pub floor: bool,
    /// Whether something holds the solid part where it is.
    pub held: bool,
}
impl Pool {
    /// Seconds in one step: ripples as small as the cubes must not outrun it.
    pub fn beat(&self) -> f64 {
        let l = &self.liquid;
        // Where only a thin layer lies in the topmost cubes, waves two cubes long swing four times as hard as elsewhere. With
        // 0.1 here such a puddle never came to rest.
        let ripples = (0.06 * l.density * self.step.powi(3) / l.tension).sqrt();
        let falls = (0.02 * self.step / self.gravity.max(1e-9)).sqrt();
        let rubs = 0.05 * self.step * self.step * l.density / l.viscosity.max(1e-9);
        // Water that crossed 0.28 cubes in one step as it hit the ground burst into numbers; with 0.2 it splashes.
        let splash = 0.12 * self.step / self.speed.max(1e-9);
        ripples.min(falls).min(rubs).min(splash)
    }
    fn lean(&self) -> [f64; 2] {
        if self.floor { self.angles.map(|a| a.to_radians().cos()) } else { [0.0; 2] }
    }
    /// What presses in a liquid that stands on something: only the weight above. Without it a glass of water would fall into
    /// itself until the pressure is found.
    fn hydrostatic(&self, depth: &[f32], speed: &[[f32; 4]], walls: &[f32]) -> Vec<f32> {
        let layer = self.n[0] * self.n[1];
        let weight = (self.gravity * self.beat().powi(2) / self.step) as f32;
        let liquid = |c: usize| depth[c] < 0.0 && walls[c] <= 0.0 && speed[c][3] >= 0.5;
        // How high the liquid reaches over every cube of it that stands on something, in cubes.
        let mut level = vec![f32::NAN; depth.len()];
        let mut next = std::collections::VecDeque::new();
        for i in 0..layer {
            let mut k = 0;
            while k < self.n[2] {
                let c = i + k * layer;
                if !liquid(c) {
                    k += 1;
                    continue;
                }
                let end = (k..self.n[2]).find(|k| !liquid(i + k * layer)).unwrap_or(self.n[2]);
                let ground = if k == 0 { self.floor } else { walls[c - layer] > 0.0 };
                // Under something it does not say how high it would reach.
                if ground && (end == self.n[2] || walls[i + end * layer] <= 0.0) {
                    let (a, b) = (depth[i + (end - 1) * layer], depth.get(i + end * layer).copied());
                    let part = b.filter(|b| *b > a).map_or(0.0, |b| (a / (a - b)).min(1.0));
                    for k in k..end {
                        level[i + k * layer] = (end - 1) as f32 + part;
                        next.push_back(i + k * layer);
                    }
                }
                k = end;
            }
        }
        // There it is as high as beside it.
        while let Some(c) = next.pop_front() {
            let p = [c % self.n[0], c / self.n[0] % self.n[1], c / layer];
            for (k, by) in [1, self.n[0], layer].into_iter().enumerate() {
                let sides = [(p[k] > 0).then(|| c - by), (p[k] + 1 < self.n[k]).then(|| c + by)];
                for o in sides.into_iter().flatten() {
                    if liquid(o)
                        && level[o].is_nan()
                        && walls[o % layer..].iter().step_by(layer).any(|v| *v > 0.0)
                    {
                        level[o] = level[c];
                        next.push_back(o);
                    }
                }
            }
        }
        (0..depth.len())
            .map(|c| if level[c].is_nan() { 0.0 } else { weight * (level[c] - (c / layer) as f32).max(0.0) })
            .collect()
    }
    fn uniform(&self, full: f64, beat: f64) -> Uniform {
        let (l, t, h) = (&self.liquid, beat, self.step);
        let lean = self.lean().map(|v| v as f32);
        Uniform {
            n: self.n.map(|n| n as u32),
            count: self.n.iter().product::<usize>() as u32,
            pull: (l.tension * t * t / (l.density * h.powi(3))) as f32,
            weight: (self.gravity * t * t / h) as f32,
            thick: (l.viscosity / l.density * t / (h * h)) as f32,
            on: lean[1],
            back: lean[0],
            full: full as f32,
            swell: (self.solid / l.density - 1.0) as f32,
            heavy: (1.0 - l.density / self.solid) as f32,
            base: u32::from(self.floor) | u32::from(self.held) << 1,
            rub: (self.layer(full) * t / h) as f32,
            sinks: 0.0,
            drags: 0.0,
        }
    }
    /// How fast the bench stops what sways above it, in m/s: Stokes' layer, which is thinner than the cubes. As often to and
    /// fro as a free drop of as many cubes.
    fn layer(&self, full: f64) -> f64 {
        let l = &self.liquid;
        let often = (8.0 * l.tension / (l.density * full * self.step.powi(3) * 0.75 / PI)).sqrt();
        (0.5 * l.viscosity / l.density * often).sqrt()
    }
}
/// What the card says about a melt after each step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    /// Cubes that it fills, and cubes of liquid surface.
    pub filled: f64,
    pub surface: f64,
    /// Highest speed, in cubes per step.
    pub fast: f64,
    /// Whether solid that floats stays where it is, and else how fast it goes, in cubes per step.
    pub fixed: bool,
    pub piece: [f64; 3],
    /// Share that is liquid, and its speed on average, in cubes per step.
    pub molten: f64,
    pub mean: f64,
    /// How far its surface goes in one step on average, in cubes. What swirls below a still surface does not count.
    pub waves: f64,
}
impl Told {
    pub fn of(note: &[u32]) -> Self {
        let f = |i: usize| f32::from_bits(note[i]) as f64;
        Self {
            filled: f(17),
            surface: f(18),
            fast: f(19),
            fixed: f(20) > 0.5,
            piece: [f(21), f(22), f(23)],
            molten: f(24),
            mean: f(25),
            waves: f(29),
        }
    }
}
/// Numbers in front of the edge in what the card notes down.
pub(super) const TOLD: usize = 48;
/// The same for every world.
#[derive(Clone)]
pub struct FlowPrograms {
    layout: wgpu::BindGroupLayout,
    all: [wgpu::ComputePipeline; 7],
    pub(super) press_layout: wgpu::BindGroupLayout,
    pub(super) press: [wgpu::ComputePipeline; 2],
    pub wade: WadePrograms,
    pub(super) drift: DriftPrograms,
}
impl FlowPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("urwrwwwww", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("flow", include_str!("flow.wgsl"));
        let all = ["move_on", "in_walls", "bend", "aim", "turn", "count", "hold"]
            .map(|n| gpu.program(&layout, &shader, n));
        let press_layout = gpu.group("urrw", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("press", include_str!("press.wgsl"));
        let press = ["blocks", "between"].map(|n| gpu.program(&press_layout, &shader, n));
        let (wade, drift) = (WadePrograms::new(gpu), DriftPrograms::new(gpu));
        Self { layout, all, press_layout, press, wade, drift }
    }
}
pub struct Flow {
    pub pool: Pool,
    /// Seconds in one step.
    pub beat: f64,
    /// Cubes that all of it would fill as a solid.
    full: f64,
    sinks: [f64; 2],
    /// Whether anything else is in the way.
    walled: bool,
    /// Distance to the surface in cubes, before and after a step, by turns.
    phi: [wgpu::Buffer; 2],
    /// Speed in cubes per step, and heat in heats of fusion above where melting begins.
    speed: [wgpu::Buffer; 2],
    pub(super) uniform: wgpu::Buffer,
    pub(super) work: wgpu::Buffer,
    pub(super) press: wgpu::Buffer,
    pub(super) note: wgpu::Buffer,
    /// What moves about in it.
    pub wade: Option<Wade>,
    /// The currents that warmth sets up while the surface lies still.
    pub(super) slow: Option<Lid>,
    /// By how much a step is longer now than those before, which the card has not heard of yet.
    pub(super) longer: f64,
    /// Whether the steps that come next have to look where things are.
    moves: bool,
    /// How often in the next steps what is warmer gets faster upwards: see [`Self::lift`].
    pub(super) lifts: usize,
    /// What is inked in it.
    pub(super) pull: Option<Load>,
    bound: [wgpu::BindGroup; 2],
    balance: [wgpu::BindGroup; 2],
    pub(super) turn: usize,
}
impl Flow {
    /// `depth` is the distance of every cube's middle to the surface in cubes, less than zero inside. `speed` holds the speed
    /// and the heat of every cube, `walls` how deep it lies in something else, in cubes.
    pub fn new(
        gpu: &Gpu,
        p: &FlowPrograms,
        pool: Pool,
        depth: &[f32],
        speed: &[[f32; 4]],
        walls: &[f32],
    ) -> Self {
        let cubes: usize = pool.n.iter().product();
        assert!(depth.len() == cubes && speed.len() == cubes && walls.len() == cubes);
        let full = volume(depth, walls, pool.n, pool.lean()) * pool.cast / pool.solid;
        let keep = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        let bytes = 4 * cubes as u64;
        let uniform = gpu.filled("pool", &[pool.uniform(full, pool.beat())], wgpu::BufferUsages::UNIFORM);
        let phi = [0, 1].map(|_| gpu.filled("surface", depth, keep));
        let mut weighs = pool.hydrostatic(depth, speed, walls);
        weighs.resize(4 * cubes, 0.0);
        let speed = [0, 1].map(|_| gpu.filled("speed", speed, keep));
        let press = gpu.filled("pressure", &weighs, keep);
        let other = gpu.room("pressure", bytes, keep);
        let work: Vec<[f32; 4]> = walls.iter().map(|w| [0.0, 0.0, 0.0, *w]).collect();
        let work = gpu.filled("work", &work, wgpu::BufferUsages::STORAGE);
        let mut first = vec![0; TOLD];
        // Where the edge is on the floor: the middles of the lowest cubes are half a cube above it.
        let flat = pool.n[0] * pool.n[1];
        first.extend((0..flat).map(|c| {
            let [low, up, upper] = [0, 1, 2].map(|k| depth[c + k * flat]);
            (low - 0.5 * (up - low) - 0.375 * (2.0 * up - low - upper).clamp(-1.0, 1.0)).to_bits()
        }));
        first.extend(vec![0; flat]);
        let note = gpu.filled("note", &first, keep);
        // Nothing is stuck to anything before the card has looked.
        let chain = gpu.filled("chain", &vec![120u32; cubes], wgpu::BufferUsages::STORAGE);
        let bound = [0, 1].map(|i| {
            let all =
                [&uniform, &phi[i], &phi[1 - i], &speed[i], &speed[1 - i], &press, &work, &note, &chain];
            gpu.bind(&p.layout, &all.map(|b| b.as_entire_binding()))
        });
        let balance = [[&uniform, &work, &press, &other], [&uniform, &work, &other, &press]]
            .map(|all| gpu.bind(&p.press_layout, &all.map(|b| b.as_entire_binding())));
        Self {
            pool,
            beat: pool.beat(),
            full,
            sinks: [0.0; 2],
            walled: walls.iter().any(|w| *w > 0.0),
            phi,
            speed,
            uniform,
            work,
            press,
            note,
            wade: None,
            slow: None,
            longer: 1.0,
            moves: false,
            lifts: 0,
            pull: None,
            bound,
            balance,
            turn: 0,
        }
    }
    /// The melt became hotter or colder and flows differently from now on. Steps stay as long as they were.
    pub fn change(&mut self, gpu: &Gpu, liquid: Liquid) {
        self.pool.liquid = liquid;
        self.tell(gpu);
    }
    /// Something solid that lies on the ground and melts from below comes down by this many cubes per step, as long as about
    /// one layer of cubes is molten under it, and what is under it takes a share `drags` of its speed along the ground in
    /// every step. 0 lets it fall as it likes.
    pub fn sink(&mut self, gpu: &Gpu, sinks: f64, drags: f64) {
        if [sinks, drags] != self.sinks {
            self.sinks = [sinks, drags];
            self.tell(gpu);
        }
    }
    /// How much there is of it, in cubes of the solid. Otherwise it is as much as the cubes hold at the start.
    pub fn fill(&mut self, gpu: &Gpu, cubes: f64) {
        self.full = cubes;
        self.tell(gpu);
    }
    fn tell(&self, gpu: &Gpu) {
        let [sinks, drags] = self.sinks.map(|v| v as f32);
        let mut all = Uniform { sinks, drags, ..self.pool.uniform(self.full, self.beat) };
        all.base |= u32::from(self.wade.is_some()) << 2;
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&all));
    }
    /// Things move about in it from now on: see [`Wade::new`].
    pub fn wades(&mut self, gpu: &Gpu, wade: Wade) {
        (self.wade, self.walled) = (Some(wade), true);
        self.tell(gpu);
    }
    /// Steps are this long from now on, in seconds. Only while things move about in it.
    pub fn pace(&mut self, gpu: &Gpu, beat: f64) {
        self.longer *= beat / self.beat;
        self.beat = beat;
        self.tell(gpu);
    }
    /// Go on by some steps in which everything moves like that: see [`Wade::tell`].
    pub fn swim(
        &mut self,
        gpu: &Gpu,
        p: &FlowPrograms,
        encoder: &mut wgpu::CommandEncoder,
        strides: &[Vec<Stride>],
        twice: usize,
    ) {
        let wade = self.wade.as_mut().expect("something that moves in it");
        self.moves = wade.tell(gpu, strides, std::mem::replace(&mut self.longer, 1.0));
        self.run(p, encoder, strides.len(), twice);
        self.moves = false;
    }
    /// Go on by some steps. In each the pressure is balanced `twice` times two rounds.
    pub fn run(&mut self, p: &FlowPrograms, encoder: &mut wgpu::CommandEncoder, steps: usize, twice: usize) {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let n = self.pool.n.map(|n| n as u32);
        let cubes = n.map(|n| n.div_ceil(4));
        let blocks = [n[0].div_ceil(8), n[1].div_ceil(8), n[2].div_ceil(4)];
        // Half a block farther on it takes one more to reach the end.
        let between = [(n[0] + 4).div_ceil(8), (n[1] + 4).div_ceil(8), (n[2] + 2).div_ceil(4)];
        let [go, walls, bend, aim, turn, count, hold] = &p.all;
        let run = |pass: &mut wgpu::ComputePass,
                   p: &wgpu::ComputePipeline,
                   g: &wgpu::BindGroup,
                   [x, y, z]: [u32; 3]| {
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(x, y, z);
        };
        for i in 0..steps {
            let all = &self.bound[self.turn];
            if let Some(w) = self.wade.as_ref().filter(|_| self.moves) {
                w.run(&p.wade, &mut pass, self.turn, i, cubes);
            }
            run(&mut pass, go, all, cubes);
            if self.walled {
                run(&mut pass, walls, all, cubes);
            }
            [bend, aim].into_iter().for_each(|p| run(&mut pass, p, all, cubes));
            for _ in 0..twice {
                run(&mut pass, &p.press[0], &self.balance[0], blocks);
                run(&mut pass, &p.press[1], &self.balance[1], between);
            }
            run(&mut pass, turn, all, cubes);
            run(&mut pass, count, all, [1, 1, 1]);
            run(&mut pass, hold, all, cubes);
            self.turn = 1 - self.turn;
            // Only now are the speeds on the card those of a step that is as long as the next.
            if (0..self.lifts).any(|k| k * steps / self.lifts == i) {
                self.rise(p, &mut pass, self.turn);
            }
        }
        drop(pass);
        self.lifts = 0;
    }
    /// Programs that run after each other in one step.
    pub const PASSES: usize = 7;
    /// The distance to the surface now.
    pub fn surface(&self) -> &wgpu::Buffer {
        &self.phi[self.turn]
    }
    /// Speed and heat now.
    pub fn speed(&self) -> &wgpu::Buffer {
        &self.speed[self.turn]
    }
    pub(super) fn both(&self, i: usize) -> [&wgpu::Buffer; 2] {
        [&self.phi[i], &self.speed[i]]
    }
    /// For [`Told::of`].
    pub fn note(&self) -> &wgpu::Buffer {
        &self.note
    }
}
/// Cubes that are filled, counted as the card does it: without what is in the way.
fn volume(phi: &[f32], walls: &[f32], n: [usize; 3], [back, on]: [f64; 2]) -> f64 {
    let get = |q: [isize; 3]| {
        let [i, j, k] = [0, 1, 2].map(|a| q[a].clamp(0, n[a] as isize - 1) as usize);
        let c = i + n[0] * (j + n[1] * k);
        let v = phi[c] as f64;
        if q[2] >= 0 {
            return v;
        }
        let [low, high] = [0, 1].map(|k| (phi[c + (k + 1) * n[0] * n[1]] - phi[c + k * n[0] * n[1]]) as f64);
        v + (low + (low - high).clamp(-1.0, 1.0)).clamp(on, back) * q[2] as f64
    };
    (0..phi.len())
        .filter(|c| walls[*c] <= 0.0)
        .map(|c| {
            let q = [c % n[0], c / n[0] % n[1], c / n[0] / n[1]].map(|v| v as isize);
            let d = [0, 1, 2].map(|a| {
                let (mut lo, mut hi) = (q, q);
                lo[a] -= 1;
                hi[a] += 1;
                0.5 * (get(hi) - get(lo))
            });
            let long = d.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-3);
            let w = (d.iter().map(|v| v.abs()).sum::<f64>() / long).max(1.0);
            (0.5 - phi[c] as f64 / w).clamp(0.0, 1.0)
        })
        .sum()
}
