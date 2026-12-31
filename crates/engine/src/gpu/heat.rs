//! The heat of all bodies, on the card.
use super::Gpu;
use crate::{
    World,
    heat::{CONTENTS, Grid, Law, STEPS, Torch, parts, simple_step, stages},
    vec::*,
    world::Drive,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Stage {
    mu: f32,
    nu: f32,
    f: f32,
    f0: f32,
    first: u32,
    count: u32,
    turn: u32,
    start: u32,
    stride: [u32; 3],
    law: u32,
    least: f32,
    most: f32,
    density: f32,
    pad: f32,
    drive: [f32; 4],
    spot: [f32; 4],
    step: [f32; 3],
    shine: f32,
    fades: f32,
    p: [f32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Cell {
    side: [f32; 4],
    up: [f32; 2],
    bare: f32,
    driven: f32,
}
/// Where one body's boxes are.
pub struct Field {
    pub grid: Grid,
    pub first: u32,
    /// Longest step of a simple scheme, in seconds.
    pub simple: f64,
    /// What it loses and gains at every temperature.
    pub law: Law,
    base: Stage,
}
pub struct Heater {
    /// In the order of the bodies; none for those whose heat was never measured.
    pub fields: Vec<Option<Field>>,
    content: wgpu::Buffer,
    /// Kelvin and conduction of every box; zero where there is nothing.
    pub state: wgpu::Buffer,
    stages: wgpu::Buffer,
    bound: wgpu::BindGroup,
    programs: HeatPrograms,
}
/// The same for every world.
#[derive(Clone)]
pub struct HeatPrograms {
    layout: wgpu::BindGroupLayout,
    tell: wgpu::ComputePipeline,
    flow: wgpu::ComputePipeline,
    settle: wgpu::ComputePipeline,
}
impl HeatPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("dwwwwrr", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("heat", include_str!("heat.wgsl"));
        let [tell, flow, settle] = ["tell", "flow", "settle"].map(|n| gpu.program(&layout, &shader, n));
        Self { layout, tell, flow, settle }
    }
}
/// Bytes between two uniforms.
const APART: u64 = 256;
/// Stages of all bodies together in one step.
const ROOM: u64 = 4096;
const NOTHING: f32 = -1e20;

impl Heater {
    pub fn new(gpu: &Gpu, w: &World, boxes: usize) -> Self {
        Self::with(gpu, &HeatPrograms::new(gpu), w, boxes)
    }
    pub fn with(gpu: &Gpu, programs: &HeatPrograms, w: &World, boxes: usize) -> Self {
        let (mut cells, mut content, mut laws) = (vec![], vec![], vec![]);
        let fields = w
            .bodies
            .iter()
            .map(|b| {
                let m = b.part.material;
                if !m.conducts() {
                    return None;
                }
                let (grid, law) = (Grid::new(b, boxes), Law::new(b, w));
                let first = cells.len() as u32;
                let stride = [1, grid.n[0], grid.n[0] * grid.n[1]];
                let face =
                    [grid.step[1] * grid.step[2], grid.step[2] * grid.step[0], grid.step[0] * grid.step[1]];
                let start = m.enthalpy(b.kelvin).unwrap_or(0.0) as f32;
                let mut total = [0.0; 2];
                for (c, x) in grid.boxes.iter().enumerate() {
                    if x.fill == 0.0 {
                        cells.push(Cell::zeroed());
                        content.push(NOTHING);
                        continue;
                    }
                    let (kg, p) = (m.density * grid.volume() * x.fill, grid.place(c));
                    let g = |k: usize, open: f64| (open * face[k] / grid.step[k] / kg) as f32;
                    let below =
                        |k: usize| if p[k] > 0 { g(k, grid.boxes[c - stride[k]].open[k]) } else { 0.0 };
                    if x.drive > 0 {
                        total[x.drive as usize - 1] += x.driven;
                    }
                    cells.push(Cell {
                        side: [below(0), g(0, x.open[0]), below(1), g(1, x.open[1])],
                        up: [below(2), g(2, x.open[2])],
                        bare: (x.bare / kg) as f32,
                        driven: (x.driven / kg) as f32 * if x.drive == 2 { -1.0 } else { 1.0 },
                    });
                    content.push(start);
                }
                let mut drive = [0.0f32; 4];
                for (i, d) in b.drives.iter().take(2).enumerate() {
                    let (a, c) = match *d {
                        Drive::Hold { end, kelvin } => {
                            let k = 2.0 / grid.step[end.axis];
                            (k * m.conduction(kelvin).unwrap_or(0.0), k)
                        }
                        Drive::Feed { watts, .. } => (watts / total[i], 0.0),
                    };
                    (drive[2 * i], drive[2 * i + 1]) = (a as f32, c as f32);
                }
                let base = Stage {
                    first,
                    count: grid.boxes.len() as u32,
                    stride: stride.map(|s| s as u32),
                    law: laws.len() as u32,
                    least: law.least as f32,
                    most: law.most as f32,
                    density: law.density as f32,
                    drive,
                    step: grid.step.map(|v| (100.0 * v) as f32),
                    ..Zeroable::zeroed()
                };
                debug_assert!(law.kelvin.len() == CONTENTS && law.flow.len() == STEPS);
                for t in [&law.kelvin, &law.flow, &law.loss, &law.gain] {
                    laws.extend(t.iter().map(|v| *v as f32));
                }
                Some(Field { simple: simple_step(&grid, m), grid, first, law, base })
            })
            .collect();
        use wgpu::BufferUsages as U;
        let n = cells.len() as u64;
        let content = gpu.filled("content", &content, U::STORAGE | U::COPY_SRC);
        let state = gpu.room("state", 8 * n, U::STORAGE | U::COPY_SRC);
        let change = gpu.room("change", 8 * n, U::STORAGE);
        let began = gpu.room("began", 4 * n, U::STORAGE);
        let cells = gpu.filled("cells", &cells, U::STORAGE);
        let laws = gpu.filled("laws", &laws, U::STORAGE);
        let stages = gpu.room("stages", APART * ROOM, U::UNIFORM);
        let one = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &stages,
            offset: 0,
            size: wgpu::BufferSize::new(size_of::<Stage>() as u64),
        });
        let all = [&content, &change, &began, &state, &cells, &laws].map(|b| b.as_entire_binding());
        let bound = gpu.bind(&programs.layout, &[&[one][..], &all[..]].concat());
        let me = Self { fields, content, state, stages, bound, programs: programs.clone() };
        // Temperatures before the first step.
        let mut e = gpu.device.create_command_encoder(&Default::default());
        me.run(gpu, &mut e, 0.0);
        gpu.queue.submit([e.finish()]);
        me
    }
    /// Heat on one spot from now on, or no more.
    pub fn point(&mut self, t: Option<Torch>) {
        for (i, f) in self.fields.iter_mut().enumerate() {
            let Some(f) = f else { continue };
            f.base.shine = 0.0;
            if let Some(t) = t.filter(|t| t.body == i) {
                let at = mul(sub(t.at, f.grid.lo), 100.0);
                f.base.spot = [at[0] as f32, at[1] as f32, at[2] as f32, (1e-4 / (t.wide * t.wide)) as f32];
                f.base.fades = t.fades() as f32;
                f.base.shine = f.grid.brightest(&t) as f32;
            }
        }
    }
    /// Boxes of all bodies together.
    pub fn boxes(&self) -> usize {
        self.fields.iter().flatten().map(|f| f.grid.boxes.len()).sum()
    }
    /// Kelvin at a place in a body's own directions, from numbers read back from [`Self::state`].
    pub fn kelvin(&self, state: &[[f32; 2]], body: usize, p: V) -> Option<f64> {
        let f = self.fields[body].as_ref()?;
        let g = &f.grid;
        let x = [0, 1, 2].map(|k| (p[k] - g.lo[k]) / g.step[k] - 0.5);
        let (mut sum, mut all) = (0.0, 0.0);
        for i in 0..27 {
            let o = [i % 3, i / 3 % 3, i / 9].map(|v| v as f64 - 1.0);
            let q = [0, 1, 2].map(|k| (x[k].round() + o[k]).clamp(0.0, g.n[k] as f64 - 1.0));
            let t = *state.get(f.first as usize + g.at(q.map(|v| v as usize)))?;
            if t[0] > 0.0 {
                let w: f64 = (0..3).map(|k| (1.0 - (q[k] - x[k]).abs()).max(0.0)).product::<f64>() + 1e-6;
                sum += w * t[0] as f64;
                all += w;
            }
        }
        (all > 0.0).then_some(sum / all)
    }
    /// Seconds that fit into one step with this many stages for the most demanding body.
    pub fn reach(&self, stages: usize) -> f64 {
        let s = stages as f64;
        let simple = self.fields.iter().flatten().map(|f| f.simple).fold(f64::MAX, f64::min);
        simple * 0.95 * (s * s + s - 2.0) / 4.0
    }
    /// Boxes worked on per second of simulated time, for a step of this length: what the card has to do.
    pub fn work(&self, seconds: f64) -> f64 {
        self.fields
            .iter()
            .flatten()
            .map(|f| parts(seconds / (0.95 * f.simple)) as f64 * f.base.count as f64)
            .sum()
    }
    /// One step of this many seconds. Hand over the commands before the next one.
    pub fn run(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, seconds: f64) {
        let mut list: Vec<(Stage, u32)> = vec![];
        for f in self.fields.iter().flatten() {
            let f_ = &f.base;
            if seconds > 0.0 {
                let table = stages(parts(seconds / (0.95 * f.simple)));
                for (i, [mu, nu, a, a0]) in table.iter().enumerate() {
                    let s = Stage {
                        mu: *mu as f32,
                        nu: *nu as f32,
                        f: (a * seconds) as f32,
                        f0: (a0 * seconds) as f32,
                        turn: (i as u32 + 1) % 2,
                        start: u32::from(i == 0),
                        ..*f_
                    };
                    list.push((s, 0));
                }
                list.push((Stage { turn: (table.len() as u32 + 1) % 2, ..*f_ }, 1));
            }
            list.push((Stage { start: 1, ..*f_ }, 2));
        }
        let mut bytes = vec![0u8; list.len() * APART as usize];
        for (i, (s, _)) in list.iter().enumerate() {
            let at = i * APART as usize;
            bytes[at..at + size_of::<Stage>()].copy_from_slice(bytemuck::bytes_of(s));
        }
        assert!(list.len() as u64 <= ROOM, "a step of {} stages is too long", list.len());
        gpu.queue.write_buffer(&self.stages, 0, &bytes);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        for (i, (s, kind)) in list.iter().enumerate() {
            pass.set_bind_group(0, &self.bound, &[(i as u64 * APART) as u32]);
            let groups = s.count.div_ceil(64);
            let mut go = |p: &wgpu::ComputePipeline| {
                pass.set_pipeline(p);
                pass.dispatch_workgroups(groups, 1, 1);
            };
            match kind {
                0 => {
                    go(&self.programs.tell);
                    go(&self.programs.flow);
                }
                1 => go(&self.programs.settle),
                _ => go(&self.programs.tell),
            }
        }
    }
    /// J/kg in every box, for tests.
    pub fn content(&self) -> &wgpu::Buffer {
        &self.content
    }
}
