//! Sunlight that turns into heat, on the card, against what the measured index of every material says on paper.
use gnostic_engine::{World, gpu::*};
use gnostic_matter::{Material, ROOM, SUNSHINE, WATTS};
use std::sync::{Mutex, MutexGuard};

/// The card, for one test at a time.
fn card() -> (MutexGuard<'static, ()>, Gpu) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (one, pollster::block_on(Gpu::alone()).expect("a graphics card"))
}
/// Watts that end in every body, on the bench and in the sky, after this many pictures.
struct Ends {
    bodies: Vec<f64>,
    bench: f64,
    sky: f64,
    /// Watts that came in.
    all: f64,
}
fn shine(gpu: &Gpu, text: &str, pictures: usize) -> Ends {
    let w = World::read(text).unwrap();
    let heater = Heater::new(gpu, &w, 4000);
    let mut eye = Eye::new(gpu, &w, &heater, wgpu::TextureFormat::Rgba8Unorm);
    let f = Frame {
        size: [16, 16],
        samples: 1,
        bounces: 1,
        band: Band::Light,
        memory: 1e6,
        smooth: 0,
        moves: false,
        stirs: [0.0; 4],
        brief: f32::MAX,
        parts: 1,
    };
    for _ in 0..pictures {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        eye.frame(gpu, &mut e, &heater, &Camera::of(&w), &f, false);
        eye.warm(gpu, &mut e, &heater, [false; 2]);
        gpu.queue.submit([e.finish()]);
    }
    let watts: Vec<f32> = wait_for(gpu, &eye.bask.watts).unwrap();
    let n = w.bodies.len();
    let s = w.sun.unwrap();
    Ends {
        bodies: watts[..n].iter().map(|v| *v as f64).collect(),
        bench: watts[n] as f64,
        sky: watts[SKY] as f64,
        all: s.lux * WATTS * s.area(),
    }
}
/// The mean over all that the sun sends.
fn mean(f: impl Fn(f64) -> f64) -> f64 {
    let part = |w: &[f64]| {
        (0..8).map(|i| f(1e-3 * (w[0] + (w[1] - w[0]) * (i as f64 + 0.5) / 8.0))).sum::<f64>() / 8.0
    };
    SUNSHINE.windows(2).map(part).sum::<f64>() / (SUNSHINE.len() - 1) as f64
}
fn near(what: &str, got: f64, want: f64, by: f64) {
    println!("{what}: {got:.5}, on paper {want:.5}");
    assert!((got - want).abs() <= by, "{what}: {got} instead of {want}");
}

#[test]
fn every_metal_takes_from_the_sun_what_its_index_says() {
    let (_one, gpu) = card();
    for id in [
        "gold",
        "silver",
        "copper",
        "aluminium",
        "iron",
        "nickel",
        "titanium",
        "chromium",
        "tungsten",
        "platinum",
    ] {
        let m = Material::find(id).unwrap();
        let e = shine(
            &gpu,
            &format!("sun 10 mm from 0 0 80 to 0 0 0\ndisc 20 x 3 mm {id} fixed at 0 0 10 finish mirror"),
            8,
        );
        // In air they have a skin of oxide.
        let film = m.oxide().map_or(0.0, |o| o.first);
        let want = mean(|um| 1.0 - m.tarnished(um, ROOM, 1.0, film));
        near(id, e.bodies[0] / e.all, want, 0.01 * want + 2e-3);
        near("everything", (e.bodies[0] + e.bench + e.sky) / e.all, 1.0, 5e-3);
    }
}
#[test]
fn clear_things_take_what_fades_in_them() {
    let (_one, gpu) = card();
    for id in ["glass", "silica", "polycarbonate", "ice", "sapphire", "diamond"] {
        let m = Material::find(id).unwrap();
        let text = format!(
            "floating\nvacuum\nsun 10 mm from 0 0 300 to 0 0 0\nblock 30 x 30 x 10 mm {id} {} fixed at 0 0 20 finish mirror",
            if id == "ice" { "-20 C" } else { "20 C" }
        );
        let e = shine(&gpu, &text, 24);
        // To and fro between its two faces.
        let t = if id == "ice" { 253.0 } else { ROOM };
        let want = mean(|um| {
            let r = m.reflectance(um, t, 1.0);
            let p = (-0.01 * m.absorption(um, t)).exp();
            (1.0 - r) * (1.0 - p) / (1.0 - r * p)
        });
        println!("{id}: bench {:.4}, sky {:.4}", e.bench / e.all, e.sky / e.all);
        near(id, e.bodies[0] / e.all, want, 0.04 * want + 2e-3);
        near("everything", (e.bodies[0] + e.bench + e.sky) / e.all, 1.0, 5e-3);
    }
}
