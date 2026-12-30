//! A picture that is always there: few samples and a filter while the eye moves, more and more samples at rest.
use crate::{
    Canvas, Gpu, Shot, Tracer,
    outline::Outline,
    tracer::Chosen,
    workshop::{Soon, Text, Workshop},
};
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
    p0: u32,
    right: [f32; 3],
    p1: u32,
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
/// What the graphics card's own clock says about one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lap {
    /// When it was handed to the card, in milliseconds of this program's clock.
    pub sent: f64,
    /// When the card began with it, in milliseconds of the card's clock. The two clocks started at different times.
    pub began: f64,
    /// Milliseconds from there until the card had finished it.
    pub work: f32,
    /// It showed an eye that moved.
    pub whole: bool,
}
/// Milliseconds of every frame, for someone who measures.
#[derive(Clone, Debug, Default)]
pub struct Frames {
    /// From handing it to the card until it was finished.
    pub done: Vec<f64>,
    /// What the card's own clock said about it. Fewer than frames if marks were missing or did not fit together.
    pub laps: Vec<Lap>,
    /// Frames handed over before this do not count.
    since: Option<std::time::Instant>,
}
impl Frames {
    fn counts(&self, begun: std::time::Instant) -> bool {
        self.since.is_none_or(|s| begun >= s)
    }
}
/// Marks on the graphics card's own clock: before the samples, after them, and at the end of the frame if
/// [`View::mark`] was used. Every frame has a place of its own, and its marks are fetched by a later frame, once the card
/// says that it is finished. Fetched by the frame itself they are, on some systems, still those of the frame before.
struct Clock {
    began: std::time::Instant,
    set: wgpu::QuerySet,
    on_card: wgpu::Buffer,
    places: Vec<Place>,
    period: f32,
}
/// Marks of one frame on their way from the card.
struct Place {
    back: wgpu::Buffer,
    /// What became of them: [`FREE`], [`DRAWING`], [`DRAWN`], [`FETCHED`] or [`READING`].
    state: Arc<AtomicU32>,
    /// There is a mark at the end of the frame.
    ended: std::sync::atomic::AtomicBool,
    of: Timed,
}
/// The frame that marks belong to.
#[derive(Clone, Copy, Default)]
struct Timed {
    begun: Option<std::time::Instant>,
    /// When it was handed to the card, in milliseconds of this program's clock.
    sent: f64,
    /// Millions of samples.
    work: f32,
    whole: bool,
    /// They were most of the frame's work. A few rows alone look dearer than they are.
    fair: bool,
    /// Millions of samples for the next pass, if this frame ended one at rest.
    later: Option<f32>,
}
/// Takes in what was measured now: quick to notice that it got slower, slow to believe that it got faster. At rest the
/// strips of a frame come from everywhere and some are dearer than others, so there only much slower counts as slower.
/// Otherwise the strips would look dearer than they are on the whole, and time would stay unused.
fn learn(known: &AtomicU32, now: f32, rests: bool) {
    let old = f32::from_bits(known.load(Relaxed));
    let slower = now > old * if rests { 1.5 } else { 1.0 };
    known.store((old + (now - old) * if slower { 0.5 } else { 0.2 }).to_bits(), Relaxed);
}
/// What one frame draws.
#[derive(Clone, Copy)]
struct Part {
    /// So many for each pixel of the next so many rows.
    samples: u32,
    rows: u32,
    /// Whole passes after them, if they were the rest of one.
    more: u32,
    /// Rows of the pass after that. They come after the filter, which counts on as many samples in every row.
    later: u32,
}
/// What a frame at rest draws of a picture with so many `rows`, if `left` of them are missing in the pass that was begun.
/// One `pass` takes so many milliseconds, `ask` is wanted for samples, and `most` is what there is for them in a frame
/// that goes on with a pass, and in one that ends it and filters.
fn split(rows: u32, left: u32, pass: f32, ask: f32, most: [f32; 2]) -> Part {
    let [plain, last] = most.map(|most| ((ask.min(most) / pass * rows as f32) as u32).max(8));
    let later = |rest: u32| (rest % rows).min(rows.saturating_sub(8));
    // Whole passes when they fit, a part of one otherwise. Where the end of a pass takes only some of the time, the rest
    // goes into the next ones.
    if last < left {
        Part { samples: 1, rows: plain.min(left - 8), more: 0, later: 0 }
    } else if left == rows {
        Part { samples: (last / rows).min(8), rows, more: 0, later: later(last) }
    } else {
        let rest = last - left;
        Part { samples: 1, rows: left, more: (rest / rows).min(7), later: later(rest) }
    }
}
const FREE: u32 = 0;
const DRAWING: u32 = 1;
const DRAWN: u32 = 2;
const FETCHED: u32 = 3;
const READING: u32 = 4;
/// Frames with the card, and those whose marks are on their way.
const PLACES: usize = 8;
/// Where the marks of each place are on the card, in bytes.
const APART: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;
impl Clock {
    fn new(gpu: &Gpu) -> Option<Self> {
        gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY).then(|| {
            let make = |size, usage| {
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("times"),
                    size,
                    usage,
                    mapped_at_creation: false,
                })
            };
            use wgpu::BufferUsages as U;
            let place = |_| Place {
                back: make(24, U::COPY_DST | U::MAP_READ),
                state: Arc::default(),
                ended: false.into(),
                of: Timed::default(),
            };
            Self {
                began: std::time::Instant::now(),
                set: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: None,
                    ty: wgpu::QueryType::Timestamp,
                    count: 3 * PLACES as u32,
                }),
                on_card: make(APART * PLACES as u64, U::QUERY_RESOLVE | U::COPY_SRC),
                places: (0..PLACES).map(place).collect(),
                period: gpu.queue.get_timestamp_period(),
            }
        })
    }
    /// Fetch the marks of all frames that are finished.
    fn fetch(&self, encoder: &mut wgpu::CommandEncoder) {
        for (i, p) in self.places.iter().enumerate().filter(|(_, p)| p.state.load(Relaxed) == DRAWN) {
            let (first, at) = (3 * i as u32, APART * i as u64);
            let marks = if p.ended.load(Relaxed) { 3 } else { 2 };
            encoder.resolve_query_set(&self.set, first..first + marks, &self.on_card, at);
            encoder.copy_buffer_to_buffer(&self.on_card, at, &p.back, 0, 8 * u64::from(marks));
            p.state.store(FETCHED, Relaxed);
        }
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
    /// The same for everything in one frame. Only counts at rest.
    pub most: f32,
    /// A whole pass now, or whatever part of one fits.
    pub whole: bool,
    /// For exports: from [`SETTLED`] samples on show their mean as it is.
    pub exact: bool,
}
pub struct View {
    pub tracer: Tracer,
    filter: [Soon<wgpu::ComputePipeline>; 7],
    filter_group: wgpu::BindGroupLayout,
    display: Soon<wgpu::RenderPipeline>,
    display_group: wgpu::BindGroupLayout,
    show: wgpu::Buffer,
    format: wgpu::TextureFormat,
    outline: Mutex<Outline>,
    /// Samples and rows that a frame at rest always takes, for comparing frames of equal work.
    pub held: Option<[u32; 2]>,
    /// One for an eye that moves and one for an eye at rest, and which of them is on the screen.
    pictures: [Option<Picture>; 2],
    shown: usize,
    /// Frames in motion so far.
    turn: u32,
    clock: Option<Clock>,
    timed: Option<usize>,
    /// The marks around its samples tell what a sample costs; see [`Timed`].
    fair: bool,
    /// Millions of samples after the filter, if there was one at rest.
    later: Option<f32>,
    /// Bits of the milliseconds a million samples took, as last measured: in motion and at rest.
    cost: [Arc<AtomicU32>; 2],
    /// The same for all that a frame at rest does after its samples: if it goes on with a pass, and if it ends one.
    tail: [Arc<AtomicU32>; 2],
    /// Milliseconds for samples that frames at rest could not take because they had to filter. The next ones take them.
    owed: f32,
    waiting: Arc<AtomicU32>,
    /// Frames that were finished since someone last looked, for [`View::laps`] and [`View::frames`].
    laps: Arc<Mutex<Vec<Lap>>>,
    log: Arc<Mutex<Option<Frames>>>,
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
const AGREE: usize = 6;

impl View {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        Self::over(gpu, format, &Workshop::new(|| ()), &[])
    }
    /// One whose programs are made in this workshop, with those for `scenes`. The first scene can be drawn first.
    pub fn over(gpu: &Gpu, format: wgpu::TextureFormat, shop: &Workshop, scenes: &[&Scene]) -> Self {
        let d = &gpu.device;
        let mut tracer = Tracer::over(gpu, shop.clone());
        scenes.iter().take(1).for_each(|s| tracer.programs(gpu, s));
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
        let text = Text::new("filter", include_str!("filter.wgsl"));
        let filter = ["carry", "gather", "begin", "smoothen", "renew", "news", "agree"].map(|name| {
            let (text, layout) = (text.clone(), layout(&filter_group));
            shop.program(gpu, format!("filter, {name}"), move |gpu| {
                Ok(gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: Some(&layout),
                    module: text.module(gpu)?,
                    entry_point: Some(name),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    cache: None,
                }))
            })
        });
        let (text, layout) = (Text::new("display", include_str!("display.wgsl")), layout(&display_group));
        let display = shop.program(gpu, "display", move |gpu| {
            let module = text.module(gpu)?;
            Ok(gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("display"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("paint"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            }))
        });
        let outline = Outline::new(gpu, format, shop);
        scenes.iter().skip(1).for_each(|s| tracer.programs(gpu, s));
        let show = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("show"),
            size: size_of::<Show>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            tracer,
            filter,
            filter_group,
            display,
            display_group,
            show,
            format,
            outline: Mutex::new(outline),
            held: None,
            pictures: [None, None],
            shown: 0,
            turn: 0,
            clock: Clock::new(gpu),
            timed: None,
            fair: true,
            later: None,
            cost: [12f32; 2].map(|x| Arc::new(AtomicU32::new(x.to_bits()))),
            tail: [0.5f32, 2.0].map(|x| Arc::new(AtomicU32::new(x.to_bits()))),
            owed: 0.0,
            waiting: Arc::default(),
            laps: Arc::default(),
            log: Arc::default(),
        }
    }
    /// Whether this scene can be drawn without waiting.
    pub fn ready(&self, s: &Scene) -> bool {
        self.filter.iter().all(Soon::ready) && self.display.ready() && self.tracer.ready(s)
    }
    /// Whether the line around a part of this scene can be drawn without waiting.
    pub fn outlines(&self, s: &Scene) -> bool {
        let outline = self.outline.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        outline.ready() && self.tracer.finds(s)
    }
    /// Milliseconds a million samples took, as last measured, in motion and at rest.
    pub fn cost(&self) -> [f32; 2] {
        [0, 1].map(|k| f32::from_bits(self.cost[k].load(Relaxed)))
    }
    /// How long every frame took since the last call. The first call starts the record. When a frame was finished is
    /// as exact as the device is polled often; the card's own clock does not depend on that.
    pub fn frames(&self) -> Frames {
        let new = Frames { since: Some(std::time::Instant::now()), ..Default::default() };
        let mut all =
            self.log.lock().map_or_else(|_| Frames::default(), |mut l| l.replace(new).unwrap_or_default());
        all.laps.sort_by(|a, b| a.sent.total_cmp(&b.sent));
        all
    }
    /// What the card's clock said about the frames finished since the last call. Empty if it has none.
    pub fn laps(&self) -> Vec<Lap> {
        let mut all = self.laps.lock().map_or_else(|_| vec![], |mut l| std::mem::take(&mut *l));
        // Those that came together came in the order of their places.
        all.sort_by(|a, b| a.sent.total_cmp(&b.sent));
        all
    }
    /// For the last pass of a frame: a mark at its end, if the frame is timed.
    pub fn mark(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (c, i) = (self.clock.as_ref()?, self.timed?);
        c.places[i].ended.store(true, Relaxed);
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &c.set,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(3 * i as u32 + 2),
        })
    }
    /// Milliseconds on this program's clock, as in [`Lap::sent`].
    pub fn now(&self) -> f64 {
        self.clock.as_ref().map_or(0.0, |c| c.began.elapsed().as_secs_f64() * 1e3)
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
        let Part { samples, rows, more, later } = if work.whole {
            // The names of the last frame are needed once more, and so is the light that was carried to it.
            std::mem::swap(&mut p.canvas.seen, &mut p.was);
            p.carried.swap(0, 1);
            p.canvas.restart();
            self.owed = 0.0;
            p.canvas.guess = true;
            p.canvas.lattice =
                if past.is_some() { (SIDE, TURNS[turn as usize % TURNS.len()]) } else { (1, [0; 2]) };
            self.turn = turn.wrapping_add(1);
            Part { samples: 1, rows: size[1], more: 0, later: 0 }
        } else if let Some([samples, rows]) = self.held {
            Part { samples, rows: rows.min(size[1]), more: 0, later: 0 }
        } else {
            let ask = work.budget + self.owed;
            let most = [0, 1].map(|k| work.most - f32::from_bits(self.tail[k].load(Relaxed)));
            let part = split(size[1], p.canvas.left(), cost * area, ask, most);
            let taken = cost * area * (part.samples * part.rows + part.more * size[1] + part.later) as f32
                / size[1] as f32;
            self.owed = if work.exact { 0.0 } else { (ask - taken).clamp(0.0, work.budget) };
            part
        };
        let marks = |set, first, last| wgpu::ComputePassTimestampWrites {
            query_set: set,
            beginning_of_pass_write_index: first,
            end_of_pass_write_index: last,
        };
        self.timed = None;
        if let Some(c) = &self.clock {
            c.fetch(encoder);
            self.timed = c.places.iter().position(|p| p.state.load(Relaxed) == FREE);
        }
        let before = p.canvas.samples;
        let times = self.clock.as_ref().zip(self.timed).map(|(c, i)| {
            c.places[i].ended.store(false, Relaxed);
            marks(&c.set, Some(3 * i as u32), Some(3 * i as u32 + 1))
        });
        // Every frame in motion throws its own dice, or the same specks would stay.
        let shot = &Shot { seed: if work.whole { shot.seed.wrapping_add(turn) } else { shot.seed }, ..*shot };
        let taken = area * samples as f32 * (p.canvas.band(rows) as f32 / size[1] as f32);
        self.fair = p.canvas.band(rows) >= later + more * size[1];
        self.later = None;
        let done = self.tracer.add(gpu, encoder, s, origin, shot, &mut p.canvas, samples, rows, times);
        if !done {
            return taken;
        }
        let more = if work.exact { 0 } else { more };
        if more > 0 {
            self.tracer.add(gpu, encoder, s, origin, shot, &mut p.canvas, more, size[1], None);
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
            pass.set_pipeline(self.filter[which].wait());
            pass.set_bind_group(0, &bound, &[]);
            // These look at one pixel of every block.
            let side = if which == NEWS || which == AGREE { 8 * raw.side.max(1) } else { 8 };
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
                let all = [&p.params[PASSES + 1], &p.canvas.sum, &p.canvas.seen, to, &p.carried[0], seen];
                run(encoder, NEWS, &raw, PASSES + 1, &all);
                let all =
                    [&p.params[PASSES + 1], &p.canvas.sum, &p.canvas.seen, to, &p.light[0], &p.carried[0]];
                run(encoder, AGREE, &raw, PASSES + 1, &all);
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
        let later = if work.exact || p.canvas.samples >= ENOUGH { 0 } else { later };
        if later >= 8 {
            self.tracer.add(gpu, encoder, s, origin, shot, &mut p.canvas, 1, later, None);
        }
        self.later = (!work.whole).then_some(area * (more * size[1] + later) as f32 / size[1] as f32);
        let outline = self.outline.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner);
        outline.follow(gpu, encoder, &self.tracer, (&p.canvas, p.camera));
        self.shown = k;
        taken
    }
    /// Time a frame that was just submitted, `begun` being the moment before that and `work` what [`View::trace`]
    /// returned. The moment after it would not do: handing over can take milliseconds, and the card does not wait.
    pub fn time(&mut self, gpu: &Gpu, begun: std::time::Instant, work: f32, whole: bool) {
        let waiting = self.waiting.clone();
        waiting.fetch_add(1, Relaxed);
        let log = self.log.clone();
        let timed = self.timed.take().zip(self.clock.as_mut()).map(|(i, c)| {
            let p = &mut c.places[i];
            p.of = Timed {
                begun: Some(begun),
                sent: begun.duration_since(c.began).as_secs_f64() * 1e3,
                work,
                whole,
                fair: self.fair,
                later: self.later,
            };
            p.state.store(DRAWING, Relaxed);
            p.state.clone()
        });
        gpu.queue.on_submitted_work_done(move || {
            waiting.fetch_sub(1, Relaxed);
            if let Ok(Some(log)) = log.lock().as_deref_mut()
                && log.counts(begun)
            {
                log.done.push(begun.elapsed().as_secs_f64() * 1e3);
            }
            if let Some(state) = timed {
                state.store(DRAWN, Relaxed);
            }
        });
        for i in 0..PLACES {
            self.receive(i);
        }
    }
    /// Read the marks of a place, if they were fetched.
    fn receive(&mut self, i: usize) {
        let Some(c) = &self.clock else { return };
        let Place { back, state, ended, of } = &c.places[i];
        if state.load(Relaxed) != FETCHED {
            return;
        }
        state.store(READING, Relaxed);
        let (from, state, ended, of) = (back.clone(), state.clone(), ended.load(Relaxed), *of);
        let (cost, tail, period) =
            (self.cost[!of.whole as usize].clone(), self.tail[of.later.is_some() as usize].clone(), c.period);
        let (laps, log) = (self.laps.clone(), self.log.clone());
        back.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            if r.is_ok() {
                if let Ok(view) = from.slice(..).get_mapped_range() {
                    let t: &[u64] = bytemuck::cast_slice(&view);
                    let now = t[1].saturating_sub(t[0]) as f32 * period * 1e-6 / of.work;
                    if of.fair && t[0] > 0 && now.is_finite() && now > 0.0 {
                        learn(&cost, now.min(400.0), !of.whole);
                    }
                    let ms = |ticks: u64| ticks as f64 * f64::from(period) * 1e-6;
                    let end = if ended { t[2] } else { t[1] };
                    if t[0] > 0 && t[1] > t[0] && end >= t[1] {
                        let work = ms(end - t[0]) as f32;
                        if !of.whole {
                            let more = of.later.unwrap_or(0.0) * f32::from_bits(cost.load(Relaxed));
                            learn(&tail, (ms(end - t[1]) as f32 - more).clamp(0.0, 400.0), false);
                        }
                        let lap = Lap { sent: of.sent, began: ms(t[0]), work, whole: of.whole };
                        // Someone who never looks must not fill the memory.
                        if let Ok(mut all) = laps.lock()
                            && all.len() < 64
                        {
                            all.push(lap);
                        }
                        if let Ok(Some(log)) = log.lock().as_deref_mut()
                            && of.begun.is_some_and(|b| log.counts(b))
                        {
                            log.laps.push(lap);
                        }
                    }
                }
                from.unmap();
            }
            state.store(FREE, Relaxed);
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
        pass.set_pipeline(self.display.wait());
        pass.set_bind_group(0, &bound, &[]);
        pass.draw(0..3, 0..1);
        let of = (o.selected != 0).then_some(Chosen { part: o.selected, copy: o.copy });
        let mut outline = self.outline.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        outline.draw(gpu, pass, &self.tracer, (&p.canvas, p.camera), of, (o.corner, o.out));
    }
    /// The last picture as a window of the overlay's size shows it, three bytes for every pixel. For tests; it waits.
    pub fn screen(&self, gpu: &Gpu, states: &States, o: &Overlay) -> Result<Vec<u8>, String> {
        let target = crate::texture(gpu, o.out.map(|x| x as u32), self.format);
        let to = target.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let colour = wgpu::RenderPassColorAttachment {
                view: &to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(colour)],
                ..Default::default()
            });
            self.draw(gpu, &mut pass, states, o);
        }
        gpu.queue.submit([encoder.finish()]);
        crate::pixels(gpu, &target)
    }
    /// The light on the screen, before the tone curve. For tests; it waits.
    pub fn light(&self, gpu: &Gpu) -> Result<(Vec<[f32; 4]>, [u32; 2]), String> {
        let p = self.pictures[self.shown].as_ref().ok_or("nothing was drawn")?;
        Ok((crate::tracer::fetch(gpu, &p.light[0])?, p.canvas.size))
    }
}
pub(crate) fn bind(gpu: &Gpu, layout: &wgpu::BindGroupLayout, all: &[&wgpu::Buffer]) -> wgpu::BindGroup {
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

#[cfg(test)]
mod tests {
    use super::{Part, split};

    #[test]
    fn frames_at_rest_use_their_time_and_no_more() {
        let (budget, most) = (6.4f32, 7.7f32);
        for rows in [600, 904, 1080, 1800, 2160] {
            for pass in [0.5, 3.0, 9.0, 20.0, 90.0, 400.0f32] {
                for tail in [1.5, 5.0f32] {
                    let (mut left, mut owed, mut sum) = (rows, 0f32, 0f32);
                    let said = format!("{rows} rows, {pass} ms, {tail} ms after them");
                    for _ in 0..2000 {
                        let ask = budget + owed;
                        let Part { samples, rows: now, more, later } =
                            split(rows, left, pass, ask, [most - 0.5, most - tail]);
                        // The tracer draws whole strips.
                        let now = now.next_multiple_of(8).min(left);
                        let later = later.next_multiple_of(8);
                        let ends = now == left;
                        assert!(samples >= 1 && (ends || (samples, more, later) == (1, 0, 0)), "{said}");
                        let took = pass * (samples * now + more * rows + later) as f32 / rows as f32;
                        let strip = 2.0 * 8.0 * pass / rows as f32;
                        assert!(took + if ends { tail } else { 0.5 } <= most + strip, "{said}: {took}");
                        owed = (ask - took).clamp(0.0, budget);
                        left = if ends { rows - later } else { left - now };
                        sum += took;
                    }
                    let mean = sum / 2000.0;
                    // As few frames for a pass as can hold it, and only the last of them filters.
                    let [plain, last] = [most - 0.5, most - tail];
                    let frames = 1.0 + ((pass - last) / plain).ceil();
                    let can = budget.min(if pass <= last { last } else { pass / frames });
                    // Eight passes in one frame are the most.
                    assert!(pass < 1.0 || mean > 0.95 * can, "{said}: {mean} of {can}");
                }
            }
        }
    }
}
