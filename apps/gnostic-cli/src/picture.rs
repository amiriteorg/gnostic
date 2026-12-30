//! Draws one view of the assembly, or one of the reference scenes, without a window.
use gnostic_experiments::stage::{DOSE, Stage, Studio, camera, photograph};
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

/// Electrons are counted one by one, so a mean of n of them strays by the root of n. `gain` is the radiance that stands
/// for one electron out for one in.
fn counted(i: &mut Image, gain: f64) {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut roll = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    for p in &mut i.mean {
        let bell = (-2.0 * (1.0 - roll()).ln()).sqrt() * (2.0 * std::f64::consts::PI * roll()).cos();
        *p = [(p[1] + bell * (p[1].max(0.0) * gain / DOSE).sqrt()).max(0.0); 3];
    }
}

pub struct Ask {
    pub view: String,
    /// Metres across the picture, if not as far away as the stop is.
    pub across: Option<f64>,
    /// Another place on the board's upper face to look at, and the turn and tilt of the eye.
    pub from: Option<[f64; 4]>,
    pub size: [usize; 2],
    pub samples: u32,
    pub cpu: bool,
    /// The solids as the gates know them, through a pinhole.
    pub plain: bool,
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
        let mut a = a.clone();
        if let Some([x, y, turn, tilt]) = ask.from {
            a.orbit = gnostic_navigation::Orbit { focus: [x, y, 0.0], turn, tilt, ..a.orbit };
        }
        if let Some(across) = ask.across {
            a.orbit.distance = 0.5 * across / (0.5 * a.orbit.wide).tan();
        }
        let aspect = ask.size[0] as f64 / ask.size[1] as f64;
        let set = if ask.plain { Studio::even } else { Studio::around };
        let studio = set(&a.orbit, a.cut);
        if ask.plain {
            (stage.scene(&studio, a.cut), camera(&a.orbit, aspect))
        } else {
            (stage.looks(&a.orbit, &studio, a.cut), photograph(&a.orbit, a.cut, None, aspect))
        }
    };
    let clock = Instant::now();
    let mut image = if ask.cpu {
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
        if let Some(b) = &scene.beam {
            counted(&mut image, b.gain);
        }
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

#[cfg(test)]
mod tests {
    #[test]
    fn mitsuba_is_compared_on_the_table_that_the_die_wears() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let f = gnostic_store::Fixtures::open(&root).unwrap();
        let (a, b) = (gnostic_optics::oxide(&f).unwrap(), &gnostic_board::scene::die().plain);
        assert_eq!((a.size, a.span, &a.values), (b.size, b.span, &b.values));
    }
}
