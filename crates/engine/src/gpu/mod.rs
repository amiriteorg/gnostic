//! The engine on a graphics card.
mod air;
mod bask;
mod drift;
mod eye;
mod fetch;
mod film;
mod flow;
mod glow;
mod heat;
mod ink;
mod laser;
mod melt;
mod strain;
mod sun;
mod thaw;
mod wade;

pub use air::*;
pub use bask::*;
pub use drift::*;
pub use eye::*;
pub use fetch::*;
pub use film::*;
pub use flow::*;
pub use glow::*;
pub use heat::*;
pub use ink::*;
pub use laser::*;
pub use melt::*;
pub use strain::*;
pub use sun::*;
pub use thaw::*;
pub use wade::*;

/// What a program that follows light has to reckon with. Anything else is left out of it: even what is never reached takes up
/// room on a card and makes it slower.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Holds {
    /// Something that has melted or is a liquid.
    pub melts: bool,
    /// One that is clear. It is a melt, too.
    pub water: bool,
    /// And dye in such a one.
    pub ink: bool,
}
impl Holds {
    /// How many kinds of programs there are.
    pub const KINDS: usize = 4;
    pub fn kind(self) -> usize {
        if self.ink {
            3
        } else if self.water {
            2
        } else {
            usize::from(self.melts)
        }
    }
    pub fn constants(self) -> [(&'static str, f64); 3] {
        let kind = self.kind();
        [("MELTS", 1), ("WATER", 2), ("INK", 3)].map(|(name, from)| (name, f64::from(kind >= from)))
    }
}
/// The card. Copies stand for the same one.
#[derive(Clone)]
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}
impl Gpu {
    pub async fn open(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("No usable graphics card: {e}"))?;
        let has = adapter.limits();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("engine"),
                required_limits: wgpu::Limits {
                    max_storage_buffer_binding_size: has.max_storage_buffer_binding_size.min(1 << 28),
                    max_buffer_size: has.max_buffer_size.min(1 << 28),
                    ..wgpu::Limits::default().using_resolution(has)
                },
                required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("The graphics card refused to start: {e}"))?;
        Ok(Self { adapter, device, queue })
    }
    /// The way to the card. `WGPU_BACKEND` chooses another one. Windows gets Direct3D 12: with
    /// Vulkan a card by NVIDIA used to stop over water in a glass, and since that is mended few cards have been tried.
    pub fn way() -> wgpu::Instance {
        let usual = if cfg!(windows) { wgpu::Backends::DX12 } else { wgpu::Backends::all() };
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or(usual),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    }
    /// Without a window.
    pub async fn alone() -> Result<Self, String> {
        Self::open(&Self::way(), None).await
    }
    pub(crate) fn shader(&self, label: &str, text: &str) -> wgpu::ShaderModule {
        self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(text.into()),
        })
    }
    /// A buffer of this many bytes, never empty.
    pub(crate) fn room(&self, label: &str, bytes: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes.max(64).next_multiple_of(16),
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
    pub(crate) fn filled<T: bytemuck::Pod>(
        &self,
        label: &str,
        data: &[T],
        usage: wgpu::BufferUsages,
    ) -> wgpu::Buffer {
        let b = self.room(label, size_of_val(data) as u64, usage);
        self.queue.write_buffer(&b, 0, bytemuck::cast_slice(data));
        b
    }
    /// One group of buffers for a program: `u` uniform, `d` uniform with an offset, `r` read, `w` read and written; `t` a
    /// picture with depth to look into, `s` how to look into it, `o` one to write.
    pub(crate) fn group(&self, kinds: &str, stages: wgpu::ShaderStages) -> wgpu::BindGroupLayout {
        let entries: Vec<_> = kinds
            .chars()
            .enumerate()
            .map(|(i, k)| wgpu::BindGroupLayoutEntry {
                binding: i as u32,
                visibility: stages,
                ty: match k {
                    't' => wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    's' => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    'o' => wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    k => wgpu::BindingType::Buffer {
                        ty: match k {
                            'u' | 'd' => wgpu::BufferBindingType::Uniform,
                            k => wgpu::BufferBindingType::Storage { read_only: k == 'r' },
                        },
                        has_dynamic_offset: k == 'd',
                        min_binding_size: None,
                    },
                },
                count: None,
            })
            .collect();
        self.device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
    }
    /// Whether the processor draws because there is no graphics card. It is right, but takes minutes for seconds.
    pub fn basic(&self) -> bool {
        self.adapter.get_info().device_type == wgpu::DeviceType::Cpu
    }
    pub(crate) fn bind(
        &self,
        layout: &wgpu::BindGroupLayout,
        all: &[wgpu::BindingResource<'_>],
    ) -> wgpu::BindGroup {
        let entries: Vec<_> = all
            .iter()
            .enumerate()
            .map(|(i, r)| wgpu::BindGroupEntry { binding: i as u32, resource: r.clone() })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
    }
    pub(crate) fn program(
        &self,
        layout: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
        name: &str,
    ) -> wgpu::ComputePipeline {
        self.program_with(layout, module, name, &[])
    }
    /// With other values for some of the program's `override`s.
    pub(crate) fn program_with(
        &self,
        layout: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
        name: &str,
        constants: &[(&str, f64)],
    ) -> wgpu::ComputePipeline {
        self.program_in(&[layout], module, name, constants)
    }
    /// One that may be needed later. The page does not wait for it.
    pub(crate) fn spare(
        &self,
        layout: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
        name: &str,
        constants: &[(&str, f64)],
    ) -> wgpu::ComputePipeline {
        self.program_called(&format!("spare {name}"), &[layout], module, name, constants)
    }
    /// With more than one group of buffers.
    pub(crate) fn program_in(
        &self,
        layouts: &[&wgpu::BindGroupLayout],
        module: &wgpu::ShaderModule,
        name: &str,
        constants: &[(&str, f64)],
    ) -> wgpu::ComputePipeline {
        self.program_called(name, layouts, module, name, constants)
    }
    fn program_called(
        &self,
        label: &str,
        layouts: &[&wgpu::BindGroupLayout],
        module: &wgpu::ShaderModule,
        name: &str,
        constants: &[(&str, f64)],
    ) -> wgpu::ComputePipeline {
        let layouts: Vec<_> = layouts.iter().map(|l| Some(*l)).collect();
        let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &layouts,
            immediate_size: 0,
        });
        self.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            module,
            entry_point: Some(name),
            compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
            cache: None,
        })
    }
}
