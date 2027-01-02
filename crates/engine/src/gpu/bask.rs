//! Sunlight that turns into heat: followed through glass and off metal to where it ends, and handed over to the boxes there.
use super::{
    Gpu, Heater, Holds, Sunlight,
    sun::{BYTES, Scene},
};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::{SUNSHINE, WATTS};
use std::sync::OnceLock;

/// Counts for one photon, and how many there are before those of the boxes, as in bask.wgsl.
const ONE: f64 = 1024.0;
pub const SUMS: usize = 32;
/// The last of them: what goes on into the sky.
pub const SKY: usize = SUMS - 1;
/// Photons for a picture, and how many are enough where nothing changes.
const PHOTONS: u32 = 1 << 16;
const ENOUGH: f64 = 4e6;
/// How much of what was counted is kept the next time while something changes, and for how many pictures after something moved.
const KEEPS: f64 = 0.9;
const CALM: u32 = 20;
/// After how many pictures somebody looks again whether it still is so: where temperatures change fast, and otherwise.
const SOON: u32 = 4;
const REST: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Store {
    boxes: u32,
    keep: f32,
    worth: f32,
    p0: u32,
}
struct Programs {
    follow: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    casts: [OnceLock<wgpu::ComputePipeline>; Holds::KINDS],
    hand: wgpu::BindGroupLayout,
    store: wgpu::ComputePipeline,
}
/// What the card keeps for the boxes that there are.
struct Kept {
    counts: wgpu::Buffer,
    sums: wgpu::Buffer,
    light: wgpu::Buffer,
    boxes: u32,
    /// Which cut of the boxes the kilograms belong to.
    cut: u32,
}
pub struct Bask {
    programs: OnceLock<Programs>,
    optic: wgpu::Buffer,
    hues: wgpu::Buffer,
    sun: wgpu::Buffer,
    store: wgpu::Buffer,
    /// Watts for every body, then the bench, and last what leaves.
    pub watts: wgpu::Buffer,
    kept: Option<Kept>,
    /// Photons behind what is known, pictures since somebody looked and since something moved, and the next photon.
    count: f64,
    rest: u32,
    calm: u32,
    first: u32,
}
impl Bask {
    pub(super) fn new(gpu: &Gpu, optic: wgpu::Buffer) -> Self {
        use wgpu::BufferUsages as U;
        let hues: Vec<f32> = SUNSHINE.iter().map(|nm| (1e-3 * nm) as f32).collect();
        Self {
            programs: OnceLock::new(),
            optic,
            hues: gpu.filled("sunshine", &hues, U::STORAGE),
            sun: gpu.room("warming sun", BYTES, U::UNIFORM),
            store: gpu.room("store", size_of::<Store>() as u64, U::UNIFORM),
            watts: gpu.room("sunny watts", 4 * SUMS as u64, U::STORAGE | U::COPY_SRC),
            kept: None,
            count: 0.0,
            rest: 0,
            calm: CALM,
            first: 0,
        }
    }
    /// Look at another world from now on.
    pub(super) fn turn_to(&mut self, optic: wgpu::Buffer) {
        (self.optic, self.kept, self.count, self.rest) = (optic, None, 0.0, 0);
        self.calm = CALM;
    }
    /// Nothing of what was counted holds any more.
    pub(super) fn begin(&mut self) {
        (self.kept, self.count) = (None, 0.0);
    }
    fn programs(&self, gpu: &Gpu) -> &Programs {
        self.programs.get_or_init(|| {
            let at = wgpu::ShaderStages::COMPUTE;
            let hand = gpu.group("uwwrrww", at);
            Programs {
                follow: gpu.group("urrrrtsturw", at),
                shader: gpu.shader(
                    "bask",
                    concat!(
                        include_str!("beam.wgsl"),
                        include_str!("solid.wgsl"),
                        include_str!("optics.wgsl"),
                        include_str!("rays.wgsl"),
                        include_str!("bask.wgsl")
                    ),
                ),
                casts: Default::default(),
                store: gpu.program(&hand, &gpu.shader("store", include_str!("store.wgsl")), "store"),
                hand,
            }
        })
    }
    /// Ask for the programs: a browser translates them in the background.
    pub(super) fn program(&self, gpu: &Gpu, holds: Holds, spare: bool) -> &wgpu::ComputePipeline {
        let p = self.programs(gpu);
        let make = if spare { Gpu::spare } else { Gpu::program_with };
        p.casts[holds.kind()].get_or_init(|| make(gpu, &p.follow, &p.shader, "bask", &holds.constants()))
    }
    /// Once for every picture, when it is known where everything stands: whether anything of that has moved, and whether it is
    /// getting so much warmer or colder that it may soon take another share of the light.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run(
        &mut self,
        gpu: &Gpu,
        e: &mut wgpu::CommandEncoder,
        sun: &Sunlight,
        heater: &Heater,
        scene: &Scene<'_>,
        holds: Holds,
        [moves, turns]: [bool; 2],
    ) {
        let Some(s) = sun.sun else { return };
        use wgpu::BufferUsages as U;
        let boxes = heater.light.len() as u32;
        if self.kept.as_ref().is_none_or(|k| k.boxes != boxes) {
            let n = 4 * (boxes as u64 + SUMS as u64);
            self.kept = Some(Kept {
                counts: gpu.room("counts", n, U::STORAGE),
                sums: gpu.room("sunny", n, U::STORAGE | U::COPY_SRC),
                light: gpu.filled("light", &heater.light, U::STORAGE),
                boxes,
                cut: heater.cut,
            });
            self.count = 0.0;
        }
        let kept = self.kept.as_mut().expect("just made");
        if kept.cut != heater.cut {
            gpu.queue.write_buffer(&kept.light, 0, bytemuck::cast_slice(&heater.light));
            kept.cut = heater.cut;
        }
        self.rest += 1;
        self.calm = if moves { 0 } else { self.calm + 1 };
        // Nothing could be said about the sun before the first of them.
        let (many, keep) = if self.calm < CALM || self.count <= 0.0 || turns && self.rest >= SOON {
            (PHOTONS, KEEPS)
        } else if !turns && (self.count < ENOUGH || self.rest >= REST) {
            (PHOTONS, ((ENOUGH - PHOTONS as f64) / self.count.max(1.0)).min(1.0))
        } else {
            (0, 1.0)
        };
        self.count = self.count * keep + many as f64;
        let watts = s.lux * WATTS * s.area();
        let store = Store { boxes, keep: keep as f32, worth: (watts / ONE / self.count) as f32, p0: 0 };
        gpu.queue.write_buffer(&self.store, 0, bytemuck::bytes_of(&store));
        let kept = self.kept.as_ref().expect("made above");
        let p = self.programs(gpu);
        let program = self.program(gpu, holds, false);
        let [_, cells] = heater.contents();
        let hand = [&self.store, &kept.counts, &kept.sums, &kept.light, cells, heater.aired(), &self.watts];
        let hand = gpu.bind(&p.hand, &hand.map(|b| b.as_entire_binding()));
        let mut pass = e.begin_compute_pass(&Default::default());
        if many > 0 {
            gpu.queue.write_buffer(&self.sun, 0, &sun.starts(self.first, many));
            use wgpu::BindingResource::{Sampler, TextureView};
            let cast = gpu.bind(
                &p.follow,
                &[
                    scene.view.as_entire_binding(),
                    scene.solids[0].as_entire_binding(),
                    scene.solids[1].as_entire_binding(),
                    scene.state.as_entire_binding(),
                    self.optic.as_entire_binding(),
                    TextureView(scene.melts),
                    Sampler(scene.soft),
                    TextureView(scene.inks),
                    self.sun.as_entire_binding(),
                    self.hues.as_entire_binding(),
                    kept.counts.as_entire_binding(),
                ],
            );
            pass.set_pipeline(program);
            pass.set_bind_group(0, &cast, &[]);
            pass.dispatch_workgroups(many / 64, 1, 1);
        }
        pass.set_pipeline(&p.store);
        pass.set_bind_group(0, &hand, &[]);
        pass.dispatch_workgroups((boxes + SUMS as u32).div_ceil(64), 1, 1);
        if many > 0 {
            (self.rest, self.first) = (0, self.first.wrapping_add(many));
        }
    }
}
