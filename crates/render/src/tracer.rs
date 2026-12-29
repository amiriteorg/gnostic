//! Runs the path tracer on the GPU and adds up its samples.
use crate::Gpu;
use bytemuck::{Pod, Zeroable};
use gnostic_reference::{Camera, Image, Kind, Matter, Scene, Shadowing, Solid};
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
    pad: [u32; 3],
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
    pad: f32,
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
    p0: f32,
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
    clip: [Pair; 4],
    lamp: [RawLight; 4],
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
        Self { size, sum: make("samples"), seen: make("seen"), samples: 0, row: 0 }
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
    size: [u32; 4],
}
pub struct Tracer {
    pipeline: wgpu::ComputePipeline,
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
        let group =
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&group)],
            immediate_size: 0,
        });
        let pipeline = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("path tracer"),
            layout: Some(&layout),
            module: &shader,
            entry_point: Some("paint"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let frame = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline, group, frame, loaded: None, canvas: None }
    }
    /// Hand over a scene, its positions counted from `origin`.
    pub fn load(&mut self, gpu: &Gpu, s: &Scene, origin: [f64; 3]) {
        // Faces are worked out in double precision, so that those near the origin stay exact.
        let raw = |x: &Solid, from: [f64; 3]| {
            let upright = x.kind == Kind::Lattice || x.kind == Kind::Box && x.turn == 0.0;
            let low = [0, 1, 2].map(|k| x.centre[k] - from[k] - x.half[k]);
            let high = [0, 1, 2].map(|k| x.centre[k] - from[k] + x.half[k]);
            let (a, b) = if upright {
                (low, high)
            } else {
                ([x.centre[0] - from[0], x.centre[1] - from[1], low[2]], [x.half[0], x.half[1], high[2]])
            };
            RawSolid {
                a: plain(a),
                kind: if upright && x.kind == Kind::Box { 5 } else { x.kind as u32 },
                b: plain(b),
                matter: x.matter,
                turn: [x.turn.sin() as f32, x.turn.cos() as f32],
                holes: x.holes,
                id: x.id,
                pad: [0; 3],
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
        let matters: Vec<RawMatter> = s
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
                Matter::Coated { colour, index, rough } => RawMatter {
                    kind: 3,
                    a: plain(*colour),
                    index: *index as f32,
                    rough: *rough as f32,
                    kept: gnostic_reference::matter::kept_inside(*index) as f32,
                    ..Default::default()
                },
                Matter::Measured { table: t, rough } => {
                    size = [t.size[0] as u32, t.size[1] as u32, t.size[2] as u32, 1];
                    table = t.values.iter().flatten().copied().collect();
                    RawMatter { kind: 4, rough: rough[0] as f32, deep: rough[1] as f32, ..Default::default() }
                }
                Matter::Mask { tint, index, rough, deep } => RawMatter {
                    kind: 5,
                    a: plain(*tint),
                    index: *index as f32,
                    rough: *rough as f32,
                    deep: *deep as f32,
                    kept: gnostic_reference::matter::kept_inside(*index) as f32,
                    ..Default::default()
                },
            })
            .collect();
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
        self.loaded = Some(Loaded {
            solids: buffer("solids", bytemuck::cast_slice(&solids)),
            holes: buffer("holes", bytemuck::cast_slice(&holes)),
            nodes: buffer("nodes", bytemuck::cast_slice(&nodes)),
            matters: buffer("matters", bytemuck::cast_slice(&matters)),
            table: buffer("table", bytemuck::cast_slice(&table)),
            size,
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
            curtain: s.curtain.map_or([0.0; 4], |c| [c[0] as f32, c[1] as f32, c[2] as f32, 1.0]),
            clip: Default::default(),
            lamp: Default::default(),
        };
        for (to, c) in frame.clip.iter_mut().zip(&s.clips) {
            *to = Pair { at: near(c.at, origin), normal: plain(c.normal), ..Default::default() };
        }
        for (to, x) in frame.lamp.iter_mut().zip(&s.lights) {
            *to = RawLight {
                at: near(x.at, origin),
                u: plain(x.u),
                v: plain(x.v),
                radiance: plain(x.radiance),
                ..Default::default()
            };
        }
        gpu.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        let all = [&self.frame, &l.solids, &l.holes, &l.nodes, &l.matters, &l.table, &t.sum, &t.seen];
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bound, &[]);
        pass.dispatch_workgroups(t.size[0].div_ceil(8), rows.div_ceil(8), 1);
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
