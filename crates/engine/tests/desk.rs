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
        println!("left out: a processor would take too long");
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
            // What the card has to say is there before the next picture, or every run would be a little different.
            let _ = d.gpu.device.poll(wgpu::PollType::wait_indefinitely());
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
fn what_the_sun_leaves_behind_warms_things() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    // One in the light and nothing that could take away heat but its own glow; and a glass of water.
    let text = [
        "floating\nvacuum\nsun 10 mm from 0 0 80 to 0 0 0\ndisc 20 x 1 mm iron fixed at 0 0 10",
        "sun 16 mm from 0 0 90 to 0 0 0\ncup 40 x 30 x 1 mm glass at 0 0\ndisc 37.8 x 20 mm water at 0 0 1.1",
    ];
    let mut gpu = Some(gpu);
    for (text, speed) in text.into_iter().zip([2.0, 20.0]) {
        let mut d =
            Desk::new(gpu.take().expect("handed back"), wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
        d.speed = speed;
        let start = above(&d);
        let (mut came, mut went, mut then) = (0.0, 0.0, 0.0);
        watch(&mut d, |d| {
            let (dt, n) = (d.time - then, d.world.bodies.len());
            came += dt * d.now[..n].iter().map(|n| n.basks).sum::<f64>();
            went += dt * d.now[..n].iter().map(|n| n.gives.iter().sum::<f64>()).sum::<f64>();
            then = d.time;
            d.time > 20.0 * speed
        });
        let now: f64 = above(&d).iter().zip(&start).map(|(a, b)| a - b).sum();
        println!("{text}\nthe sun brought {came:.3} J, {went:.3} J left, {now:.3} J are there; {:?}", d.now);
        assert!((now - came + went).abs() < 0.04 * came, "{now} J instead of {came} - {went}");
        gpu = Some(d.gpu);
    }
}
#[test]
fn a_shutter_can_be_closed_and_opened_while_things_are_hot() {
    let (_one, gpu) = card();
    // The burning glass: its bead gets warmer by more than a hundred degrees a second.
    let text = "sun 66 mm from 0 0 210 to 0 0 10\nlens 70 x 130 mm silica fixed at 0 0 140 turn 90 x
rod 1 x 9 mm silica fixed at 0 0 stand\nball 2.5 mm iron fixed at 0 0 9 skin magnetite";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    watch(&mut d, |d| d.time > 1.2);
    let mut was = d.now[2].most;
    assert!((310.0..600.0).contains(&was), "the bead is at {was} K after {} s", d.time);
    for closed in [true, false, true, false] {
        d.shut(closed);
        let end = d.time + 0.6;
        watch(&mut d, |d| d.time > end);
        println!("closed {closed}: {:?}", d.now.iter().map(|n| [n.least, n.most]).collect::<Vec<_>>());
        let now = d.now[2].most;
        assert!(
            now < 700.0 && (now < was) == closed,
            "{was} K, then {now} K with the shutter closed: {closed}"
        );
        was = now;
    }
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

/// Hot water poured into a glass: while it still washes about, heat goes into the glass, and the heat that is gone is the heat
/// that was reported.
#[test]
fn hot_water_warms_its_glass() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "cup 60 x 70 x 1.5 mm silica at 0 0\ndisc 56.8 x 40 mm water 70 C at 0 0 1.6
rod 6 x 90 mm copper at 8 4 3 turn 70 y";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let start = above(&d);
    let (mut lost, mut then) = (0.0, 0.0);
    watch(&mut d, |d| {
        lost += d.now.iter().flat_map(|n| n.gives).sum::<f64>() * (d.time - then);
        then = d.time;
        d.time > 15.0
    });
    let now = above(&d);
    let [glass, water, rod] = [0, 1, 2].map(|i| d.now[i].mean - 273.15);
    println!(
        "after {:.1} s: glass {glass:.1} °C, water {water:.1}, rod {rod:.1}, {:?}",
        d.time, d.now[1].gives
    );
    let gone = start.iter().sum::<f64>() - now.iter().sum::<f64>();
    println!("joules: {start:.0?} to {now:.0?}, {gone:.0} are gone and {lost:.0} were reported");
    assert!(d.time > 15.0, "only {:.1} s passed", d.time);
    assert!((55.0..69.0).contains(&water) && (35.0..water).contains(&glass) && rod > 30.0);
    assert!((gone - lost).abs() < 0.001 * start.iter().sum::<f64>());
}

/// W/m²/K from a ball or a level rod, `wide` metres across, to water around it: Churchill (1983), and Churchill and Chu
/// (1975).
fn still_water(ball: bool, wide: f64, surface: f64, water: f64) -> f64 {
    let m = gnostic_matter::Material::find("water").unwrap();
    let film = 0.5 * (surface + water);
    let l = m.liquid(film).unwrap();
    let [hot, cold] = [surface, water].map(|t| m.liquid(t).unwrap().density);
    let (k, rubs) = (m.conductivity(film).unwrap(), l.viscosity / l.density);
    let spreads = k / (l.density * m.heat_capacity(film).unwrap());
    let rayleigh = 9.81 * (cold - hot) / l.density * wide.powi(3) / (rubs * spreads);
    let [least, grows, bends] = if ball { [2.0, 0.589, 0.469] } else { [0.36, 0.518, 0.559] };
    let slow = (1.0 + (bends * spreads / rubs).powf(9.0 / 16.0)).powf(4.0 / 9.0);
    (least + grows * rayleigh.powf(0.25) / slow) * k / wide
}
/// Nothing but the currents that it sets up itself cools something hot in water.
#[test]
fn something_hot_cools_in_water_as_fast_as_it_should() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    for (ball, wide, thing) in
        [(true, 0.016, "ball 16 mm copper 80 C fixed"), (false, 0.008, "rod 8 x 50 mm copper 80 C fixed")]
    {
        let text = format!(
            "cup 60 x 70 x 1.5 mm silica at 0 0\ndisc 56.8 x 50 mm water 20 C at 0 0 1.6\n{thing} at 0 0 20"
        );
        let mut d = Desk::new(gpu.clone(), wgpu::TextureFormat::Rgba8UnormSrgb, &text).unwrap();
        let (part, start) = (d.world.bodies[2].part.clone(), d.world.bodies[2].kelvin);
        let ([volume, area], m) = (part.solid.size(), part.material);
        let (mut should, mut then) = (start, 0.0);
        watch(&mut d, |d| {
            let water = d.now[1].mean;
            let watts = still_water(ball, wide, should, water) * area * (should - water);
            should -= watts * (d.time - then) / (volume * m.density * m.heat_capacity(should).unwrap());
            then = d.time;
            d.time > 7.0
        });
        let [water, is_] = [1, 2].map(|i| d.now[i].mean);
        println!(
            "after {:.1} s it is at {:.1} °C and should be at {:.1}, the water at {:.1}",
            d.time,
            is_ - 273.15,
            should - 273.15,
            water - 273.15
        );
        let [is_, should] = [is_, should].map(|t| ((start - water) / (t - water)).ln());
        println!("{is_:.3}, should be {should:.3}");
        // The laws themselves are right to ten or fifteen parts in a hundred. They know neither the first second, in which the
        // current is still slow, nor the glass, which sends it back later and lets it run faster than in open water.
        assert!((is_ / should - 1.0).abs() < 0.2);
        assert!(d.now[1].most - d.now[1].least > 5.0, "the water is as warm everywhere");
    }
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

/// Red, green and blue of every pixel, after this many more pictures of a bench that has come to rest.
fn look(d: &mut Desk, [wide, high]: [u32; 2], pictures: usize) -> Vec<[u8; 3]> {
    let gpu = d.gpu.clone();
    let size = wgpu::Extent3d { width: wide, height: high, depth_or_array_layers: 1 };
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = t.create_view(&Default::default());
    let mut k = 0;
    while k < pictures {
        if d.ready() {
            d.frame(&view, [wide, high]);
            k += 1;
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let line = (4 * wide).next_multiple_of(256);
    let b = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (line * high) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let mut e = gpu.device.create_command_encoder(&Default::default());
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(line), rows_per_image: None };
    e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &b, layout }, size);
    gpu.queue.submit([e.finish()]);
    let raw: Vec<u8> = wait_for(&gpu, &b).unwrap();
    raw.chunks(line as usize)
        .flat_map(|row| row[..4 * wide as usize].chunks(4).map(|p| [p[0], p[1], p[2]]))
        .collect()
}
/// Water in a glass with a leaning rod in it: none gets lost and none gets out, it comes to rest, and then the bench does
/// too. A piece of gold on the ground is seen where Snell's law puts it.
#[test]
fn water_in_a_glass_comes_to_rest() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "cup 60 x 50 x 1.5 mm silica fixed at 0 0
disc 56.8 x 30 mm water 20 C at 0 0 1.6
rod 6 x 70 mm copper fixed at -10 14 3 turn 75 y
disc 10 x 1 mm gold fixed at 0 0 1.6";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let put = 1e9 * d.world.bodies[1].part.solid.size()[0];
    let mut least = f64::MAX;
    watch(&mut d, |d| {
        least = least.min(form(d, 1).map_or(f64::MAX, |f| f.0));
        d.time > 5.0
    });
    let (fills, _, size) = form(&d, 1).expect("it is a liquid");
    println!("{fills:.0} mm³ of {put:.0}, at least {least:.0}, {size:.1?} mm");
    assert!(
        (fills / put - 1.0).abs() < 0.01 && least > 0.97 * put,
        "{fills:.0} mm³ of {put:.0}, once {least:.0}"
    );
    assert!(size.iter().take(2).all(|v| (55.0..60.1).contains(v)), "{size:?}");
    let (mut version, mut since) = (0, d.time);
    watch(&mut d, |d| {
        let now = d.world.bodies[1].blob.as_ref().unwrap().version;
        if now != version {
            (version, since) = (now, d.time);
        }
        d.time > since + 1.0 || d.time > 20.0
    });
    println!("at rest after {since:.1} s");
    assert!(since < 12.0, "it never comes to rest");

    // How high it stands, away from the walls.
    let level = {
        let b = d.world.bodies[1].blob.as_ref().unwrap();
        let up = |z: f64| b.away([0.012, -0.012, z]);
        let (mut lo, mut hi) = (0.01, 0.049);
        for _ in 0..40 {
            let z = 0.5 * (lo + hi);
            if up(z) < 0.0 { lo = z } else { hi = z }
        }
        lo
    };
    // What stands in it lifts it: the gold, and 28 mm of the rod. What creeps up the wall is missing in the middle: its weight
    // is what the surface pulls up all around, 72.8 mN/m times the cosine of an angle between 25° and 55°.
    let pi = std::f64::consts::PI;
    let free = pi * 28.5f64.powi(2);
    let rod = pi * 9.0 * 28.0 / 15f64.to_radians().cos();
    let creeps = |a: f64| 1e6 * 0.0728 * a.to_radians().cos() * 2.0 * pi * 28.5 / (998.0 * 9.81);
    let should = |a: f64| 1.5 + (put + 78.5 + rod - creeps(a)) / free;
    let (high, [low, top]) = (1e3 * level, [should(25.0), should(55.0)]);
    println!("it stands {high:.2} mm high, by its volume {low:.2} to {top:.2}");
    // The wall is known to a part of a cube of 1.6 mm.
    assert!(
        high > low - 0.3 && high < top + 0.3,
        "it stands {high:.2} mm high instead of {low:.2} to {top:.2}"
    );

    // A hand on the camera, or the bench would choose the view.
    d.turn(1.0, 0.0);
    (d.target, d.pitch, d.yaw, d.far) = ([0.0, 0.0, 0.01], 1.15, 0.0, 0.4);
    let size = [640u32, 400];
    let all = look(&mut d, size, 60);
    let (mut sum, mut mid) = (0.0, [0.0; 2]);
    for (i, p) in all.iter().enumerate() {
        let at = [i as f64 % size[0] as f64, (i / size[0] as usize) as f64];
        // Gold is yellow. Lower down it is seen once more, in the wall of the glass.
        let near = (at[0] - 320.0).abs() < 40.0 && (180.0..225.0).contains(&at[1]);
        if near && p[0] as f64 > 1.25 * p[2] as f64 && p[1] as f64 > 1.15 * p[2] as f64 {
            sum += 1.0;
            (0..2).for_each(|k| mid[k] += at[k] + 0.5);
        }
    }
    let mid = mid.map(|v| v / sum);
    let c = d.camera();
    // Where a place on the ground is seen, through water with this index.
    let seen = |x: f64, y: f64, n: f64| {
        let z = 0.0026;
        let flat = [c.eye[0] - x, c.eye[1] - y];
        let far = flat[0].hypot(flat[1]);
        let (mut lo, mut hi) = (0.0, far);
        for _ in 0..60 {
            let r = 0.5 * (lo + hi);
            let below = r / r.hypot(level - z);
            let over = (far - r) / (far - r).hypot(c.eye[2] - level);
            if n * below < over { lo = r } else { hi = r }
        }
        let p = [x + flat[0] * lo / far, y + flat[1] * lo / far, level];
        let into = [0, 1, 2].map(|k| (c.target[k] - c.eye[k]) / d.far);
        let q = [0, 1, 2].map(|k| p[k] - c.eye[k]);
        let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
        let up = [0.0, d.pitch.sin(), d.pitch.cos()];
        let deep = dot(q, into) * c.wide;
        [320.0 * (1.0 + q[0] / deep), 200.0 - 320.0 * dot(q, up) / deep]
    };
    let mean = |n: f64| {
        let mut sum = [0.0; 3];
        for i in 0..400 {
            let [x, y] = [(i % 20) as f64 / 9.5 - 1.0, (i / 20) as f64 / 9.5 - 1.0];
            if x.hypot(y) < 1.0 {
                let p = seen(5e-3 * x, 5e-3 * y, n);
                sum = [sum[0] + p[0], sum[1] + p[1], sum[2] + 1.0];
            }
        }
        [sum[0] / sum[2], sum[1] / sum[2]]
    };
    let (snell, dry) = (mean(1.334), mean(1.0));
    println!("gold in {sum} pixels around {mid:.1?}, by Snell {snell:.1?}, without water {dry:.1?}");
    assert!(
        (mid[0] - snell[0]).abs() < 1.5 && (mid[1] - snell[1]).abs() < 1.5,
        "{mid:?} instead of {snell:?}"
    );
}
/// A drop falls on copper: nothing of it is lost, and it stays there as a low lens.
#[test]
fn a_drop_stays_whole() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "block 40 x 40 x 4 mm copper 20 C fixed at 0 0\nball 5 mm water 20 C at 0 0 14";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let put = 1e9 * d.world.bodies[1].part.solid.size()[0];
    let (mut least, mut most) = (f64::MAX, 0.0f64);
    watch(&mut d, |d| {
        if let Some((v, ..)) = form(d, 1) {
            (least, most) = (least.min(v), most.max(v));
        }
        d.time > 1.5
    });
    let (fills, far, size) = form(&d, 1).expect("it is a liquid");
    println!(
        "{fills:.1} mm³ of {put:.1}, {least:.1} to {most:.1} on the way, {far:.2} mm away, {size:.1?} mm"
    );
    assert!((fills / put - 1.0).abs() < 0.02, "{fills:.1} mm³ of {put:.1}");
    assert!(least > 0.95 * put && most < 1.05 * put, "{least:.1} to {most:.1} mm³ of {put:.1}");
    // As a part of a ball it would be 8.4 mm wide where its edge creeps on and 11.4 mm where it draws back; its own weight
    // makes it a little wider.
    assert!(
        size.iter().take(2).all(|w| (8.0..14.0).contains(w)) && (0.9..2.6).contains(&size[2]),
        "{size:?}"
    );
    assert!(far < 0.5, "it went {far:.2} mm away");
}
/// Ice on warm copper swims on its own melt. How fast it sinks is what Stefan's law for the film says, reckoned here from
/// scratch, and what the ice takes in is what the copper gives.
#[test]
fn ice_sinks_as_fast_as_its_film_lets_it() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "block 90 x 90 x 8 mm copper 40 C fixed at 0 0 finish satin\ncube 14 mm ice -1 C at 0 0 8";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let ice = d.world.bodies[1].part.material;
    let kg = 1e-9 * 14f64.powi(3) * 917.0;
    let holds = |d: &Desk| {
        let a = above(d);
        a[0] + a[1] + kg * ice.fusion().unwrap()[1] * d.now[1].liquid
    };
    // Half a cube under the foot the copper is this much colder than in the mean: heat comes in from the sides to a spot of
    // 14 mm in a plate of 8 mm.
    let (mut slow, mut fast, mut then) = (0.0, 0.0, 0.0);
    let (mut gone, mut start, mut from) = (0.0, None, 0.0);
    watch(&mut d, |d| {
        let dt = d.time - then;
        then = d.time;
        if d.time < 1.0 {
            return false;
        }
        if start.is_none() {
            (start, from) = (Some([holds(d), above(d)[0]]), d.now[1].liquid);
        }
        gone += d.now.iter().map(|n| n.gives.iter().sum::<f64>()).sum::<f64>() * dt;
        // Water between 0 and 15 °C: 0.58 W/m/K, 1.4 mPa s, 4.2 kJ/kg/K. A square foot is as good as a round one of the same
        // area within 2 %.
        let left = 14.0 * (1.0 - d.now[1].liquid);
        for (sum, level, colder) in [(&mut fast, 0.0f64, 0.0), (&mut slow, 3.5, 5.0)] {
            let over = d.now[0].mean - 273.15 - colder;
            let press = 9.81 * (0.917 * left - level.min(0.6 * left));
            let latent = 333.6e3 + 0.5 * 4.2e3 * over;
            let a2 = 14e-3f64.powi(2);
            let melts = 0.58 * over / (1000.0 * latent);
            let film = (1.5 / std::f64::consts::PI * 1.4e-3 * melts * a2 / press).powf(0.25);
            *sum += 1e3 * melts * 1000.0 / 917.0 / film * dt;
        }
        d.time > 11.0
    });
    let went = 14.0 * (d.now[1].liquid - from);
    let [all, copper] = start.unwrap();
    let (lost, passed) = (holds(&d) - all + gone, copper - above(&d)[0]);
    println!("{went:.2} mm melted in 10 s; by the film alone {slow:.2} to {fast:.2} mm");
    println!("{passed:.0} J came out of the copper, {lost:.1} J are missing");
    // Its sides melt as well, in the water around them and in the air.
    assert!(went > 0.95 * slow && went < 1.15 * fast, "{went:.2} mm instead of {slow:.2} to {fast:.2}");
    assert!(lost.abs() < 0.03 * passed, "{lost:.1} J of {passed:.0} are missing");
}
/// What falls into a glass of water sinks or floats as Archimedes says, the water makes room for it, and none of it is lost.
/// A hand reaches it where it is seen, not where it is, and takes it out again.
#[test]
fn things_sink_and_float_in_a_glass() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "cup 60 x 60 x 1.5 mm silica at 0 0
disc 56.8 x 36 mm water 20 C at 0 0 1.6
ball 16 mm copper at 8 4 80
cube 14 mm ice -2 C at -12 -6 65";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let put = 1e9 * d.world.bodies[1].part.solid.size()[0];
    let height = |d: &Desk, i: usize| 1e3 * d.world.bodies[i].pose.at[2];
    // How high the card says that the water stands, between the things in it.
    let level = |d: &Desk| {
        let b = d.world.bodies[1].blob.as_ref().unwrap();
        (0..600).map(|k| 1e-4 * k as f64).rfind(|z| b.away([0.0, 0.017, *z]) < 0.0).unwrap_or(0.0) * 1e3
    };
    let (mut least, mut most, mut deepest) = (f64::MAX, 0.0f64, f64::MAX);
    watch(&mut d, |d| {
        if let Some((v, ..)) = form(d, 1).filter(|_| d.time > 0.05) {
            (least, most) = (least.min(v), most.max(v));
        }
        deepest = deepest.min(height(d, 3));
        d.time > 3.0
    });
    let (fills, ..) = form(&d, 1).expect("it is a liquid");
    let under = d.motion().under(3);
    let bath = 1e3 * d.motion().baths[0].level;
    println!(
        "ball {:.2} mm high, ice {:.2} mm after {deepest:.1}, {under:.4} of it under; water {fills:.0} mm³ of {put:.0}, \
         {least:.0} to {most:.0} on the way, {:.2} mm high for {bath:.2}",
        height(&d, 2),
        height(&d, 3),
        level(&d)
    );
    // 917 kg/m³ in 998.
    assert!((under - 0.9187).abs() < 2e-3 && (height(&d, 2) - 9.5).abs() < 0.05);
    assert!((fills / put - 1.0).abs() < 5e-3 && least > 0.96 * put && most < 1.02 * put);
    // What creeps up the glass and the ice is missing in the middle: 0.6 mm of it at 25°, less at 55°.
    let creeps = |d: &Desk| 1e3 * d.motion().baths[0].level - level(d);
    assert!((0.2..1.1).contains(&creeps(&d)), "{} mm lower", creeps(&d));

    // A hand on the camera, or the bench would choose the view.
    d.turn(1.0, 0.0);
    // The ice floats where it likes: look from where it is not in front of the ball.
    let [ball, ice] = [2, 3].map(|i| d.world.bodies[i].pose.at);
    let yaw = (ball[0] - ice[0]).atan2(ice[1] - ball[1]);
    (d.target, d.pitch, d.yaw, d.far) = ([0.0, 0.0, 0.03], 0.35, yaw, 0.42);
    d.running = false;
    let all = look(&mut d, [640, 400], 60);
    d.running = true;
    // Copper is redder than everything else. Below it is seen once more, in the ground of the glass.
    let at = |i: usize| [(i as f64 % 640.0 + 0.5) / 640.0, ((i / 640) as f64 + 0.5) / 400.0];
    let red = |i: &usize| *i < 270 * 640 && all[*i][0] as f64 > 1.12 * all[*i][2] as f64;
    // In the ice copper is seen where it is not, and single points are noise at the edges of the glass.
    let sure = |i: &usize| red(i) && [i - 1, i + 1, i - 640, i + 640].iter().filter(|k| red(k)).count() > 2;
    let body = |p: &[f64; 2]| d.pick(p[0], p[1]).map(|s| s.body);
    let seen: Vec<[f64; 2]> =
        (640..all.len() - 640).filter(sure).map(at).filter(|p| body(p) != Some(3)).collect();
    let hits = seen.iter().filter(|p| body(p) == Some(2)).count();
    println!("{} pixels show copper, and the pointer finds it in {hits} of them", seen.len());
    assert!(seen.len() > 250 && hits as f64 > 0.95 * seen.len() as f64);

    let mid = [0, 1].map(|k| seen.iter().map(|p| p[k]).sum::<f64>() / seen.len() as f64);
    assert!(d.grab(mid[0], mid[1]));
    let wait = |d: &mut Desk, seconds: f64| {
        let from = d.time;
        watch(d, |d| d.time > from + seconds);
    };
    wait(&mut d, 1.0);
    assert!(height(&d, 2) > 60.0, "the ball is {:.1} mm high", height(&d, 2));
    for k in 1..=20 {
        d.drag(mid[0] + 0.0125 * k as f64, mid[1]);
        wait(&mut d, 0.04);
    }
    d.drop();
    wait(&mut d, 2.0);
    let (fills, ..) = form(&d, 1).expect("it is a liquid");
    let at = d.world.bodies[2].pose.at;
    println!(
        "the ball lies at {at:.4?}; water {fills:.0} mm³, {:.2} mm lower than without an edge",
        creeps(&d)
    );
    assert!((height(&d, 2) - 8.0).abs() < 0.05 && at[0].hypot(at[1]) > 0.038);
    assert!((fills / put - 1.0).abs() < 5e-3 && (0.2..1.1).contains(&creeps(&d)));
    assert!((d.motion().under(3) - 0.9187).abs() < 2e-3);
}
/// A glass that is full nearly to its rim is still a glass: its wall stops the water, in cubes fine enough to have it.
#[test]
fn a_tall_glass_keeps_what_is_in_it() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "cup 60 x 100 x 2 mm silica at 0 0\ndisc 55.8 x 90 mm water 20 C at 0 0 2.1";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    let put = 1e9 * d.world.bodies[1].part.solid.size()[0];
    watch(&mut d, |d| d.time > 1.0 && form(d, 1).is_some());
    let (fills, off, size) = form(&d, 1).expect("it is a liquid");
    let step = 1e3 * d.world.bodies[1].blob.as_ref().unwrap().basin.step;
    println!(
        "cubes of {step:.2} mm; water {fills:.0} mm³ of {put:.0}, {size:.1?} mm, {off:.2} mm off the middle"
    );
    assert!(step < 2.5 && (fills / put - 1.0).abs() < 0.01 && off < 0.3);
    assert!(size[0] < 60.0 && size[1] < 60.0, "it came through the wall");
}

/// What the schlieren camera shows of the air over a hot ball: black where the ball is, lighter on one side of what rises from
/// it, darker on the other, and grey where nothing happens. Whoever looks away from the air finds the eye where it was.
#[test]
fn hot_air_can_be_seen() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, "ball 20 mm iron 500 C at 0 0").unwrap();
    look(&mut d, [640, 400], 2);
    d.turn(0.3, 0.1);
    d.zoom(0.9);
    let seat = |d: &Desk| (d.target, d.far, d.yaw, d.pitch);
    let before = seat(&d);
    d.look_with(Band::Air);
    watch(&mut d, |d| d.time > 1.0);
    let all = look(&mut d, [640, 400], 4);
    let ball = (0..640 * 400)
        .filter(|i| d.pick((i % 640) as f64 / 640.0, (i / 640) as f64 / 400.0).is_some_and(|s| s.body == 0));
    let ball: Vec<[usize; 2]> = ball.map(|i| [i % 640, i / 640]).collect();
    let end = |k: usize, most: bool| {
        let all = ball.iter().map(|p| p[k]);
        if most { all.max() } else { all.min() }.expect("the ball is in the picture")
    };
    let (left, right, top) = (end(0, false), end(0, true), end(1, false));
    let at = |x: usize, y: usize| all[x + 640 * y][1];
    let (mid, wide, over) = ((left + right) / 2, right - left, top - (right - left) / 2);
    let row = |from: usize, to: usize| (from..to).map(|x| at(x, over));
    let (light, dark) = (row(mid - wide, mid).max().unwrap(), row(mid, mid + wide).min().unwrap());
    let grey = at(20, over);
    println!(
        "ball {} at its middle, air {light} and {dark} beside what rises, {grey} far from it",
        at(mid, top + wide / 2)
    );
    assert!(at(mid, top + wide / 2) < 3 && light > grey + 30 && dark + 30 < grey);
    d.look_with(Band::Light);
    assert_eq!(seat(&d), before);
}
/// Two discs as far from something hot, one above it and one beside it. The air warms the upper one, whatever somebody looks
/// at; without air both get only what the ball radiates, and stay nearly the same. In a hurry it takes longer to get there:
/// what counts is how fast it warms the disc from then on.
#[test]
fn warm_air_finds_what_is_above_in_every_view() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let text = "ball 20 mm iron 400 C fixed at 0 0 20 skin magnetite finish matte
disc 24 x 1 mm graphite fixed at 0 0 54
disc 24 x 1 mm graphite fixed turn 90 y at 24.5 0 18";
    let run = |text: &str, band: Band, speed: f64| {
        let mut d = Desk::new(gpu.clone(), wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
        d.look_with(band);
        d.speed = speed;
        watch(&mut d, |d| d.time > 5.0);
        let (began, first) = (d.time, d.now[1].mean);
        watch(&mut d, |d| d.time > 10.0);
        let [above, beside] = [1, 2].map(|i| d.now[i].mean - 293.15);
        let rises = (d.now[1].mean - first) / (d.time - began);
        println!(
            "{band:?}, {speed} times as fast: {above:.1} K above and {rises:.2} K more each second, {beside:.1} K beside"
        );
        (above, beside, rises)
    };
    let air = run(text, Band::Air, 1.0);
    let heat = run(text, Band::Heat, 2.0);
    let none = run(&format!("vacuum\n{text}"), Band::Heat, 2.0);
    assert!(air.0 > 20.0 && air.0 > 8.0 * air.1);
    assert!((heat.2 / air.2 - 1.0).abs() < 0.12 && heat.0 > 20.0);
    assert!(none.0 < 5.0 && (none.0 - none.1).abs() < 1.0);
}
/// A wall thinner than one cube of the air stands in its way all the same, wherever it lies between the cubes; and however
/// fast it follows the air, nothing ever gets warmer than what is hot, or faster than warm air can rise.
#[test]
fn thin_walls_stop_the_air() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    for (thick, z) in [(0.2, 54.0), (0.2, 53.3), (0.5, 53.0), (0.5, 54.6)] {
        let text = format!(
            "ball 20 mm iron 400 C fixed at 0 0 20 skin magnetite finish matte
disc 24 x {thick} mm graphite fixed at 0 0 {z}"
        );
        let mut d = Desk::new(gpu.clone(), wgpu::TextureFormat::Rgba8UnormSrgb, &text).unwrap();
        d.look_with(Band::Heat);
        d.speed = 4.0;
        let (mut warm, mut fast) = (0f32, 0f32);
        for k in 1..=10 {
            watch(&mut d, |d| d.time > 0.8 * k as f64);
            let (v, b) = d.air().unwrap().all(&gpu).unwrap();
            warm = b.iter().copied().fold(warm, f32::max);
            fast =
                v.iter().flatten().fold(fast, |a, b| if b.is_finite() { a.max(b.abs()) } else { f32::MAX });
        }
        let a = d.air().unwrap();
        let (v, _) = a.all(&gpu).unwrap();
        let [nx, ny, nz] = a.n;
        // Straight through the middle of the disc: on one of the faces close to it nothing goes up.
        let (x, y) = (nx / 2, ny / 2);
        let up = |z: usize| v[x + (nx + 1) * (y + (ny + 1) * z)][2];
        let near = (1e-3 * (z + 0.5 * thick) - a.lo[2]) / a.step;
        let closed = (0..=nz).filter(|k| (*k as f64 - near).abs() < 1.1 && up(*k) == 0.0).count();
        println!("{thick} mm at {z} mm: up to {warm:.3} lighter, {fast:.2} m/s, {closed} closed");
        let hot = 1.0 - 293.15 / 673.15;
        assert!(warm < hot + 0.08 && fast < 1.0 && closed == 1, "{thick} mm at {z} mm");
        assert!(d.now[1].most < 673.0 && d.now[1].least > 300.0);
    }
}
