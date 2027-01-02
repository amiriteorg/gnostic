//! Liquids against what is known about them.
use gnostic_engine::gpu::*;
use gnostic_matter::Material;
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
/// Half an hour on the four processors of a public test machine is too long. These tests run on every other card.
fn too_slow(gpu: &Gpu) -> bool {
    if gpu.basic() {
        println!("left out: a processor would take too long");
    }
    gpu.basic()
}
fn go(gpu: &Gpu, p: &FlowPrograms, f: &mut Flow, steps: usize) {
    for part in (0..steps).step_by(20) {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        f.run(p, &mut e, 20.min(steps - part), 1);
        gpu.queue.submit([e.finish()]);
    }
}
/// Everything inside `distance` (in metres), and how much of its heat of fusion each place holds.
fn pour(
    gpu: &Gpu,
    p: &FlowPrograms,
    pool: Pool,
    distance: impl Fn([f64; 3]) -> f64,
    heat: impl Fn([f64; 3]) -> f64,
) -> Flow {
    let [a, b, c] = pool.n;
    let places: Vec<[f64; 3]> =
        (0..a * b * c).map(|i| [i % a, i / a % b, i / a / b].map(|v| (v as f64 + 0.5) * pool.step)).collect();
    let phi: Vec<f32> = places.iter().map(|q| (distance(*q) / pool.step) as f32).collect();
    let speed: Vec<[f32; 4]> = places.iter().map(|q| [0.0, 0.0, 0.0, heat(*q) as f32]).collect();
    Flow::new(gpu, p, pool, &phi, &speed, &vec![-9.0; phi.len()])
}
fn told(gpu: &Gpu, f: &Flow) -> Told {
    Told::of(&wait_for::<u32>(gpu, f.note()).unwrap())
}
fn block(q: [f64; 3], mid: [f64; 3], half: [f64; 3]) -> f64 {
    let d = [0, 1, 2].map(|k| (q[k] - mid[k]).abs() - half[k]);
    let out = d.map(|v| v.max(0.0)).iter().map(|v| v * v).sum::<f64>().sqrt();
    out + d[0].max(d[1]).max(d[2]).min(0.0)
}
/// Where the surface is above a place, in cubes.
fn top(phi: &[f32], n: [usize; 3], i: usize, j: usize) -> f64 {
    let at = |k: usize| phi[i + n[0] * (j + n[1] * k)] as f64;
    let k = (0..n[2]).rev().find(|k| at(*k) < 0.0).expect("something there");
    k as f64 + 0.5 + at(k) / (at(k) - at(k + 1))
}
/// Farthest the surface reaches from the middle along an axis, in cubes.
fn reach(phi: &[f32], n: [usize; 3], axis: usize, from: [usize; 3]) -> f64 {
    let mut q = from;
    loop {
        let at = |q: [usize; 3]| phi[q[0] + n[0] * (q[1] + n[1] * q[2])] as f64;
        let mut r = q;
        r[axis] += 1;
        if r[axis] >= n[axis] {
            return f64::NAN;
        }
        if at(r) >= 0.0 {
            return (q[axis] - from[axis]) as f64 + at(q) / (at(q) - at(r));
        }
        q = r;
    }
}

#[test]
fn a_drop_of_aluminium_swings_as_lamb_worked_out() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let m = Material::find("aluminium").unwrap();
    let liquid = m.liquid(m.melts().unwrap()).unwrap();
    // The finer the cubes, the closer it gets.
    for (cells, off) in [(16, 0.07), (24, 0.035), (40, 0.015)] {
        let r = 5e-3;
        let step = 3.2 * r / cells as f64;
        let pool = Pool {
            n: [cells; 3],
            step,
            liquid,
            solid: liquid.density,
            cast: liquid.density,
            gravity: 0.0,
            speed: 0.0,
            angles: [90.0; 2],
            floor: false,
            held: false,
        };
        // A ball that is 8 % longer along z.
        let mid = 0.5 * cells as f64 * step;
        let ball = |q: [f64; 3]| {
            let d = q.map(|v| v - mid);
            let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            let c = d[2] / l;
            l - r * (1.0 + 0.08 * 0.5 * (3.0 * c * c - 1.0))
        };
        let mut f = pour(&gpu, &p, pool, ball, |_| 1.0);
        // The slowest of its swings: w² = 8 g / (rho r³).
        let period = 2.0 * PI / (8.0 * liquid.tension / (liquid.density * r.powi(3))).sqrt();
        let every = 10;
        let samples = (4.2 * period / pool.beat() / every as f64) as usize;
        let from = [cells / 2; 3];
        let mut heights = vec![];
        for _ in 0..samples {
            go(&gpu, &p, &mut f, every);
            let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
            heights.push(reach(&phi, pool.n, 2, from) - reach(&phi, pool.n, 0, from));
        }
        let tell = told(&gpu, &f);
        // Times at which it is round, on its way up or down.
        let zeros: Vec<f64> = heights
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] * w[1] < 0.0)
            .map(|(i, w)| (i as f64 + 1.0 + w[0] / (w[0] - w[1])) * every as f64 * pool.beat())
            .collect();
        let turns = zeros.len() - 1;
        let got = 2.0 * (zeros[turns] - zeros[0]) / turns as f64;
        let high = |from: usize| heights[from..from + samples / 4].iter().fold(0.0f64, |m, h| m.max(h.abs()));
        println!(
            "{cells} cubes, steps of {:.0} µs: round every {got:.5} s, on paper {period:.5} s; swings {:.2} cubes wide at first, {:.2} at last; {tell:?}",
            1e6 * pool.beat(),
            high(0),
            high(3 * samples / 4 - 1)
        );
        assert!((got / period - 1.0).abs() < off, "{got} s instead of {period} s");
        let full = 4.0 / 3.0 * PI * (r / step).powi(3);
        assert!((tell.filled / full - 1.0).abs() < 0.03, "{:.1} cubes of {full:.1}", tell.filled);
    }
}

/// Height, greatest radius and radius of the foot of a drop at rest that holds this many m³ and meets the floor at this
/// angle, after Young and Laplace: followed from its top down along the surface.
fn at_rest(volume: f64, l: &gnostic_matter::Liquid, gravity: f64, angle: f64) -> [f64; 3] {
    let c = l.density * gravity / l.tension;
    // For a drop whose top bends like a ball of radius b.
    let follow = |b: f64| {
        let (mut x, mut z, mut a, mut v, mut wide) = (1e-9, 0.0, 0.0f64, 0.0, 0.0f64);
        let h = b.min(0.01) / 4000.0;
        while a < angle.to_radians() {
            let turn = 2.0 / b + c * z - if x < 1e-8 { 1.0 / b } else { a.sin() / x };
            let m = a + 0.5 * h * turn;
            v += PI * x * x * m.sin() * h;
            x += m.cos() * h;
            z += m.sin() * h;
            a += turn * h;
            wide = wide.max(x);
        }
        (v, [z, wide, x])
    };
    let (mut lo, mut hi) = (1e-4, 10.0);
    for _ in 0..60 {
        let mid = f64::sqrt(lo * hi);
        if follow(mid).0 < volume { lo = mid } else { hi = mid }
    }
    follow(lo).1
}

#[test]
fn a_melted_cube_comes_to_rest_as_young_and_laplace_say() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    for (name, side, angle) in [("aluminium", 0.014, 140.0), ("gold", 0.010, 120.0), ("silver", 0.006, 160.0)]
    {
        let m = Material::find(name).unwrap();
        let mut liquid = m.liquid(m.melts().unwrap()).unwrap();
        // Thick as syrup, so that it stops swinging soon. Where it ends does not depend on that.
        liquid.viscosity = 0.05 * (liquid.density * liquid.tension * side).sqrt();
        let step = side / 16.0;
        let pool = Pool {
            n: [44, 44, 24],
            step,
            liquid,
            solid: liquid.density,
            cast: liquid.density,
            gravity: 9.81,
            speed: 0.0,
            angles: [angle; 2],
            floor: true,
            held: false,
        };
        let mid = 22.0 * step;
        let half = 0.5 * side;
        let mut f = pour(&gpu, &p, pool, |q| block(q, [mid, mid, 0.0], [half, half, side]), |_| 1.0);
        let began = std::time::Instant::now();
        let steps = (0.5 / pool.beat()) as usize;
        go(&gpu, &p, &mut f, steps);
        let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
        let took = began.elapsed().as_secs_f64();
        let tell = told(&gpu, &f);
        let k = pool.n[0] * (pool.n[1] + 1) / 2;
        let high = {
            let c = (0..pool.n[2]).take_while(|z| phi[k + pool.n[0] * pool.n[1] * z] < 0.0).count();
            let at = |z: usize| phi[k + pool.n[0] * pool.n[1] * z] as f64;
            c as f64 - 0.5 + at(c - 1) / (at(c - 1) - at(c))
        };
        let rows: Vec<f64> = (0..pool.n[2])
            .map(|z| {
                if phi[k + pool.n[0] * pool.n[1] * z] < 0.0 {
                    reach(&phi, pool.n, 0, [22, 22, z]) + 0.5
                } else {
                    0.0
                }
            })
            .collect();
        let wide = rows.iter().fold(0.0f64, |m, r| m.max(*r));
        let foot = 1.5 * rows[0] - 0.5 * rows[1];
        let [h, w, x] = at_rest(tell.filled * step.powi(3), &liquid, 9.81, angle).map(|v| 1e3 * v);
        let mm = 1e3 * step;
        println!(
            "{name}, {angle}°: {:.2} mm high for {h:.2}, {:.2} mm wide for {w:.2}, foot {:.2} for {x:.2}; speed {:.4}, content {:.1}; {steps} steps of {:.0} µs in {took:.2} s",
            high * mm,
            wide * mm,
            foot * mm,
            tell.fast,
            tell.filled,
            1e6 * pool.beat()
        );
        assert!((high * mm / h - 1.0).abs() < 0.025 && (wide * mm / w - 1.0).abs() < 0.04);
        assert!((tell.filled / 4096.0 - 1.0).abs() < 0.005, "{:.1} cubes of 4096", tell.filled);
    }
}

#[test]
fn what_is_still_solid_falls_and_stands_as_one_piece() {
    let (_one, gpu) = card();
    let p = FlowPrograms::new(&gpu);
    let m = Material::find("aluminium").unwrap();
    let liquid = m.liquid(m.melts().unwrap()).unwrap();
    let step = 0.5e-3;
    let pool = Pool {
        n: [32, 32, 40],
        step,
        liquid,
        solid: liquid.density,
        cast: liquid.density,
        gravity: 9.81,
        speed: 0.0,
        angles: [130.0; 2],
        floor: true,
        held: false,
    };
    // A block of 12 x 12 x 10 cubes, 16 cubes above the floor.
    let shape =
        |q: [f64; 3]| block(q, [16.0 * step, 16.0 * step, 21.0 * step], [6.0 * step, 6.0 * step, 5.0 * step]);
    let mut f = pour(&gpu, &p, pool, shape, |_| -1.0);
    let before: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
    let steps = 60;
    go(&gpu, &p, &mut f, steps);
    let t = told(&gpu, &f);
    let want = 9.81 * pool.beat() * pool.beat() / step * (steps as f64 - 1.0);
    println!("after {steps} steps {t:?}, on paper {want:.5}");
    // The first step only finds out that nothing holds it.
    assert!((-t.piece[2] / want - 1.0).abs() < 0.03 && !t.fixed);
    let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
    let sunk = top(&before, pool.n, 16, 16) - top(&phi, pool.n, 16, 16);
    let far = 0.5 * want * steps as f64;
    println!("fell {sunk:.3} cubes, on paper {far:.3}");
    assert!((sunk - far).abs() < 0.05 * far + 0.05);
    go(&gpu, &p, &mut f, 600);
    let (t, phi): (Told, Vec<f32>) = (told(&gpu, &f), wait_for(&gpu, f.surface()).unwrap());
    let (high, corner) = (top(&phi, pool.n, 16, 16), top(&phi, pool.n, 11, 11));
    println!("at last {t:?}, {high:.2} high in the middle, {corner:.2} near a corner");
    assert!(t.piece == [0.0; 3] && t.molten == 0.0);
    assert!((high - 10.0).abs() < 1.0 && (corner - high).abs() < 0.5);
}
#[test]
fn a_solid_piece_sinks_into_its_own_melt() {
    let (_one, gpu) = card();
    let p = FlowPrograms::new(&gpu);
    let m = Material::find("aluminium").unwrap();
    let liquid = m.liquid(m.melts().unwrap()).unwrap();
    let step = 0.8e-3;
    let pool = Pool {
        n: [48, 48, 24],
        step,
        liquid,
        solid: m.density,
        cast: m.density,
        gravity: 9.81,
        speed: 0.0,
        angles: [115.0, 140.0],
        floor: true,
        held: false,
    };
    // A block 16 cubes wide and high; its lower 6 layers are molten.
    let shape =
        |q: [f64; 3]| block(q, [24.0 * step, 24.0 * step, 0.0], [8.0 * step, 8.0 * step, 16.0 * step]);
    let mut f = pour(&gpu, &p, pool, shape, |q| if q[2] < 6.0 * step { 1.2 } else { 0.0 });
    let mut t = Told::default();
    let mut tops = vec![];
    for _ in 0..12 {
        go(&gpu, &p, &mut f, 100);
        let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
        tops.push(top(&phi, pool.n, 24, 24));
        t = told(&gpu, &f);
        println!("{:.0} ms: top at {:.2}, {t:?}", 1e5 * f.beat * tops.len() as f64, tops[tops.len() - 1]);
    }
    let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
    let mid = middle(&phi, pool.n);
    println!("middle at {mid:.2?}");
    // It sinks until it nearly stands on the ground, 10 of its cubes high, with the melt all around it.
    assert!(tops[0] < 15.0 && (tops[11] - 10.0).abs() < 1.5, "{tops:?}");
    assert!((mid[0] - 23.5).abs() < 0.5 && (mid[1] - 23.5).abs() < 0.5, "it slid to {mid:?}");
    // Six layers of melt, and what their warmth can melt besides.
    assert!((0.37..0.5).contains(&t.molten), "{:.3} molten", t.molten);
    let full = 4096.0 * (1.0 + (pool.solid / pool.liquid.density - 1.0) * t.molten);
    assert!((t.filled / full - 1.0).abs() < 0.01, "{:.0} cubes of {full:.0}", t.filled);
}

/// Middle of what is filled, in cubes.
fn middle(phi: &[f32], n: [usize; 3]) -> [f64; 3] {
    let mut sum = [0.0; 4];
    for (c, v) in phi.iter().enumerate() {
        let f = (0.5 - *v as f64).clamp(0.0, 1.0);
        let q = [c % n[0], c / n[0] % n[1], c / n[0] / n[1]];
        (0..3).for_each(|k| sum[k] += f * q[k] as f64);
        sum[3] += f;
    }
    [0, 1, 2].map(|k| sum[k] / sum[3])
}
/// Nothing pushes a drop that floats: whatever its surface does with the solid that is left in it, its middle stays.
#[test]
fn a_floating_drop_cannot_push_itself() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let m = Material::find("aluminium").unwrap();
    let liquid = m.liquid(m.melts().unwrap()).unwrap();
    let step = 0.8e-3;
    let pool = Pool {
        n: [40; 3],
        step,
        liquid,
        solid: liquid.density,
        cast: liquid.density,
        gravity: 0.0,
        speed: 0.0,
        angles: [90.0; 2],
        floor: false,
        held: false,
    };
    // Longer than wide by a third.
    let shape = |q: [f64; 3]| {
        let d = [0, 1, 2].map(|k| (q[k] / step - 20.0) / [8.0, 6.0, 6.0][k]);
        let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        (l - 1.0) * 6.6 * step
    };
    for (what, solid) in [("none", -1.0), ("a third", 5.0), ("a half", 8.0), ("a corner", 100.0)] {
        let heat = |q: [f64; 3]| {
            let x = q.map(|v| v / step - 12.0);
            let cold = if solid > 50.0 { x[0] < 9.0 && x[1] < 9.0 && x[2] < 7.0 } else { x[0] < solid };
            if cold { -0.2 } else { 1.2 }
        };
        let mut f = pour(&gpu, &p, pool, shape, heat);
        let from = middle(&wait_for::<f32>(&gpu, f.surface()).unwrap(), pool.n);
        let mut far = 0.0;
        for _ in 0..8 {
            go(&gpu, &p, &mut f, 100);
            let now = middle(&wait_for::<f32>(&gpu, f.surface()).unwrap(), pool.n);
            let t = told(&gpu, &f);
            println!(
                "{what} solid, {:.0} ms: middle {:.3?}, fast {:.4}, mean {:.4}, piece {:.4?}, molten {:.3}, filled {:.1}",
                1e3 * f.beat * 100.0,
                [0, 1, 2].map(|k| now[k] - from[k]),
                t.fast,
                t.mean,
                t.piece,
                t.molten,
                t.filled
            );
            far = [0, 1, 2].map(|k| now[k] - from[k]).iter().map(|v| v * v).sum::<f64>().sqrt();
        }
        // The drop is 14 cubes across. Before all this was balanced it went as far as 17.
        assert!(far < 2.5, "{what} solid: it went {far:.1} cubes by itself");
    }
}

/// A round cup in the middle of the grid: how deep each cube lies in its wall or its floor, in cubes.
fn cup(n: [usize; 3], step: f64, r: f64, low: f64) -> (Vec<[f64; 3]>, Vec<f32>) {
    let places: Vec<[f64; 3]> = (0..n.iter().product::<usize>())
        .map(|i| [i % n[0], i / n[0] % n[1], i / n[0] / n[1]].map(|v| (v as f64 + 0.5) * step))
        .collect();
    let mid = [0.5 * n[0] as f64 * step, 0.5 * n[1] as f64 * step];
    let walls = places
        .iter()
        .map(|q| (((q[0] - mid[0]).hypot(q[1] - mid[1]) - r).max(low - q[2]) / step) as f32)
        .collect();
    (places, walls)
}
/// How much lower the surface of a melt in a round cup is so far out than in the middle, after Young and Laplace.
fn dip(r: f64, out: f64, l: &gnostic_matter::Liquid, gravity: f64, angle: f64) -> f64 {
    let c = l.density * gravity / l.tension;
    // How steep it is where it comes to the wall, and how low, for a top that bends like a ball of radius b.
    let follow = |b: f64| {
        let (mut x, mut z, mut a, mut there) = (1e-9, 0.0, 0.0f64, 0.0);
        let h = r / 4000.0;
        while x < r && a < 0.5 * PI {
            a += h * (2.0 / b + c * z - if x < 1e-8 { 1.0 / b } else { a.sin() / x });
            x += a.cos() * h;
            z += a.sin() * h;
            if x < out {
                there = z;
            }
        }
        (a, there)
    };
    let (mut lo, mut hi) = (1e-4f64, 10.0);
    for _ in 0..60 {
        let b = (lo * hi).sqrt();
        if follow(b).0 > (angle - 90.0).to_radians() { lo = b } else { hi = b }
    }
    follow(lo).1
}
#[test]
fn a_melt_in_a_cup_meets_its_wall_as_young_and_laplace_say() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    for (name, r, angle) in [("aluminium", 6e-3, 130.0), ("silver", 5e-3, 115.0), ("gold", 4e-3, 140.0)] {
        let m = Material::find(name).unwrap();
        let liquid = m.liquid(m.melts().unwrap()).unwrap();
        let n = [32, 32, 24];
        let step = 2.0 * r / 26.0;
        let pool = Pool {
            n,
            step,
            liquid,
            solid: liquid.density,
            cast: liquid.density,
            gravity: 9.81,
            speed: 0.0,
            angles: [angle; 2],
            floor: true,
            held: false,
        };
        let (places, walls) = cup(n, step, r, 2.0 * step);
        // Filled with a flat surface at first.
        let phi: Vec<f32> = places.iter().map(|q| (q[2] / step - 14.0) as f32).collect();
        let phi: Vec<f32> = phi.iter().zip(&walls).map(|(d, w)| if *w > 3.5 { 7.5 } else { *d }).collect();
        let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, 0.0, 1.0]; phi.len()], &walls);
        let mut tops = vec![];
        for _ in 0..60 {
            go(&gpu, &p, &mut f, 50);
            let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
            // The middle, and close to the wall where it is still well inside: at four fifths of the way.
            let at = |i: usize| {
                0.25 * [[i, 15], [i, 16], [15, i], [16, i]]
                    .iter()
                    .map(|q| top(&phi, n, q[0], q[1]))
                    .sum::<f64>()
            };
            tops.push([at(15), at(28)]);
        }
        let late = &tops[tops.len() / 2..];
        let [mid, side] = [0, 1].map(|k| late.iter().map(|t| t[k]).sum::<f64>() / late.len() as f64);
        let (lower, paper) = (mid - side, dip(r, 12.5 * step, &liquid, 9.81, angle) / step);
        let t = told(&gpu, &f);
        println!("{name}: at the wall {lower:.3} cubes lower than in the middle, on paper {paper:.3}; {t:?}");
        assert!((lower - paper).abs() < 0.1, "{name}: {lower} instead of {paper} cubes");
        assert!(t.waves < 0.001, "{name} does not come to rest: {t:?}");
    }
}
/// In a round cup the edge meets an upright wall, or stays on its floor. The melt has to come to rest there as well.
#[test]
fn a_melt_in_a_cup_comes_to_rest() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let m = Material::find("aluminium").unwrap();
    let liquid = m.liquid(m.melts().unwrap()).unwrap();
    let step = 0.65e-3;
    let n = [40, 40, 24];
    let pool = Pool {
        n,
        step,
        liquid,
        solid: liquid.density,
        cast: liquid.density,
        gravity: 9.81,
        speed: 0.0,
        angles: [115.0, 140.0],
        floor: true,
        held: false,
    };
    let low = 1.5e-3;
    let mid = 20.0 * step;
    let (places, walls) = cup(n, step, 10.5e-3, low);
    let phi: Vec<f32> = places
        .iter()
        .map(|q| (block(*q, [mid, mid, low + 4e-3], [5.5e-3, 5.5e-3, 4e-3]) / step) as f32)
        .collect();
    let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, 0.0, 1.0]; phi.len()], &walls);
    go(&gpu, &p, &mut f, 3000);
    let mut waves = vec![];
    for _ in 0..12 {
        go(&gpu, &p, &mut f, 50);
        waves.push(told(&gpu, &f));
    }
    let calm = waves.iter().map(|t| t.waves).sum::<f64>() / 12.0;
    let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
    let c = middle(&phi, n);
    let last = waves[11];
    println!(
        "after {:.2} s its surface goes {calm:.5} cubes a step, middle at {c:.3?}; {last:?}",
        3600.0 * f.beat
    );
    assert!(calm < 0.003, "its surface still goes {calm} cubes a step");
    assert!((c[0] - 19.5).abs() < 0.3 && (c[1] - 19.5).abs() < 0.3, "it wandered to {c:?}");
    let full = 2.0 * 4e-3 * 11e-3 * 11e-3 / step.powi(3);
    assert!((last.filled / full - 1.0).abs() < 0.03, "{:.0} cubes of {full:.0}", last.filled);
}

/// Water in a glass comes to rest at any height, also where its flat surface lies right in the middles of a layer of cubes.
#[test]
fn a_level_surface_lies_still_at_any_height() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let liquid = Material::find("water").unwrap().liquid(293.15).unwrap();
    let step = 1.6e-3;
    let n = [32, 32, 16];
    let (places, walls) = cup(n, step, 22.0e-3, 1.6e-3);
    let mid = 16.0 * step;
    let clings = [0.0, 0.2, 0.35, 0.45, 0.5, 0.55, 0.65, 0.8].map(|part| (part, [25.0, 55.0]));
    // Where the wall does not hold it, a level surface right at the middles of the cubes is the hardest to calm.
    let free = [0.45, 0.5, 0.52].map(|part| (part, [90.0; 2]));
    for (part, angles) in clings.into_iter().chain(free) {
        let pool = Pool {
            n,
            step,
            liquid,
            solid: liquid.density,
            cast: liquid.density,
            gravity: 9.81,
            speed: 0.0,
            angles,
            floor: true,
            held: true,
        };
        let top = (9.0 + part) * step;
        // It begins a little aslant and sways.
        let phi: Vec<f32> =
            places.iter().map(|q| ((q[2] - top - 0.03 * (q[0] - mid)) / step) as f32).collect();
        let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, 0.0, 1.0]; phi.len()], &walls);
        go(&gpu, &p, &mut f, 4000);
        let forms: Vec<Vec<f32>> = (0..12)
            .map(|_| {
                go(&gpu, &p, &mut f, 25);
                wait_for(&gpu, f.surface()).unwrap()
            })
            .collect();
        // How far the surface still goes up and down.
        let near = (0..phi.len()).filter(|c| walls[*c] <= 0.0 && forms[0][*c].abs() < 0.8);
        let spans: Vec<f32> = near
            .map(|c| {
                let all = forms.iter().map(|p| p[c]);
                all.clone().fold(f32::MIN, f32::max) - all.fold(f32::MAX, f32::min)
            })
            .collect();
        let mean = spans.iter().sum::<f32>() / spans.len() as f32;
        println!(
            "{angles:?}, {part:.2} of a cube higher: goes {mean:.4} cubes up and down; {:?}",
            told(&gpu, &f)
        );
        assert!(mean < 0.02, "at {part} it still goes {mean} cubes up and down");
    }
}

/// Water on a metal block. Poured, it creeps on until its edge meets the block at no more than 55°, and there it stays: also
/// right beside the edge of the block, which draws nothing. A puddle that is flatter, but not as flat as 25°, does not move.
#[test]
fn an_edge_clings_between_its_two_angles() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let liquid = Material::find("water").unwrap().liquid(293.15).unwrap();
    let step = 0.75e-3;
    let n = [88, 88, 12];
    let wide = 32.0;
    // How deep a cube lies in the block, which is 64 cubes wide and 4 high.
    let mid = 44.0;
    let places: Vec<[f64; 3]> = (0..n.iter().product())
        .map(|i| [i % n[0], i / n[0] % n[1], i / n[0] / n[1]].map(|v| v as f64 + 0.5))
        .collect();
    let walls: Vec<f32> =
        places.iter().map(|q| -block(*q, [mid, mid, 0.0], [wide, wide, 4.0]) as f32).collect();
    let pool = Pool {
        n,
        step,
        liquid,
        solid: liquid.density,
        cast: liquid.density,
        gravity: 9.81,
        speed: 0.0,
        angles: [25.0, 55.0],
        floor: true,
        held: false,
    };
    // Cubes of the lowest layer that are wet, at first and later on; and how many lie beside the block.
    let covers = |r: f64, high: f64, aside: f64| {
        let phi: Vec<f32> = places
            .iter()
            .map(|q| {
                let far = (q[0] - mid - aside).hypot(q[1] - mid) - r / step;
                far.max(q[2] - 4.0 - high / step).max(4.0 - q[2]) as f32
            })
            .collect();
        let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, 0.0, 1.0]; phi.len()], &walls);
        let layer = n[0] * n[1];
        [0, 3000, 3000].map(|steps| {
            go(&gpu, &p, &mut f, steps);
            let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
            let wet = |c: &usize| walls[*c] <= 0.0 && phi[*c] < 0.0;
            let on = (4 * layer..5 * layer).filter(wet).count() as f64;
            (on, (0..4 * layer).filter(wet).count())
        })
    };
    // In the lowest layer it is as wide as half a cube above the ground.
    let paper = |r: f64, high: f64, angle: f64| {
        let foot =
            at_rest(PI * r * r * high, &liquid, 9.81, angle)[2] / step - 0.5 / angle.to_radians().tan();
        PI * foot * foot
    };
    let (r, high) = (20e-3, 1.6e-3);
    let [first, then, last] = covers(r, high, 0.0);
    println!(
        "flat: {} cubes, then {}, {}; 55° {:.0}, 25° {:.0}",
        first.0,
        then.0,
        last.0,
        paper(r, high, 55.0),
        paper(r, high, 25.0)
    );
    assert!((last.0 / first.0 - 1.0).abs() < 0.05 && last.1 == 0, "{first:?} became {last:?}");

    let (r, high) = (13e-3, 2.4e-3);
    let most = paper(r, high, 55.0);
    for aside in [0.0, 10.0] {
        let [first, then, last] = covers(r, high, aside);
        println!("poured {aside} aside: {} cubes, then {}, {}; 55° {most:.0}", first.0, then.0, last.0);
        assert!((0.88..1.05).contains(&(last.0 / most)), "{} cubes instead of {most:.0}", last.0);
        assert!((last.0 / then.0 - 1.0).abs() < 0.03, "it creeps on: {then:?}, {last:?}");
        assert!(last.1 == 0, "{} cubes hang over the edge", last.1);
    }
}

/// A drop of water that falls onto a block has a round edge afterwards, though the grid is not round.
#[test]
fn a_drop_lands_and_stays_round() {
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let liquid = Material::find("water").unwrap().liquid(293.15).unwrap();
    let step = 0.2e-3;
    let n = [64, 64, 28];
    let mid = 32.0;
    let places: Vec<[f64; 3]> = (0..n.iter().product())
        .map(|i| [i % n[0], i / n[0] % n[1], i / n[0] / n[1]].map(|v| v as f64 + 0.5))
        .collect();
    let walls: Vec<f32> =
        places.iter().map(|q| -block(*q, [mid, mid, 0.0], [30.0, 30.0, 4.0]) as f32).collect();
    let pool = Pool {
        n,
        step,
        liquid,
        solid: liquid.density,
        cast: liquid.density,
        gravity: 9.81,
        speed: 0.37,
        angles: [25.0, 55.0],
        floor: true,
        held: false,
    };
    let phi: Vec<f32> =
        places.iter().map(|q| ((q[0] - mid).hypot(q[1] - mid).hypot(q[2] - 15.0) - 10.0) as f32).collect();
    let falls = (-pool.speed * pool.beat() / step) as f32;
    let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, falls, 1.0]; phi.len()], &walls);
    go(&gpu, &p, &mut f, (0.3 / pool.beat()) as usize);
    let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
    // How far the edge is from the middle in 32 directions, in the lowest layer.
    let at = |x: f64, y: f64| {
        let (i, j) = ((x - 0.5).floor(), (y - 0.5).floor());
        let (s, t) = (x - 0.5 - i, y - 0.5 - j);
        let v = |a: f64, b: f64| phi[(i + a) as usize + n[0] * ((j + b) as usize + n[1] * 4)] as f64;
        (v(0.0, 0.0) * (1.0 - s) + v(1.0, 0.0) * s) * (1.0 - t)
            + (v(0.0, 1.0) * (1.0 - s) + v(1.0, 1.0) * s) * t
    };
    let edge: Vec<f64> = (0..32)
        .map(|k| {
            let (s, c) = (PI * k as f64 / 16.0).sin_cos();
            (0..290).map(|r| 0.1 * r as f64).find(|r| at(mid + r * c, mid + r * s) >= 0.0).unwrap()
        })
        .collect();
    let mean = edge.iter().sum::<f64>() / 32.0;
    let off = (edge.iter().map(|r| (r / mean - 1.0).powi(2)).sum::<f64>() / 32.0).sqrt();
    println!("its edge is {mean:.1} cubes from the middle, {:.1} % off a circle: {edge:.1?}", 100.0 * off);
    assert!(off < 0.025);
}

/// A melt that is equally warm all over washes around in a cup: it stays so, also in the cubes along the wall that empty and
/// fill again.
#[test]
fn a_wall_does_not_change_how_warm_a_melt_is() {
    let (_one, gpu) = card();
    let p = FlowPrograms::new(&gpu);
    let m = Material::find("aluminium").unwrap();
    let liquid = m.liquid(m.melts().unwrap()).unwrap();
    let step = 0.65e-3;
    let n = [40, 40, 24];
    let pool = Pool {
        n,
        step,
        liquid,
        solid: liquid.density,
        cast: liquid.density,
        gravity: 9.81,
        speed: 0.0,
        angles: [115.0, 140.0],
        floor: true,
        held: false,
    };
    let low = 1.5e-3;
    let mid = 20.0 * step;
    let (places, walls) = cup(n, step, 10.5e-3, low);
    let phi: Vec<f32> = places
        .iter()
        .map(|q| (block(*q, [mid - 4e-3, mid - 2e-3, low + 6e-3], [3e-3, 4e-3, 6e-3]) / step) as f32)
        .collect();
    // Three heats of fusion above the solid.
    let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, 0.0, 3.0]; phi.len()], &walls);
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    for _ in 0..20 {
        go(&gpu, &p, &mut f, 50);
        let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
        let speed: Vec<[f32; 4]> = wait_for(&gpu, f.speed()).unwrap();
        for ((v, d), _) in speed.iter().zip(&phi).zip(&walls).filter(|c| *c.0.1 < 0.0 && *c.1 <= 0.0) {
            (least, most) = (least.min(v[3]), most.max(v[3]));
            assert!(d.is_finite());
        }
    }
    println!("heat from {least:.4} to {most:.4}");
    assert!(
        (least - 3.0).abs() < 0.01 && (most - 3.0).abs() < 0.01,
        "heat from {least} to {most} instead of 3"
    );
}

/// A block whose lowest cubes have melted: its weight is not enough to press them out against the pull of their surface, so
/// it stands on them, and nothing gets lost.
#[test]
fn a_block_stands_on_a_thin_film_of_its_melt() {
    let (_one, gpu) = card();
    let p = FlowPrograms::new(&gpu);
    let m = Material::find("aluminium").unwrap();
    let liquid = m.liquid(m.melts().unwrap()).unwrap();
    let step = 0.75e-3;
    let n = [40, 40, 24];
    for in_cup in [false, true] {
        for thick in [1.0, 2.0] {
            let low = if in_cup { 2.0 * step } else { 0.0 };
            let pool = Pool {
                n,
                step,
                liquid,
                solid: m.density,
                cast: m.density,
                gravity: 9.81,
                speed: 0.0,
                angles: [115.0, 140.0],
                floor: true,
                held: false,
            };
            let mid = 20.0 * step;
            let (places, mut walls) = cup(n, step, 10.5e-3, low);
            if !in_cup {
                walls.fill(-9.0);
            }
            let half = 8.0 * step;
            let phi: Vec<f32> = places
                .iter()
                // It stands: no surface runs between it and the ground.
                .map(|q| (block(*q, [mid, mid, low - 6.0 * step], [half, half, 20.0 * step]) / step) as f32)
                .collect();
            let speed: Vec<[f32; 4]> = places
                .iter()
                .map(|q| [0.0, 0.0, 0.0, if q[2] < low + thick * step { 1.0 } else { 0.0 }])
                .collect();
            let mut f = Flow::new(&gpu, &p, pool, &phi, &speed, &walls);
            let full = 16.0 * 16.0 * 14.0;
            for _ in 0..10 {
                go(&gpu, &p, &mut f, 50);
                let t = told(&gpu, &f);
                // What melts takes more room.
                let should = full * (1.0 + (m.density / liquid.density - 1.0) * t.molten);
                assert!(
                    (t.filled / should - 1.0).abs() < 0.012,
                    "in a cup: {in_cup}, {thick} thick: {t:?} for {should}"
                );
            }
            let t = told(&gpu, &f);
            println!(
                "in a cup: {in_cup}, {thick} thick: {:.0} cubes, {:.3} molten, {t:?}",
                t.filled, t.molten
            );
            assert!(t.piece[2].abs() < 1e-3, "it still sinks: {t:?}");
        }
    }
}

/// A ball dips into a glass of water, stays there and comes out again: the water rises by as much as the ball pushes aside,
/// none of it gets lost, and it comes to rest. While the ball is fast the steps are shorter.
#[test]
fn water_makes_room_for_a_ball() {
    use gnostic_engine::{shape::Solid, vec::Pose};
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let liquid = Material::find("water").unwrap().liquid(293.15).unwrap();
    let (step, n) = (1.2e-3, [48, 48, 48]);
    let layer = n[0] * n[1];
    let (low, deep) = (3.0 * step, 22.3);
    let (places, walls) = cup(n, step, 20.0 * step, low);
    let phi: Vec<f32> = places.iter().map(|q| (q[2] / step - 3.0 - deep) as f32).collect();
    let pool = Pool {
        n,
        step,
        liquid,
        solid: liquid.density,
        cast: liquid.density,
        gravity: 9.81,
        speed: 0.1,
        angles: [25.0, 55.0],
        floor: true,
        held: false,
    };
    let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, 0.0, 1.0]; phi.len()], &walls);
    let area = walls[10 * layer..11 * layer].iter().filter(|w| **w <= 0.0).count() as f64;
    let r = 7.0;
    let wade = Wade::new(&gpu, &p.wade, &f, &[&Solid::ball(2.0 * r * step)], [0.0; 3], &walls);
    f.wades(&gpu, wade);
    let at = |z: f64| Pose { at: [25.7 * step, 23.6 * step, z * step], ..Pose::default() };
    let usual = f.beat;
    let (above, under) = (3.0 + deep + 1.3 * r, 3.0 + 0.45 * deep);
    let mut z = above;
    let (mut most, mut off) = (0.0f64, 0.0);
    let mut water = 0.0f64;
    // Goes there at so many m/s and stays until so many seconds are over. Says how high the water stands in the middle, how
    // fast it got, and how many cubes below its level hold air.
    let mut go_on = |to: f64, fast: f64, seconds: f64| {
        let (mut time, mut quick, mut level, mut air) = (0.0, 0.0f64, 0.0, 0);
        while time < seconds {
            let quickest = water.max(if z == to { 0.0 } else { fast });
            let beat = (0.25 * step / quickest).min(usual).min(1.5 * f.beat);
            f.pace(&gpu, beat);
            let strides: Vec<Vec<Stride>> = (0..16)
                .map(|_| {
                    let was = z;
                    z += (to - z).clamp(-fast * beat / step, fast * beat / step);
                    vec![[at(was), at(z)]]
                })
                .collect();
            let mut e = gpu.device.create_command_encoder(&Default::default());
            f.swim(&gpu, &p, &mut e, &strides, 1);
            gpu.queue.submit([e.finish()]);
            time += 16.0 * beat;
            let t = told(&gpu, &f);
            off = (t.filled / (deep * area) - 1.0).abs();
            most = most.max(off);
            water = t.fast * step / beat;
            quick = quick.max(water);
            if time >= seconds {
                let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
                assert!(phi.iter().all(|v| v.is_finite()));
                let open = (0..layer).filter(|c| walls[c + 10 * layer] < -4.0);
                let mut all: Vec<f64> = open.map(|c| top(&phi, n, c % n[0], c / n[0])).collect();
                // Here and there a drop hangs on the ball.
                all.sort_by(f64::total_cmp);
                level = all[all.len() / 2];
                air = (0..phi.len())
                    .filter(|c| {
                        let q = [c % n[0], c / n[0] % n[1], c / layer].map(|v| v as f64 + 0.5);
                        let far = ((q[0] - 25.7).powi(2) + (q[1] - 23.6).powi(2) + (q[2] - z).powi(2)).sqrt();
                        walls[*c] <= 0.0 && phi[*c] > 0.0 && q[2] < 2.0 + deep && far > r
                    })
                    .count();
                println!(
                    "{:.2} s, ball at {z:.1}: water at {level:.3} cubes, at most {quick:.3} m/s, now {water:.4}, {air} cubes of air in it",
                    time
                );
            }
        }
        (level, quick, air)
    };
    let (calm, ..) = go_on(above, 1.0, 0.8);
    let (_, splash, behind) = go_on(under, 0.7, 0.04);
    let (_, back, closed) = go_on(under, 0.7, 0.06);
    let (full, ..) = go_on(under, 0.7, 1.5);
    let (_, still, _) = go_on(under, 0.7, 0.2);
    go_on(above, 0.3, 0.15);
    let (again, ..) = go_on(above, 0.3, 1.5);
    let rises = 4.0 / 3.0 * PI * r.powi(3) / area;
    println!(
        "{:.3} ms a step; splashes with {splash:.2} and {back:.2} m/s, rises by {:.3} cubes instead of {rises:.3}, falls back to {:+.3}; {:.2} % off at most, {:.2} % in the end",
        1e3 * usual,
        full - calm,
        again - calm,
        100.0 * most,
        100.0 * off
    );
    // Its edge clings to the glass, and stands steeper after the water has gone up and down than before.
    assert!((full - calm - rises).abs() < 0.2 && (again - calm).abs() < 0.2);
    assert!(splash.max(back) > 0.5 && splash.max(back) < 2.5 && still < 0.03);
    // While it splashes, drops smaller than a cube are lost for a moment: 2 to 4 %, and which is a matter of chance.
    assert!(most < 0.06 && off < 0.005);
    // Water wets the ball, and lets no air down behind it: the ball itself has 1,437 cubes.
    assert!(behind.max(closed) < 60);
}

/// A disc that is pushed into water at a steady speed leaves a hole behind it, which closes about half way down. That takes
/// 2.3 (Glasheen and McMahon, 1996) or 2.49 (Bergmann and others, 2009) times the root of its radius over gravity; the place
/// is 1.10 radii times the root of the Froude number deep, and the hole gets about 1.3 times as wide as the disc.
#[test]
fn a_hole_closes_behind_a_disc() {
    use gnostic_engine::{shape::Solid, vec::Pose};
    let (_one, gpu) = card();
    if too_slow(&gpu) {
        return;
    }
    let p = FlowPrograms::new(&gpu);
    let liquid = Material::find("water").unwrap().liquid(293.15).unwrap();
    let (gravity, fast) = (9.81f64, 1.0);
    for wide in [0.02f64, 0.01] {
        let step = wide / 8.0;
        let froude = fast * fast / (gravity * wide);
        let unit = (wide / gravity).sqrt();
        let deep = (2.9 * fast * unit / step).ceil() + 4.0;
        let n = [96, 96, (16usize + deep as usize).next_multiple_of(4)];
        let layer = n[0] * n[1];
        let (places, walls) = cup(n, step, 45.5 * step, 3.0 * step);
        let phi: Vec<f32> = places.iter().map(|q| (q[2] / step - 3.0 - deep) as f32).collect();
        let pool = Pool {
            n,
            step,
            liquid,
            solid: liquid.density,
            cast: liquid.density,
            gravity,
            speed: 0.1,
            angles: [25.0, 55.0],
            floor: true,
            held: false,
        };
        let mut f = Flow::new(&gpu, &p, pool, &phi, &vec![[0.0, 0.0, 0.0, 1.0]; phi.len()], &walls);
        let thick = 1.5 * step;
        let disc = Solid::disc(2.0 * wide, thick);
        let wade = Wade::new(&gpu, &p.wade, &f, &[&disc], [0.0; 3], &walls);
        f.wades(&gpu, wade);
        // By how much its underside is below the level of the water.
        let at = |down: f64| {
            let high = (3.0 + deep) * step - down + 0.5 * thick;
            Pose { at: [48.0 * step, 48.0 * step, high], ..Pose::default() }
        };
        let holds = deep * walls[4 * layer..5 * layer].iter().filter(|w| **w <= 0.0).count() as f64;
        let (mut water, mut down, mut off) = (0.0, -step, 0.0f64);
        let usual = f.beat;
        // When the hole was as narrow as this, in radii, how far down, and how wide it ever got below the level.
        let (mut neck, mut most) = ((0.0, 1.0, 0.0), 0.0f64);
        while neck.1 > 0.0 {
            assert!(down < 2.8 * fast * unit, "it does not close");
            let beat = (0.25 * step / f64::max(water, fast)).min(usual).min(1.5 * f.beat);
            f.pace(&gpu, beat);
            let strides: Vec<Vec<Stride>> = (0..4)
                .map(|_| {
                    let was = down;
                    down += fast * beat;
                    vec![[at(was), at(down)]]
                })
                .collect();
            let mut e = gpu.device.create_command_encoder(&Default::default());
            f.swim(&gpu, &p, &mut e, &strides, 1);
            gpu.queue.submit([e.finish()]);
            let t = told(&gpu, &f);
            water = t.fast * step / beat;
            off = off.max((t.filled / holds - 1.0).abs());
            if down < 1.2 * fast * unit {
                continue;
            }
            let phi: Vec<f32> = wait_for(&gpu, f.surface()).unwrap();
            // From half a radius below the level to a little above the disc.
            let holes = (4..(down / step) as usize - 4).map(|k| {
                let low = (2 + deep as usize - k) * layer;
                let air = (low..low + layer).filter(|c| walls[*c] <= 0.0 && phi[*c] > 0.0).count();
                ((air as f64 / PI).sqrt() * step / wide, (k as f64 + 0.5) * step)
            });
            let holes: Vec<(f64, f64)> = holes.collect();
            most = holes.iter().map(|h| h.0).fold(most, f64::max);
            let least = holes.iter().map(|h| h.0).fold(f64::MAX, f64::min);
            // In the end it closes along a stretch at nearly the same time, and where first is a matter of chance: a disc
            // faster by a ten-thousandth moves the place by a third. So the place counts where it was narrowest just before.
            let all: Vec<f64> = holes.iter().filter(|h| h.0 < least + 0.1).map(|h| h.1).collect();
            let middle = all.iter().sum::<f64>() / all.len() as f64;
            neck = (down / fast, least, if least > 0.1 { middle } else { neck.2 });
        }
        let (time, place) = (neck.0 / unit, neck.2 / (wide * froude.sqrt()));
        println!(
            "Fr {froude:.1}: closes after {:.1} ms, {time:.2} times the root, {:.1} mm down, {place:.2} times the other; at most {most:.2} radii wide, {:.2} % of the water off",
            1e3 * neck.0,
            1e3 * neck.2,
            100.0 * off
        );
        assert!(time > 2.15 && time < 2.6 && place > 0.8 && place < 1.25);
        assert!(most > 1.2 && most < 1.7 && off < 0.01);
    }
}
