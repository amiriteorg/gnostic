//! A picture in the graphics card's memory instead of a window, and its way back.
use crate::Gpu;

pub fn texture(gpu: &Gpu, size: [u32; 2], format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
/// Three bytes for every pixel. Waits.
pub fn pixels(gpu: &Gpu, t: &wgpu::Texture) -> Result<Vec<u8>, String> {
    let (w, h) = (t.width(), t.height());
    let line = (4 * w).next_multiple_of(256);
    let copy = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("copy"),
        size: line as u64 * h as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = gpu.device.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &copy,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(line),
                rows_per_image: None,
            },
        },
        t.size(),
    );
    gpu.queue.submit([e.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    copy.slice(..).map_async(wgpu::MapMode::Read, move |r| _ = tx.send(r));
    gpu.device.poll(crate::wait()).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let view = copy.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
    let swap = matches!(t.format(), wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut out = Vec::with_capacity(3 * (w * h) as usize);
    for row in view.chunks(line as usize) {
        for p in row[..4 * w as usize].chunks(4) {
            out.extend(if swap { [p[2], p[1], p[0]] } else { [p[0], p[1], p[2]] });
        }
    }
    Ok(out)
}
