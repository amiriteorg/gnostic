//! A picture that is always there: few samples and a filter while the eye moves, more and more samples at rest.
use crate::{Canvas, Gpu, Shot, Tracer};
use bytemuck::{Pod, Zeroable};
use gnostic_reference::{Camera, Scene};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU32, Ordering::Relaxed},
};

/// Cells along one side of a page of states.
pub const PAGE: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Show {
    eye: [f32; 3],
    exposure: f32,
    into: [f32; 3],
    selected: u32,
    right: [f32; 3],
    cell: u32,
    up: [f32; 3],
    flags: u32,
    size: [f32; 2],
    out: [f32; 2],
    corner: [f32; 2],
    chip: [f32; 2],
    rings: [f32; 4],
    warm: [f32; 4],
    count: [u32; 2],
    row: u32,
    near: u32,
    volts: [f32; 4],
    word: f32,
    together: u32,
    fade: f32,
    /// Radiance of one electron in a pixel, 0 for light.
    electron: f32,
}
/// What is laid over the picture. None of it changes the light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlay {
    pub exposure: f32,
    /// Entity with an outline, 0 for none, and the copy of the cell it belongs to.
    pub selected: u32,
    pub copy: Option<[u32; 2]>,
    /// Colour by distance from the chip: the chip's place, outer radii in metres, and where each body stands on the
    /// scale from 0 to 1.
    pub heat: Option<([f64; 2], [f32; 4], [f32; 4])>,
    pub cells: Option<Cells>,
    /// For a picture made with electrons at rest: how many of them hit each pixel of the target. They come one by one,
    /// so the picture is grainy, as a real one is. 0 leaves that out.
    pub dose: f32,
    /// Radiance for each electron that comes out for one that goes in.
    pub gain: f32,
    /// Where on the target the picture goes, in pixels.
    pub corner: [f32; 2],
    pub out: [f32; 2],
}
/// Voltages of the array as shares of the supply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cells {
    pub count: [u32; 2],
    /// The open row, and in it: a cell that held a one, a cell that held a zero, their bit lines, and the word line.
    pub row: u32,
    pub volts: [f32; 4],
    pub word: f32,
    /// Finest level worth reading at this distance.
    pub near: u32,
    /// Share of the next coarser level in the picture, from 0 to 1.
    pub fade: f32,
    /// Cells are smaller than pixels.
    pub together: bool,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    size: [u32; 2],
    samples: u32,
    step: u32,
    together: u32,
    /// Whether the filter starts from a picture that was carried along.
    prior: u32,
    /// Side of the blocks in which one pixel is new, 0 if none is.
    side: u32,
    between: u32,
    /// Of the plane where the lens is sharp: one over its depth in the middle of the picture, and how that changes
    /// across and up. Then the pupil's radius times the pixels per radian, 0 without a lens.
    sharp: [f32; 4],
    /// Half the picture's width and height at depth 1.
    span: [f32; 4],
    into: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    /// The eye of the past, counted from the eye of now, and where it looked.
    old: [[f32; 4]; 4],
    new_one: [u32; 2],
    old_size: [u32; 2],
    old_samples: u32,
    most: f32,
    pad2: [u32; 2],
}
fn wide(v: [f64; 3]) -> [f32; 4] {
    [v[0] as f32, v[1] as f32, v[2] as f32, 0.0]
}
/// `sharp` and `span` of [`Params`].
fn blur(c: &Camera, wide: u32) -> ([f32; 4], [f32; 4]) {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [x, y] = [c.right, c.up].map(|v| dot(v, v).sqrt());
    let sharp = c.lens.map_or([0.0; 4], |l| {
        let far = dot([0, 1, 2].map(|k| l.at[k] - c.eye[k]), l.normal);
        let [m, r, u] = [c.into, c.right, c.up].map(|v| (dot(v, l.normal) / far) as f32);
        [m, r, u, (l.radius * wide as f64 / (2.0 * x)) as f32]
    });
    (sharp, [x as f32, y as f32, 0.0, 0.0])
}

/// One picture: its samples, and what the filter made of them.
struct Picture {
    canvas: Canvas,
    light: [wgpu::Buffer; 2],
    /// Light carried along from picture to picture, the newest first, and the names that the older one had.
    carried: [wgpu::Buffer; 2],
    was: wgpu::Buffer,
    /// Something was carried into the first, and the samples behind `light`.
    started: bool,
    behind: u32,
    params: Vec<wgpu::Buffer>,
    /// The eye the samples were taken with.
    camera: Camera,
    origin: [f64; 3],
}
impl Picture {
    fn new(gpu: &Gpu, size: [u32; 2], camera: Camera) -> Self {
        let make = |label, size, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let bytes = 16 * size[0] as u64 * size[1] as u64;
        let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        let light = [0, 1].map(|_| make("light", bytes, usage));
        let carried = [0, 1].map(|_| make("carried", bytes, usage));
        let was = make("was", bytes, usage);
        let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let params = (0..PASSES + 3).map(|_| make("params", size_of::<Params>() as u64, usage)).collect();
        let canvas = Canvas::new(gpu, size);
        Self { canvas, light, carried, was, started: false, behind: 0, params, camera, origin: [0.0; 3] }
    }
}
/// A picture whose light is carried on: its light and names, size, eye, and the samples behind it if all have the same.
struct Past {
    light: wgpu::Buffer,
    seen: wgpu::Buffer,
    size: [u32; 2],
    camera: Camera,
    samples: u32,
}
/// Two marks on the graphics card's own clock, read back a few frames later.
struct Clock {
    set: wgpu::QuerySet,
    on_card: wgpu::Buffer,
    /// Buffers to read from, and whether each is free.
    back: Vec<(wgpu::Buffer, Arc<AtomicU32>)>,
    period: f32,
}
impl Clock {
    fn new(gpu: &Gpu) -> Option<Self> {
        gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY).then(|| {
            let make = |usage| {
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("times"),
                    size: 16,
                    usage,
                    mapped_at_creation: false,
                })
            };
            use wgpu::BufferUsages as U;
            Self {
                set: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: None,
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
                on_card: make(U::QUERY_RESOLVE | U::COPY_SRC),
                back: (0..4).map(|_| (make(U::COPY_DST | U::MAP_READ), Arc::default())).collect(),
                period: gpu.queue.get_timestamp_period(),
            }
        })
    }
}
/// Colours of entities, the table of bricks and the pages of cell states.
pub struct States {
    marks: wgpu::Buffer,
    table: wgpu::Buffer,
    pages: wgpu::Buffer,
    pub capacity: usize,
}
impl States {
    pub fn new(gpu: &Gpu, entities: usize, bricks: usize, capacity: usize) -> Self {
        let make = |label, size: usize| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size.max(16) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let out = Self {
            marks: make("marks", 4 * (entities + 1)),
            table: make("table", 4 * bricks),
            pages: make("pages", PAGE * PAGE * capacity),
            capacity,
        };
        out.point(gpu, &vec![u32::MAX; bricks]);
        out
    }
    pub fn mark(&self, gpu: &Gpu, colours: &[u32]) {
        gpu.queue.write_buffer(&self.marks, 0, bytemuck::cast_slice(colours));
    }
    pub fn point(&self, gpu: &Gpu, table: &[u32]) {
        gpu.queue.write_buffer(&self.table, 0, bytemuck::cast_slice(table));
    }
    pub fn page(&self, gpu: &Gpu, at: usize, volts: &[u8]) {
        gpu.queue.write_buffer(&self.pages, (at * PAGE * PAGE) as u64, volts);
    }
}

/// What one frame may do.
#[derive(Clone, Copy, Debug)]
pub struct Work {
    /// Pixels of the picture. A new size or a new eye starts over.
    pub size: [u32; 2],
    /// Milliseconds of the graphics card for new samples.
    pub budget: f32,
    /// A whole pass now, or whatever part of one fits.
    pub whole: bool,
    /// For exports: from [`SETTLED`] samples on show their mean as it is.
    pub exact: bool,
}
pub struct View {
    pub tracer: Tracer,
    filter: [wgpu::ComputePipeline; 6],
    filter_group: wgpu::BindGroupLayout,
    display: wgpu::RenderPipeline,
    display_group: wgpu::BindGroupLayout,
    show: wgpu::Buffer,
    /// One for an eye that moves and one for an eye at rest, and which of them is on the screen.
    pictures: [Option<Picture>; 2],
    shown: usize,
    /// Frames in motion so far.
    turn: u32,
    clock: Option<Clock>,
    timed: Option<usize>,
    /// Bits of the milliseconds a million samples took, as last measured: in motion and at rest.
    cost: [Arc<AtomicU32>; 2],
    waiting: Arc<AtomicU32>,
    /// Milliseconds from handing a frame to the card until it was finished, if someone asked for them.
    log: Arc<Mutex<Option<Vec<f64>>>>,
}
/// More than this and the picture counts as finished.
pub const ENOUGH: u32 = 1024;
/// From here on an exported picture is the mean and nothing else.
pub const SETTLED: u32 = 384;
const PASSES: usize = 5;
/// The most samples a pixel remembers while the eye moves. More would be smoother, and lag behind the light.
const MEMORY: f32 = 14.0;
/// While the eye moves one pixel in a block of this side is lit in each frame.
const SIDE: u32 = 2;
/// The order in which they take turns.
const TURNS: [[u32; 2]; 4] = [[0, 0], [1, 1], [1, 0], [0, 1]];
/// Places in [`View::filter`].
const CARRY: usize = 0;
const GATHER: usize = 1;
const BEGIN: usize = 2;
const SMOOTHEN: usize = 3;
const RENEW: usize = 4;
const NEWS: usize = 5;

impl View {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let d = &gpu.device;
        let shader = |label, text: &'static str| {
            d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(text.into()),
            })
        };
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let read = wgpu::BufferBindingType::Storage { read_only: true };
        let write = wgpu::BufferBindingType::Storage { read_only: false };
        let uniform = wgpu::BufferBindingType::Uniform;
        let group = |stage, kinds: &[wgpu::BufferBindingType]| {
            let entries: Vec<_> = kinds.iter().enumerate().map(|(k, t)| entry(k as u32, stage, *t)).collect();
            d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
        };
        let filter_group = group(wgpu::ShaderStages::COMPUTE, &[uniform, read, read, read, write, read]);
        let display_group = group(wgpu::ShaderStages::FRAGMENT, &[uniform, read, read, read, read, read]);
        let layout = |g| {
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(g)],
                immediate_size: 0,
            })
        };
        let module = shader("filter", include_str!("filter.wgsl"));
        let filter = ["carry", "gather", "begin", "smoothen", "renew", "news"].map(|name| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&layout(&filter_group)),
                module: &module,
                entry_point: Some(name),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        });
        let module = shader("display", include_str!("display.wgsl"));
        let display = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("display"),
            layout: Some(&layout(&display_group)),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("paint"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let show = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("show"),
            size: size_of::<Show>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            tracer: Tracer::new(gpu),
            filter,
            filter_group,
            display,
            display_group,
            show,
            pictures: [None, None],
            shown: 0,
            turn: 0,
            clock: Clock::new(gpu),
            timed: None,
            cost: [12f32; 2].map(|x| Arc::new(AtomicU32::new(x.to_bits()))),
            waiting: Arc::default(),
            log: Arc::default(),
        }
    }
    /// Milliseconds a million samples took, as last measured, in motion and at rest.
    pub fn cost(&self) -> [f32; 2] {
        [0, 1].map(|k| f32::from_bits(self.cost[k].load(Relaxed)))
    }
    /// Milliseconds from handing each frame over until the card had finished it, since the last call. The first call
    /// starts the record. As exact as the device is polled often.
    pub fn frames(&self) -> Vec<f64> {
        self.log.lock().map_or_else(|_| vec![], |mut l| l.replace(vec![]).unwrap_or_default())
    }
    /// Frames handed to the graphics card and not finished yet.
    pub fn waiting(&self) -> u32 {
        self.waiting.load(Relaxed)
    }
    /// Samples behind every pixel on the screen, and how many pixels there are.
    pub fn progress(&self) -> (u32, [u32; 2]) {
        self.pictures[self.shown].as_ref().map_or((0, [0; 2]), |p| (p.canvas.samples, p.canvas.size))
    }
    /// What is no longer true of the picture at rest, for example because a lamp moved.
    pub fn restart(&mut self) {
        self.pictures.iter_mut().flatten().for_each(|p| p.canvas.restart());
    }
    /// Begin anew without anything of the last picture, as when light gives way to electrons.
    pub fn forget(&mut self) {
        self.restart();
        self.pictures.iter_mut().flatten().for_each(|p| (p.behind, p.started) = (0, false));
    }
    /// Take samples, and smooth what is still noise once a pass is done. `together`: cells are smaller than pixels,
    /// and this entity between them counts as part of them, 0 for none.
    /// Returns the samples taken, in millions, for [`View::time`].
    #[allow(clippy::too_many_arguments)]
    pub fn trace(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        s: &Scene,
        origin: [f64; 3],
        shot: &Shot,
        work: Work,
        together: Option<u32>,
    ) -> f32 {
        let k = !work.whole as usize;
        let size = work.size;
        // What the last frame knew: the picture on the screen, or the last one in motion.
        let past = match (&self.pictures, self.shown) {
            (&[_, Some(ref p)], 1) if p.behind > 0 => Some(Past {
                light: p.light[0].clone(),
                seen: p.canvas.seen.clone(),
                size: p.canvas.size,
                camera: p.camera,
                // Few samples of its own rest on the picture before it.
                samples: p.behind.max(MEMORY as u32),
            }),
            // The next frame in motion goes on from the samples themselves, a picture at rest from what was on the screen.
            (&[Some(ref p), _], 0) if p.behind > 0 => Some(Past {
                light: if work.whole { &p.carried[0] } else { &p.light[0] }.clone(),
                seen: p.canvas.seen.clone(),
                size: p.canvas.size,
                camera: p.camera,
                samples: if work.whole { 0 } else { MEMORY as u32 },
            }),
            _ => None,
        };
        if self.pictures[k].as_ref().is_none_or(|p| p.canvas.size != size) {
            self.pictures[k] = Some(Picture::new(gpu, size, shot.camera));
        }
        let cost = self.cost()[k];
        let turn = self.turn;
        let Some(p) = &mut self.pictures[k] else { return 0.0 };
        if p.camera != shot.camera {
            p.canvas.restart();
            p.camera = shot.camera;
        }
        p.origin = origin;
        if p.canvas.samples >= ENOUGH {
            return 0.0;
        }
        let area = size[0] as f32 * size[1] as f32 * 1e-6;
        let (samples, rows) = if work.whole {
            // The names of the last frame are needed once more, and so is the light that was carried to it.
            std::mem::swap(&mut p.canvas.seen, &mut p.was);
            p.carried.swap(0, 1);
            p.canvas.restart();
            p.canvas.guess = true;
            p.canvas.lattice =
                if past.is_some() { (SIDE, TURNS[turn as usize % TURNS.len()]) } else { (1, [0; 2]) };
            self.turn = turn.wrapping_add(1);
            (1, size[1])
        } else {
            let passes = work.budget / (cost * area);
            // Whole passes when they fit, a part of one otherwise.
            if passes >= 1.0 {
                ((passes as u32).min(8), size[1])
            } else {
                (1, ((passes * size[1] as f32) as u32).max(8))
            }
        };
        let marks = |set, first, last| wgpu::ComputePassTimestampWrites {
            query_set: set,
            beginning_of_pass_write_index: first,
            end_of_pass_write_index: last,
        };
        let free = self
            .clock
            .as_ref()
            .and_then(|c| c.back.iter().position(|b| b.1.load(Relaxed) == 0).map(|i| (i, &c.set)));
        self.timed = free.map(|f| f.0);
        let before = p.canvas.samples;
        let times = free.map(|f| marks(f.1, Some(0), Some(1)));
        // Every frame in motion throws its own dice, or the same specks would stay.
        let shot = &Shot { seed: if work.whole { shot.seed.wrapping_add(turn) } else { shot.seed }, ..*shot };
        let done = self.tracer.add(gpu, encoder, s, origin, shot, &mut p.canvas, samples, rows, times);
        if let (Some((i, set)), Some(c)) = (free, &self.clock) {
            encoder.resolve_query_set(set, 0..2, &c.on_card, 0);
            encoder.copy_buffer_to_buffer(&c.on_card, 0, &c.back[i].0, 0, 16);
        }
        let taken = area * samples as f32 * (rows.next_multiple_of(8).min(size[1]) as f32 / size[1] as f32);
        if !done {
            return taken;
        }
        let (sharp, span) = blur(&shot.camera, size[0]);
        let mut raw = Params {
            size,
            samples: p.canvas.samples,
            step: 0,
            together: together.is_some() as u32,
            prior: 0,
            side: if work.whole { p.canvas.lattice.0 } else { 0 },
            between: together.unwrap_or(0),
            sharp,
            span,
            into: wide(shot.camera.into),
            right: wide(shot.camera.right),
            up: wide(shot.camera.up),
            old: [[0.0; 4]; 4],
            new_one: p.canvas.lattice.1,
            old_size: [0; 2],
            old_samples: 0,
            most: MEMORY,
            pad2: [0; 2],
        };
        let group = &self.filter_group;
        let run = |encoder: &mut wgpu::CommandEncoder,
                   which: usize,
                   raw: &Params,
                   n: usize,
                   all: &[&wgpu::Buffer]| {
            gpu.queue.write_buffer(&p.params[n], 0, bytemuck::bytes_of(raw));
            let bound = bind(gpu, group, all);
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.filter[which]);
            pass.set_bind_group(0, &bound, &[]);
            // `news` looks at one pixel of every block.
            let side = if which == NEWS { 8 * raw.side.max(1) } else { 8 };
            pass.dispatch_workgroups(size[0].div_ceil(side), size[1].div_ceil(side), 1);
        };
        // At rest only the first pass takes something over: the picture that the eye came to rest with.
        let start = if work.whole {
            true
        } else if before == 0 {
            past.as_ref().is_some_and(|o| self.shown == 0 && o.camera == shot.camera)
        } else {
            false
        };
        if start {
            let (light, seen) = match &past {
                Some(o) => {
                    let eye = [0, 1, 2].map(|k| o.camera.eye[k] - shot.camera.eye[k]);
                    raw.old = [eye, o.camera.into, o.camera.right, o.camera.up].map(wide);
                    (raw.old_size, raw.old_samples) = (o.size, o.samples);
                    (&o.light, &o.seen)
                }
                None => (&p.carried[1], &p.was),
            };
            // In motion the new samples come in on the way from `light` to `carried`.
            let to = if work.whole { &p.light[1] } else { &p.carried[0] };
            let all = [&p.params[PASSES], &p.canvas.sum, &p.canvas.seen, light, to, seen];
            run(encoder, CARRY, &raw, PASSES, &all);
            if work.whole {
                let all = [&p.params[PASSES + 1], &p.canvas.sum, &p.canvas.seen, to, &p.light[0], seen];
                run(encoder, NEWS, &raw, PASSES + 1, &all);
                let all =
                    [&p.params[PASSES + 2], &p.canvas.sum, &p.canvas.seen, to, &p.carried[0], &p.light[0]];
                run(encoder, RENEW, &raw, PASSES + 2, &all);
            }
        }
        let started = start || (before > 0 && p.started);
        raw.prior = (started && !work.whole) as u32;
        let passes = if work.exact && before + samples >= SETTLED { 1 } else { PASSES };
        for n in 0..passes {
            // Wide steps first would smear small things, so they come last.
            raw.step = if n == 0 { 0 } else { 1 << (n - 1) };
            // The last pass must end in light 0.
            let (mut from, to) = (&p.light[(n + 1) % 2], &p.light[n % 2]);
            let which = match (n, work.whole) {
                (0, true) => GATHER,
                (0, false) => BEGIN,
                _ => SMOOTHEN,
            };
            if n == 0 {
                from = &p.carried[0];
            }
            let all = [&p.params[n], &p.canvas.sum, &p.canvas.seen, from, to, &p.was];
            run(encoder, which, &raw, n, &all);
        }
        (p.started, p.behind) = (started, p.canvas.samples);
        self.shown = k;
        taken
    }
    /// Time a frame that was just submitted, `work` being what [`View::trace`] returned.
    pub fn time(&mut self, gpu: &Gpu, work: f32, whole: bool) {
        let waiting = self.waiting.clone();
        waiting.fetch_add(1, Relaxed);
        let (log, begun) = (self.log.clone(), std::time::Instant::now());
        gpu.queue.on_submitted_work_done(move || {
            waiting.fetch_sub(1, Relaxed);
            if let Ok(Some(log)) = log.lock().as_deref_mut() {
                log.push(begun.elapsed().as_secs_f64() * 1e3);
            }
        });
        let (Some(c), Some(i)) = (&self.clock, self.timed.take()) else { return };
        let (buffer, busy) = &c.back[i];
        busy.store(1, Relaxed);
        let (cost, period, from, busy) =
            (self.cost[!whole as usize].clone(), c.period, buffer.clone(), busy.clone());

        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            if r.is_ok() {
                if let Ok(view) = from.slice(..).get_mapped_range() {
                    let t: &[u64] = bytemuck::cast_slice(&view);
                    let now = t[1].saturating_sub(t[0]) as f32 * period * 1e-6 / work;
                    if t[0] > 0 && now.is_finite() && now > 0.0 {
                        let old = f32::from_bits(cost.load(Relaxed));
                        // Quick to notice that it got slower, slow to believe that it got faster.
                        let share = if now > old { 0.5 } else { 0.2 };
                        cost.store((old + (now.min(400.0) - old) * share).to_bits(), Relaxed);
                    }
                }
                from.unmap();
            }
            busy.store(0, Relaxed);
        });
    }
    pub fn draw(&self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>, states: &States, o: &Overlay) {
        let Some(p) = &self.pictures[self.shown] else { return };
        let plain = |v: [f64; 3]| v.map(|x| x as f32);
        let mut show = Show {
            size: p.canvas.size.map(|x| x as f32),
            eye: [0, 1, 2].map(|k| (p.camera.eye[k] - p.origin[k]) as f32),
            into: plain(p.camera.into),
            right: plain(p.camera.right),
            up: plain(p.camera.up),
            exposure: o.exposure,
            selected: o.selected,
            cell: o.copy.map_or(u32::MAX, |[i, j]| i << 16 | j),
            out: o.out,
            corner: o.corner,
            electron: if o.dose > 0.0 { o.gain / o.dose } else { 0.0 },
            ..Default::default()
        };
        if let Some((chip, rings, warm)) = o.heat {
            show.flags |= 1;
            show.chip = [0, 1].map(|k| (chip[k] - p.origin[k]) as f32);
            (show.rings, show.warm) = (rings, warm);
        }
        if let Some(c) = o.cells {
            show.flags |= 2;
            (show.count, show.row, show.near) = (c.count, c.row, c.near);
            (show.volts, show.word, show.together, show.fade) = (c.volts, c.word, c.together as u32, c.fade);
        }
        gpu.queue.write_buffer(&self.show, 0, bytemuck::bytes_of(&show));
        let all = [&self.show, &p.light[0], &p.canvas.seen, &states.marks, &states.table, &states.pages];
        let bound = bind(gpu, &self.display_group, &all);
        pass.set_pipeline(&self.display);
        pass.set_bind_group(0, &bound, &[]);
        pass.draw(0..3, 0..1);
    }
    /// The light on the screen, before the tone curve. For tests; it waits.
    pub fn light(&self, gpu: &Gpu) -> Result<(Vec<[f32; 4]>, [u32; 2]), String> {
        let p = self.pictures[self.shown].as_ref().ok_or("nothing was drawn")?;
        Ok((crate::tracer::fetch(gpu, &p.light[0])?, p.canvas.size))
    }
}
fn bind(gpu: &Gpu, layout: &wgpu::BindGroupLayout, all: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<_> = all
        .iter()
        .enumerate()
        .map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() })
        .collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}

/// Sizes of the levels of a pyramid over `count` cells in pages: bricks across and down, and the first one's number.
pub fn levels(count: [u32; 2]) -> Vec<([u32; 2], usize)> {
    let mut first = 0;
    (0..8)
        .map(|l| {
            let bricks = count.map(|c| c.div_ceil(1 << l).div_ceil(PAGE as u32));
            let here = (bricks, first);
            first += (bricks[0] * bricks[1]) as usize;
            here
        })
        .collect()
}
