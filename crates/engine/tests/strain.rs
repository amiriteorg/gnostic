//! Stress in solid things: on the processor against formulas, on the card against the processor, and what the eye makes of it.
use gnostic_engine::{
    World,
    desk::Desk,
    gpu::{Band, Gpu, HeatPrograms, Heater, StrainPrograms, Strains, cut},
    heat::Grid,
    motion::Motion,
    strain::*,
    vec::*,
};
use std::{
    f64::consts::PI,
    sync::{Mutex, MutexGuard},
};

/// The card, for one test at a time: Windows' own software card breaks when several programs open it at once.
fn card() -> (MutexGuard<'static, ()>, Gpu) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (one, pollster::block_on(Gpu::alone()).expect("a graphics card"))
}
/// Young's modulus, Poisson's ratio, growth for each kelvin, density.
const YOUNG: f64 = 2.35e9;
const POISSON: f64 = 0.37;
const GROWS: f64 = 65e-6;
fn made(line: &str, boxes: usize) -> Strain {
    let w = World::read(&format!("floating\n{line}")).unwrap();
    let grid = Grid::new(&w.bodies[0], boxes);
    Strain::new(Frame::new(&grid), Stiff::new(YOUNG, POISSON, GROWS, 1200.0))
}
fn settled(mut s: Strain, loads: &[(usize, V)]) -> Strain {
    s.bear(loads);
    s.settle(1e-4, 20_000);
    assert!(s.open() <= 1e-4);
    s
}
/// Boxes that hold something.
fn full(s: &Strain) -> impl Iterator<Item = usize> + '_ {
    (0..s.frame.fill.len()).filter(|c| s.frame.fill[*c] > 0.0)
}

#[test]
fn a_beam_bends_as_bernoulli_says() {
    let s = made("block 120 x 10 x 15 mm polycarbonate", 8000);
    let (push, arm, wide, high) = (100.0, 0.05, 0.010, 0.015);
    // Along a line across the beam, from above in the middle and from below near both ends.
    let line = |x: f64, z: f64, f: f64| {
        spread(&s.frame, &[-0.005, 0.005].map(|y| ([x, y, z], [0.0, 0.0, 0.5 * f])), 0.0)
    };
    let mut loads = line(0.0, 0.5 * high, -push);
    [-arm, arm].iter().for_each(|x| loads.extend(line(*x, -0.5 * high, 0.5 * push)));
    let s = settled(s, &loads);
    // Half way between where it is pushed and where it is held, the ends of both no longer count.
    let most = 0.5 * push * 0.5 * arm * 0.5 * high / (wide * high.powi(3) / 12.0);
    let (mut seen, mut worst) = (0, 0.0f64);
    for c in full(&s) {
        let [x, _, z] = s.frame.middle(c);
        if (x - 0.5 * arm).abs() < 0.5 * s.frame.step[0] {
            let moment = 0.5 * push * (arm - x);
            let good = -moment * z / (wide * high.powi(3) / 12.0);
            let t = s.stress(c);
            assert!((t[0] - good).abs() < 0.02 * most, "at {z}: {} Pa instead of {good}", t[0]);
            assert!(t[1].abs().max(t[2].abs()) < 0.02 * most);
            worst = worst.max((t[0] - good).abs() / most);
            seen += 1;
        }
    }
    println!("{seen} boxes, off by {worst:.4} of the most at worst");
    assert!(seen > 50);
}
#[test]
fn a_disc_between_two_points_pulls_apart_in_the_middle() {
    let s = made("disc 50 x 6 mm polycarbonate", 8000);
    let push = 300.0;
    let line =
        |x: f64, f: f64| spread(&s.frame, &[-0.003, 0.003].map(|z| ([x, 0.0, z], [0.5 * f, 0.0, 0.0])), 0.0);
    let mut loads = line(0.025, -push);
    loads.extend(line(-0.025, push));
    let s = settled(s, &loads);
    // Hertz, 1883: pulled by 2 P/πDt across the line of the push, pushed by three times that along it.
    let one = push / (PI * 0.05 * 0.006);
    let (mut sum, mut all) = ([0.0; 6], 0.0);
    for c in full(&s) {
        let m = s.frame.middle(c);
        if m[0].hypot(m[1]) < 1.5e-3 {
            let t = s.stress(c);
            (0..6).for_each(|i| sum[i] += t[i]);
            all += 1.0;
        }
    }
    let mean = sum.map(|t| t / all / one);
    println!("{mean:.3?} instead of -6, 2, 0");
    assert!((mean[0] + 6.0).abs() < 0.2 && (mean[1] - 2.0).abs() < 0.1, "{mean:.3?}");
    assert!(mean[2].abs() < 0.1 && mean[5].abs() < 0.02, "{mean:.3?}");
}
#[test]
fn a_ball_with_a_warm_heart_strains_itself() {
    let mut s = made("ball 30 mm polycarbonate", 20_000);
    let (r, warm) = (0.015f64, 50.0);
    for c in 0..s.warm.len() {
        let m = s.frame.middle(c);
        s.warm[c] = if s.frame.fill[c] > 0.0 { warm * (1.0 - dot(m, m) / (r * r)) } else { 0.0 };
    }
    let s = settled(s, &[]);
    // Timoshenko and Goodier, for warmth that falls off with the square of the way from the middle.
    let most = 0.4 * YOUNG * GROWS * warm / (1.0 - POISSON);
    let (mut off, mut all) = (0.0, 0.0);
    for c in full(&s) {
        let m = s.frame.middle(c);
        let q = dot(m, m) / (r * r);
        // Only boxes with matter all around them: a box at the surface holds the mean over its part.
        if q > 1e-4 && q < 0.64 {
            let e = unit(m);
            let t = s.stress(c);
            let along = (0..3).map(|a| e[a] * e[a] * t[a]).sum::<f64>()
                + 2.0 * (e[1] * e[2] * t[3] + e[0] * e[2] * t[4] + e[0] * e[1] * t[5]);
            let around = 0.5 * (t[0] + t[1] + t[2] - along);
            off += (along / most + (1.0 - q)).powi(2) + (around / most + (1.0 - 2.0 * q)).powi(2);
            all += 2.0;
        }
    }
    let off = (off / all).sqrt();
    println!("off by {off:.4} of the most");
    assert!(all > 1000.0 && off < 0.03, "{off}");
}
/// However few places touch, all of the force arrives, and it turns the body as it did.
#[test]
fn forces_keep_their_sum_and_their_turn() {
    let s = made("block 40 x 30 x 10 mm polycarbonate", 20_000);
    let f = &s.frame;
    let top = |x: f64, y: f64, n: f64| ([1e-3 * x, 1e-3 * y, 5e-3], [0.1 * n, 0.0, -n]);
    for places in [
        vec![top(3.0, -4.0, 20.0)],
        vec![top(-12.0, 2.0, 10.0), top(12.0, 5.0, 14.0)],
        vec![top(-10.0, -8.0, 5.0), top(10.0, -8.0, 7.0), top(10.0, 8.0, 9.0), top(-10.0, 8.0, 6.0)],
    ] {
        let sum = places.iter().fold([0.0; 3], |a, p| add(a, p.1));
        let turn = places.iter().fold([0.0; 3], |a, p| add(a, cross(p.0, p.1)));
        let on = spread(f, &places, 0.0);
        let got = on.iter().fold([0.0; 3], |a, p| add(a, p.1));
        assert!(len(sub(got, sum)) < 1e-9 * len(sum));
        // They lie in the boxes below the surface, which is a little off where they came from.
        let low = 5e-3 - on.iter().map(|p| f.middle(p.0)[2] * p.1[2]).sum::<f64>() / sum[2];
        assert!((0.0..1.5e-3).contains(&low), "{low}");
        let turned = on.iter().fold([0.0; 3], |a, p| add(a, cross(add(f.middle(p.0), [0.0, 0.0, low]), p.1)));
        assert!(len(sub(turned, turn)) < 2e-4 * len(sum), "{turned:?} instead of {turn:?}");
        // Nothing is pulled upwards.
        assert!(on.iter().all(|p| p.1[2] < 0.0));
    }
}

/// The stress in the middle of each box that holds something, in MPa, from how far the card has moved everything.
fn stresses(s: &Strain) -> Vec<Stress> {
    (0..s.frame.fill.len())
        .map(|c| if s.frame.fill[c] > 0.0 { s.stress(c).map(|v| 1e-6 * v) } else { [0.0; 6] })
        .collect()
}
#[test]
fn the_card_agrees_with_the_processor() {
    let (_one, gpu) = card();
    let w = World::read(
        "block 90 x 12 x 16 mm polycarbonate at 0 0 12\nblock 8 x 20 x 12 mm iron at -36 0\nblock 8 x 20 x 12 mm iron at 36 0\n\
         press 150 N from 6 1 80\ncube 24 mm polycarbonate at 0 40",
    )
    .unwrap();
    let mut m = Motion::new(&w);
    m.go(0.6, u64::MAX);
    let heat = HeatPrograms::new(&gpu);
    let heater = Heater::with(&gpu, &heat, &w, &vec![5000; w.bodies.len()]);
    let programs = StrainPrograms::new(&gpu);
    let boxes = if gpu.basic() { 8_000 } else { 50_000 };
    let mut s = Strains::new(&gpu, &programs, &w, &heater, boxes);
    let t = std::time::Instant::now();
    let mut pictures = 0;
    for _ in 0..200 {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        let work = s.run(&gpu, &mut e, &w, &m, &heater, 0.1, false, 60);
        gpu.queue.submit([e.finish()]);
        s.ask();
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        if work.is_none() {
            break;
        }
        pictures += 1;
        if pictures % 5 == 0 {
            println!("{pictures}: open {:.2e} after {:.3} s", s.open(), t.elapsed().as_secs_f64());
        }
    }
    println!(
        "{} boxes, {pictures} pictures of 60 steps in {:.2} s, open {:.1e}",
        s.boxes(),
        t.elapsed().as_secs_f64(),
        s.open()
    );
    let mut most = 0.0f64;
    for body in [0, 3] {
        let (f, stiff) = cut(&w, body, boxes / 2).unwrap();
        let mut slow = Strain::new(f, stiff);
        slow.bear(&s.forces(body));
        slow.settle(1e-6, 20_000);
        let good = stresses(&slow);
        let (_, moved) = s.moved(&gpu, body).unwrap();
        for (a, b) in slow.moved.iter_mut().zip(&moved) {
            *a = [0, 1, 2].map(|k| 1e-6 * b[k] as f64);
        }
        let card = stresses(&slow);
        let size = |v: &[Stress]| v.iter().flatten().map(|v| v * v).sum::<f64>().sqrt();
        let off: Vec<Stress> =
            good.iter().zip(&card).map(|(a, b)| std::array::from_fn(|i| a[i] - b[i])).collect();
        // The beam bears far more than the cube beside it, which only bears itself.
        most = most.max(size(&good));
        let top = good.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs()));
        println!("body {body}: up to {top:.4} MPa, off by {:.1e} of the most", size(&off) / most);
        assert!(top > 0.0 && size(&off) < 0.005 * most);
    }
}
#[test]
fn the_hardest_pull_and_push_of_all_directions() {
    let near = |t: Stress, want: [f64; 2]| {
        let got = pulled(&t);
        assert!((0..2).all(|i| (got[i] - want[i]).abs() < 1e-9), "{got:?} instead of {want:?}");
    };
    near([3.0, 3.0, 3.0, 0.0, 0.0, 0.0], [3.0, 3.0]);
    near([5.0, -2.0, 1.0, 0.0, 0.0, 0.0], [5.0, -2.0]);
    near([0.0, 0.0, 0.0, 0.0, 0.0, 4.0], [4.0, -4.0]);
    // 2, 2 and 8 along the diagonal of a cube.
    near([4.0, 4.0, 4.0, 2.0, 2.0, 2.0], [8.0, 2.0]);
    near([-4.0, -4.0, -4.0, -2.0, -2.0, -2.0], [-2.0, -8.0]);
}
/// Small pictures in the view for stress until nothing more changes, or for this many seconds. Without a graphics card
/// pictures take so long that they are counted instead, and it goes on until nothing stirs in the things any more.
fn look(d: &mut Desk, seconds: f64) {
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
    d.beat = Some(0.04);
    d.look_with(Band::Stress);
    let began = std::time::Instant::now();
    let (mut pictures, least) = (0.0, (50.0 * seconds).min(150.0));
    // A slow card, or a busy one, needs longer until everything has found its place.
    let busy = |d: &Desk, pictures: f64| pictures < least || d.strains().is_some_and(|s| s.stirs());
    while !d.done && (began.elapsed().as_secs_f64() < seconds || busy(d, pictures)) {
        if !d.ready() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        } else {
            d.frame(&view, [160, 100]);
            pictures += 1.0;
        }
    }
}
/// A post that is pressed evenly from above shows one colour all over, and that colour follows from how hard it is pressed.
#[test]
fn a_pressed_post_has_the_colour_it_must_have() {
    let (_one, gpu) = card();
    for newton in [60.0, 140.0] {
        let text = format!(
            "block 20 x 20 x 40 mm polycarbonate at 0 0\nblock 20 x 20 x 12 mm aluminium at 0 0 40\npress {newton} N from 0 0 90"
        );
        let mut d = Desk::new(gpu.clone(), wgpu::TextureFormat::Rgba8UnormSrgb, &text).unwrap();
        // The first picture finds its own place to look from.
        look(&mut d, 0.1);
        (d.yaw, d.pitch, d.done) = (0.0, 0.03, false);
        look(&mut d, 60.0);
        let b = &d.world.bodies;
        let weight = |i: usize| 9.81 * b[i].part.solid.size()[0] * b[i].part.material.density;
        // In the middle of the post, half of it weighs on what is below.
        let pull = (newton + weight(1) + 0.5 * weight(0)) / 4e-4;
        let law = b[0].part.material.strained().unwrap();
        let (mut want, mut white) = ([0.0; 3], 0.0);
        for i in 0..60 {
            let nm = 402.5 + 5.0 * i as f64;
            let eye = gnostic_matter::observer(nm).map(|v| v * gnostic_matter::daylight(nm));
            // Two kinds of light that leave each other by so many waves.
            let waves = law.turns(1e-3 * nm) * pull * 0.02 / (1e-9 * nm);
            (0..3).for_each(|k| want[k] += eye[k] * (PI * waves).sin().powi(2));
            white += eye[1];
        }
        let want = want.map(|v| v / white);
        let light = d.light().unwrap();
        let wide = (light.len() as f64 * 1.6).sqrt().round() as usize;
        let (x, y, _) = d.find(gnostic_engine::desk::Spot { body: 0, at: [0.0; 3], room: false }).unwrap();
        let (x, y) = ((x * wide as f64) as usize, (y * (light.len() / wide) as f64) as usize);
        let mut got = [0.0; 3];
        for (i, j) in (0..9).map(|i| (i % 3, i / 3)) {
            (0..3).for_each(|k| got[k] += light[x + i - 1 + wide * (y + j - 1)][k] as f64 / 9.0);
        }
        // And the card says how hard it is pulled and pushed there, and that nothing in it is pulled much.
        d.feel(Some(gnostic_engine::desk::Spot { body: 0, at: [0.0; 3], room: false }));
        look(&mut d, 60.0);
        let strains = d.strains().unwrap();
        let [most, least] = pulled(&strains.here().unwrap());
        println!(
            "pulled by {most:.4} MPa, pushed by {:.4}, {:.4} by hand; most {:?}",
            -least,
            1e-6 * pull,
            strains.most(0)
        );
        assert!(most.abs() < 0.03 * 1e-6 * pull && (least + 1e-6 * pull).abs() < 0.01 * 1e-6 * pull);
        assert!(strains.most(0).unwrap() < 0.3 * 1e-6 * pull);
        println!("{newton} N: {got:.4?}, {want:.4?} by hand");
        assert!((0..3).all(|k| (got[k] - want[k]).abs() < 0.015), "{got:.4?} instead of {want:.4?}");
    }
}
/// Uneven warmth, as the bench works it out, strains a clear thing on the card as it does on the processor.
#[test]
fn warmth_strains_on_the_card_too() {
    let (_one, gpu) = card();
    let text = "block 30 x 16 x 12 mm glass fixed at 0 0 20 hold left 90 C";
    let mut d = Desk::new(gpu.clone(), wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    d.look_with(Band::Stress);
    d.speed = 10.0;
    let began = d.time;
    let target = |d: &mut Desk| look(d, 0.3);
    while d.time < began + 20.0 {
        target(&mut d);
    }
    d.running = false;
    d.done = false;
    look(&mut d, 20.0);
    let (f, moved) = d.strains().unwrap().moved(&gpu, 0).unwrap();
    let m = d.world.bodies[0].part.material;
    let [young, poisson] = m.springs(d.world.room).unwrap();
    let mut slow = Strain::new(f.clone(), Stiff::new(young, poisson, m.strained().unwrap().grows, m.density));
    for c in 0..f.fill.len() {
        if f.fill[c] > 0.0 {
            slow.warm[c] =
                d.kelvin(gnostic_engine::desk::Spot { body: 0, at: f.middle(c), room: false }) - d.world.room;
        }
    }
    let top = slow.warm.iter().copied().fold(0.0, f64::max);
    slow.bear(&[]);
    slow.settle(1e-5, 20_000);
    let good = stresses(&slow);
    for (a, b) in slow.moved.iter_mut().zip(&moved) {
        *a = [0, 1, 2].map(|k| 1e-6 * b[k] as f64);
    }
    let card = stresses(&slow);
    let size = |v: &[Stress]| v.iter().flatten().map(|v| v * v).sum::<f64>().sqrt();
    let off: Vec<Stress> =
        good.iter().zip(&card).map(|(a, b)| std::array::from_fn(|i| a[i] - b[i])).collect();
    let most = good.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs()));
    println!("{top:.1} K warmer at one end: up to {most:.3} MPa, off by {:.1e}", size(&off) / size(&good));
    assert!(top > 40.0 && most > 1.0 && size(&off) < 3e-3 * size(&good));
}
/// The stress next to round surfaces, which run through the boxes: a ring that is warmest at its hole, against the formula
/// for it (Timoshenko and Goodier).
#[test]
fn round_surfaces_bear_what_they_must() {
    let (hole, rim, warm) = (0.012f64, 0.030f64, 50.0);
    let mut s = made("floating\nring 60 x 24 x 4 mm polycarbonate", 30_000);
    let heat = |r: f64| warm * (1.0 - (r / rim).powi(2));
    for c in 0..s.warm.len() {
        let m = s.frame.middle(c);
        s.warm[c] = if s.frame.fill[c] > 0.0 { heat(m[0].hypot(m[1])) } else { 0.0 };
    }
    let s = settled(s, &[]);
    // Warmth times radius, added up from the hole outwards.
    let sum = |r: f64| warm * (0.5 * (r * r - hole * hole) - 0.25 * (r.powi(4) - hole.powi(4)) / (rim * rim));
    let all = sum(rim) / (rim * rim - hole * hole);
    // Around minus along the radius: that is what turns light.
    let good = |r: f64| YOUNG * GROWS / (r * r) * (2.0 * hole * hole * all + 2.0 * sum(r) - heat(r) * r * r);
    let most = good(hole).abs();
    let seen = s.stresses();
    let mut off = [[0.0f64; 2]; 3];
    for c in (0..seen.len()).filter(|c| s.frame.fill[*c] > 0.0) {
        let (m, t) = (s.frame.middle(c), seen[c]);
        let r = m[0].hypot(m[1]);
        let (x, y) = (m[0] / r, m[1] / r);
        let got = (x * x - y * y) * (t[1] - t[0]) - 4.0 * x * y * t[5];
        let wide = 3.0 * s.frame.step[0];
        let i = if s.frame.fill[c] < 0.98 { 0 } else { 1 + (r > hole + wide && r < rim - wide) as usize };
        let d = (got - good(r.clamp(hole, rim))) / most;
        off[i] = [off[i][0] + s.frame.fill[c] * d * d, off[i][1] + s.frame.fill[c]];
    }
    let [cut, near, inside] = off.map(|o| (o[0] / o[1]).sqrt());
    println!("off by {cut:.3} of the most where it is cut, {near:.3} beside, {inside:.4} inside");
    assert!(cut < 0.1 && near < 0.06 && inside < 0.01, "{cut} {near} {inside}");
}
/// What the card shows at a round rim, where boxes are cut and borrow from the whole ones beside them.
#[test]
fn the_card_shows_what_the_processor_shows() {
    let (_one, gpu) = card();
    let w = World::read("ring 60 x 24 x 10 mm polycarbonate stand turn 90\npress 200 N from 0 0 80").unwrap();
    let mut m = Motion::new(&w);
    m.go(0.6, u64::MAX);
    let heat = HeatPrograms::new(&gpu);
    let heater = Heater::with(&gpu, &heat, &w, &[5000]);
    let mut s = Strains::new(&gpu, &StrainPrograms::new(&gpu), &w, &heater, 8_000);
    let go = |s: &mut Strains| {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        let work = s.run(&gpu, &mut e, &w, &m, &heater, 0.1, false, 60);
        gpu.queue.submit([e.finish()]);
        s.ask();
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        work.is_some()
    };
    while go(&mut s) {}
    let (f, moved) = s.moved(&gpu, 0).unwrap();
    let (_, stiff) = cut(&w, 0, 8_000).unwrap();
    let mut slow = Strain::new(f.clone(), stiff);
    for (a, b) in slow.moved.iter_mut().zip(&moved) {
        *a = [0, 1, 2].map(|k| 1e-6 * b[k] as f64);
    }
    let good = slow.stresses();
    let most = good.iter().flatten().fold(0.0f64, |a, b| a.max(b.abs()));
    let (mut cuts, mut off) = (0, 0.0f64);
    for c in (0..good.len()).filter(|c| slow.frame.fill[*c] >= 0.5).step_by(29) {
        s.feel(Some((0, slow.frame.middle(c))));
        (0..3).for_each(|_| _ = go(&mut s));
        let here = s.here().expect("there is something");
        (0..6).for_each(|k| off = off.max((here[k] - 1e-6 * good[c][k]).abs() / (1e-6 * most)));
        cuts += (slow.frame.fill[c] < 0.98) as usize;
    }
    println!("up to {:.2} MPa, off by {off:.1e} at most, {cuts} cut boxes", 1e-6 * most);
    assert!(cuts > 10 && off < 1e-3, "{cuts} {off}");
}
/// A fingertip on a beam that is seen from the front presses it down, and its feet carry that, too.
#[test]
fn a_fingertip_presses_from_above() {
    let (_one, gpu) = card();
    let text = "block 120 x 10 x 10 mm polycarbonate at 0 0 20\nblock 8 x 30 x 20 mm iron fixed at -50 0\n\
                block 8 x 30 x 20 mm iron fixed at 50 0";
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8UnormSrgb, text).unwrap();
    d.look_with(Band::Stress);
    look(&mut d, 0.1);
    (d.yaw, d.pitch) = (0.0, 0.05);
    look(&mut d, 0.1);
    let on = |d: &Desk, y: f64| d.pick(0.5, y).filter(|s| s.body == 0).is_some();
    let rows: Vec<f64> = (0..200).map(|i| i as f64 / 200.0).filter(|y| on(&d, *y)).collect();
    assert!(rows.len() > 3, "the beam is not in the middle of the picture");
    assert!(d.press(Some((0.5, rows[rows.len() / 2])), 40.0));
    look(&mut d, 1.5);
    let m = d.motion();
    let p = m.presses()[0];
    assert!(p.body == 0 && len(sub(p.force, [0.0, 0.0, -40.0])) < 1e-6, "{p:?}");
    assert!(p.at[0].abs() < 1e-2 && p.at[1].abs() < 1e-3 && (p.at[2] - 5e-3).abs() < 1e-6, "{p:?}");
    let feet: f64 = m.pushes().iter().filter(|p| p.0.contains(&0)).map(|p| p.2[2].abs()).sum();
    let all = 40.0 + 9.81 * m.mass(0);
    let most = d.strains().unwrap().most(0).unwrap();
    // Carried at two places 92 mm apart, pushed between them.
    let good = 1e-6 * 40.0 * (0.046 - p.at[0]) * (0.046 + p.at[0]) / 0.092 * 6.0 / 0.01f64.powi(3);
    println!("the feet carry {feet:.3} N of {all:.3}, pulled by {most:.2} MPa, {good:.2} by hand");
    assert!((feet - all).abs() < 0.01 * all && (most - good).abs() < 0.15 * good);
}
