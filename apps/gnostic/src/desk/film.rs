//! The desk without a window: the same frames, drawn into a texture. For exports, tests and measurements.
use super::{
    Desk,
    hands::{Done, Hands},
    paint::Painter,
    ui::{Ask, Controls, status},
};
use crate::style;
use egui::{Event, Pos2, RawInput, Rect, vec2};
use gnostic_render::Gpu;
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// What came out of one frame besides the picture.
pub struct Shown {
    pub platform: egui::PlatformOutput,
    /// The next frame would look different.
    pub busy: bool,
    pub wait: Duration,
}
/// One frame of the desk into `target`.
#[allow(clippy::too_many_arguments)]
pub fn frame(
    ctx: &egui::Context,
    raw: RawInput,
    desk: &mut Desk,
    controls: &mut Controls,
    painter: &mut Painter,
    target: &wgpu::TextureView,
    size: [u32; 2],
    dt: f64,
) -> Shown {
    let moving = desk.tick(dt);
    let samples = painter.samples();
    let out = ctx.run_ui(raw, |ui| controls.show(ui, desk, samples));
    let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
    let more = painter.paint(desk, target, size, out.pixels_per_point, &jobs, &out.textures_delta);
    let wait = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
    Shown { platform: out.platform_output, busy: moving || more || wait.is_zero(), wait }
}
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
    gpu.device.poll(gnostic_render::wait()).map_err(|e| e.to_string())?;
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

/// Where exports of the shown run go: beside the run.
pub fn exports(desk: &Desk) -> PathBuf {
    desk.run().dir.parent().map_or("exports".into(), |p| p.join("exports"))
}
/// The shown frame with its caption, and beside it everything needed to read it.
pub fn export(
    ctx: &egui::Context,
    desk: &mut Desk,
    controls: &mut Controls,
    painter: &mut Painter,
    (size, ratio): ([u32; 2], f32),
    format: wgpu::TextureFormat,
    folder: &Path,
) -> Result<String, String> {
    let target = texture(&painter.gpu, size, format);
    let view = target.create_view(&Default::default());
    let playing = std::mem::replace(&mut desk.clock.playing, false);
    (controls.bare, painter.steady) = (true, true);
    // Enough samples that no smoothing is left in the picture.
    for _ in 0..4000 {
        let raw = input(size, ratio, 0.0, vec![]);
        frame(ctx, raw, desk, controls, painter, &view, size, 0.0);
        _ = painter.gpu.device.poll(gnostic_render::wait());
        if painter.samples() >= gnostic_render::SETTLED {
            break;
        }
    }
    (controls.bare, painter.steady, desk.clock.playing) = (false, false, playing);
    let rgb = pixels(&painter.gpu, &target)?;
    let s = status(desk);
    let report = painter.gpu.report();
    let sidecar = json!({
        "schema": "gnostic.frame.v1",
        "status": s,
        "frame_time_s": desk.now(),
        "clock": desk.clock,
        "scale": {
            "metres_per_pixel_at_focus": desk.orbit.pixel(size[0] as f64),
            "exaggeration": 1.0,
        },
        "view": desk.orbit, "cut": desk.cut, "lamps": desk.studio, "exposure": desk.exposure,
        "selected": desk.picked.map(|p| json!({
            "name": desk.name(p.entity), "row_and_column": p.cell, "at_m": p.at,
            "readings": super::ui::readings(desk),
        })),
        "receipt": desk.run().done.receipt,
        "picture": { "size": size, "samples_per_pixel": painter.samples(), "smoothed": false,
            "tone": "linear to 0.7 of display white, then a shoulder; sRGB" },
        "drawn_on": { "adapter": report.name, "through": report.api },
    });
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let word = |s: &str| {
        let s: String =
            s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
    };
    let text = serde_json::to_string_pretty(&sidecar).map_err(|e| e.to_string())? + "\n";
    let short = gnostic_world::Digest::of_bytes(text.as_bytes()).short();
    let name = format!("{}-{}-{short}", word(&desk.run().name), word(&s.time));
    gnostic_render::png(&folder.join(format!("{name}.png")), size[0] as usize, size[1] as usize, &rgb)?;
    std::fs::write(folder.join(format!("{name}.json")), text).map_err(|e| e.to_string())?;
    Ok(folder.join(format!("{name}.png")).display().to_string())
}
fn input(size: [u32; 2], ratio: f32, time: f64, events: Vec<Event>) -> RawInput {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size[0] as f32, size[1] as f32) / ratio)),
        time: Some(time),
        focused: true,
        max_texture_side: Some(8192),
        events,
        ..Default::default()
    };
    raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ratio);
    raw
}

/// A desk without a window, operated by a program.
pub struct Film {
    pub ctx: egui::Context,
    pub desk: Desk,
    pub controls: Controls,
    pub painter: Painter,
    size: [u32; 2],
    ratio: f32,
    time: f64,
    target: wgpu::Texture,
}
impl Film {
    pub fn new(desk: Desk, size: [u32; 2], ratio: f32) -> Result<Self, String> {
        let gpu = pollster::block_on(Gpu::headless_full())?;
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let target = texture(&gpu, size, FORMAT);
        let painter = Painter::new(gpu, FORMAT, &desk);
        let mut out =
            Self { ctx, desk, controls: Controls::default(), painter, size, ratio, time: 0.0, target };
        // The window's shape is known after the first frame.
        out.frame(0.0, vec![])?;
        Ok(out)
    }
}
impl Hands for Film {
    /// Waits until the card has finished.
    fn frame(&mut self, dt: f64, events: Vec<Event>) -> Done<Shown> {
        self.time += dt;
        let raw = input(self.size, self.ratio, self.time, events);
        let view = self.target.create_view(&Default::default());
        let (desk, controls, painter) = (&mut self.desk, &mut self.controls, &mut self.painter);
        let out = frame(&self.ctx, raw, desk, controls, painter, &view, self.size, dt);
        painter.gpu.device.poll(gnostic_render::wait()).map_err(|e| e.to_string())?;
        for Ask::Export in std::mem::take(&mut controls.asks) {
            let folder = exports(desk);
            let made = export(&self.ctx, desk, controls, painter, (self.size, self.ratio), FORMAT, &folder);
            controls.said = Some(made);
        }
        Ok(out)
    }
    fn desk(&mut self) -> &mut Desk {
        &mut self.desk
    }
    fn controls(&mut self) -> &mut Controls {
        &mut self.controls
    }
    fn painter(&mut self) -> &mut Painter {
        &mut self.painter
    }
    fn size(&self) -> ([u32; 2], f32) {
        (self.size, self.ratio)
    }
    fn resize(&mut self, size: [u32; 2]) -> Done {
        self.size = size;
        self.target = texture(&self.painter.gpu, size, FORMAT);
        self.step(vec![]).map(|_| ())
    }
    fn picture(&mut self) -> Done<Vec<u8>> {
        pixels(&self.painter.gpu, &self.target)
    }
    fn live(&self) -> bool {
        false
    }
}
