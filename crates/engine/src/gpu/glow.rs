//! Heat that bodies radiate at each other, on the card.
use super::{Eye, Gpu, Heater};
use crate::{MOST, World};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Look {
    bodies: u32,
    frame: u32,
    rays: u32,
    patches: u32,
    keep: f32,
    room: f32,
    bare: u32,
    p0: u32,
    slab: Slab,
    laws: [[u32; 4]; 7],
}
/// Where the warm piece of the bench is, for the programs that look at it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Slab {
    at: [f32; 4],
    n: [u32; 4],
}
impl Slab {
    pub fn of(heater: &Heater) -> Self {
        let Some(f) = heater.fields.last().filter(|_| heater.bench).and_then(Option::as_ref) else {
            return Self::default();
        };
        let g = &f.grid;
        let cm = |v: f64| (100.0 * v) as f32;
        Self {
            at: [cm(g.lo[0]), cm(g.lo[1]), cm(g.step[0]), cm(g.step[1])],
            n: [f.first, g.n[0] as u32, g.n[1] as u32, 1],
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Patch {
    at: [f32; 3],
    cell: u32,
    out: [f32; 3],
    body: u32,
    area: f32,
    run: u32,
    weight: f32,
    p: u32,
}
/// The same for every world.
#[derive(Clone)]
pub struct GlowPrograms {
    layout: wgpu::BindGroupLayout,
    look: wgpu::ComputePipeline,
    gather: wgpu::ComputePipeline,
}
impl GlowPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("urrrrrwwts", wgpu::ShaderStages::COMPUTE);
        let text = concat!(include_str!("solid.wgsl"), include_str!("law.wgsl"), include_str!("glow.wgsl"));
        let shader = gpu.shader("glow", text);
        let [look, gather] = ["look", "gather"].map(|n| gpu.program(&layout, &shader, n));
        Self { layout, look, gather }
    }
}
pub struct Glow {
    programs: GlowPrograms,
    view: wgpu::Buffer,
    bound: wgpu::BindGroup,
    look: Look,
    patches: wgpu::Buffer,
    /// Pictures since it began.
    count: u32,
}
impl Glow {
    pub fn new(gpu: &Gpu, programs: &GlowPrograms, w: &World, heater: &Heater, eye: &Eye) -> Self {
        let mut patches: Vec<Patch> = vec![];
        let mut laws = [[0u32; 4]; 7];
        assert!(w.bodies.len() <= MOST);
        for (i, f) in heater.fields.iter().enumerate() {
            let Some(f) = f else { continue };
            laws[i / 4][i % 4] = f.tables;
            let mut head: Option<usize> = None;
            for p in &f.grid.skin {
                let cell = f.first + p.cell as u32;
                match head.filter(|h| patches[*h].cell == cell) {
                    Some(h) => patches[h].run += 1,
                    None => head = Some(patches.len()),
                }
                let kg = f.law.density * f.grid.volume() * f.grid.boxes[p.cell].fill;
                patches.push(Patch {
                    at: p.at.map(|v| (100.0 * v) as f32),
                    cell,
                    out: p.out.map(|v| v as f32),
                    body: i as u32,
                    area: (1e4 * p.area) as f32,
                    run: u32::from(head == Some(patches.len())),
                    weight: (1e-4 / kg) as f32,
                    p: 0,
                });
            }
        }
        use wgpu::BufferUsages as U;
        let look = Look {
            bodies: w.bodies.len() as u32,
            patches: patches.len() as u32,
            room: w.room as f32,
            bare: u32::from(w.bare),
            slab: Slab::of(heater),
            laws,
            ..Default::default()
        };
        let view = gpu.room("glow", size_of::<Look>() as u64, U::UNIFORM);
        let fresh = gpu.room("heard", 8 * patches.len() as u64, U::STORAGE);
        let patches = gpu.filled("patches", &patches, U::STORAGE);
        let [sides, bodies] = eye.solids();
        let all = [&view, sides, bodies, &heater.state, &patches, &heater.laws, &heater.extra, &fresh]
            .map(|b| b.as_entire_binding());
        let melts = [
            wgpu::BindingResource::TextureView(&heater.atlas.view),
            wgpu::BindingResource::Sampler(&heater.atlas.soft),
        ];
        let bound = gpu.bind(&programs.layout, &[&all[..], &melts[..]].concat());
        Self { programs: programs.clone(), view, bound, look, patches, count: 0 }
    }
    /// The same after some surfaces have changed; what was seen until now still counts.
    pub fn renew(&mut self, gpu: &Gpu, w: &World, heater: &Heater, eye: &Eye) {
        *self = Self { count: self.count, ..Self::new(gpu, &self.programs, w, heater, eye) };
    }
    /// Every piece of bare surface, as `Patch` in `glow.wgsl`, and how many there are.
    pub(super) fn patches(&self) -> &wgpu::Buffer {
        &self.patches
    }
    pub(super) fn pieces(&self) -> u32 {
        self.look.patches
    }
    /// Look around once. `rays` for every piece of surface; what was seen in the last `memory` rounds counts, too.
    pub fn run(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, rays: u32, memory: u32) {
        if self.look.patches == 0 {
            return;
        }
        self.count += 1;
        let look = Look { frame: self.count, rays, keep: 1.0 / self.count.min(memory) as f32, ..self.look };
        gpu.queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&look));
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_bind_group(0, &self.bound, &[]);
        for p in [&self.programs.look, &self.programs.gather] {
            pass.set_pipeline(p);
            pass.dispatch_workgroups(look.patches.div_ceil(64), 1, 1);
        }
    }
}
