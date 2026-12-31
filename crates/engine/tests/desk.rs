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
/// Half an hour on the four processors of a public test machine is too long. These tests run on every other card.
fn too_slow(gpu: &Gpu) -> bool {
    if gpu.basic() {
        println!("left out: Windows' software card would take too long");
    }
    gpu.basic()
}
/// Small pictures, each 40 ms after the last, until `end` says that it is enough, or for five minutes.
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
    // By the clock a slow card would hear less often how much heat has gone where.
    d.beat = Some(0.04);
    let began = Instant::now();
    while !end(d) && began.elapsed().as_secs_f64() < 300.0 {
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
    if too_slow(&gpu) {
        return;
    }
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

/// Cubic millimetres that a melt fills, how far its middle is from the middle of the bench, and its size in millimetres.
fn form(d: &Desk, i: usize) -> Option<(f64, f64, [f64; 3])> {
    let b = d.world.bodies[i].blob.as_ref()?;
    let (mut full, mut mid) = (0.0, [0.0; 2]);
    for (c, v) in b.phi.iter().enumerate().filter(|(c, _)| b.walls[*c] <= 0.0) {
        let part = (0.5 - *v as f64).clamp(0.0, 1.0);
        let at = b.basin.middle(c);
        full += part;
        (0..2).for_each(|k| mid[k] += part * at[k]);
    }
    let size = [0, 1, 2].map(|k| 1e3 * (b.high[k] - b.low[k]));
    Some((full * (1e3 * b.basin.step).powi(3), 1e3 * mid[0].hypot(mid[1]) / full, size))
}
/// A cube on the bench is heated from below until it is a puddle: no heat and no metal gets lost on the way, it stays where
/// it was, and it ends up as high as Young and Laplace let it be.
#[test]
fn a_cube_melts_without_losing_heat_or_metal() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "cube 14 mm aluminium 640 C at 0 0 feed bottom 260 W";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let m = d.world.bodies[0].part.material;
    let [solid, fusion] = [d.world.bodies[0].part.solid.size()[0], m.fusion().unwrap()[1]];
    let holds = |d: &Desk| above(d)[0] + solid * m.density * fusion * d.now[0].liquid;
    let start = holds(&d);
    let (mut gone, mut then, mut said) = (0.0, 0.0, 0.0);
    watch(&mut d, |d| {
        gone += d.now[0].gives.iter().sum::<f64>() * (d.time - then);
        then = d.time;
        if d.time > said {
            let n = d.now[0];
            println!(
                "{:.1} s: {:.1} % molten, {:.0} to {:.0} K, holds {:.0} J more of {:.0}, {:.1?}",
                d.time,
                100.0 * n.liquid,
                n.least,
                n.most,
                holds(d) - start,
                260.0 * d.time - gone,
                form(d, 0)
            );
            said += 2.0;
        }
        d.time > 32.0
    });
    let (more, given) = (holds(&d) - start, 260.0 * d.time - gone);
    let (fills, far, [wide, deep, high]) = form(&d, 0).expect("it never began to flow");
    let should = 1e9 * solid * m.density / m.liquid(d.now[0].mean).unwrap().density;
    println!("{fills:.0} mm³ for {should:.0}");
    assert!(d.now[0].liquid > 0.9999, "not all of it is molten");
    assert!((more / given - 1.0).abs() < 0.03, "{given:.0} J went in, it holds {more:.0} J");
    assert!((fills / should - 1.0).abs() < 0.03, "it fills {fills:.0} mm³ instead of {should:.0}");
    // Its edge may be anywhere between where it creeps on and where it draws back, and it need not be round.
    assert!(
        (8.5..11.5).contains(&high) && [wide, deep].iter().all(|w| (17.0..29.0).contains(w)),
        "{wide} {deep} {high}"
    );
    assert!(far < 4.0, "it went {far:.1} mm away");
}
/// The same in a cup whose wall is only two cubes thick: all of it stays, and all of it stays inside.
#[test]
fn what_melts_in_a_thin_cup_stays_in_it() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text =
        "cup 24 x 16 x 1.5 mm titanium 900 C at 0 0 feed bottom 200 W\ncube 11 mm aluminium 655 C at 0 0 2";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let m = d.world.bodies[1].part.material;
    let solid = d.world.bodies[1].part.solid.size()[0];
    let mut said = 0.0;
    let (mut most, mut least) = (0.0f64, f64::MAX);
    watch(&mut d, |d| {
        if d.time > said {
            println!("{:.1} s: {:.1} % molten, {:.1?}", d.time, 100.0 * d.now[1].liquid, form(d, 1));
            said += 1.0;
        }
        if let Some((fills, far, _)) = form(d, 1) {
            most = most.max(far);
            least = least.min(fills);
        }
        d.time > 12.0
    });
    let (fills, far, size) = form(&d, 1).expect("it never began to flow");
    let should = 1e9 * solid * m.density / m.liquid(d.now[1].mean).unwrap().density;
    println!("{fills:.0} mm³ for {should:.0}, {far:.1} mm from the middle and {most:.1} at most, {size:.1?}");
    assert!(d.now[1].liquid > 0.9999, "not all of it is molten");
    assert!((fills / should - 1.0).abs() < 0.03, "it fills {fills:.0} mm³ instead of {should:.0}");
    // Not even for a while: the solid cube has 1331 mm³.
    assert!(least > 1290.0, "for a while there were only {least:.0} mm³ of it");
    // From wall to wall there are 21 mm.
    assert!(size.iter().all(|v| *v < 21.5) && size[2] > 6.0, "{size:?}");
    // The melt knows its walls only where they were, so nothing may push them away, and no hand may take them.
    let cup = d.world.bodies[0].pose.at;
    assert!(cup[0].hypot(cup[1]) < 1e-4, "the cup went to {cup:?}");
    let all = (0..160 * 100).step_by(7).map(|i| [(i % 160) as f64, (i / 160) as f64]);
    assert!(!all.into_iter().any(|p| d.grab(p[0], p[1])), "a hand took the cup away from the melt in it");
}
/// The bench saves its card where nothing moves and nothing cools. What hangs there is knocked on and heard all the same.
#[test]
fn what_hangs_still_can_be_heard() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "cup 70 x 90 x 1.5 mm glass fixed at 0 0 40";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let mut ears = gnostic_engine::choir::Choir::new(&d.world, 48e3);
    while ears.work() {}
    let began = Instant::now();
    let wait =
        |d: &mut Desk, until: f64| watch(d, |d| d.motion().time >= until || began.elapsed().as_secs() > 20);
    wait(&mut d, 0.4);
    ears.hear(d.news());
    d.tap(0);
    let mut loud = 0.0f32;
    for i in 1..=10 {
        ears.hear(d.news());
        let mut some = vec![[0.0f32; 2]; 1920];
        ears.play(&mut some);
        loud = some.iter().flatten().fold(loud, |a, x| a.max(x.abs()));
        wait(&mut d, 0.4 + 0.04 * i as f64);
    }
    println!("{:.2} s, up to {loud:.2} Pa", d.motion().time);
    assert!(d.motion().time >= 0.79 && loud > 0.1);
}
