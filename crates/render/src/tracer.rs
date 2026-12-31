//! Runs the path tracer on the GPU and adds up its samples.
use crate::{
    Gpu,
    tree::{Raw, Trees},
    workshop::{Soon, Text, Workshop},
};
use bytemuck::{Pod, Zeroable};
use gnostic_reference::Relief;
use gnostic_reference::{
    Camera, Image, Kind, Lattice, Matter, Scene, Shadowing, Sight, Solid, matter::veiled,
};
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
    /// The eye that it was last drawn with.
    frame: Option<Frame>,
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
        Self { size, sum, seen, samples: 0, row: 0, lattice: (1, [0; 2]), guess: false, frame: None }
    }
    /// Forget the samples taken so far.
    pub fn restart(&mut self) {
        (self.samples, self.row) = (0, 0);
    }
    /// How many rows are drawn if there is time for `rows`: whole strips, up to the end of the pass.
    pub(crate) fn band(&self, rows: u32) -> u32 {
        rows.max(1).next_multiple_of(8).min(self.left())
    }
    /// Rows until every pixel has as many samples as the others.
    pub(crate) fn left(&self) -> u32 {
        self.size[1] - self.row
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
    roots: [u32; 3],
    /// Which of [`Tracer::trees`], the solids of a repeated group and where they are repeated, and where positions are
    /// counted from.
    which: usize,
    group: Vec<Solid>,
    lattices: Vec<Lattice>,
    origin: [f64; 3],
    /// Entities that are films, and how far one sees into them.
    films: ([u32; 2], f32),
}
/// One part that stands alone, for its outline.
#[derive(Clone)]
pub(crate) struct Alone {
    solids: wgpu::Buffer,
    nodes: wgpu::Buffer,
    root: u32,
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
    cells: bool,
}
impl Parts {
    fn of(s: &Scene) -> Self {
        // Electrons see into the cells wherever there are some, so no program comes later for the sake of them.
        let cells = s.beam.is_some() || s.lattices.iter().any(|l| l.parts[1] > 0);
        let mut out = Self { scan: s.beam.is_some(), cells, ..Self::default() };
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
    fn constants(self) -> [(&'static str, f64); 6] {
        let on = f64::from;
        [
            ("SCAN", on(self.scan)),
            ("GLASS", on(self.glass)),
            ("MEASURED", on(self.measured)),
            ("FILMED", on(self.film)),
            ("SHEETS", on(self.sheets)),
            ("CELLS", on(self.cells)),
        ]
    }
}
/// What is drawn with an outline: an entity, and the copy of the cell it belongs to. [`Chosen::ARRAY`] stands for the
/// whole array of cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Chosen {
    pub part: u32,
    pub copy: Option<[u32; 2]>,
}
impl Chosen {
    pub const ARRAY: u32 = u32::MAX;
}
pub struct Tracer {
    /// Names every pixel, and samples them, for the parts of the program that a scene needs. Made when first needed.
    pipelines: HashMap<Parts, [Soon<wgpu::ComputePipeline>; 2]>,
    /// Finds one part that stands alone.
    single: HashMap<Parts, Soon<wgpu::ComputePipeline>>,
    shop: Workshop,
    single_group: wgpu::BindGroupLayout,
    single_layout: wgpu::PipelineLayout,
    /// The trees of the scenes drawn last, in light and with electrons. Another origin leaves them as they are.
    trees: Vec<(Vec<Solid>, Trees)>,
    /// Counts the calls of [`Tracer::load`].
    pub(crate) loads: u32,
    shader: Arc<Text>,
    layout: wgpu::PipelineLayout,
    group: wgpu::BindGroupLayout,
    frame: wgpu::Buffer,
    loaded: Option<Loaded>,
    pub canvas: Option<Canvas>,
}

/// How many of a scene's solids are in its trees. The parts of repeated groups come after them.
fn in_trees(s: &Scene) -> usize {
    s.lattices.iter().map(|l| l.parts[0] as usize).min().unwrap_or(s.solids.len())
}
fn films(s: &Scene) -> ([u32; 2], f32) {
    let (mut ids, mut depth) = (vec![], 0f64);
    for x in &s.solids {
        if let Some(Matter::Film { deep, .. }) = s.matters.get(x.matter as usize) {
            depth = depth.max(*deep);
            if !ids.contains(&x.id) {
                ids.push(x.id);
            }
        }
    }
    ids.resize(2, 0);
    ([ids[0], ids[1]], depth as f32)
}
/// A step that visits all of `n` strips, each far from the ones before it.
fn apart(n: u32) -> u32 {
    let common = |mut a: u32, mut b: u32| {
        while b > 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    // The golden section leaves the most even gaps.
    let best = n * 55 / 89;
    (0..n).flat_map(|d| [best + d, best.saturating_sub(d)]).find(|k| common(*k, n) == 1).unwrap_or(1)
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
    raw(gpu, from).map(|b| bytemuck::pod_collect_to_vec(&b))
}
fn raw(gpu: &Gpu, from: &wgpu::Buffer) -> Result<Vec<u8>, String> {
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
    Ok(view.to_vec())
}

const SHADER: &str = include_str!("tracer.wgsl");
pub(crate) fn module(gpu: &Gpu, text: &str) -> wgpu::ShaderModule {
    gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("path tracer"),
        source: wgpu::ShaderSource::Wgsl(text.into()),
    })
}
pub(crate) fn layouts(gpu: &Gpu) -> (wgpu::PipelineLayout, wgpu::BindGroupLayout) {
    layout(gpu, &[1, 2, 3, 4, 5, 8], &[6, 7])
}
/// Bindings that the shader reads, and those that it writes.
fn layout(gpu: &Gpu, read: &[u32], write: &[u32]) -> (wgpu::PipelineLayout, wgpu::BindGroupLayout) {
    let d = &gpu.device;
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    };
    let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
    let mut entries = vec![entry(0, wgpu::BufferBindingType::Uniform)];
    entries.extend(read.iter().map(|k| entry(*k, storage(true))));
    entries.extend(write.iter().map(|k| entry(*k, storage(false))));
    let group =
        d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
    let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    });
    (layout, group)
}
pub(crate) fn pipeline(
    gpu: &Gpu,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    constants: &[(&str, f64)],
    name: &str,
) -> wgpu::ComputePipeline {
    gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(name),
        layout: Some(layout),
        module: shader,
        entry_point: Some(name),
        compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
        cache: None,
    })
}
fn storage(gpu: &Gpu, label: &str, bytes: &[u8]) -> wgpu::Buffer {
    // An empty list still needs a buffer.
    let contents = if bytes.is_empty() { &[0u8; 64][..] } else { bytes };
    gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    })
}
/// Faces are worked out in double precision, so that those near the origin stay exact.
fn raw_solid(x: &Solid, from: [f64; 3]) -> RawSolid {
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
}
pub(crate) fn bind(gpu: &Gpu, layout: &wgpu::BindGroupLayout, all: &[&wgpu::Buffer]) -> wgpu::BindGroup {
    let entries: Vec<_> = all
        .iter()
        .enumerate()
        .map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() })
        .collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}
/// `rows` rows of a picture in which one pixel of every block of `side` is lit, after `names` for all of them if this is
/// where the picture begins.
pub(crate) fn dispatch(
    encoder: &mut wgpu::CommandEncoder,
    (names, paint): (Option<&wgpu::ComputePipeline>, &wgpu::ComputePipeline),
    bound: &wgpu::BindGroup,
    size: [u32; 2],
    rows: u32,
    side: u32,
    times: Option<wgpu::ComputePassTimestampWrites<'_>>,
) {
    let mut pass = encoder
        .begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("samples"), timestamp_writes: times });
    pass.set_bind_group(0, bound, &[]);
    if let Some(names) = names {
        pass.set_pipeline(names);
        pass.dispatch_workgroups(size[0].div_ceil(8), rows.div_ceil(8), 1);
    }
    pass.set_pipeline(paint);
    pass.dispatch_workgroups(size[0].div_ceil(8 * side), rows.div_ceil(8 * side), 1);
}

impl Tracer {
    pub fn new(gpu: &Gpu) -> Self {
        Self::over(gpu, Workshop::new(|| ()))
    }
    /// One whose programs are made in this workshop.
    pub fn over(gpu: &Gpu, shop: Workshop) -> Self {
        let shader = Text::new("path tracer", SHADER);
        let (drawing, group) = layouts(gpu);
        let (single_layout, single_group) = layout(gpu, &[1, 2, 3, 4, 8], &[7, 9]);
        let frame = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        Self {
            pipelines: HashMap::new(),
            single: HashMap::new(),
            shop,
            single_group,
            single_layout,
            trees: vec![],
            loads: 0,
            shader,
            layout: drawing,
            group,
            frame,
            loaded: None,
            canvas: None,
        }
    }
    /// Have everything for this scene made that takes long, so that nothing waits for it later.
    pub fn prepare(&mut self, gpu: &Gpu, s: &Scene) {
        self.programs(gpu, s);
        self.tree(s);
    }
    /// Have the programs for this scene made.
    pub(crate) fn programs(&mut self, gpu: &Gpu, s: &Scene) {
        let parts = Parts::of(s);
        if self.pipelines.contains_key(&parts) {
            return;
        }
        let make = |layout: &wgpu::PipelineLayout, name: &'static str, what: &str| {
            let (text, layout) = (self.shader.clone(), layout.clone());
            let by = if parts.scan { "electrons" } else { "light" };
            self.shop.program(gpu, format!("{what}, {by}"), move |gpu| {
                Ok(pipeline(gpu, &layout, text.module(gpu)?, &parts.constants(), name))
            })
        };
        // The one that takes longest first.
        let paint = make(&self.layout, if parts.scan { "scan" } else { "paint" }, "picture");
        let names = make(&self.layout, "names", "names of the parts");
        let single = make(&self.single_layout, "single", "part by itself");
        self.pipelines.insert(parts, [names, paint]);
        self.single.insert(parts, single);
    }
    /// Until every program that was asked for is there. Who takes times calls this first.
    ///
    /// # Panics
    /// If one could not be made.
    pub fn finish(&self) {
        self.shop.finish().unwrap_or_else(|e| panic!("{e}"));
    }
    /// Whether this scene can be drawn without waiting.
    pub(crate) fn ready(&self, s: &Scene) -> bool {
        self.pipelines.get(&Parts::of(s)).is_some_and(|p| p.iter().all(Soon::ready))
    }
    /// Whether one of its parts can be found by itself without waiting.
    pub(crate) fn finds(&self, s: &Scene) -> bool {
        self.single.get(&Parts::of(s)).is_some_and(Soon::ready)
    }
    /// Which of the trees is this scene's.
    fn tree(&mut self, s: &Scene) -> usize {
        let own = &s.solids[..in_trees(s)];
        if let Some(k) = self.trees.iter().position(|t| t.0 == own) {
            return k;
        }
        if self.trees.len() > 1 {
            self.trees.remove(0);
        }
        self.trees.push((own.to_vec(), Trees::of(own)));
        self.trees.len() - 1
    }
    /// Hand over a scene, its positions counted from `origin`.
    pub fn load(&mut self, gpu: &Gpu, s: &Scene, origin: [f64; 3]) {
        self.prepare(gpu, s);
        self.pipelines[&Parts::of(s)].iter().for_each(|p| _ = p.wait());
        let (parts, which) = (in_trees(s), self.tree(s));
        let trees = &self.trees[which].1;
        let mut solids: Vec<_> =
            trees.solids.iter().map(|k| raw_solid(&s.solids[*k as usize], origin)).collect();
        let later = solids.len() as u32;
        // Counted from its cell, not from the origin.
        solids.extend(s.solids[parts..].iter().map(|x| raw_solid(x, [0.0, 0.0, origin[2]])));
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
            let first = later + l.parts[0] - parts as u32;
            holes.push([l.count[0], l.count[1], first, l.parts[1]].map(|x| x as f32));
            holes.push([base[0] as f32, base[1] as f32, 0.0, 0.0]);
            // The box of every part, counted like the parts themselves.
            for part in &s.solids[l.parts[0] as usize..][..l.parts[1] as usize] {
                let (low, high) = part.bounds();
                holes.push([low[0] as f32, low[1] as f32, (low[2] - origin[2]) as f32, 0.0]);
                holes.push([high[0] as f32, high[1] as f32, (high[2] - origin[2]) as f32, 0.0]);
            }
            for (x, own) in solids.iter_mut().zip(&trees.solids) {
                let own = &s.solids[*own as usize];
                if own.kind == Kind::Lattice && own.holes[0] as usize == k {
                    x.holes = [place, 0];
                }
            }
        }
        let nodes: Vec<Raw> = trees.nodes.iter().map(|n| Raw::of(n, origin)).collect();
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
                Matter::Film { absorb, index, rough, deep, own } => RawMatter {
                    kind: 5,
                    a: plain(*absorb),
                    b: plain(*own),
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
        let buffer = |label, bytes: &[u8]| storage(gpu, label, bytes);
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
                words.extend(s.relief.iter().flat_map(|r| &r.around));
                words.resize(words.len().next_multiple_of(2), 0);
                Heights { of: s.relief.clone(), on_card: buffer("heights", bytemuck::cast_slice(&words)) }
            }
        };
        self.loads += 1;
        self.loaded = Some(Loaded {
            heights,
            solids: buffer("solids", bytemuck::cast_slice(&solids)),
            holes: buffer("holes", bytemuck::cast_slice(&holes)),
            nodes: buffer("nodes", bytemuck::cast_slice(&nodes)),
            matters: buffer("matters", bytemuck::cast_slice(&matters)),
            table: buffer("table", bytemuck::cast_slice(&table)),
            size,
            parts: Parts::of(s),
            roots: trees.roots,
            which,
            group: s.solids[parts..].to_vec(),
            lattices: s.lattices.clone(),
            origin,
            films: films(s),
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
        let Some(pipelines) = self.pipelines.get(&l.parts) else { return false };
        let rows = t.band(rows);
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
            roots: [l.roots[0], l.roots[1], l.roots[2], apart(t.size[1].div_ceil(8))],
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
            frame.film_there = if r.around.is_empty() { 1 } else { 2 };
            frame.film = [r.pitch as f32, (r.base - origin[2]) as f32, r.step as f32, r.steep as f32];
            frame.scan[1] = r.bent as f32;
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
        // In the encoder and not in the queue, since one frame can hold the end of a pass and the start of the next.
        let now = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame"),
            contents: bytemuck::bytes_of(&frame),
            usage: wgpu::BufferUsages::COPY_SRC,
        });
        encoder.copy_buffer_to_buffer(&now, 0, &self.frame, 0, now.size());
        t.frame = Some(frame);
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
        let bound = bind(gpu, &self.group, &all);
        let [names, paint] = pipelines.each_ref().map(Soon::wait);
        let names = (t.samples == 0).then_some(names);
        dispatch(encoder, (names, paint), &bound, t.size, rows, t.lattice.0, times);
        t.row += rows;
        let done = t.row >= t.size[1];
        if done {
            t.row = 0;
            t.samples += samples;
        }
        done
    }
    /// Entities that are films, and how far one sees into them.
    pub(crate) fn films(&self) -> ([u32; 2], f32) {
        self.loaded.as_ref().map_or(([0; 2], 0.0), |l| l.films)
    }
    /// For every pixel of `like`, where its ray meets one part that stands alone. `to` gets two words for each: how far
    /// away that is, 0 for a miss and below zero for a face that looks down, and the normal.
    /// With the part's name the picture's own names are used, which must be there by then.
    /// False if the picture is older than the scene that is loaded.
    pub(crate) fn single(
        &self,
        gpu: &Gpu,
        pass: &mut wgpu::ComputePass<'_>,
        (own, name): (&Alone, Option<Chosen>),
        like: &Canvas,
        to: &wgpu::Buffer,
    ) -> bool {
        let (Some(l), Some(frame)) = (&self.loaded, like.frame) else { return false };
        let Some(program) = self.single.get(&l.parts) else { return false };
        if frame.origin != plain(l.origin) {
            return false;
        }
        let samples = name.filter(|n| n.copy.is_none() && n.part != Chosen::ARRAY).map_or(0, |n| n.part);
        let frame = Frame { roots: [own.root; 4], samples, ..frame };
        let frame = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame"),
            contents: bytemuck::bytes_of(&frame),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let all = [
            (0, &frame),
            (1, &own.solids),
            (2, &l.holes),
            (3, &own.nodes),
            (4, &l.matters),
            (7, &like.seen),
            (8, &l.heights.on_card),
            (9, to),
        ];
        let bound = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.single_group,
            entries: &all
                .map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }),
        });
        pass.set_pipeline(program.wait());
        pass.set_bind_group(0, &bound, &[]);
        pass.dispatch_workgroups(like.size[0].div_ceil(8), like.size[1].div_ceil(8), 1);
        true
    }
    /// None before a scene is loaded.
    pub(crate) fn alone(&self, gpu: &Gpu, of: Chosen) -> Option<Alone> {
        let l = self.loaded.as_ref()?;
        let all = &self.trees[l.which].0;
        let plain = |s: &Solid| Solid { kind: Kind::Box, holes: [0; 2], id: of.part, ..*s };
        let frames = || all.iter().filter(|s| s.kind == Kind::Lattice);
        let place = |g: &Lattice, [i, j]: [u32; 2]| {
            [g.low[0] + f64::from(i) * g.pitch[0], g.low[1] + f64::from(j) * g.pitch[1]]
        };
        let own: Vec<Solid> = match of {
            Chosen { part: Chosen::ARRAY, .. } => frames().map(plain).collect(),
            Chosen { part, copy: Some(cell) } => {
                let from = |g: &Lattice, s: &Solid| {
                    let at = place(g, cell);
                    Solid { centre: [s.centre[0] + at[0], s.centre[1] + at[1], s.centre[2]], ..*s }
                };
                let groups = || frames().filter_map(|s| Some((s, l.lattices.get(s.holes[0] as usize)?)));
                let parts = l.group.iter().filter(|s| s.id == part);
                let own: Vec<_> =
                    groups().flat_map(|(_, g)| parts.clone().map(move |s| from(g, s))).collect();
                if !own.is_empty() {
                    own
                } else {
                    // Light shows no parts of a cell, only the place that it takes.
                    let cell = |(s, g): (&Solid, &Lattice)| {
                        let (at, half) = (place(g, cell), g.pitch.map(|p| 0.5 * p));
                        let centre = [at[0] + half[0], at[1] + half[1], s.centre[2]];
                        Solid { centre, half: [half[0], half[1], s.half[2]], ..plain(s) }
                    };
                    groups().map(cell).collect()
                }
            }
            Chosen { part, .. } => {
                all.iter().filter(|s| s.id == part && s.sight != Sight::Bounced).copied().collect()
            }
        };
        let trees = Trees::of(&own);
        let solids: Vec<_> = trees.solids.iter().map(|k| raw_solid(&own[*k as usize], l.origin)).collect();
        let nodes: Vec<_> = trees.nodes.iter().map(|n| Raw::of(n, l.origin)).collect();
        Some(Alone {
            solids: storage(gpu, "solids alone", bytemuck::cast_slice(&solids)),
            nodes: storage(gpu, "nodes alone", bytemuck::cast_slice(&nodes)),
            root: trees.roots[Sight::Eye as usize],
        })
    }
    /// The program and the scene just as they are on the card, to be timed against another version.
    pub fn tape(&self, gpu: &Gpu, name: &str) -> Result<crate::Tape, String> {
        let l = self.loaded.as_ref().ok_or("nothing was loaded")?;
        let all = [&l.solids, &l.holes, &l.nodes, &l.matters, &l.table, &l.heights.on_card];
        let buffers = all.iter().map(|b| raw(gpu, b)).collect::<Result<_, _>>()?;
        Ok(crate::Tape::new(name, SHADER, &l.parts.constants(), buffers))
    }
    pub(crate) fn eye(&self, gpu: &Gpu) -> Result<Vec<u8>, String> {
        raw(gpu, &self.frame)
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

#[cfg(test)]
mod tests {
    use super::apart;
    use std::collections::HashMap;
    use wgpu::naga::{Block, Function, Handle, Statement, front::wgsl};

    fn calls(block: &Block, to: &mut Vec<Handle<Function>>) {
        for s in block.iter() {
            match s {
                Statement::Block(b) => calls(b, to),
                Statement::If { accept, reject, .. } => {
                    [accept, reject].into_iter().for_each(|b| calls(b, to))
                }
                Statement::Switch { cases, .. } => cases.iter().for_each(|c| calls(&c.body, to)),
                Statement::Loop { body, continuing, .. } => {
                    [body, continuing].into_iter().for_each(|b| calls(b, to));
                }
                Statement::Call { function, .. } => to.push(*function),
                _ => {}
            }
        }
    }
    /// Drivers put a copy of a function wherever it is called, and in all copies of the caller. The time they need grows
    /// with that: with 6 copies of the search and 28 of a shape's height, light took 83 s on one graphics card.
    #[test]
    fn programs_hold_few_copies() {
        let m =
            wgsl::parse_str(super::SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(super::SHADER)));
        let of = |entry: &str| {
            let mut copies: HashMap<_, usize> = HashMap::new();
            let mut todo = vec![];
            let e = m.entry_points.iter().find(|e| e.name == entry).expect(entry);
            calls(&e.function.body, &mut todo);
            while let Some(f) = todo.pop() {
                *copies.entry(m.functions[f].name.clone().unwrap_or_default()).or_default() += 1;
                calls(&m.functions[f].body, &mut todo);
            }
            ["trace", "walk", "gap", "finish"].map(|f| copies.get(f).copied().unwrap_or(0))
        };
        assert_eq!(of("names"), [1, 1, 2, 0]);
        assert_eq!(of("single"), [1, 1, 2, 0]);
        assert_eq!(of("paint"), [2, 1, 2, 1], "along the path, and to all the rest");
        assert_eq!(of("scan"), [1, 1, 2, 0]);
    }
    #[test]
    fn bands_draw_every_strip_once_and_come_from_everywhere() {
        for n in 1..=600 {
            let mut all: Vec<u32> = (0..n).map(|k| k * apart(n) % n).collect();
            if n >= 64 {
                let mut some = all[..8].to_vec();
                some.sort_unstable();
                some.push(n);
                assert!(some[0] == 0 && some.windows(2).all(|w| w[1] - w[0] <= n / 4), "{n}: {some:?}");
            }
            all.sort_unstable();
            assert!(all.into_iter().eq(0..n), "{n}");
        }
    }
    /// The names and the samples of a frame have to be those of the same rows.
    #[test]
    fn every_program_takes_its_rows_in_the_same_order() {
        let uses = |what| super::SHADER.matches(what).count();
        assert_eq!((uses("frame.start"), uses("next_row(here.y)")), (1, 2));
    }
}
