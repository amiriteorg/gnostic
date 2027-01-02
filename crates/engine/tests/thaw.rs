//! Ice in a glass of water: it melts away, and neither heat nor water is lost.
use gnostic_engine::{desk::*, gpu::*};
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
/// Joules that a body would give off on its way to 20 °C; ice melts on that way.
fn holds(d: &Desk, i: usize) -> f64 {
    let (b, n) = (&d.world.bodies[i], &d.now[i]);
    if d.left(i) == 0.0 {
        return 0.0;
    }
    let m = b.part.material;
    let kilograms = b.part.solid.size()[0] * m.density;
    // What is still ice has as much heat as ice has before it melts, and as much more as has gone into melting.
    match m.fusion().zip(m.melts()).filter(|_| b.blob.is_none()) {
        Some(([_, latent], melts)) => {
            kilograms * (m.enthalpy(n.mean.min(melts - 1e-3)).unwrap() + latent * n.soft)
        }
        None => kilograms * m.enthalpy(n.mean).unwrap(),
    }
}
#[test]
fn ice_melts_away_in_a_glass_of_water() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let text = "cup 60 x 60 x 1.5 mm silica at 0 0
disc 56.8 x 36 mm water 20 C at 0 0 1.6
cube 8 mm ice -2 C at 4 3 46";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let mass = |d: &Desk, i: usize| {
        let b = &d.world.bodies[i];
        if d.left(i) == 0.0 { 0.0 } else { 1e3 * b.part.solid.size()[0] * b.part.material.density }
    };
    let all = mass(&d, 1) + mass(&d, 2);
    watch(&mut d, 0.04, |d| d.time > 3.0);
    let level = d.motion().baths[0].level;
    // What it holds now, by every picture of a second: in some the ice has just got a new form, and what is said about its
    // heat is still about the old one.
    let (mut lost, mut then, mut next) = (0.0, d.time, 0.0);
    let mut starts = vec![];
    watch(&mut d, 0.04, |d| {
        lost += (d.time - then) * d.now.iter().map(|n| n.gives.iter().sum::<f64>()).sum::<f64>();
        then = d.time;
        starts.push((0..3).map(|i| holds(d, i)).sum::<f64>() + lost);
        d.time > 4.0
    });
    starts.sort_by(f64::total_cmp);
    let start = starts[starts.len() / 2];
    d.speed = 20.0;
    watch(&mut d, 0.04, |d| {
        lost += (d.time - then) * d.now.iter().map(|n| n.gives.iter().sum::<f64>()).sum::<f64>();
        then = d.time;
        if d.time > next {
            next = d.time + 10.0;
            let s = &d.world.bodies[2].part.solid;
            let size = [0, 1, 2].map(|k| 1e3 * (s.hi[k] - s.lo[k]));
            let now: f64 = (0..3).map(|i| holds(d, i)).sum();
            println!(
                "{:5.1} s: {:.1} % left, {size:.1?} mm, {} sides, {:.2} g together, water {:.2} °C from {:.1}, \
                 {:.3} mm higher, {:.1} J came, {:.1} J more than that, pace {:.1}",
                d.time,
                100.0 * d.left(2),
                s.keep.len(),
                mass(d, 1) + mass(d, 2),
                d.now[1].mean - 273.15,
                d.now[1].least - 273.15,
                1e3 * (d.motion().baths[0].level - level),
                -lost,
                now - start + lost,
                d.pace,
            );
        }
        d.left(2) == 0.0
    });
    println!("gone after {:.0} s; {:.6} g of {all:.6}", d.time, mass(&d, 1));
    assert!(d.left(2) == 0.0 && (mass(&d, 1) / all - 1.0).abs() < 1e-5);
    // What is said about the heat is some pictures old, so only now that all is calm it can be added up.
    d.speed = 1.0;
    let end = d.time + 2.0;
    watch(&mut d, 0.04, |d| {
        lost += (d.time - then) * d.now.iter().map(|n| n.gives.iter().sum::<f64>()).sum::<f64>();
        then = d.time;
        d.time > end
    });
    let off = (0..3).map(|i| holds(&d, i)).sum::<f64>() - start + lost;
    println!("{off:.1} J came from nowhere");
    assert!(off.abs() < 5.0, "to melt it took 160 J");
}
/// W/m²K at which still water takes a melting ball of this diameter, by the currents that the cold water sets up (Churchill,
/// 1983). What melts keeps some of the warmth away: it takes that along.
fn melts(m: &gnostic_matter::Material, wide: f64, water: f64) -> f64 {
    const ICE: f64 = 273.15;
    let film = 0.5 * (ICE + water);
    let l = m.liquid(film).unwrap();
    let density = |t: f64| m.liquid(t).unwrap().density;
    // The heaviest is not the coldest.
    let heavy = (0..=40).map(|i| density(ICE + (water - ICE) * i as f64 / 40.0)).fold(0.0, f64::max);
    let (k, rubs) = (m.conductivity(film).unwrap(), l.viscosity / l.density);
    let spreads = k / (l.density * m.heat_capacity(film).unwrap());
    let rayleigh = 9.81 * (heavy - density(water)) / l.density * wide.powi(3) / (rubs * spreads);
    let slow = (1.0 + (0.469 * spreads / rubs).powf(9.0 / 16.0)).powf(4.0 / 9.0);
    let warms = m.heat_capacity(film).unwrap() * (water - ICE) / m.fusion().unwrap()[1];
    (2.0 + 0.589 * rayleigh.powf(0.25) / slow) * k / wide * warms.ln_1p() / warms
}
/// Held in the middle of a glass, it gets smaller as fast as that says.
#[test]
fn a_ball_of_ice_melts_as_fast_as_it_should() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    for warm in [20.0, 40.0] {
        // Only the ice is to set up currents: the glass and the air are as warm as the water.
        let text = format!(
            "room {warm} C
cup 60 x 70 x 1.5 mm silica {warm} C at 0 0
disc 56.8 x 56 mm water {warm} C at 0 0 1.6
ball 14 mm ice -0.1 C fixed at 0 0 24"
        );
        let mut d = Desk::new(gpu.clone(), wgpu::TextureFormat::Rgba8UnormSrgb, &text).unwrap();
        let water = gnostic_matter::Material::find("water").unwrap();
        let ice = d.world.bodies[2].part.material;
        let latent = ice.fusion().unwrap()[1];
        let (mut wide, mut then, mut next) = (0.014, 0.0, 5.0);
        let mut share = 0.0;
        d.speed = 8.0;
        watch(&mut d, 0.04, |d| {
            let mean = d.now[1].mean;
            let goes = melts(water, wide, mean) * (mean - 273.15) / (latent * ice.density);
            wide -= 2.0 * goes * (d.time - then);
            then = d.time;
            if d.time > next {
                next += 5.0;
                let s = &d.world.bodies[2].part.solid;
                let is_ = (6.0 * s.size()[0] / std::f64::consts::PI).cbrt();
                let size = [0, 1, 2].map(|k| 1e3 * (s.hi[k] - s.lo[k]));
                share = (0.014 - is_) / (0.014 - wide);
                println!(
                    "{:.1} s: {:.2} mm, should be {:.2}; {size:.2?} mm, water {:.2} °C",
                    d.time,
                    1e3 * is_,
                    1e3 * wide,
                    mean - 273.15
                );
            }
            wide < 0.009
        });
        println!("in water at {warm} °C it melts {share:.2} times as fast as it should");
        // The law itself is right to ten or fifteen parts in a hundred.
        assert!((share - 1.0).abs() < 0.25);
    }
}
