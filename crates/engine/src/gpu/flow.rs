//! Melts that flow, on the card: see `flow.wgsl`.
use super::Gpu;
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
    p: [u32; 2],
}
/// Where a melt may flow, and how.
#[derive(Clone, Copy, Debug)]
pub struct Pool {
    pub n: [usize; 3],
    /// Metres from cube to cube.
    pub step: f64,
    pub liquid: Liquid,
    /// kg/m³ of what has not melted.
    pub solid: f64,
    /// m/s².
    pub gravity: f64,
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
        let ripples = (0.1 * l.density * self.step.powi(3) / l.tension).sqrt();
        let falls = (0.02 * self.step / self.gravity.max(1e-9)).sqrt();
        let rubs = 0.05 * self.step * self.step * l.density / l.viscosity.max(1e-9);
        ripples.min(falls).min(rubs)
    }
    fn lean(&self) -> [f64; 2] {
        if self.floor { self.angles.map(|a| a.to_radians().cos()) } else { [0.0; 2] }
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
            p: [0; 2],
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
pub(super) const TOLD: usize = 44;
/// The same for every world.
#[derive(Clone)]
pub struct FlowPrograms {
    layout: wgpu::BindGroupLayout,
    all: [wgpu::ComputePipeline; 7],
    press_layout: wgpu::BindGroupLayout,
    press: [wgpu::ComputePipeline; 2],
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
        Self { layout, all, press_layout, press }
    }
}
pub struct Flow {
    pub pool: Pool,
    /// Seconds in one step.
    pub beat: f64,
    /// Cubes that all of it would fill as a solid.
    full: f64,
    /// Whether anything else is in the way.
    walled: bool,
    /// Distance to the surface in cubes, before and after a step, by turns.
    phi: [wgpu::Buffer; 2],
    /// Speed in cubes per step, and heat in heats of fusion above where melting begins.
    speed: [wgpu::Buffer; 2],
    uniform: wgpu::Buffer,
    pub(super) work: wgpu::Buffer,
    note: wgpu::Buffer,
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
        let full = volume(depth, walls, pool.n, pool.lean());
        let keep = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        let bytes = 4 * cubes as u64;
        let uniform = gpu.filled("pool", &[pool.uniform(full, pool.beat())], wgpu::BufferUsages::UNIFORM);
        let phi = [0, 1].map(|_| gpu.filled("surface", depth, keep));
        let speed = [0, 1].map(|_| gpu.filled("speed", speed, keep));
        let [press, other] = [4, 1].map(|k| gpu.room("pressure", k * bytes, keep));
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
            walled: walls.iter().any(|w| *w > 0.0),
            phi,
            speed,
            uniform,
            work,
            note,
            bound,
            balance,
            turn: 0,
        }
    }
    /// The melt became hotter or colder and flows differently from now on. Steps stay as long as they were.
    pub fn change(&mut self, gpu: &Gpu, liquid: Liquid) {
        self.pool.liquid = liquid;
        gpu.queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&self.pool.uniform(self.full, self.beat)),
        );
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
        let mut run = |p: &wgpu::ComputePipeline, g: &wgpu::BindGroup, [x, y, z]: [u32; 3]| {
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(x, y, z);
        };
        for _ in 0..steps {
            let all = &self.bound[self.turn];
            run(go, all, cubes);
            if self.walled {
                run(walls, all, cubes);
            }
            [bend, aim].into_iter().for_each(|p| run(p, all, cubes));
            for _ in 0..twice {
                run(&p.press[0], &self.balance[0], blocks);
                run(&p.press[1], &self.balance[1], between);
            }
            run(turn, all, cubes);
            run(count, all, [1, 1, 1]);
            run(hold, all, cubes);
            self.turn = 1 - self.turn;
        }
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
