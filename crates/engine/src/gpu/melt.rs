//! Bodies that melt, on the card: their flow, and how it hangs together with their heat. See `melt.wgsl`.
use super::{Fetch, Flow, FlowPrograms, Gpu, Heater, Pool, Told};
use crate::{
    blob::{Blob, MEETS},
    vec::*,
    world::{Body, Drive, World},
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    n: [u32; 3],
    first: u32,
    start: f32,
    latent: f32,
    kilograms: f32,
    step: f32,
    base: u32,
    high: u32,
    p: [u32; 2],
    rows: [[f32; 4]; 3],
    old_n: [u32; 3],
    old_first: u32,
}
/// The same for every world.
#[derive(Clone)]
pub struct MeltPrograms {
    pub flow: FlowPrograms,
    layout: wgpu::BindGroupLayout,
    weigh_old: wgpu::ComputePipeline,
    pour: wgpu::ComputePipeline,
    weigh: wgpu::ComputePipeline,
    tally: wgpu::ComputePipeline,
    even_out: wgpu::ComputePipeline,
    write: wgpu::ComputePipeline,
}
impl MeltPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("urwwwwwrro", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("melt", include_str!("melt.wgsl"));
        let [weigh_old, pour, weigh, tally, even_out, write] =
            ["weigh_old", "pour", "weigh", "tally", "even_out", "put_back"]
                .map(|n| gpu.program(&layout, &shader, n));
        Self { flow: FlowPrograms::new(gpu), layout, weigh_old, pour, weigh, tally, even_out, write }
    }
}
/// All melts in one picture that the instruments look into: how far every place is from the surface in cubes, how molten
/// it is, and how molten it ever was. One lies above the other.
pub struct Atlas {
    pub view: wgpu::TextureView,
    pub soft: wgpu::Sampler,
    size: [usize; 3],
}
impl Atlas {
    pub fn new(gpu: &Gpu, size: [usize; 3]) -> Self {
        let size = size.map(|n| n.max(1));
        let picture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("melts"),
            size: wgpu::Extent3d {
                width: size[0] as u32,
                height: size[1] as u32,
                depth_or_array_layers: size[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let soft = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { view: picture.create_view(&Default::default()), soft, size }
    }
    /// Room for these, one above the other. Says where each begins.
    pub fn fit(gpu: &Gpu, all: &[[usize; 3]]) -> (Self, Vec<usize>) {
        let most = |k: usize| all.iter().map(|n| n[k]).max().unwrap_or(1);
        let mut high = 0;
        let mut from = vec![];
        for n in all {
            from.push(high);
            high += n[2];
        }
        (Self::new(gpu, [most(0), most(1), high]), from)
    }
    pub fn size(&self) -> [usize; 3] {
        self.size
    }
}
/// One body that melts.
pub struct Melt {
    pub body: usize,
    pub flow: Flow,
    data: Uniform,
    uniform: wgpu::Buffer,
    once: wgpu::Buffer,
    note: wgpu::Buffer,
    filled: wgpu::Buffer,
    bound: Option<[wgpu::BindGroup; 2]>,
    /// The surface and what the card says about the flow, on their way back.
    pub surface: Fetch,
    pub news: Fetch,
    pub told: Told,
    /// Seconds that the flow is behind.
    pub late: f64,
}
/// Whether a body can melt and flow: nothing holds it at one end, no current runs through it, and what heats it does so from
/// below.
pub fn flows(w: &World, b: &Body) -> bool {
    let m = b.part.material;
    let below = |d: &Drive| match d {
        Drive::Feed { end, .. } => {
            !w.bare && !b.fixed && b.pose.axes[end.axis][2] * if end.far { 1.0 } else { -1.0 } < -0.9
        }
        Drive::Hold { .. } => false,
    };
    m.conducts()
        && m.liquid(0.0).is_some()
        && m.fusion().is_some()
        && b.current == 0.0
        && b.drives.iter().all(below)
}
impl Melt {
    /// Give a body cubes instead of a formula. `was` is the body as it was until now, `blob` its form on the grid. The heater
    /// gets new boxes for it, which stay empty until [`Self::pour`].
    pub fn new(
        gpu: &Gpu,
        p: &MeltPrograms,
        w: &World,
        heater: &mut Heater,
        body: usize,
        blob: &Blob,
    ) -> Self {
        let b = &w.bodies[body];
        let m = b.part.material;
        let [start, latent] = m.fusion().expect("something that melts");
        let kilograms = m.density * b.part.solid.size()[0];
        let g = blob.basin;
        let old = heater.fields[body].as_ref().expect("a body with heat");
        let (old_n, old_first) = (old.grid.n.map(|n| n as u32), old.first);
        let filled: Vec<f32> = old.grid.boxes.iter().map(|c| c.fill as f32).collect();
        // From cubes to metres in the room, then into the body's own directions, then to boxes.
        let at = b.pose.inner(g.lo);
        let rows = [0, 1, 2].map(|k| {
            let a = b.pose.axes[k];
            let s = old.grid.step[k];
            let r = [a[0], a[1], a[2]].map(|v| (v * g.step / s) as f32);
            [r[0], r[1], r[2], ((at[k] - old.grid.lo[k]) / s) as f32]
        });
        let watts: f64 =
            b.drives.iter().map(|d| if let Drive::Feed { watts, .. } = d { *watts } else { 0.0 }).sum();
        let first = heater.melt(gpu, body, blob.grid(kilograms, m.density), watts);
        let data = Uniform {
            n: g.n.map(|n| n as u32),
            first,
            start: start as f32,
            latent: latent as f32,
            kilograms: kilograms as f32,
            step: g.step as f32,
            base: u32::from(g.floor),
            high: 0,
            p: [0; 2],
            rows,
            old_n,
            old_first,
        };
        let pool = Pool {
            n: g.n,
            step: g.step,
            liquid: m.liquid(m.melts().unwrap_or(0.0)).expect("a known melt"),
            solid: m.density,
            gravity: w.gravity,
            angles: MEETS,
            floor: g.floor,
            held: b.fixed,
        };
        // It goes on as it moved until now.
        let beat = pool.beat();
        let v = b.speed;
        let speed = v.map(|v| (v * beat / g.step).clamp(-0.6, 0.6) as f32);
        let speed = vec![[speed[0], speed[1], speed[2], 1.0]; g.cubes()];
        let flow = Flow::new(gpu, &p.flow, pool, &blob.phi, &speed, &blob.walls);
        use wgpu::BufferUsages as U;
        Self {
            body,
            data,
            uniform: gpu.room("melt", size_of::<Uniform>() as u64, U::UNIFORM),
            once: gpu.room("once", 4 * g.cubes() as u64, U::STORAGE),
            note: gpu.room("sums", 64, U::STORAGE | U::COPY_SRC),
            filled: gpu.filled("filled", &filled, U::STORAGE),
            bound: None,
            surface: Fetch::new(gpu, flow.surface().size()),
            news: Fetch::new(gpu, 4 * super::flow::TOLD as u64),
            told: Told::default(),
            late: 0.0,
            flow,
        }
    }
    /// After the heater or the picture got new buffers.
    pub fn bind(&mut self, gpu: &Gpu, p: &MeltPrograms, heater: &Heater, high: usize) {
        self.data.high = high as u32;
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.data));
        self.bound = Some([0, 1].map(|i| {
            let [phi, speed] = self.flow.both(i);
            let [content, cells] = heater.contents();
            let all = [
                &self.uniform,
                phi,
                speed,
                content,
                cells,
                &self.once,
                &self.note,
                &self.flow.work,
                &self.filled,
            ]
            .map(|b| b.as_entire_binding());
            let picture = wgpu::BindingResource::TextureView(&heater.atlas.view);
            gpu.bind(&p.layout, &[&all[..], &[picture]].concat())
        }));
    }
    fn pass(&self, encoder: &mut wgpu::CommandEncoder, list: &[(&wgpu::ComputePipeline, [u32; 3])]) {
        let Some(bound) = &self.bound else { return };
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_bind_group(0, &bound[self.flow.turn], &[]);
        for (p, [x, y, z]) in list {
            pass.set_pipeline(p);
            pass.dispatch_workgroups(*x, *y, *z);
        }
    }
    fn cubes(&self) -> [u32; 3] {
        self.data.n.map(|n| n.div_ceil(4))
    }
    /// The heat of the body as it was, into its cubes.
    pub fn pour(&mut self, p: &MeltPrograms, encoder: &mut wgpu::CommandEncoder) {
        let old: u32 = self.data.old_n.iter().product();
        let all = self.cubes();
        self.pass(
            encoder,
            &[
                (&p.weigh_old, [old.div_ceil(64), 1, 1]),
                (&p.pour, all),
                (&p.tally, all),
                (&p.even_out, [1; 3]),
                (&p.write, all),
            ],
        );
    }
    /// Some steps of the flow, with the heat that the heater has worked out in between.
    pub fn run(&mut self, p: &MeltPrograms, encoder: &mut wgpu::CommandEncoder, steps: usize) {
        let all = self.cubes();
        self.pass(encoder, &[(&p.weigh, all)]);
        self.flow.run(&p.flow, encoder, steps, 1);
        self.pass(encoder, &[(&p.tally, all), (&p.even_out, [1; 3]), (&p.write, all)]);
    }
    /// How far the surface of the melt or its solid piece goes on average in one step, in cubes, as last heard.
    pub fn stir(&self) -> f64 {
        self.told.waves.max(len(self.told.piece))
    }
    /// What one step costs, in boxes of the heater.
    pub fn work(&self) -> f64 {
        2.0 * self.flow.pool.n.iter().product::<usize>() as f64
    }
}
