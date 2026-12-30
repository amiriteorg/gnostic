use serde::Serialize;

/// The card. Copies stand for the same one.
#[derive(Clone)]
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// What the adapter probe records.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AdapterReport {
    pub name: String,
    pub api: String,
    pub kind: String,
    pub driver: String,
    /// Whether results can be drawn to 32-bit float and read back, which the CPU comparison needs.
    pub float_targets: bool,
    pub max_texture: u32,
}
impl AdapterReport {
    pub fn of(adapter: &wgpu::Adapter) -> Self {
        let i = adapter.get_info();
        let float = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba32Float);
        let api = match i.backend {
            wgpu::Backend::BrowserWebGpu => "WebGPU".into(),
            wgpu::Backend::Gl if cfg!(target_arch = "wasm32") => "WebGL 2".into(),
            b => format!("{b:?}"),
        };
        let known = |s: String| if s.trim().is_empty() { "not reported".into() } else { s };
        Self {
            name: known(i.name),
            api,
            kind: format!("{:?}", i.device_type),
            driver: known(format!("{} {}", i.driver, i.driver_info).trim().to_owned()),
            float_targets: float.allowed_usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT),
            max_texture: adapter.limits().max_texture_dimension_2d,
        }
    }
}

pub async fn adapters() -> Vec<AdapterReport> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    instance.enumerate_adapters(wgpu::Backends::all()).await.iter().map(AdapterReport::of).collect()
}

impl Gpu {
    /// Open the adapter best suited to a surface, or any adapter when there is none.
    pub async fn open(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, String> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        };
        let adapter = instance.request_adapter(&options).await.map_err(|e| format!("No usable GPU: {e}"))?;
        // Ask for little, so the same build runs on WebGL 2.
        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        Self::start(adapter, limits, wgpu::Features::empty()).await
    }
    /// The same with compute shaders and large buffers, which the path tracer needs.
    pub async fn open_full(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, String> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        };
        let adapter = instance.request_adapter(&options).await.map_err(|e| format!("No usable GPU: {e}"))?;
        let limits = wgpu::Limits {
            max_storage_buffer_binding_size: adapter.limits().max_storage_buffer_binding_size.min(1 << 30),
            max_buffer_size: adapter.limits().max_buffer_size.min(1 << 30),
            ..wgpu::Limits::default().using_resolution(adapter.limits())
        };
        let features = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        Self::start(adapter, limits, features).await
    }
    async fn start(
        adapter: wgpu::Adapter,
        limits: wgpu::Limits,
        required_features: wgpu::Features,
    ) -> Result<Self, String> {
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("gnostic"),
            required_limits: limits,
            required_features,
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        };
        let (device, queue) = adapter
            .request_device(&descriptor)
            .await
            .map_err(|e| format!("The GPU refused to start: {e}"))?;
        Ok(Self { adapter, device, queue })
    }
    pub async fn headless_full() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        Self::open_full(&instance, None).await
    }
    pub async fn headless() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        Self::open(&instance, None).await
    }
    pub fn report(&self) -> AdapterReport {
        AdapterReport::of(&self.adapter)
    }
}
