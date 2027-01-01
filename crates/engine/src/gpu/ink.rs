//! Ink in a liquid, which shows how that flows: see `ink.wgsl`.
use super::{Atlas, Flow, Gpu, Pool};
use crate::{vec::*, world::Drop};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::Dye;

/// Drops that can be put in at once.
const DROPS: usize = 4;
/// Steps for one picture, at most.
const MOST: usize = 12;
/// Seconds in which its weight has certainly set something in motion, and the speed in m/s below which that is over.
const LASTS: f64 = 5.0;
const REST: f64 = 5e-5;

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Uniform {
    n: [u32; 3],
    fine: u32,
    high: u32,
    drops: u32,
    long: f32,
    falls: f32,
    half: [f32; 3],
    gives: f32,
    rows: [[f32; 4]; 3],
    drop: [[f32; 4]; DROPS],
    dose: [f32; DROPS],
}
/// The same for every world.
#[derive(Clone)]
pub struct InkPrograms {
    layout: wgpu::BindGroupLayout,
    all: [wgpu::ComputePipeline; 4],
    pull_layout: wgpu::BindGroupLayout,
    sink: wgpu::ComputePipeline,
}
impl InkPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("urwrrwwo", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("ink", include_str!("ink.wgsl"));
        let all = ["carry", "weigh", "even", "put"].map(|n| gpu.program(&layout, &shader, n));
        let pull_layout = gpu.group("urwrr", wgpu::ShaderStages::COMPUTE);
        let sink = gpu.program(&pull_layout, &shader, "sink");
        Self { layout, all, pull_layout, sink }
    }
}
/// Something that melts and gives off ink: where it is, its size along its own axes, and the milligrams that come off.
#[derive(Clone, Copy, Debug)]
pub struct Giver {
    pub pose: Pose,
    pub lo: V,
    pub hi: V,
    pub milligrams: f64,
}
/// What is inked is heavier, and a flow pulls it down in every step.
pub struct Load {
    sink: wgpu::ComputePipeline,
    cubes: [u32; 3],
    /// One for short steps, one for long ones.
    uniform: [wgpu::Buffer; 2],
    /// For each of those, where the flow keeps its speed now, and where the ink is.
    bound: [[[wgpu::BindGroup; 2]; 2]; 2],
    turn: usize,
}
impl Load {
    /// From now on one step of this kind takes so many seconds. `beat` is how long those are that the speeds on the card are
    /// counted in.
    pub(super) fn tell(&self, gpu: &Gpu, which: usize, pool: &Pool, seconds: f64, beat: f64) {
        // A litre weighs a kilogram, give or take what does not matter here.
        let falls = pool.gravity * 1e-6 * Dye::blue().heavier * seconds * beat / pool.step;
        let at = std::mem::offset_of!(Uniform, falls) as u64;
        gpu.queue.write_buffer(&self.uniform[which], at, bytemuck::bytes_of(&(falls as f32)));
    }
    /// Load at what is in this one of the two places for the speed.
    pub(super) fn run(&self, pass: &mut wgpu::ComputePass, which: usize, speed: usize) {
        let [x, y, z] = self.cubes;
        pass.set_pipeline(&self.sink);
        pass.set_bind_group(0, &self.bound[which][speed][self.turn], &[]);
        pass.dispatch_workgroups(x, y, z);
    }
}
pub struct Ink {
    /// Cubes of the ink along one of the flow's.
    pub fine: usize,
    n: [usize; 3],
    step: f64,
    lo: V,
    uniform: wgpu::Buffer,
    dye: [wgpu::Buffer; 2],
    note: wgpu::Buffer,
    bound: Option<[[wgpu::BindGroup; 2]; 2]>,
    /// Where its part of the picture begins.
    high: u32,
    turn: usize,
    /// What is to be put in with the next step.
    pub drops: Vec<Drop>,
    /// Seconds for which it may still make currents by its weight.
    stirs: f64,
    /// Nobody has seen it yet.
    new: bool,
}
impl Ink {
    /// In a flow whose grid begins at `lo`, with so many mg/L of it everywhere.
    pub fn new(gpu: &Gpu, flow: &Flow, lo: V, strength: f64) -> Self {
        let n = flow.pool.n;
        let cubes: usize = n.iter().product();
        let fine = if cubes <= 160_000 { 2 } else { 1 };
        let all = cubes * fine * fine * fine;
        use wgpu::BufferUsages as U;
        Self {
            fine,
            n,
            step: flow.pool.step,
            lo,
            uniform: gpu.room("ink", size_of::<Uniform>() as u64, U::UNIFORM),
            dye: [0, 1].map(|_| gpu.filled("dye", &vec![strength as f32; all], U::STORAGE | U::COPY_SRC)),
            note: gpu.room("ink sums", 64, U::STORAGE),
            bound: None,
            high: 0,
            turn: 0,
            drops: vec![],
            stirs: 0.0,
            new: true,
        }
    }
    /// The size of its part of the picture.
    pub fn size(&self) -> [usize; 3] {
        self.n.map(|n| n * self.fine)
    }
    pub fn bind(&mut self, gpu: &Gpu, p: &InkPrograms, flow: &mut Flow, picture: &Atlas, high: usize) {
        (self.high, self.new) = (high as u32, true);
        self.bound = Some([0, 1].map(|i| {
            [0, 1].map(|k| {
                let [phi, speed] = flow.both(i);
                let all = [&self.uniform, phi, speed, &flow.work, &self.dye[k], &self.dye[1 - k], &self.note]
                    .map(|b| b.as_entire_binding());
                let picture = wgpu::BindingResource::TextureView(&picture.view);
                gpu.bind(&p.layout, &[&all[..], &[picture]].concat())
            })
        }));
        let n = self.n.map(|n| n as u32);
        let all = Uniform { n, fine: self.fine as u32, ..Default::default() };
        let uniform = [0, 1].map(|_| gpu.filled("pull", &[all], wgpu::BufferUsages::UNIFORM));
        let bound = [0, 1].map(|u| {
            [0, 1].map(|i| {
                let [phi, speed] = flow.both(i);
                [0, 1].map(|k| {
                    let all = [&uniform[u], phi, speed, &flow.work, &self.dye[k]];
                    gpu.bind(&p.pull_layout, &all.map(|b| b.as_entire_binding()))
                })
            })
        });
        let cubes = n.map(|n| n.div_ceil(4));
        flow.pull = Some(Load { sink: p.sink.clone(), cubes, uniform, bound, turn: self.turn });
    }
    /// Goes along with the flow for so many seconds, which have gone by there already. `fast` is how many cubes the fastest
    /// of it goes in one step. Says in how many steps of its own.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        gpu: &Gpu,
        p: &InkPrograms,
        flow: &mut Flow,
        encoder: &mut wgpu::CommandEncoder,
        seconds: f64,
        fast: f64,
        gives: Option<Giver>,
    ) -> usize {
        let Some(bound) = &self.bound else { return 0 };
        self.new = false;
        // Speeds on the card are those of steps that are as long as it last heard.
        let beat = flow.beat / flow.longer;
        let steps = seconds / beat;
        let times = ((fast * steps * self.fine as f64 / 0.4).ceil() as usize).clamp(1, MOST);
        let cube = self.step / self.fine as f64;
        let to = |at: V| mul(sub(at, self.lo), 1.0 / cube);
        let mut u = Uniform {
            n: self.n.map(|n| n as u32),
            fine: self.fine as u32,
            high: self.high,
            long: (steps * self.fine as f64 / times as f64) as f32,
            ..Default::default()
        };
        for (i, d) in self.drops.drain(..self.drops.len().min(DROPS)).enumerate() {
            let [x, y, z] = to(d.at).map(|v| v as f32);
            u.drop[i] = [x, y, z, (0.5 * d.wide / cube) as f32];
            // What is added goes to the liquid within it, all of it: here how much that is, for one cube.
            let cubes = std::f64::consts::PI / 6.0 * (d.wide / cube).powi(3);
            u.dose[i] = (d.strength * if d.strength < 0.0 { cubes } else { 1.0 }) as f32;
            u.drops += 1;
        }
        if let Some(g) = gives {
            let mid = g.pose.outer(mul(add(g.lo, g.hi), 0.5));
            let from = mul(sub(self.lo, mid), 1.0 / self.step);
            u.rows = [0, 1, 2].map(|k| {
                let a = g.pose.axes[k];
                [a[0] as f32, a[1] as f32, a[2] as f32, dot(a, from) as f32]
            });
            u.half = [0, 1, 2].map(|k| (0.5 * (g.hi[k] - g.lo[k]) / self.step) as f32);
            // 1 mg/L is one gram in a cubic metre.
            u.gives = (g.milligrams * 1e-3 / cube.powi(3)) as f32;
        }
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let all = self.size().map(|n| n.div_ceil(4) as u32);
        let [carry, weigh, even, put] = &p.all;
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let mut go = |p: &wgpu::ComputePipeline, turn: usize, [x, y, z]: [u32; 3]| {
            pass.set_pipeline(p);
            pass.set_bind_group(0, &bound[flow.turn][turn], &[]);
            pass.dispatch_workgroups(x, y, z);
        };
        for _ in 0..times {
            go(carry, self.turn, all);
            self.turn = 1 - self.turn;
        }
        // These work on what was written last.
        for (p, n) in [(weigh, all), (even, [1; 3]), (put, all)] {
            go(p, 1 - self.turn, n);
        }
        if let Some(p) = &mut flow.pull {
            p.turn = self.turn;
        }
        times
    }
    /// Whether the picture does not know everything yet.
    pub fn waits(&self) -> bool {
        self.new || !self.drops.is_empty()
    }
    /// There is some more of it in one place than in others.
    pub fn stir(&mut self) {
        self.stirs = self.stirs.max(LASTS);
    }
    /// Whether it may make currents by its weight.
    pub fn stirs(&self) -> bool {
        self.stirs > 0.0
    }
    /// So many seconds have gone by, and the liquid goes at most this fast, in m/s.
    pub(super) fn calm(&mut self, seconds: f64, fast: f64) {
        self.stirs = (self.stirs - seconds).max(0.0);
        if fast > REST && self.stirs > 0.0 {
            self.stir();
        }
    }
    /// mg/L in every cube now, and how large those are, in metres.
    pub fn now(&self) -> (&wgpu::Buffer, f64) {
        (&self.dye[self.turn], self.step / self.fine as f64)
    }
}
