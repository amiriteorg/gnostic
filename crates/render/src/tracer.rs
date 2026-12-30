//! Runs the path tracer on the GPU and adds up its samples.
use crate::Gpu;
use bytemuck::{Pod, Zeroable};
use gnostic_reference::Relief;
use gnostic_reference::{Camera, Image, Kind, Matter, Scene, Shadowing, Solid, matter::veiled};
use std::{collections::HashMap, sync::Arc};
use wgpu::util::DeviceExt;

type V = [f32; 3];
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawSolid {
    a: V,
    kind: u32,
    b: V,
    matter: u32,
    turn: [f32; 2],
    holes: [u32; 2],
    id: u32,
    skin: u32,
    edge: f32,
    lean: f32,
    seam: f32,
    rag: f32,
    lip: f32,
    sight: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawNode {
    low: V,
    next: u32,
    high: V,
    count: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct RawMatter {
    a: V,
    kind: u32,
    b: V,
    rough: f32,
    index: f32,
    deep: f32,
    kept: f32,
    grained: f32,
    veil: V,
    p0: f32,
    inner: V,
    p1: f32,
    bumps: [f32; 4],
    spots: [f32; 4],
    dust: V,
    pattern: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Pair {
    at: V,
    p0: f32,
    normal: V,
    p1: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct RawLight {
    at: V,
    fall: f32,
    u: V,
    p1: f32,
    v: V,
    p2: f32,
    radiance: V,
    p3: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    eye: V,
    lights: u32,
    into: V,
    clips: u32,
    right: V,
    joint: u32,
    up: V,
    bounces: u32,
    above: V,
    seed: u32,
    level: V,
    samples: u32,
    below: V,
    ceiling: f32,
    size: [u32; 2],
    before: u32,
    start: u32,
    table: [u32; 4],
    curtain: [f32; 4],
    high: [f32; 4],
    sharp: V,
    pupil: f32,
    across: V,
    soft: f32,
    origin: V,
    pixel: f32,
    floor: [f32; 2],
    floor_matter: u32,
    cloths: u32,
    film_base: [i32; 2],
    film_part: [f32; 2],
    film_count: [i32; 2],
    film_there: u32,
    grained: u32,
    film: [f32; 4],
    clip: [Pair; 4],
    lamp: [RawLight; 4],
    cloth: [[f32; 4]; 24],
    thread: [[f32; 4]; 12],
    roots: [u32; 4],
    lattice: [u32; 4],
    tower: [f32; 4],
    scan: [f32; 4],
    edge: [f32; 4],
    level_at: [f32; 4],
    waves: [i32; 4],
    part: [f32; 4],
}

/// How to look at a scene.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub camera: Camera,
    /// For [`Tracer::picture`]. A canvas has its own.
    pub size: [u32; 2],
    pub seed: u32,
    pub bounces: u32,
    /// Largest value a single sample may add, 0 for no limit. A limit removes bright specks and some light with them,
    /// so measurements run without one.
    pub ceiling: f32,
}
/// What the middle of a pixel shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub distance: f32,
    pub id: u32,
    /// On a face that only exists because of a cut.
    pub cut: bool,
    pub cell: Option<[u32; 2]>,
}

/// Where samples pile up. A pass over it may be spread over several frames, a band of rows at a time.
pub struct Canvas {
    pub size: [u32; 2],
    pub(crate) sum: wgpu::Buffer,
    pub(crate) seen: wgpu::Buffer,
    /// Finished passes, and the first row that the next band covers.
    pub samples: u32,
    row: u32,
    /// Light one pixel in every block of this side only, and which one. All pixels get their names.
    pub lattice: (u32, [u32; 2]),
    /// Count light that is still on its way when its bounces are used up as if it met the open room.
    pub guess: bool,
}
impl Canvas {
    pub fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        let make = |label| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16 * size[0] as u64 * size[1] as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        };
        let (sum, seen) = (make("samples"), make("seen"));
        Self { size, sum, seen, samples: 0, row: 0, lattice: (1, [0; 2]), guess: false }
    }
    /// Forget the samples taken so far.
    pub fn restart(&mut self) {
        (self.samples, self.row) = (0, 0);
    }
}
struct Loaded {
    solids: wgpu::Buffer,
    holes: wgpu::Buffer,
    nodes: wgpu::Buffer,
    matters: wgpu::Buffer,
    table: wgpu::Buffer,
    heights: Heights,
    size: [u32; 4],
    parts: Parts,
}
/// The film's heights on the card, and whose they are, so that a new origin does not send them again.
#[derive(Clone)]
struct Heights {
    of: Option<Arc<Relief>>,
    on_card: wgpu::Buffer,
}
/// Which parts of the program a scene needs: electrons or light, and the kinds of matter that need code of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Parts {
    scan: bool,
    glass: bool,
    measured: bool,
    film: bool,
    sheets: bool,
}
impl Parts {
    fn of(s: &Scene) -> Self {
        let mut out = Self { scan: s.beam.is_some(), ..Self::default() };
        let floor = s.floor.map(|f| f.matter);
        for m in s.solids.iter().flat_map(|x| [Some(x.matter), x.skin]).chain([floor]).flatten() {
            match s.matters.get(m as usize) {
                Some(Matter::Glass { .. }) => out.glass = true,
                Some(Matter::Measured { .. }) => out.measured = true,
                Some(Matter::Film { .. }) => out.film = true,
                Some(Matter::Layered { .. }) => out.sheets = true,
                _ => {}
            }
        }
        out
    }
    fn constants(self) -> [(&'static str, f64); 5] {
        let on = f64::from;
        [
            ("SCAN", on(self.scan)),
            ("GLASS", on(self.glass)),
            ("MEASURED", on(self.measured)),
            ("FILMED", on(self.film)),
            ("SHEETS", on(self.sheets)),
        ]
    }
}
pub struct Tracer {
    /// Names every pixel, and samples them, for the parts of the program that a scene needs. Made when first needed.
    pipelines: HashMap<Parts, [wgpu::ComputePipeline; 2]>,
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    group: wgpu::BindGroupLayout,
    frame: wgpu::Buffer,
    loaded: Option<Loaded>,
    pub canvas: Option<Canvas>,
}

fn near(p: [f64; 3], origin: [f64; 3]) -> V {
    [0, 1, 2].map(|k| (p[k] - origin[k]) as f32)
}
fn plain(p: [f64; 3]) -> V {
    p.map(|x| x as f32)
}

fn four(p: [f64; 3], w: f32) -> [f32; 4] {
    [p[0] as f32, p[1] as f32, p[2] as f32, w]
}

pub(crate) fn fetch(gpu: &Gpu, from: &wgpu::Buffer) -> Result<Vec<[f32; 4]>, String> {
    let copy = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("copy"),
        size: from.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = gpu.device.create_command_encoder(&Default::default());
    e.copy_buffer_to_buffer(from, 0, &copy, 0, from.size());
    gpu.queue.submit([e.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    copy.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        _ = tx.send(r);
    });
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let view = copy.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
    Ok(bytemuck::cast_slice(&view).to_vec())
}

impl Tracer {
    pub fn new(gpu: &Gpu) -> Self {
        let d = &gpu.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("path tracer"),
            source: wgpu::ShaderSource::Wgsl(include_str!("tracer.wgsl").into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let mut entries = vec![entry(0, wgpu::BufferBindingType::Uniform)];
        entries.extend((1..6).map(|k| entry(k, storage(true))));
        entries.extend((6..8).map(|k| entry(k, storage(false))));
        entries.push(entry(8, storage(true)));
        let group =
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&group)],
            immediate_size: 0,
        });
        let frame = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipelines: HashMap::new(), shader, layout, group, frame, loaded: None, canvas: None }
    }
    /// Have the program for this scene ready, so that nothing waits for it later.
    pub fn prepare(&mut self, gpu: &Gpu, s: &Scene) {
        let parts = Parts::of(s);
        self.pipelines.entry(parts).or_insert_with(|| {
            ["names", "paint"].map(|name| {
                gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: Some(&self.layout),
                    module: &self.shader,
                    entry_point: Some(name),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &parts.constants(),
                        ..Default::default()
                    },
                    cache: None,
                })
            })
        });
    }
    /// Hand over a scene, its positions counted from `origin`.
    pub fn load(&mut self, gpu: &Gpu, s: &Scene, origin: [f64; 3]) {
        self.prepare(gpu, s);
        // Faces are worked out in double precision, so that those near the origin stay exact.
        let raw = |x: &Solid, from: [f64; 3]| {
            let upright = x.kind == Kind::Lattice || x.kind == Kind::Box && x.turn == 0.0 && x.lean == 0.0;
            let low = [0, 1, 2].map(|k| x.centre[k] - from[k] - x.half[k]);
            let high = [0, 1, 2].map(|k| x.centre[k] - from[k] + x.half[k]);
            let (a, b) = if upright {
                (low, high)
            } else {
                ([x.centre[0] - from[0], x.centre[1] - from[1], low[2]], [x.half[0], x.half[1], high[2]])
            };
            RawSolid {
                a: plain(a),
                kind: match x.kind {
                    Kind::Box if upright => 5,
                    Kind::Cushion => 6,
                    Kind::Stroke => 7,
                    Kind::Fillet => 8,
                    Kind::Drape => 9,
                    k => k as u32,
                },
                b: plain(b),
                matter: x.matter,
                turn: [x.turn.sin() as f32, x.turn.cos() as f32],
                holes: x.holes,
                id: x.id,
                skin: x.skin.unwrap_or(u32::MAX),
                edge: x.edge as f32,
                lean: x.lean as f32,
                seam: x.seam as f32,
                rag: if x.kind.walked() { x.rag } else { x.sunk } as f32,
                lip: x.lip as f32,
                sight: x.sight as u32,
            }
        };
        let mut solids: Vec<RawSolid> = s.solids.iter().map(|x| raw(x, origin)).collect();
        let mut holes: Vec<[f32; 4]> = s
            .holes
            .iter()
            .map(|h| {
                let y = if h.round { -1.0 } else { h.half[1] as f32 };
                [(h.at[0] - origin[0]) as f32, (h.at[1] - origin[1]) as f32, h.half[0] as f32, y]
            })
            .collect();
        for (k, l) in s.lattices.iter().enumerate() {
            let place = holes.len() as u32;
            // Cells are counted from the one nearest the origin, so that small numbers stay exact there.
            let base = [0, 1]
                .map(|k| ((origin[k] - l.low[k]) / l.pitch[k]).floor().clamp(0.0, l.count[k] as f64 - 1.0));
            let low = [0, 1].map(|k| (l.low[k] + base[k] * l.pitch[k] - origin[k]) as f32);
            holes.push([low[0], low[1], l.pitch[0] as f32, l.pitch[1] as f32]);
            holes.push([l.count[0], l.count[1], l.parts[0], l.parts[1]].map(|x| x as f32));
            holes.push([base[0] as f32, base[1] as f32, 0.0, 0.0]);
            // The box of every part, counted like the parts themselves.
            for part in &s.solids[l.parts[0] as usize..][..l.parts[1] as usize] {
                let (low, high) = part.bounds();
                holes.push([low[0] as f32, low[1] as f32, (low[2] - origin[2]) as f32, 0.0]);
                holes.push([high[0] as f32, high[1] as f32, (high[2] - origin[2]) as f32, 0.0]);
            }
            for (x, own) in solids.iter_mut().zip(&s.solids) {
                if own.kind == Kind::Lattice && own.holes[0] as usize == k {
                    x.holes = [place, 0];
                }
            }
            for i in l.parts[0]..l.parts[0] + l.parts[1] {
                // Counted from its cell, not from the origin.
                solids[i as usize] = raw(&s.solids[i as usize], [0.0, 0.0, origin[2]]);
            }
        }
        // Grown by a hair, since rounding must never lose a solid.
        let nodes: Vec<RawNode> = s
            .bvh
            .nodes
            .iter()
            .map(|n| {
                let (low, high) = (near(n.min, origin), near(n.max, origin));
                let hair = |x: f32| x.abs() * 4e-7 + 1e-12;
                RawNode {
                    low: low.map(|x| x - hair(x)),
                    next: n.next,
                    high: high.map(|x| x + hair(x)),
                    count: n.count,
                }
            })
            .collect();
        let (mut table, mut size) = (vec![0.0f32; 4], [2u32, 2, 2, 0]);
        let mut thin: Vec<f32> = vec![];
        let mut matters: Vec<RawMatter> = s
            .matters
            .iter()
            .map(|m| match m {
                Matter::Diffuse { colour } => RawMatter { a: plain(*colour), ..Default::default() },
                Matter::Conductor { eta, k, rough } => RawMatter {
                    kind: 1,
                    a: plain(*eta),
                    b: plain(*k),
                    rough: *rough as f32,
                    ..Default::default()
                },
                Matter::Glass { index, absorb } => {
                    RawMatter { kind: 2, a: plain(*absorb), index: *index as f32, ..Default::default() }
                }
                Matter::Coated { colour, index, rough, veil } => RawMatter {
                    kind: 3,
                    a: plain(*colour),
                    index: *index as f32,
                    rough: *rough as f32,
                    kept: gnostic_reference::matter::kept_inside(*index) as f32,
                    veil: plain(*veil),
                    inner: plain(veiled(*index)),
                    ..Default::default()
                },
                Matter::Layered { table: t, thick, rough } => {
                    // The measured table comes first in the list.
                    let at = thin.len();
                    thin.extend(t.values.iter().flatten());
                    RawMatter {
                        kind: 7,
                        a: [t.size[0] as f32, t.size[1] as f32, 0.0],
                        rough: *rough as f32,
                        index: at as f32,
                        deep: t.span as f32,
                        kept: *thick as f32,
                        ..Default::default()
                    }
                }
                Matter::Measured { table: t, rough } => {
                    size = [t.size[0] as u32, t.size[1] as u32, t.size[2] as u32, 1];
                    table = t.values.iter().flatten().copied().collect();
                    RawMatter { kind: 4, rough: rough[0] as f32, deep: rough[1] as f32, ..Default::default() }
                }
                Matter::Film { absorb, index, rough, deep } => RawMatter {
                    kind: 5,
                    a: plain(*absorb),
                    index: *index as f32,
                    rough: *rough as f32,
                    deep: *deep as f32,
                    kept: gnostic_reference::matter::kept_inside(*index) as f32,
                    inner: plain(veiled(*index)),
                    ..Default::default()
                },
            })
            .collect();
        for m in matters.iter_mut().filter(|m| m.kind == 7) {
            m.index += table.len() as f32;
        }
        table.append(&mut thin);
        if let Some(b) = &s.beam {
            let target = |t: &gnostic_reference::Target| {
                let [p, q] = t.weights(b).map(|w| (w * b.gain) as f32);
                RawMatter {
                    kind: 6,
                    a: plain([t.escape, t.straight, t.reach]),
                    b: [p, q, t.grain as f32],
                    ..Default::default()
                }
            };
            matters = s.targets.iter().map(target).collect();
        }
        for (m, g) in matters.iter_mut().zip(&s.grains) {
            let [[a, b], [c, d]] = g.bumps;
            m.grained = (*g != Default::default()) as u32 as f32;
            m.bumps = [a, b, c, d].map(|x| x as f32);
            m.spots = [g.patches[0], g.patches[1], g.specks[0], g.specks[1]].map(|x| x as f32);
            m.dust = plain(g.dust);
            m.pattern = g.pattern as u32;
        }
        let buffer = |label, bytes: &[u8]| {
            // An empty list still needs a buffer.
            let bytes = if bytes.is_empty() { &[0u8; 64][..] } else { bytes };
            let usage = wgpu::BufferUsages::STORAGE;
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage,
            })
        };
        let same = |h: &Heights| match (&h.of, &s.relief) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let heights = match self.loaded.take().map(|l| l.heights).filter(same) {
            Some(h) => h,
            None => {
                let mut words = s.relief.as_ref().map_or(vec![0u16; 2], |r| r.values.clone());
                words.resize(words.len().next_multiple_of(2), 0);
                Heights { of: s.relief.clone(), on_card: buffer("heights", bytemuck::cast_slice(&words)) }
            }
        };
        self.loaded = Some(Loaded {
            heights,
            solids: buffer("solids", bytemuck::cast_slice(&solids)),
            holes: buffer("holes", bytemuck::cast_slice(&holes)),
            nodes: buffer("nodes", bytemuck::cast_slice(&nodes)),
            matters: buffer("matters", bytemuck::cast_slice(&matters)),
            table: buffer("table", bytemuck::cast_slice(&table)),
            size,
            parts: Parts::of(s),
        });
    }
    /// Add `samples` to every pixel of the next `rows` rows, which are counted in eights. True when that finished a
    /// pass. The scene's lamps, sky and cuts may differ from those it was loaded with.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        s: &Scene,
        origin: [f64; 3],
        shot: &Shot,
        t: &mut Canvas,
        samples: u32,
        rows: u32,
        times: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) -> bool {
        let Some(l) = &self.loaded else { return false };
        let Some([names, paint]) = self.pipelines.get(&l.parts) else { return false };
        let rows = rows.max(1).next_multiple_of(8).min(t.size[1] - t.row);
        let mut frame = Frame {
            eye: near(shot.camera.eye, origin),
            lights: s.lights.len().min(4) as u32,
            into: plain(shot.camera.into),
            clips: s.clips.len().min(4) as u32,
            right: plain(shot.camera.right),
            joint: (s.shadowing == Shadowing::Joint) as u32,
            up: plain(shot.camera.up),
            bounces: shot.bounces,
            above: plain(s.sky.up),
            seed: shot.seed,
            level: plain(s.sky.level),
            samples,
            below: plain(s.sky.down),
            ceiling: shot.ceiling,
            size: t.size,
            before: t.samples,
            start: t.row,
            table: l.size,
            curtain: s.curtain.map_or([0.0; 4], |c| four(c.level, 1.0)),
            high: s.curtain.map_or([0.0; 4], |c| four(c.high, 1.0)),
            sharp: shot.camera.lens.map_or([0.0; 3], |l| near(l.at, origin)),
            pupil: shot.camera.lens.map_or(0.0, |l| l.radius as f32),
            across: shot.camera.lens.map_or([0.0; 3], |l| plain(l.normal)),
            soft: shot.camera.lens.map_or(0.0, |l| l.soft as f32),
            origin: plain(origin),
            pixel: (2.0 * shot.camera.right.iter().map(|x| x * x).sum::<f64>().sqrt() / t.size[0] as f64)
                as f32,
            floor: s.floor.map_or([0.0; 2], |f| [(f.z - origin[2]) as f32, f.share as f32]),
            floor_matter: s.floor.map_or(0, |f| f.matter),
            cloths: s.cloths.len().min(12) as u32,
            film_base: [0; 2],
            film_part: [0.0; 2],
            film_count: [0; 2],
            film_there: 0,
            grained: !s.grains.is_empty() as u32,
            film: [0.0; 4],
            cloth: [[0.0; 4]; 24],
            thread: [[0.0; 4]; 12],
            roots: [s.bvh.roots[0], s.bvh.roots[1], s.bvh.roots[2], 0],
            lattice: [t.lattice.0, t.lattice.1[0], t.lattice.1[1], t.guess as u32],
            tower: s.beam.map_or([0.0; 4], |b| four(b.detector, b.lean as f32)),
            scan: [s.beam.map_or(0.0, |b| b.far as f32), 0.0, 0.0, 0.0],
            edge: [0.0; 4],
            level_at: [0.0; 4],
            waves: [0; 4],
            part: [0.0; 4],
            clip: Default::default(),
            lamp: Default::default(),
        };
        if let Some(b) = &s.beam {
            let [on, normal] = b.plane;
            let at = origin.map(|x| x / b.size);
            frame.edge = four([0, 1, 2].map(|k| on[k] - origin[k]), b.stray as f32);
            frame.level_at = four(normal, b.size as f32);
            (0..3).for_each(|k| {
                (frame.waves[k], frame.part[k]) = (at[k].floor() as i32, (at[k] - at[k].floor()) as f32);
            });
        }
        if let Some(r) = &s.relief {
            // Whole steps of the grid are taken off in double precision.
            let at = [0, 1].map(|k| (origin[k] - r.low[k]) / r.pitch);
            frame.film_base = at.map(|x| x.floor() as i32);
            frame.film_part = at.map(|x| (x - x.floor()) as f32);
            frame.film_count = r.count.map(|n| n as i32);
            frame.film_there = 1;
            frame.film = [r.pitch as f32, (r.base - origin[2]) as f32, r.step as f32, r.steep as f32];
        }
        for (k, c) in s.cloths.iter().take(12).enumerate() {
            frame.cloth[2 * k] = [c.middle, c.half, c.pitch[0], c.pitch[1]].map(|x| x as f32);
            frame.cloth[2 * k + 1] = [c.width[0], c.width[1], c.shift[0], c.shift[1]].map(|x| x as f32);
            frame.thread[k][0] = c.filament as f32;
        }
        for (to, c) in frame.clip.iter_mut().zip(&s.clips) {
            *to = Pair { at: near(c.at, origin), normal: plain(c.normal), ..Default::default() };
        }
        for (to, x) in frame.lamp.iter_mut().zip(&s.lights) {
            *to = RawLight {
                at: near(x.at, origin),
                u: plain(x.u),
                v: plain(x.v),
                radiance: plain(x.radiance),
                fall: x.fall as f32,
                ..Default::default()
            };
        }
        gpu.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        let all = [
            &self.frame,
            &l.solids,
            &l.holes,
            &l.nodes,
            &l.matters,
            &l.table,
            &t.sum,
            &t.seen,
            &l.heights.on_card,
        ];
        let entries: Vec<_> = all
            .iter()
            .enumerate()
            .map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() })
            .collect();
        let bound = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.group,
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("samples"),
            timestamp_writes: times,
        });
        pass.set_bind_group(0, &bound, &[]);
        let side = 8 * t.lattice.0;
        if t.lattice.0 > 1 {
            pass.set_pipeline(names);
            pass.dispatch_workgroups(t.size[0].div_ceil(8), t.size[1].div_ceil(8), 1);
        }
        pass.set_pipeline(paint);
        pass.dispatch_workgroups(t.size[0].div_ceil(side), rows.div_ceil(side), 1);
        drop(pass);
        t.row += rows;
        let done = t.row >= t.size[1];
        if done {
            t.row = 0;
            t.samples += samples;
        }
        done
    }
    /// Mean of every pixel so far. Only the green variance is known.
    pub fn read(&self, gpu: &Gpu) -> Result<Image, String> {
        let t = self.canvas.as_ref().ok_or("nothing was drawn")?;
        let n = t.samples as f64;
        let raw = fetch(gpu, &t.sum)?;
        let mean: Vec<_> = raw.iter().map(|p| [0, 1, 2].map(|k| p[k] as f64 / n)).collect();
        let variance = raw
            .iter()
            .zip(&mean)
            .map(|(p, m)| [((p[3] as f64 / n - m[1] * m[1]).max(0.0)) / (n - 1.0).max(1.0); 3])
            .collect();
        Ok(Image { width: t.size[0] as usize, height: t.size[1] as usize, mean, variance })
    }
    pub fn seen(&self, gpu: &Gpu) -> Result<Vec<Option<Seen>>, String> {
        let t = self.canvas.as_ref().ok_or("nothing was drawn")?;
        let raw = fetch(gpu, &t.seen)?;
        let read = |p: &[f32; 4]| {
            let (id, cell) = (p[1].to_bits(), p[3].to_bits());
            Seen {
                distance: p[0],
                id: id & 0x3fff_ffff,
                cut: id >> 30 & 1 == 1,
                cell: (cell != u32::MAX).then_some([cell >> 16, cell & 0xffff]),
            }
        };
        Ok(raw.iter().map(|p| (p[0] > 0.0).then(|| read(p))).collect())
    }
    /// Draw a whole picture without a window.
    pub fn picture(&mut self, gpu: &Gpu, s: &Scene, shot: &Shot, samples: u32) -> Result<Image, String> {
        let origin = shot.camera.eye;
        self.load(gpu, s, origin);
        let old = self.canvas.take().filter(|c| c.size == shot.size);
        let mut canvas = old.unwrap_or_else(|| Canvas::new(gpu, shot.size));
        canvas.restart();
        while canvas.samples < samples {
            let n = (samples - canvas.samples).min(16);
            let mut e = gpu.device.create_command_encoder(&Default::default());
            self.add(gpu, &mut e, s, origin, shot, &mut canvas, n, u32::MAX - 8, None);
            gpu.queue.submit([e.finish()]);
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        }
        self.canvas = Some(canvas);
        self.read(gpu)
    }
}
