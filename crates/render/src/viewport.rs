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
    pad: u32,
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
    pad: [u32; 3],
}

/// One picture: its samples, and what the filter made of them.
struct Picture {
    canvas: Canvas,
    light: [wgpu::Buffer; 2],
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
        let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let params = (0..PASSES).map(|_| make("params", size_of::<Params>() as u64, usage)).collect();
        Self { canvas: Canvas::new(gpu, size), light, params, camera, origin: [0.0; 3] }
    }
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
}
pub struct View {
    pub tracer: Tracer,
    filter: [wgpu::ComputePipeline; 2],
    filter_group: wgpu::BindGroupLayout,
    display: wgpu::RenderPipeline,
    display_group: wgpu::BindGroupLayout,
    show: wgpu::Buffer,
    /// One for an eye that moves and one for an eye at rest, and which of them is on the screen.
    pictures: [Option<Picture>; 2],
    shown: usize,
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
/// From here on the mean is shown as it is.
pub const SETTLED: u32 = 384;
const PASSES: usize = 5;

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
        let filter_group = group(wgpu::ShaderStages::COMPUTE, &[uniform, read, read, read, write]);
        let display_group = group(wgpu::ShaderStages::FRAGMENT, &[uniform, read, read, read, read, read]);
        let layout = |g| {
            d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(g)],
                immediate_size: 0,
            })
        };
        let module = shader("filter", include_str!("filter.wgsl"));
        let filter = ["begin", "smoothen"].map(|name| {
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
    /// Take samples, and smooth what is still noise once a pass is done. `together`: cells are smaller than pixels.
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
        together: bool,
    ) -> f32 {
        let k = !work.whole as usize;
        let size = work.size;
        if self.pictures[k].as_ref().is_none_or(|p| p.canvas.size != size) {
            self.pictures[k] = Some(Picture::new(gpu, size, shot.camera));
        }
        let cost = self.cost()[k];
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
            (((work.budget / (cost * area)) as u32).clamp(1, 4), size[1])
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
        let done = self.tracer.add(gpu, encoder, s, origin, shot, &mut p.canvas, samples, rows, times);
        if let (Some((i, set)), Some(c)) = (free, &self.clock) {
            encoder.resolve_query_set(set, 0..2, &c.on_card, 0);
            encoder.copy_buffer_to_buffer(&c.on_card, 0, &c.back[i].0, 0, 16);
        }
        let taken = area * samples as f32 * (rows.next_multiple_of(8).min(size[1]) as f32 / size[1] as f32);
        if !done {
            return taken;
        }
        self.shown = k;
        let passes = if before + samples >= SETTLED { 1 } else { PASSES };
        for n in 0..passes {
            // Wide steps first would smear small things, so they come last.
            let step = if n == 0 { 0 } else { 1 << (n - 1) };
            let samples = p.canvas.samples;
            let raw = Params { size, samples, step, together: together as u32, pad: [0; 3] };
            gpu.queue.write_buffer(&p.params[n], 0, bytemuck::bytes_of(&raw));
            // The last pass must end in light 0.
            let (from, to) = (&p.light[(n + 1) % 2], &p.light[n % 2]);
            let all = [&p.params[n], &p.canvas.sum, &p.canvas.seen, from, to];
            let bound = bind(gpu, &self.filter_group, &all);
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.filter[(n > 0) as usize]);
            pass.set_bind_group(0, &bound, &[]);
            pass.dispatch_workgroups(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        }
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
