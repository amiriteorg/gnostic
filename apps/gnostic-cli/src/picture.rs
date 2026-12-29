//! Draws one view of the assembly, or one of the reference scenes, without a window.
use gnostic_experiments::stage::{Stage, Studio, camera};
use gnostic_reference::Image;
use gnostic_render::{Gpu, Shot, Tracer, png};
use std::{path::Path, time::Instant};

/// 8-bit sRGB. Straight up to 0.7, then a shoulder, so that measured colours keep their values.
pub fn shown(c: f64) -> u8 {
    let c = if c < 0.7 { c.max(0.0) } else { 0.7 + 0.3 * (1.0 - (-(c - 0.7) / 0.3).exp()) };
    let s = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}
pub fn save(path: &Path, i: &Image) -> Result<(), String> {
    let rgb: Vec<u8> = i.mean.iter().flatten().map(|c| shown(*c)).collect();
    png(path, i.width, i.height, &rgb)
}

pub struct Ask {
    pub view: String,
    pub size: [usize; 2],
    pub samples: u32,
    pub cpu: bool,
}
pub fn draw(root: &Path, ask: &Ask, out: &Path) -> Result<(), String> {
    let fixtures = gnostic_store::Fixtures::open(&root.join("fixtures"))?;
    let studies = gnostic_optics::Studies::open(&fixtures)?;
    let (scene, camera) = if let Some(s) = studies.studies.iter().find(|s| s.name == ask.view) {
        studies.scene(&fixtures, s)?
    } else {
        let stage = Stage::read(&fixtures)?;
        let a = stage.anchors.iter().find(|a| a.name.eq_ignore_ascii_case(&ask.view)).ok_or_else(|| {
            let mut names: Vec<&str> = stage.anchors.iter().map(|a| a.name).collect();
            names.extend(studies.studies.iter().map(|s| s.name.as_str()));
            format!("no view '{}'; there are {}", ask.view, names.join(", "))
        })?;
        let camera = camera(&a.orbit, ask.size[0] as f64 / ask.size[1] as f64);
        (stage.scene(&Studio::around(&a.orbit, a.cut), a.cut), camera)
    };
    let clock = Instant::now();
    let image = if ask.cpu {
        scene.picture(&camera, ask.size[0], ask.size[1], ask.samples, 1)
    } else {
        let gpu = pollster::block_on(Gpu::headless_full())?;
        let size = ask.size.map(|x| x as u32);
        let shot = Shot { camera, size, seed: 1, bounces: gnostic_reference::BOUNCES, ceiling: 0.0 };
        Tracer::new(&gpu).picture(&gpu, &scene, &shot, ask.samples)?
    };
    if out.extension().is_some_and(|e| e == "f32") {
        // Linear radiance, three numbers of four bytes a pixel, row by row from the top.
        let raw: Vec<u8> = image.mean.iter().flatten().flat_map(|c| (*c as f32).to_le_bytes()).collect();
        std::fs::write(out, raw).map_err(|e| format!("{}: {e}", out.display()))?;
    } else {
        save(out, &image)?;
    }
    println!(
        "{}: {} solids, {} openings, {} samples per pixel in {:.2} s",
        out.display(),
        scene.solids.len(),
        scene.holes.len(),
        ask.samples,
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}
