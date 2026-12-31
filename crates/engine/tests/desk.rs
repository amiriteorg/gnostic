//! The whole bench without a window: what falls, touches and glows also passes on its heat.
use gnostic_engine::{desk::*, gpu::*, heat::Heat, world::World};
use std::{
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// The card, for one test at a time: Windows' own software card breaks when several programs open it at once.
fn card() -> (MutexGuard<'static, ()>, Gpu) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (one, pollster::block_on(Gpu::alone()).expect("a graphics card"))
}
/// Small pictures until `end` says that it is enough, or for 40 seconds.
fn watch(d: &mut Desk, mut end: impl FnMut(&Desk) -> bool) {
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
    let began = Instant::now();
    while !end(d) && began.elapsed().as_secs_f64() < 40.0 {
        if d.ready() {
            d.frame(&view, [160, 100]);
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
/// Joules in every body above what they hold at the temperature of the room.
fn above(d: &Desk) -> Vec<f64> {
    d.world
        .bodies
        .iter()
        .zip(&d.now)
        .map(|(b, n)| {
            let m = b.part.material;
            let h = |t: f64| {
                (0..200)
                    .map(|i| {
                        let k = d.world.room + (t - d.world.room) * (i as f64 + 0.5) / 200.0;
                        m.heat_capacity(k).unwrap() * (t - d.world.room) / 200.0
                    })
                    .sum::<f64>()
            };
            b.part.solid.size()[0] * m.density * h(n.mean)
        })
        .collect()
}

#[test]
fn a_hot_ball_warms_the_tray_it_lands_in() {
    let (_one, gpu) = card();
    let text = "ball 20 mm iron 900 C at 0 0 30 skin magnetite\ncup 60 x 16 x 2 mm aluminium at 0 0";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    d.speed = 3.0;
    let start = above(&d);
    // What both say that they lose, added up as time goes on.
    let (mut lost, mut then) = (0.0, 0.0);
    watch(&mut d, |d| {
        lost += d.now.iter().flat_map(|n| n.gives).sum::<f64>() * (d.time - then);
        then = d.time;
        d.time > 30.0
    });
    let now = above(&d);
    println!("after {:.1} s: ball {:?}, tray {:?}, bench up to {:.1} K", d.time, d.now[0], d.now[1], d.bench);
    let gone = start.iter().sum::<f64>() - now.iter().sum::<f64>();
    println!("joules: {start:.0?} to {now:.0?}, {gone:.0} are gone and {lost:.0} were reported");
    // Alone in the room it would have kept more: the same ball in double precision.
    let alone = World::read("ball 20 mm iron 900 C skin magnetite").unwrap();
    let mut h = Heat::new(&alone.bodies[0], &alone, 6000);
    h.step(d.time);
    let (mut mean, mut all) = (0.0, 0.0);
    for (c, x) in h.grid.boxes.iter().enumerate().filter(|x| x.1.fill > 0.0) {
        mean += x.fill * h.kelvin(c);
        all += x.fill;
    }
    println!("alone it would be at {:.1} K", mean / all);
    assert!(d.now[0].mean < mean / all - 5.0, "the ball lost nothing to the tray");
    assert!(d.time > 30.0, "only {:.1} s passed", d.time);
    assert!(d.now[1].mean > 302.0, "the tray stays at {:.1} K", d.now[1].mean);
    assert!(d.bench > 296.0, "the bench stays at {:.1} K", d.bench);
    assert!((gone / lost - 1.0).abs() < 0.04, "{gone:.0} J are gone, {lost:.0} J were reported");
    assert!(
        d.now[0].gives.iter().sum::<f64>() > 0.0 && d.now[1].gives[0] < 0.0,
        "{:?} {:?}",
        d.now[0].gives,
        d.now[1].gives
    );
}
