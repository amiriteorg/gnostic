//! Ink in water: it goes where the water goes, none of it gets lost, and it colours as much as it was measured to.
use gnostic_engine::{desk::*, gpu::*, vec::*, world::Drop};
use std::{
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// Pictures of a bench until `end` says that it is enough, or for some minutes; each `beat` seconds after the last.
fn watch(d: &mut Desk, beat: f64, mut end: impl FnMut(&Desk) -> bool) {
    let target = d.gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 160, height: 100, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    d.beat = Some(beat);
    let began = Instant::now();
    while !end(d) && began.elapsed().as_secs_f64() < 240.0 {
        if d.ready() {
            d.frame(&view, [160, 100]);
            // So that every run is the same: see `watch` in desk.rs.
            let _ = d.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
/// The card, for one test at a time.
fn card() -> (MutexGuard<'static, ()>, Gpu) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (one, pollster::block_on(Gpu::alone()).expect("a graphics card"))
}
/// Milligrams of dye, and where the middle of them is.
fn sum(all: &[(V, f64)]) -> (f64, V) {
    let (m, p) = all.iter().fold((0.0, [0.0; 3]), |(m, p), (at, one)| (m + one, mad(p, *at, *one)));
    (m, mul(p, 1.0 / m.max(1e-30)))
}
const GLASS: &str = "cup 64 x 70 x 1.5 mm silica at 0 0
disc 60.8 x 60 mm water 20 C at 0 0 1.6";

/// Against a calculation that shares nothing with the engine: waves instead of cubes, in a box without walls
/// (pseudo-spectral, 96 waves each way on 72 mm).
#[test]
fn a_heavy_drop_falls_as_fast_as_it_should() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, GLASS).unwrap();
    watch(&mut d, 1.0 / 60.0, |d| d.time > 4.0);
    assert!(d.drip(1, Drop { at: [0.0, 0.0, 0.036], wide: 0.016, strength: 2000.0 }));
    let (began, mut next, mut first) = (d.time, 0, None);
    let want = [[0.3, 0.186], [1.5, 4.257], [2.1, 7.880], [3.0, 14.088]];
    watch(&mut d, 1.0 / 60.0, |d| {
        let t = d.time - began;
        if t >= want[next][0] - 1e-3 {
            let (all, at) = sum(&d.dye(1));
            let (down, want) = (1e3 * (0.036 - at[2]), want[next][1]);
            println!("{t:.2} s: {all:.6} mg, {down:.3} mm down for {want:.3}");
            // It sets out some hundredths of a second late.
            assert!((down - want).abs() < 0.12 * want + 0.15, "{down} mm for {want}");
            let before = *first.get_or_insert(all);
            assert!((all / before - 1.0).abs() < 1e-4 && (all / 4.289 - 1.0).abs() < 0.01, "{all} mg");
            next += 1;
        }
        next == want.len()
    });
    assert!(next == want.len());
}
/// What was in the ice is in the water afterwards.
#[test]
fn dyed_ice_leaves_its_dye_in_the_water() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let text = "cup 60 x 60 x 1.5 mm silica at 0 0
disc 56.8 x 38 mm water 40 C at 0 0 1.6
cube 8 mm ice -2 C dyed 300 at 4 3 46";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let all = 300.0 * 8f64.powi(3) * 1e-6;
    let mut next = 5.0;
    watch(&mut d, 1.0 / 30.0, |d| {
        if d.time > next || d.left(2) == 0.0 {
            next += 5.0;
            let (is, at) = sum(&d.dye(1));
            let gone = all * (1.0 - d.left(2));
            println!(
                "{:.1} s: {is:.5} mg of {gone:.5} that melted off, in the middle {:.1} mm high",
                d.time,
                1e3 * at[2]
            );
            // What came off last is still on its way.
            assert!((is - gone).abs() < 0.05 * all, "{is} mg for {gone}");
        }
        d.left(2) == 0.0
    });
    let began = d.time;
    watch(&mut d, 1.0 / 30.0, |d| d.time > began + 1.0);
    let (is, _) = sum(&d.dye(1));
    println!("in the end {is:.6} mg of {all:.6}");
    assert!(d.left(2) == 0.0 && (is / all - 1.0).abs() < 0.01, "{is} mg for {all}");
}
