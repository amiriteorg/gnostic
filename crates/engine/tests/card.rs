//! The graphics card against the same law in double precision.
use gnostic_engine::{
    gpu::*,
    heat::{FLAME, Grid, Heat, Torch, together},
    share::{Piece, Shared, around, find},
    vec::*,
    world::World,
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

#[test]
fn the_card_computes_the_same_heat() {
    let (_one, gpu) = card();
    let w = World::read(
        "ball 20 mm iron 1250 C skin magnetite\nrod 6 x 60 mm copper hold left 100 C hold right 0 C\n\
         block 10 x 12 x 14 mm aluminium 640 C feed top 400 W\nrod 1 x 40 mm tungsten current 30 A\nnut 13 x 6.8 x 6.5 mm titanium 900 C\n\
         cube 8 mm silica 900 C",
    )
    .unwrap();
    let mut heater = Heater::new(&gpu, &w, 4000);
    let mut slow: Vec<Heat> = w.bodies.iter().map(|b| Heat::new(b, &w, 4000)).collect();
    // And a torch on one flank of the nut.
    let torch = Torch { body: 4, at: [0.0055, 0.001, 0.002], wide: 0.002, watts: 60.0, flame: FLAME };
    heater.point(Some(torch));
    slow[4].point(Some(torch));
    for step in 0..20 {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        heater.run(&gpu, &mut e, 0.1);
        gpu.queue.submit([e.finish()]);
        std::thread::scope(|s| {
            for h in &mut slow {
                s.spawn(|| h.step(0.1));
            }
        });
        if step % 10 != 9 {
            continue;
        }
        let state: Vec<[f32; 4]> = wait_for(&gpu, &heater.state).unwrap();
        let joules: Vec<f32> = wait_for(&gpu, heater.content()).unwrap();
        for ((h, f), b) in slow.iter().zip(&heater.fields).zip(&w.bodies) {
            let f = f.as_ref().unwrap();
            let (mut worst, mut mean, mut content, mut n) = (0.0f64, 0.0, 0.0, 0.0);
            let m = b.part.material;
            for (c, x) in f.grid.boxes.iter().enumerate().filter(|x| x.1.fill > 0.0) {
                let (a, k) = (state[f.first as usize + c][0] as f64, h.kelvin(c));
                worst = worst.max((a - k).abs());
                mean += x.fill * k;
                content += x.fill * (joules[f.first as usize + c] as f64 - h.content[c]);
                n += x.fill;
            }
            // In kelvin, as if nothing melted.
            let off = content / n / m.heat_capacity(500.0).unwrap();
            println!(
                "{:>4.1} s {:<16} {:7.1} K on average; the card has {off:+.4} K more, and {worst:.3} K at most in one box",
                0.1 * (step + 1) as f64,
                b.name,
                mean / n
            );
            // Where metal melts, boxes finish melting a moment earlier or later.
            let melting = m.melts().is_some_and(|t| mean / n > t - 5.0);
            assert!(off.abs() < 0.05 && worst < if melting { 4.0 } else { 0.3 }, "{}", b.name);
        }
    }
}

/// Under a torch ice melts and boils away on one side, and is still cold on the other: nothing in it gets hotter than that.
#[test]
fn the_card_boils_the_same_water() {
    let (_one, gpu) = card();
    let w = World::read("cube 8 mm ice -5 C").unwrap();
    let mut heater = Heater::new(&gpu, &w, 4000);
    let mut slow = Heat::new(&w.bodies[0], &w, 4000);
    let torch = Torch { body: 0, at: [0.001, -0.004, 0.001], wide: 0.0015, watts: 120.0, flame: FLAME };
    heater.point(Some(torch));
    slow.point(Some(torch));
    for _ in 0..10 {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        heater.run(&gpu, &mut e, 0.1);
        gpu.queue.submit([e.finish()]);
        slow.step(0.1);
    }
    let state: Vec<[f32; 4]> = wait_for(&gpu, &heater.state).unwrap();
    let f = heater.fields[0].as_ref().unwrap();
    let (mut worst, mut most, mut mean, mut n) = (0.0f64, 0.0f64, [0.0; 2], 0.0);
    for (c, x) in f.grid.boxes.iter().enumerate().filter(|x| x.1.fill > 0.0) {
        let (a, k) = (state[f.first as usize + c][0] as f64, slow.kelvin(c));
        (worst, most) = (worst.max((a - k).abs()), most.max(k));
        (mean[0], mean[1], n) = (mean[0] + x.fill * a, mean[1] + x.fill * k, n + x.fill);
    }
    let [a, b] = mean.map(|m| m / n);
    println!(
        "{a:.2} K on average on the card, {b:.2} K in the slow way; at most {most:.1} K, {worst:.2} K apart"
    );
    println!("{:.1} J came from the torch, {:.1} J went off", slow.taken, slow.lost);
    assert!((a - b).abs() < 0.1 && worst < 4.0 && most < 378.0 && most > 340.0);
}

/// Iron from 100 to 900 °C along one rod, and a ball that cools: the oxide of either is as thick as the slow way says, and
/// none grows in a vacuum or where something else keeps the air away.
#[test]
fn the_card_grows_the_same_oxide() {
    let (_one, gpu) = card();
    for air in ["", "vacuum\n"] {
        let w = World::read(&format!(
            "{air}rod 6 x 60 mm iron 500 C hold left 900 C hold right 100 C\nball 9 mm iron 700 C oxide 300 nm\n\
             ball 9 mm iron 700 C skin magnetite\nball 9 mm copper 700 C"
        ))
        .unwrap();
        let mut heater = Heater::new(&gpu, &w, 1500);
        let mut slow: Vec<Heat> = w.bodies.iter().map(|b| Heat::new(b, &w, 1500)).collect();
        heater.tie(&gpu, &Shared::default(), w.room);
        for _ in 0..40 {
            let mut e = gpu.device.create_command_encoder(&Default::default());
            heater.run(&gpu, &mut e, 0.1);
            gpu.queue.submit([e.finish()]);
            slow.iter_mut().for_each(|h| h.step(0.1));
        }
        let state: Vec<[f32; 4]> = wait_for(&gpu, &heater.state).unwrap();
        for ((h, f), b) in slow.iter().zip(&heater.fields).zip(&w.bodies) {
            let f = f.as_ref().unwrap();
            let (mut worst, mut least, mut most) = (0.0f64, f64::MAX, 0.0f64);
            for c in (0..f.grid.boxes.len()).filter(|c| f.grid.boxes[*c].fill > 0.0) {
                // What is about to come counts as well.
                let s = state[f.first as usize + c];
                let (got, want) = (s[2] as f64 + s[3] as f64, h.film[c]);
                worst = worst.max((got - want).abs() / want.max(1.0));
                (least, most) = (least.min(want), most.max(want));
            }
            println!("{air:?} {:<12} {least:.1} to {most:.0} nm, off by {worst:.5} at most", b.name);
            // The card knows the pace every two kelvin; near 580 °C, where another oxide takes over, that is a little coarse.
            assert!(worst < 1e-2, "{}", b.name);
            let grows = air.is_empty() && b.part.grows().is_some();
            assert!(if grows { most > 300.0 } else { least == b.part.film() && most == least }, "{}", b.name);
        }
    }
}

/// What the bodies of a world and its bench share, as the desk works it out.
fn shared(w: &World, grids: &[&Grid]) -> Shared {
    let mut first = 0;
    let pieces: Vec<Piece> = grids
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let p = match w.bodies.get(i) {
                Some(b) => Piece::of(b, g, first, b.kelvin, w),
                None => Piece::bench(g, first, w.room, w),
            };
            first += g.boxes.len() as u32;
            p
        })
        .collect();
    let mut all = Shared::default();
    for i in 0..pieces.len() {
        let s = find(&pieces, i, &around(&pieces, i));
        all.ties.extend(s.ties);
        all.covers.extend(s.covers);
    }
    all
}
#[test]
fn the_card_shares_heat_the_same_way() {
    let (_one, gpu) = card();
    // A hot ball in a cup on the bench, and a cube beside it on a cold sheet of glass.
    let w = World::read(
        "cup 30 x 12 x 2 mm aluminium at 0 0\nball 12 mm iron 900 C at 1 2 2\nblock 24 x 24 x 2 mm silica at 32 0\n\
         cube 9 mm copper 700 C at 31 1 2 turn 20",
    )
    .unwrap();
    let mut heater = Heater::new(&gpu, &w, 4000);
    let slab = heater.fields.last().unwrap().as_ref().unwrap().grid.clone();
    let mut slow: Vec<Heat> = w.bodies.iter().map(|b| Heat::new(b, &w, 4000)).collect();
    slow.push(Heat::stone(slab, &w));
    let ties = shared(&w, &slow.iter().map(|h| &h.grid).collect::<Vec<_>>());
    println!("{} ties, {} boxes under cover", ties.ties.len(), ties.covers.len());
    heater.tie(&gpu, &ties, w.room);
    // The step that the card takes counts how closely boxes are tied; so does the slow one, each in its own way.
    for _ in 0..20 {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        heater.run(&gpu, &mut e, 0.1);
        gpu.queue.submit([e.finish()]);
        together(&mut slow, &ties, 0.1);
    }
    let state: Vec<[f32; 4]> = wait_for(&gpu, &heater.state).unwrap();
    for (i, (h, f)) in slow.iter().zip(&heater.fields).enumerate() {
        let f = f.as_ref().unwrap();
        let (mut worst, mut mean, mut off, mut n, mut most) = (0.0f64, 0.0, 0.0, 0.0, 0.0f64);
        for (c, x) in f.grid.boxes.iter().enumerate().filter(|x| x.1.fill > 0.0) {
            let (a, k) = (state[f.first as usize + c][0] as f64, h.kelvin(c));
            worst = worst.max((a - k).abs());
            most = most.max(k);
            mean += x.fill * k;
            off += x.fill * (a - k);
            n += x.fill;
        }
        let name = w.bodies.get(i).map_or("bench", |b| &b.name);
        println!(
            "{name:<18} {:7.2} K on average, {most:7.1} at most; the card has {:+.4} K more, and {worst:.3} K at most in one box",
            mean / n,
            off / n
        );
        assert!((off / n).abs() < 0.05 && worst < 0.5, "{name}");
    }
}

/// So many rounds of looking around.
fn radiation(gpu: &Gpu, w: &World, boxes: usize, rounds: u32, rays: u32) -> (Heater, Vec<[f32; 4]>) {
    let heater = Heater::new(gpu, w, boxes);
    let eye = Eye::new(gpu, w, &heater, wgpu::TextureFormat::Rgba8Unorm);
    let mut glow = Glow::new(gpu, &GlowPrograms::new(gpu), w, &heater, &eye);
    for _ in 0..rounds {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        glow.run(gpu, &mut e, rays, 40);
        gpu.queue.submit([e.finish()]);
    }
    let extra = wait_for(gpu, &heater.extra).unwrap();
    (heater, extra)
}
/// Watts that a body takes from others by radiation.
fn taken(heater: &Heater, extra: &[[f32; 4]], i: usize) -> f64 {
    let f = heater.fields[i].as_ref().unwrap();
    let kg = f.law.density * f.grid.volume();
    f.grid.boxes.iter().enumerate().map(|(c, b)| kg * b.fill * extra[f.first as usize + c][1] as f64).sum()
}
/// Two parallel squares, each cut into small tiles that see each other as their distance and slant say. The tiles are
/// checked against the known factor for the whole (Howell, configuration factor C-11).
#[test]
fn facing_squares_see_as_much_of_each_other_as_their_formula_says() {
    let (_one, gpu) = card();
    // 40 mm wide, 20 mm apart. Both stay as warm as they are.
    let w = World::read(
        "vacuum\nfloating\nblock 40 x 40 x 4 mm iron 1000 K at 0 0 0 skin magnetite\nblock 40 x 40 x 4 mm iron 600 K at 0 0 24 skin magnetite",
    )
    .unwrap();
    let (heater, extra) = radiation(&gpu, &w, 6000, 200, 64);
    const N: usize = 28;
    let tile = 0.04 / N as f64;
    let share = |a: usize, b: usize| {
        let d = [(a % N) as f64 - (b % N) as f64, (a / N) as f64 - (b / N) as f64].map(|v| v * tile);
        let r = d[0] * d[0] + d[1] * d[1] + 0.0004;
        tile * tile * 0.0004 / (PI * r * r)
    };
    let seen = |sent: &[f64]| -> Vec<f64> {
        (0..N * N).map(|a| (0..N * N).map(|b| share(a, b) * sent[b]).sum()).collect()
    };
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let x = 2.0f64;
    let q = (1.0 + x * x).sqrt();
    let factor = 2.0 / (PI * x * x)
        * (((1.0 + x * x).powi(2) / (1.0 + 2.0 * x * x)).sqrt().ln() + 2.0 * x * q * (x / q).atan()
            - 2.0 * x * x.atan());
    let tiles = mean(&seen(&[1.0; N * N]));
    println!("factor {tiles:.5} by tiles, {factor:.5} by formula");
    assert!((tiles / factor - 1.0).abs() < 1e-3);
    // Own glow and what is thrown back, less what the room would send.
    let law = |i: usize| &heater.fields[i].as_ref().unwrap().law;
    let t = [1000.0, 600.0];
    let mut want = [0.0; 2];
    // Heat from either source by itself, since a surface takes more from a hot one.
    for source in 0..2 {
        let takes = [0, 1].map(|i| law(i).takes(t[i], t[source]));
        let own = [0, 1].map(|i| if i == source { law(i).glow(t[i]) } else { 0.0 });
        let mut sent = own.map(|v| vec![v; N * N]);
        for _ in 0..12 {
            let got = [seen(&sent[1]), seen(&sent[0])];
            for i in 0..2 {
                sent[i] = got[i].iter().map(|g| own[i] + (1.0 - takes[i]) * g).collect();
            }
        }
        for i in 0..2 {
            want[i] += 0.0016 * takes[i] * mean(&seen(&sent[1 - i]));
        }
    }
    let got = [0, 1].map(|i| taken(&heater, &extra, i));
    println!(
        "the hot one takes {:.4} W for {:.4}, the other {:.3} W for {:.3}",
        got[0], want[0], got[1], want[1]
    );
    assert!((0..2).all(|i| (got[i] / want[i] - 1.0).abs() < 0.01));
}
/// Two balls beside each other, against ways that are followed from ball to ball in double precision.
#[test]
fn two_balls_warm_each_other_as_much_as_they_should() {
    let (_one, gpu) = card();
    let w = World::read(
        "vacuum\nfloating\nball 20 mm iron 900 K at -13 0 0 skin magnetite\nball 10 mm iron 900 K at 5 0 5 oxide 700 nm",
    )
    .unwrap();
    let (heater, extra) = radiation(&gpu, &w, 8000, 100, 64);
    let sends = [0, 1].map(|i| {
        let (law, nm) = (&heater.fields[i].as_ref().unwrap().law, w.bodies[i].part.film());
        (law.glow_under(nm, 900.0), law.takes_under(nm, 900.0, 900.0))
    });
    println!("glow and share taken: {sends:.3?}");
    let balls = [([-0.013, 0.0, 0.01], 0.01), ([0.005, 0.0, 0.01], 0.005)];
    // Any numbers that look random will do (Vigna's splitmix).
    let mut seed = 1u64;
    let mut roll = || {
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z >> 11) as f64 / (1u64 << 53) as f64
    };
    for i in 0..2 {
        const WAYS: usize = 4_000_000;
        let mut sum = 0.0;
        for _ in 0..WAYS {
            let (mut on, z, turn) = (i, 2.0 * roll() - 1.0, 2.0 * PI * roll());
            let c = (1.0 - z * z).sqrt();
            let mut n = [c * turn.cos(), c * turn.sin(), z];
            let mut gain = 1.0;
            loop {
                let (x, y) = frame(n);
                let (a, turn) = (roll(), 2.0 * PI * roll());
                let d = add(
                    mad(mul(x, a.sqrt() * turn.cos()), y, a.sqrt() * turn.sin()),
                    mul(n, (1.0 - a).sqrt()),
                );
                let p = mad(balls[on].0, n, balls[on].1);
                let (mid, r) = balls[1 - on];
                let c = sub(mid, p);
                let t = dot(c, d);
                let deep = r * r - (dot(c, c) - t * t);
                if t <= 0.0 || deep <= 0.0 {
                    break;
                }
                on = 1 - on;
                sum += gain * sends[on].0;
                gain *= 1.0 - sends[on].1;
                n = unit(sub(mad(p, d, t - deep.sqrt()), mid));
            }
        }
        let want = 4.0 * PI * balls[i].1.powi(2) * sends[i].1 * sum / WAYS as f64;
        let got = taken(&heater, &extra, i);
        println!("ball {i} takes {got:.4} W for {want:.4}");
        assert!((got / want - 1.0).abs() < 0.01);
    }
}
/// In a closed hollow that is equally warm everywhere, every place gets back all that it sends, however badly the walls
/// shine: Kirchhoff's cavity.
#[test]
fn a_closed_hollow_loses_nothing_inside() {
    let (_one, gpu) = card();
    let w = World::read(
        "vacuum\nfloating\ncup 40 x 30 x 4 mm iron 1000 K at 0 0 0\ndisc 40 x 4 mm iron 1000 K at 0 0 30\nball 10 mm copper 1000 K at 4 0 8",
    )
    .unwrap();
    // Without a graphics card that would take ten minutes.
    let rounds = if gpu.basic() { 60 } else { 300 };
    let (heater, extra) = radiation(&gpu, &w, 20_000, rounds, 32);
    for i in 0..3 {
        let f = heater.fields[i].as_ref().unwrap();
        let sends = f.law.glow(1000.0);
        let pose = &w.bodies[i].pose;
        let (mut inside, mut area) = (0.0, 0.0);
        for p in &f.grid.skin {
            let at = pose.outer(p.at);
            let stays = extra[f.first as usize + p.cell][3] as f64 * p.area;
            // Not the boxes that hold both the wall inside and the rim.
            if at[0].hypot(at[1]) < 0.0162 && at[2] > 0.0038 && at[2] < 0.0302 {
                (inside, area) = (inside + stays, area + p.area);
            }
        }
        println!("{}: sends {sends:.0} W/m², inside {:.0} stay", w.bodies[i].name, inside / area);
        assert!((inside / area / sends - 1.0).abs() < 0.03, "{}", w.bodies[i].name);
    }
}
