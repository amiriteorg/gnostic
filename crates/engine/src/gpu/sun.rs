//! Sunlight on the card: followed forwards, through glass and off metal, to where it lands on the bench or meets mist.
use super::{Gpu, Holds};
use crate::{World, vec::*, world};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::{LUMENS, daylight, observer};
use std::sync::OnceLock;

const CM: f64 = 100.0;
/// Cells along one side of the watched piece of the bench, and of the mist above it.
const SIDE: u32 = 1024;
/// The same for a piece that is this many times as wide.
const WIDE: u32 = 512;
const WIDER: f64 = 4.0;
const FOG: [u32; 3] = [256, 256, 32];
/// Wavelengths in the table, as in sun.wgsl, and counts for one photon.
const HUES: usize = 256;
const ONE: f64 = 1024.0;
/// How much of what was counted is kept for the next picture while something moves, and for how many pictures after.
const KEEPS: f32 = 0.75;
const CALM: u32 = 14;
/// Of what the programs have to know about the sun.
pub(super) const BYTES: u64 = size_of::<SunData>() as u64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SunData {
    mid: [f32; 3],
    slits: u32,
    along: [f32; 3],
    every: f32,
    u: [f32; 3],
    round: u32,
    v: [f32; 3],
    angle: f32,
    half: [f32; 2],
    bright: f32,
    first: u32,
    whole: [f32; 3],
    many: u32,
    plate: [f32; 4],
    wide: [f32; 4],
    fog: [f32; 4],
    grain: [f32; 4],
    fog_n: [u32; 4],
    worth: [f32; 3],
    keep: f32,
    speck: [f32; 4],
}
struct Programs {
    layout: wgpu::BindGroupLayout,
    casts: [OnceLock<wgpu::ComputePipeline>; Holds::KINDS],
    shader: wgpu::ShaderModule,
    settles: wgpu::BindGroupLayout,
    bench: [[wgpu::ComputePipeline; 3]; 2],
    fog: wgpu::ComputePipeline,
}
/// What the card needs to follow the sun's light, and what came of it.
struct Lit {
    hues: wgpu::Buffer,
    cells: wgpu::Buffer,
    sums: wgpu::Buffer,
    faint: wgpu::Buffer,
}
pub struct Sunlight {
    programs: OnceLock<Programs>,
    lit: Option<Lit>,
    data: SunData,
    pub(super) settings: wgpu::Buffer,
    /// The light on the bench and in the mist.
    pub(super) plate: wgpu::TextureView,
    pub(super) around: wgpu::TextureView,
    pub(super) mist: wgpu::TextureView,
    pub(super) sun: Option<world::Sun>,
    /// Photons behind the pictures, and pictures since something moved.
    count: f64,
    calm: u32,
}
/// What the eye already has on the card.
pub(super) struct Scene<'a> {
    pub view: &'a wgpu::Buffer,
    pub solids: [&'a wgpu::Buffer; 2],
    pub state: &'a wgpu::Buffer,
    pub optic: &'a wgpu::Buffer,
    pub melts: &'a wgpu::TextureView,
    pub soft: &'a wgpu::Sampler,
    pub inks: &'a wgpu::TextureView,
    pub specks: &'a wgpu::Buffer,
}
fn picture(gpu: &Gpu, label: &str, [x, y, z]: [u32; 3]) -> wgpu::TextureView {
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: x, height: y, depth_or_array_layers: z },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    t.create_view(&Default::default())
}
/// X, Y and Z of one unit of daylight.
fn whole() -> V {
    let mut sum = [0.0; 3];
    for i in 0..81 {
        let nm = 380.0 + 5.0 * i as f64;
        sum = mad(sum, observer(nm), daylight(nm) * 5e-3 * LUMENS);
    }
    sum
}
/// Wavelengths in micrometres, as many where the eye gets more of daylight, and what each stands for.
fn hues() -> Vec<[f32; 4]> {
    let all = whole();
    // One step is a tenth of a nanometre.
    let step = |i: usize| 380.05 + 0.1 * i as f64;
    let part = |i: usize| mul(observer(step(i)), daylight(step(i)) * 1e-4 * LUMENS / all[1]);
    let sums: f64 = (0..4000).map(|i| part(i).iter().sum::<f64>()).sum();
    let mut out = vec![[0.38, 0.0, 0.0, 0.0]; HUES + 1];
    let (mut at, mut sum) = (0, 0.0);
    for i in 0..4000 {
        let p = part(i);
        // None so rare that there would be no light of it at all.
        sum += 0.96 * p.iter().sum::<f64>() / sums + 0.04 / 4000.0;
        for k in 0..3 {
            out[at][k + 1] += (p[k] * HUES as f64) as f32;
        }
        if sum * HUES as f64 >= (at + 1) as f64 && at + 1 < HUES {
            at += 1;
            out[at][0] = (380.1e-3 + 1e-4 * i as f64) as f32;
        }
    }
    out[HUES][0] = 0.78;
    out
}
impl Sunlight {
    pub fn new(gpu: &Gpu, w: &World) -> Self {
        let mut me = Self {
            programs: OnceLock::new(),
            lit: None,
            data: Zeroable::zeroed(),
            settings: gpu.room("sun", BYTES, wgpu::BufferUsages::UNIFORM),
            plate: picture(gpu, "plate", [1; 3]),
            around: picture(gpu, "around", [1; 3]),
            mist: picture(gpu, "mist", [1; 3]),
            sun: None,
            count: 0.0,
            calm: 0,
        };
        me.turn_to(gpu, w);
        me
    }
    pub fn shines(&self) -> bool {
        self.sun.is_some()
    }
    /// Lux on the bench where the sun falls straight on it.
    pub fn lux(&self) -> f64 {
        self.sun.map_or(0.0, |s| s.lux * -s.along[2].min(0.0))
    }
    /// As many lux as would make white paper two and a half times as bright as a centimetre of the lit mist, from the side.
    pub fn glow(&self) -> Option<f64> {
        let side = 0.0178;
        self.sun
            .filter(|_| self.data.fog_n[3] != 0)
            .map(|s| 2.5 * std::f64::consts::PI * s.lux * self.data.grain[3] as f64 * side)
    }
    /// Look at another world from now on.
    pub fn turn_to(&mut self, gpu: &Gpu, w: &World) {
        (self.count, self.calm, self.sun) = (0.0, 0, w.sun);
        let Some(s) = w.sun else {
            self.lit = None;
            return;
        };
        // Everything that stands there, the opening, where its light would land if nothing stood there, and some space around.
        let (mid, r) = w.extent();
        let top = mid[2];
        let mut spots = w.sunlit();
        spots.push((mid, r));
        let end = |k: usize, s: f64| spots.iter().map(|(p, r)| s * p[k] + r).fold(f64::MIN, f64::max);
        let [x, y] = [0, 1].map(|k| [-end(k, -1.0), end(k, 1.0)]);
        let side = ((x[1] - x[0]).max(y[1] - y[0]) + 2.0 * r).clamp(0.05, 0.5);
        let mid = [0.5 * (x[0] + x[1]), 0.5 * (y[0] + y[1])];
        let [u, v] = s.across();
        let all = whole();
        let f3 = |v: V| v.map(|x| x as f32);
        let corner = [mid[0] - 0.5 * side, mid[1] - 0.5 * side];
        let fine = SIDE as f64 / (side * CM);
        let around = mid.map(|m| m - 0.5 * WIDER * side);
        let loose = WIDE as f64 / (WIDER * side * CM);
        // The mist is watched as high up as light goes in, or things stand, and farther out than the bench.
        let high = (top + r).max(s.from[2] + 0.5 * s.size[1]).clamp(0.01, 0.4) * 1.1;
        let airy = (1.25 * side).max(1.5 * high);
        let from = mid.map(|m| (m - 0.5 * airy) * CM);
        let [rough, rise] = [FOG[0] as f64 / (airy * CM), FOG[2] as f64 / (high * CM)];
        let misty = w.mist > 0.0;
        // What falls on the bench comes from above, and little of it from below.
        let glow = w.lux / std::f64::consts::TAU * 1.09 / all[1];
        self.data = SunData {
            mid: f3(mul(s.from, CM)),
            slits: s.slits,
            along: f3(s.along),
            every: (s.every * CM) as f32,
            u: f3(u),
            round: u32::from(s.round),
            v: f3(v),
            angle: (0.5 * s.wide).tan() as f32,
            half: s.size.map(|x| (0.5 * x * CM) as f32),
            bright: (s.lux / all[1]) as f32,
            first: 0,
            whole: f3(all),
            many: 0,
            plate: [(corner[0] * CM) as f32, (corner[1] * CM) as f32, fine as f32, SIDE as f32],
            wide: [(around[0] * CM) as f32, (around[1] * CM) as f32, loose as f32, WIDE as f32],
            fog: [from[0] as f32, from[1] as f32, 0.0, glow as f32],
            grain: [rough as f32, rough as f32, rise as f32, (w.mist / CM) as f32],
            fog_n: [FOG[0], FOG[1], FOG[2], u32::from(misty)],
            // Kilolux in a cell of the bench for one count out of one photon, and thousands of candela per square metre from
            // a centimetre of mist.
            worth: [
                (1e-3 * s.lux * s.area() * 1e4 * fine * fine / ONE) as f32,
                (1e-3 * s.lux * s.area() * 1e4 * loose * loose / ONE) as f32,
                (1e-3 * s.lux * s.area() * 1e4 * rough * rough * rise * w.mist / CM / ONE) as f32,
            ],
            keep: 0.0,
            speck: [(1e-3 * s.lux * s.area() * 1e4 / ONE) as f32, 0.0, 0.0, 0.0],
        };
        use wgpu::BufferUsages as U;
        let flat = SIDE * SIDE + WIDE * WIDE;
        let n = (flat + if misty { FOG.iter().product() } else { 0 }) as u64;
        self.lit = Some(Lit {
            hues: gpu.filled("hues", &hues(), U::STORAGE),
            cells: gpu.room("cells", 16 * n, U::STORAGE),
            sums: gpu.room("sums", 16 * n, U::STORAGE | U::COPY_SRC),
            faint: gpu.room("faint", (flat / 4) as u64, U::STORAGE),
        });
        self.plate = picture(gpu, "plate", [SIDE, SIDE, 1]);
        self.around = picture(gpu, "around", [WIDE, WIDE, 1]);
        self.mist = picture(gpu, "mist", if misty { FOG } else { [1; 3] });
    }
    /// Ask for the programs: a browser translates them in the background.
    pub(super) fn prepare(&self, gpu: &Gpu, holds: Holds, spare: bool) {
        if self.shines() {
            self.program(gpu, holds, spare);
        }
    }
    /// The same sun for somebody else who follows this many photons of it, from this one on.
    pub(super) fn starts(&self, first: u32, many: u32) -> Vec<u8> {
        bytemuck::bytes_of(&SunData { first, many, ..self.data }).to_vec()
    }
    fn programs(&self, gpu: &Gpu) -> &Programs {
        self.programs.get_or_init(|| {
            let at = wgpu::ShaderStages::COMPUTE;
            let layout = gpu.group("urrrrtsturww", at);
            let settles = gpu.group("uwwwo", at);
            let settle =
                gpu.shader("settle", concat!(include_str!("beam.wgsl"), include_str!("settle.wgsl")));
            Programs {
                layout,
                casts: Default::default(),
                shader: gpu.shader(
                    "sun",
                    concat!(
                        include_str!("beam.wgsl"),
                        include_str!("solid.wgsl"),
                        include_str!("optics.wgsl"),
                        include_str!("rays.wgsl"),
                        include_str!("sun.wgsl")
                    ),
                ),
                bench: [0.0, 1.0].map(|wide| {
                    ["gather", "blocks", "bench"]
                        .map(|name| gpu.program_with(&settles, &settle, name, &[("WIDE", wide)]))
                }),
                fog: gpu.program(&settles, &settle, "fog"),
                settles,
            }
        })
    }
    fn program(&self, gpu: &Gpu, holds: Holds, spare: bool) -> &wgpu::ComputePipeline {
        let p = self.programs(gpu);
        let make = if spare { Gpu::spare } else { Gpu::program_with };
        p.casts[holds.kind()].get_or_init(|| make(gpu, &p.layout, &p.shader, "send", &holds.constants()))
    }
    /// Send about this many photons more. What came in the last `long` pictures still counts, unless something `moves`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shine(
        &mut self,
        gpu: &Gpu,
        e: &mut wgpu::CommandEncoder,
        scene: &Scene<'_>,
        holds: Holds,
        photons: f64,
        long: f64,
        moves: bool,
    ) {
        if !self.shines() {
            return;
        }
        let groups = ((photons / 64.0) as u32).clamp(64, 60_000);
        self.calm = if moves { 0 } else { self.calm + 1 };
        let keep = (1.0 - 1.0 / long.max(1.0)) as f32;
        let keep = if self.calm < CALM { keep.min(KEEPS) } else { keep };
        self.count = self.count * keep as f64 + 64.0 * groups as f64;
        self.data.keep = keep;
        self.data.many = 64 * groups;
        let now = SunData { worth: self.data.worth.map(|w| (w as f64 / self.count) as f32), ..self.data };
        gpu.queue.write_buffer(&self.settings, 0, bytemuck::bytes_of(&now));
        self.data.first = self.data.first.wrapping_add(64 * groups);
        let Some(lit) = &self.lit else { return };
        let program = self.program(gpu, holds, false);
        let p = self.programs(gpu);
        use wgpu::BindingResource::{Sampler, TextureView};
        let cast = gpu.bind(
            &p.layout,
            &[
                scene.view.as_entire_binding(),
                scene.solids[0].as_entire_binding(),
                scene.solids[1].as_entire_binding(),
                scene.state.as_entire_binding(),
                scene.optic.as_entire_binding(),
                TextureView(scene.melts),
                Sampler(scene.soft),
                TextureView(scene.inks),
                self.settings.as_entire_binding(),
                lit.hues.as_entire_binding(),
                lit.cells.as_entire_binding(),
                scene.specks.as_entire_binding(),
            ],
        );
        let settle = |picture| {
            let all = [&self.settings, &lit.cells, &lit.sums, &lit.faint].map(|b| b.as_entire_binding());
            gpu.bind(&p.settles, &[&all[..], &[TextureView(picture)]].concat())
        };
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_pipeline(program);
        pass.set_bind_group(0, &cast, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
        for (programs, (picture, side)) in p.bench.iter().zip([(&self.plate, SIDE), (&self.around, WIDE)]) {
            pass.set_bind_group(0, &settle(picture), &[]);
            for program in programs {
                pass.set_pipeline(program);
                pass.dispatch_workgroups(side / 8, side / 8, 1);
            }
        }
        if self.data.fog_n[3] != 0 {
            pass.set_pipeline(&p.fog);
            pass.set_bind_group(0, &settle(&self.mist), &[]);
            let [x, y, z] = FOG.map(|n| n.div_ceil(4));
            pass.dispatch_workgroups(x, y, z);
        }
    }
    /// X, Y, Z in kilolux that gets below the gloss of the bench, in every cell of the watched piece of it, row by row; where
    /// its lower corner is, and how wide a cell, in metres. Waits, so only for programs without a screen.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on_bench(&self, gpu: &Gpu) -> Result<(Vec<[f32; 4]>, [f64; 3]), String> {
        let lit = self.lit.as_ref().ok_or("no sun here")?;
        let mut all: Vec<[f32; 4]> = super::wait_for(gpu, &lit.sums)?;
        all.truncate((SIDE * SIDE) as usize);
        let worth = (self.data.worth[0] as f64 / self.count) as f32;
        all.iter_mut().for_each(|c| *c = c.map(|v| v * worth));
        let [x, y, fine, _] = self.data.plate.map(|v| v as f64);
        Ok((all, [x / CM, y / CM, 1.0 / fine / CM]))
    }
    /// X, Y, Z in thousands of candela per square metre that a centimetre of lit mist sends to the eye from a place.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_mist(&self, gpu: &Gpu, p: V) -> Result<[f64; 3], String> {
        let lit = self.lit.as_ref().filter(|_| self.data.fog_n[3] != 0).ok_or("no mist here")?;
        let all: Vec<[f32; 4]> = super::wait_for(gpu, &lit.sums)?;
        let at = [0, 1, 2].map(|k| ((p[k] * CM) as f32 - self.data.fog[k]) * self.data.grain[k]);
        let [x, y, z] = [0, 1, 2].map(|k| (at[k].max(0.0) as u32).min(FOG[k] - 1));
        let c = all[(SIDE * SIDE + WIDE * WIDE + x + FOG[0] * (y + FOG[1] * z)) as usize];
        Ok([0, 1, 2].map(|k| c[k] as f64 * self.data.worth[2] as f64 / self.count))
    }
}
