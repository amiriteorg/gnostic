//! How long the graphics card needs for one sample per pixel of every view.
use gnostic_experiments::stage::{Stage, Studio, camera};
use gnostic_render::{Canvas, Gpu, Shot, Tracer};
use std::{path::Path, time::Instant};

pub fn measure(root: &Path, size: [u32; 2]) -> Result<(), String> {
    let stage = Stage::read(&gnostic_store::Fixtures::open(&root.join("fixtures"))?)?;
    let gpu = pollster::block_on(Gpu::headless_full())?;
    println!("{} x {}, milliseconds for one sample per pixel, median and 95th of 60", size[0], size[1]);
    for a in &stage.anchors {
        let scene = stage.scene(&Studio::around(&a.orbit, a.cut), a.cut);
        let camera = camera(&a.orbit, size[0] as f64 / size[1] as f64);
        let mut line = format!("{:<26}", a.name);
        for bounces in [0, 1, 2, 4, 16] {
            let mut t = Tracer::new(&gpu);
            t.load(&gpu, &scene, camera.eye);
            let mut canvas = Canvas::new(&gpu, size);
            let shot = Shot { camera, size, seed: 1, bounces, ceiling: 0.0 };
            let mut all: Vec<f64> = (0..64)
                .map(|k| {
                    if bounces == 0 {
                        canvas.restart();
                    }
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
            line += &format!("  {bounces:>2} bounces {:6.2} {:6.2}", all[30], all[57]);
        }
        println!("{line}");
    }
    Ok(())
}
