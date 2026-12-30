//! How long the graphics card needs for one sample per pixel of every view.
use gnostic_experiments::stage::{Stage, Studio, camera, photograph};
use gnostic_render::{Canvas, Gpu, Shot, Tracer, View, Work};
use std::{path::Path, time::Instant};

/// As in the window; see `MOTION_BOUNCES` in apps/gnostic/src/desk/paint.rs.
const MOTION_BOUNCES: u32 = 5;

/// `only`: a part of the names of the views to measure. `plain`: the exact solids that the gates use, without a lens.
pub fn measure(root: &Path, size: [u32; 2], only: &str, plain: bool) -> Result<(), String> {
    let stage = Stage::read(&gnostic_store::Fixtures::open(&root.join("fixtures"))?)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!(
        "{} x {}, milliseconds for one sample per pixel, 10th, 50th and 95th percentile of 60",
        size[0], size[1]
    );
    let aspect = size[0] as f64 / size[1] as f64;
    for a in stage.anchors.iter().filter(|a| a.name.to_lowercase().contains(&only.to_lowercase())) {
        let set = if plain { Studio::even } else { Studio::around };
        let studio = set(&a.orbit, a.cut);
        let (scene, camera) = if plain {
            (stage.scene(&studio, a.cut), camera(&a.orbit, aspect))
        } else {
            (stage.looks(&a.orbit, &studio, a.cut), photograph(&a.orbit, a.cut, None, aspect))
        };
        let mut line = format!("{:<26}", a.name);
        for bounces in [1, 3, 8] {
            let mut t = Tracer::new(&gpu);
            t.load(&gpu, &scene, camera.eye);
            let mut canvas = Canvas::new(&gpu, size);
            let shot = Shot { camera, size, seed: 1, bounces, ceiling: 0.0 };
            let mut all: Vec<f64> = (0..64)
                .map(|k| {
                    let clock = Instant::now();
                    let mut e = gpu.device.create_command_encoder(&Default::default());
                    t.add(&gpu, &mut e, &scene, camera.eye, &shot, &mut canvas, 1, size[1], None);
                    gpu.queue.submit([e.finish()]);
                    _ = gpu.device.poll(gnostic_render::wait());
                    if k < 4 { f64::NAN } else { clock.elapsed().as_secs_f64() * 1e3 }
                })
                .filter(|x| x.is_finite())
                .collect();
            all.sort_by(f64::total_cmp);
            line += &format!("  {bounces:>2} bounces {:6.2} {:6.2} {:6.2}", all[6], all[30], all[57]);
        }
        println!("{line}");
    }
    Ok(())
}

/// Milliseconds for a frame of the picture in motion, one right after the other, at the sizes the window may choose:
/// the samples alone, and with the filter. `size`: the window's.
pub fn moving(root: &Path, size: [u32; 2], only: &str) -> Result<(), String> {
    let stage = Stage::read(&gnostic_store::Fixtures::open(&root.join("fixtures"))?)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!("samples and whole frame, median ms, at each size in motion");
    let aspect = size[0] as f64 / size[1] as f64;
    for a in stage.anchors.iter().filter(|a| a.name.to_lowercase().contains(&only.to_lowercase())) {
        let studio = Studio::around(&a.orbit, a.cut);
        let scene = stage.looks(&a.orbit, &studio, a.cut);
        let mut view = View::new(&gpu, gnostic_render::TextureFormat::Rgba8Unorm);
        view.tracer.load(&gpu, &scene, a.orbit.focus);
        let mut line = format!("{:<26}", a.name);
        for eighths in [2, 4, 6, 8] {
            let small = size.map(|n| (n * eighths / 8).next_multiple_of(8));
            let (mut all, mut samples) = (vec![], vec![]);
            for k in 0..48 {
                let mut orbit = a.orbit;
                orbit.turn += 0.005 * f64::from((k + 12) / 24 % 2 * 2 - 1) * f64::from(k % 24);
                let shot = Shot {
                    camera: photograph(&orbit, a.cut, None, aspect),
                    size: small,
                    seed: 1,
                    bounces: MOTION_BOUNCES,
                    ceiling: 12.0,
                };
                let work = Work { size: small, budget: 9.0, whole: true, exact: false };
                let clock = Instant::now();
                let mut e = gpu.device.create_command_encoder(&Default::default());
                let taken = view.trace(&gpu, &mut e, &scene, a.orbit.focus, &shot, work, None);
                gpu.queue.submit([e.finish()]);
                view.time(&gpu, taken, true);
                _ = gpu.device.poll(gnostic_render::wait());
                let gone = clock.elapsed().as_secs_f64() * 1e3;
                if k >= 8 {
                    all.push(gone);
                    samples.push(f64::from(view.cost()[0] * taken));
                }
            }
            all.sort_by(f64::total_cmp);
            samples.sort_by(f64::total_cmp);
            line += &format!("  {}x{} {:5.1} {:5.1}", small[0], small[1], samples[20], all[20]);
        }
        println!("{line}");
    }
    Ok(())
}

/// Two drawings of the assembly against each other, one frame of this one and one of the other in turn, so that whatever
/// else the card has to do slows both alike. `other`: a folder with a `fixtures` folder of its own.
pub fn against(root: &Path, other: &Path, size: [u32; 2], only: &str) -> Result<(), String> {
    let read = |p: &Path| Stage::read(&gnostic_store::Fixtures::open(&p.join("fixtures"))?);
    let stages = [read(root)?, read(other)?];
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!(
        "samples of a frame in motion, ms: here, there, and the median of here over there, with its quarters"
    );
    for (k, a) in stages[0].anchors.iter().enumerate() {
        if !a.name.to_lowercase().contains(&only.to_lowercase()) {
            continue;
        }
        let views: Vec<_> = stages
            .iter()
            .map(|s| {
                let a = &s.anchors[k];
                let scene = s.looks(&a.orbit, &Studio::around(&a.orbit, a.cut), a.cut);
                let mut t = Tracer::new(&gpu);
                t.load(&gpu, &scene, a.orbit.focus);
                (a, scene, t)
            })
            .collect();
        let mut line = format!("{:<26}", a.name);
        for eighths in [5, 6] {
            let small = size.map(|n| (n * eighths / 8).next_multiple_of(8));
            let mut canvases = [Canvas::new(&gpu, small), Canvas::new(&gpu, small)];
            let mut all = [vec![], vec![]];
            for k in 0..66 {
                // Who goes first changes from pair to pair.
                for w in [k % 2, 1 - k % 2] {
                    let (a, scene, t) = &views[w];
                    let mut orbit = a.orbit;
                    orbit.turn += 0.004 * (k % 24) as f64;
                    let camera = photograph(&orbit, a.cut, None, f64::from(size[0]) / f64::from(size[1]));
                    let shot = Shot { camera, size: small, seed: 1, bounces: MOTION_BOUNCES, ceiling: 12.0 };
                    let clock = Instant::now();
                    let mut e = gpu.device.create_command_encoder(&Default::default());
                    t.add(&gpu, &mut e, scene, a.orbit.focus, &shot, &mut canvases[w], 1, small[1], None);
                    gpu.queue.submit([e.finish()]);
                    _ = gpu.device.poll(gnostic_render::wait());
                    if k >= 6 {
                        all[w].push(clock.elapsed().as_secs_f64() * 1e3);
                    }
                }
            }
            let mut ratio: Vec<f64> = all[0].iter().zip(&all[1]).map(|(a, b)| a / b).collect();
            all.iter_mut().chain([&mut ratio]).for_each(|v| v.sort_by(f64::total_cmp));
            let [here, there] = [&all[0], &all[1]].map(|v| v[30]);
            line += &format!(
                "  {}x{} {here:5.1} {there:5.1}  {:.2} ({:.2} to {:.2})",
                small[0], small[1], ratio[30], ratio[15], ratio[45]
            );
        }
        println!("{line}");
    }
    Ok(())
}
