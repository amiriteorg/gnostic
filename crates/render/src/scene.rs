use crate::Gpu;
use std::sync::{Arc, OnceLock};

/// The three fragment programs every experiment shader provides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Colour for the screen, already sRGB encoded.
    Display,
    /// Raw values per pixel, before any display step.
    Raw,
    /// Raw values at listed positions.
    Points,
}

pub struct Scene {
    shader: wgpu::ShaderModule,
    group: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    uniforms: wgpu::Buffer,
    bound: wgpu::BindGroup,
    display: wgpu::RenderPipeline,
}

impl Scene {
    pub fn new(gpu: &Gpu, wgsl: &str, uniform_bytes: usize, format: wgpu::TextureFormat) -> Self {
        let d = &gpu.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("experiment"),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let group = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&group)],
            ..Default::default()
        });
        let uniforms = buffer(d, uniform_bytes as u64, wgpu::BufferUsages::UNIFORM);
        let bound = bind(gpu, &group, &uniforms, &[[0.0; 2]]);
        let display = pipeline(d, &layout, &shader, Entry::Display, format);
        Self { shader, group, layout, uniforms, bound, display }
    }

    /// Set what the next frame shows.
    pub fn prepare(&self, gpu: &Gpu, uniforms: &[u8]) {
        gpu.queue.write_buffer(&self.uniforms, 0, uniforms);
    }
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.display);
        pass.set_bind_group(0, &self.bound, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Draw off screen and start copying the result back. Does not wait.
    /// `points` are the positions for `Entry::Points`, one per pixel in reading order.
    pub fn measure(
        &self,
        gpu: &Gpu,
        entry: Entry,
        uniforms: &[u8],
        [width, height]: [u32; 2],
        points: &[[f32; 2]],
    ) -> Pending {
        let d = &gpu.device;
        let (format, bytes) = match entry {
            Entry::Display => (wgpu::TextureFormat::Rgba8Unorm, 4),
            _ => (wgpu::TextureFormat::Rgba32Float, 16),
        };
        let held = buffer(d, uniforms.len() as u64, wgpu::BufferUsages::UNIFORM);
        gpu.queue.write_buffer(&held, 0, uniforms);
        let bound = bind(gpu, &self.group, &held, if points.is_empty() { &[[0.0; 2]] } else { points });
        let pipeline = pipeline(d, &self.layout, &self.shader, entry, format);
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let target = texture(d, size, format, usage);
        let stride = (width * bytes).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let back = buffer(d, (stride * height) as u64, wgpu::BufferUsages::MAP_READ);

        let mut encoder = d.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bound, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &back,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            size,
        );
        gpu.queue.submit([encoder.finish()]);
        let done = Arc::new(OnceLock::new());
        let tell = done.clone();
        back.map_async(wgpu::MapMode::Read, .., move |r| _ = tell.set(r.map_err(|e| e.to_string())));
        Pending { back, stride, row: width * bytes, done }
    }
}

/// A result on its way back from the GPU.
pub struct Pending {
    back: wgpu::Buffer,
    stride: u32,
    row: u32,
    done: Arc<OnceLock<Result<(), String>>>,
}
impl Pending {
    /// `None` while the GPU is still working. Never blocks.
    pub fn take(&self, gpu: &Gpu) -> Option<Result<Vec<u8>, String>> {
        _ = gpu.device.poll(wgpu::PollType::Poll);
        self.done.get().map(|r| r.clone().and_then(|()| self.read()))
    }
    /// For headless use only.
    pub fn wait(&self, gpu: &Gpu) -> Result<Vec<u8>, String> {
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        self.done.get().ok_or("the GPU returned nothing")?.clone()?;
        self.read()
    }
    fn read(&self) -> Result<Vec<u8>, String> {
        let view = self.back.get_mapped_range(..).map_err(|e| e.to_string())?;
        let bytes = view.to_vec();
        Ok(bytes.chunks(self.stride as usize).flat_map(|r| &r[..self.row as usize]).copied().collect())
    }
    pub fn floats(bytes: &[u8]) -> Vec<[f32; 4]> {
        bytes.as_chunks::<16>().0.iter().map(|b| bytemuck::pod_read_unaligned(b)).collect()
    }
}

fn buffer(d: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn texture(
    d: &wgpu::Device,
    size: wgpu::Extent3d,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// Uniforms plus a one-row texture of positions.
fn bind(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    uniforms: &wgpu::Buffer,
    points: &[[f32; 2]],
) -> wgpu::BindGroup {
    let size = wgpu::Extent3d { width: points.len() as u32, height: 1, depth_or_array_layers: 1 };
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    let positions = texture(&gpu.device, size, wgpu::TextureFormat::Rg32Float, usage);
    gpu.queue.write_texture(
        positions.as_image_copy(),
        bytemuck::cast_slice(points),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8 * size.width), rows_per_image: None },
        size,
    );
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&positions.create_view(&Default::default())),
            },
        ],
    })
}

fn pipeline(
    d: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    entry: Entry,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let name = match entry {
        Entry::Display => "fs_display",
        Entry::Raw => "fs_raw",
        Entry::Points => "fs_points",
    };
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(name),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(name),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}
