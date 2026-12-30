//! The line around the selected part: where that part ends, or bends away below something else, and not around things
//! that merely lie on it. It is worked out once for a picture and drawn over it.
use crate::{
    Canvas, Gpu,
    tracer::{Alone, Chosen, Tracer},
    viewport::bind,
    workshop::{Soon, Text, Workshop},
};
use bytemuck::{Pod, Zeroable};
use gnostic_reference::Camera;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Show {
    into: [f32; 3],
    /// How far one sees into a film.
    deep: f32,
    right: [f32; 3],
    p0: u32,
    up: [f32; 3],
    p1: u32,
    size: [f32; 2],
    out: [f32; 2],
    corner: [f32; 2],
    /// Entities that are films.
    films: [u32; 2],
}
/// The part by itself, and how each pixel of one picture sees it.
struct Last {
    of: Chosen,
    alone: Alone,
    /// The scene that it was taken from.
    load: u32,
    size: [u32; 2],
    camera: Camera,
    /// It belongs to a picture from before the last load, for want of a newer one.
    stale: bool,
    /// Its commands wait in the frame that is being put together.
    ahead: bool,
    rays: wgpu::Buffer,
    edges: wgpu::Buffer,
    /// The tiles of the picture that the line runs through, and how many those are, as a draw call.
    tiles: wgpu::Buffer,
    draw: wgpu::Buffer,
}
pub(crate) struct Outline {
    edge: Soon<wgpu::ComputePipeline>,
    line: Soon<wgpu::RenderPipeline>,
    show: wgpu::Buffer,
    /// Something was selected in the last frame.
    wanted: bool,
    last: Option<Last>,
}
/// Pixels of a tile on each side, as in the shader.
const TILE: u32 = 8;

impl Outline {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, shop: &Workshop) -> Self {
        let d = &gpu.device;
        let text = Text::new("outline", include_str!("outline.wgsl"));
        let of = text.clone();
        let edge = shop.program(gpu, "edges of a part", move |gpu| {
            Ok(gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("edge"),
                layout: None,
                module: of.module(gpu)?,
                entry_point: Some("edge"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    // The shader sets what it reads. Setting all of it to zero for every tile took longer than the
                    // search.
                    zero_initialize_workgroup_memory: false,
                    ..Default::default()
                },
                cache: None,
            }))
        });
        let line = shop.program(gpu, "line around a part", move |gpu| {
            let module = text.module(gpu)?;
            Ok(gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("outline"),
                layout: None,
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("tile"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("outline"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        ..format.into()
                    })],
                }),
                multiview_mask: None,
                cache: None,
            }))
        });
        let show = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("show"),
            size: size_of::<Show>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { edge, line, show, wanted: false, last: None }
    }
    /// Whether it can be drawn without waiting.
    pub fn ready(&self) -> bool {
        self.edge.ready() && self.line.ready()
    }
    /// While the eye moves, the line is found along with the samples: a frame of its own for it on the card would take
    /// longer than the work. `picture` is the one that will be shown.
    pub fn follow(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        tracer: &Tracer,
        picture: (&Canvas, Camera),
    ) {
        if let Some(of) = self.last.as_ref().filter(|_| self.wanted).map(|x| x.of)
            && !self.fits(tracer, picture, of)
        {
            self.find(gpu, encoder, tracer, picture, of, true);
        }
    }
    /// The line of the last picture around `of`, in a window of `out` pixels.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        pass: &mut wgpu::RenderPass<'_>,
        tracer: &Tracer,
        picture: (&Canvas, Camera),
        of: Option<Chosen>,
        (corner, out): ([f32; 2], [f32; 2]),
    ) {
        self.wanted = of.is_some();
        let Some(of) = of else { return };
        let ((films, deep), camera) = (tracer.films(), picture.1);
        let [into, right, up] = [camera.into, camera.right, camera.up].map(|v| v.map(|x| x as f32));
        let size = picture.0.size.map(|x| x as f32);
        let show = Show { into, deep, right, up, size, out, corner, films, ..Default::default() };
        gpu.queue.write_buffer(&self.show, 0, bytemuck::bytes_of(&show));
        if !self.fits(tracer, picture, of) {
            // What this frame already does with the old buffers would come after what is sent now.
            self.last = self.last.take().filter(|x| !x.ahead);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.find(gpu, &mut encoder, tracer, picture, of, false);
            gpu.queue.submit([encoder.finish()]);
        }
        let Some(x) = &mut self.last else { return };
        x.ahead = false;
        let line = self.line.wait();
        pass.set_pipeline(line);
        let all = [&self.show, &picture.0.seen, &x.edges, &x.tiles, &x.rays];
        pass.set_bind_group(0, &bind(gpu, &line.get_bind_group_layout(0), &all), &[]);
        pass.draw_indirect(&x.draw, 0);
    }
    fn fits(&self, tracer: &Tracer, (canvas, camera): (&Canvas, Camera), of: Chosen) -> bool {
        let same =
            |x: &Last| x.of == of && x.size == canvas.size && x.camera == camera && x.load == tracer.loads;
        self.last.as_ref().is_some_and(|x| same(x) && !x.stale)
    }
    /// `named`: the picture's names are written before this runs. What is sent on its own runs before the frame.
    #[allow(clippy::too_many_arguments)]
    fn find(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        tracer: &Tracer,
        (canvas, camera): (&Canvas, Camera),
        of: Chosen,
        named: bool,
    ) {
        let (size, load) = (canvas.size, tracer.loads);
        let blocks = size.map(|n| n.div_ceil(TILE));
        let old = self.last.take();
        let (old, alone) = match old {
            Some(x) if x.of == of && x.load == load => {
                let alone = x.alone.clone();
                (Some(x), Some(alone))
            }
            old => (old, tracer.alone(gpu, of)),
        };
        let Some(alone) = alone else { return };
        let mut x = match old.filter(|x| x.size == size) {
            Some(x) => Last { of, alone, load, camera, ..x },
            None => {
                let buffer = |bytes: u32, usage| {
                    gpu.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("outline"),
                        size: u64::from(bytes),
                        usage: wgpu::BufferUsages::STORAGE | usage,
                        mapped_at_creation: false,
                    })
                };
                let none = wgpu::BufferUsages::empty();
                let [rays, edges] = [8, 4].map(|n| buffer(n * size[0] * size[1], none));
                let tiles = buffer(8 * blocks[0] * blocks[1], none);
                let draw = buffer(16, wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST);
                Last { of, alone, load, size, camera, stale: false, ahead: false, rays, edges, tiles, draw }
            }
        };
        let mut pass = encoder.begin_compute_pass(&Default::default());
        // A picture from before the last load keeps the line that it had.
        x.stale = !tracer.single(gpu, &mut pass, (&x.alone, named.then_some(of)), canvas, &x.rays);
        if !x.stale {
            // Four corners for every tile, and no tiles yet.
            gpu.queue.write_buffer(&x.draw, 0, bytemuck::cast_slice(&[4u32, 0, 0, 0]));
            let edge = self.edge.wait();
            pass.set_pipeline(edge);
            let groups = [&[&self.show][..], &[&x.rays, &x.edges, &x.draw, &x.tiles]];
            for (k, all) in (0..).zip(groups) {
                pass.set_bind_group(k, &bind(gpu, &edge.get_bind_group_layout(k), all), &[]);
            }
            pass.dispatch_workgroups(blocks[0], blocks[1], 1);
        }
        x.ahead = !x.stale;
        self.last = Some(x);
    }
}
