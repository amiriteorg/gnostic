//! Currents that warmth sets up, against what is known about them.
use gnostic_engine::gpu::*;
use gnostic_matter::Liquid;
use std::sync::{Mutex, MutexGuard};

/// The card, for one test at a time: Windows' own software card breaks when several programs open it at once.
fn card() -> (MutexGuard<'static, ()>, Gpu) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (one, pollster::block_on(Gpu::alone()).expect("a graphics card"))
}
/// A flat box between a warm wall on the left and a cold one on the right, `cubes` wide and high.
struct Cell {
    flow: Flow,
    n: [usize; 3],
    heat: Vec<[f32; 4]>,
    /// Share of the difference that crosses a cube in one second.
    spreads: f64,
    step: f64,
    seconds: f64,
}
const SIDE: f64 = 0.01;
const PRANDTL: f64 = 0.71;
impl Cell {
    fn new(gpu: &Gpu, p: &FlowPrograms, cubes: usize, rayleigh: f64) -> Self {
        const LIGHTER: f64 = 0.01;
        let (g, step, density) = (9.81, SIDE / cubes as f64, 1000.0);
        let thin = (PRANDTL * g * LIGHTER * SIDE.powi(3) / rayleigh).sqrt();
        let n = [cubes + 2, 4, cubes + 2];
        let pool = Pool {
            n,
            step,
            liquid: Liquid { density, tension: 0.07, viscosity: thin * density },
            solid: density,
            cast: 0.0,
            gravity: g,
            speed: 0.01,
            angles: [90.0; 2],
            floor: true,
            held: false,
        };
        let wall = |i: usize| {
            let q = [i % n[0], i / n[0] / n[1]];
            q.iter().any(|v| *v == 0 || *v == cubes + 1)
        };
        let count = n.iter().product();
        let walls: Vec<f32> = (0..count)
            .map(|i| {
                let q = [i % n[0], i / n[0] / n[1]].map(|v| v as f32);
                if wall(i) {
                    0.5
                } else {
                    -q.map(|v| (v - 0.5).min(cubes as f32 + 0.5 - v)).into_iter().fold(9.0, f32::min)
                }
            })
            .collect();
        let heat: Vec<[f32; 4]> =
            (0..count).map(|i| [0.0, 0.0, 0.0, 2.0 - ((i % n[0]) as f32 - 0.5) / cubes as f32]).collect();
        let mut flow = Flow::new(gpu, p, pool, &vec![-5.0; count], &heat, &walls);
        flow.floats(
            gpu,
            p,
            Floats::of([0.9, 2.1], |h| [density * (1.0 - LIGHTER * (h - 1.5)), thin * density]),
        );
        Self { flow, n, heat, spreads: thin / PRANDTL / (step * step), step, seconds: 0.0 }
    }
    /// The longest step that the flow can take now, in seconds.
    fn stride(&self) -> f64 {
        let fast =
            self.heat.iter().map(|u| u[..3].iter().map(|v| v * v).sum::<f32>()).fold(0.0, f32::max).sqrt();
        self.flow.stride([1.0, 2.0], fast as f64 * self.step / self.flow.beat)
    }
    /// The flow goes on, and the heat that spreads by itself meanwhile. How much came in from the warm wall, as a multiple of
    /// what would if the liquid stood still.
    fn go(&mut self, gpu: &Gpu, p: &FlowPrograms, Slow { seconds: time, steps }: Slow) -> [f64; 2] {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        self.flow.drift(gpu, p, &mut e, time, steps);
        gpu.queue.submit([e.finish()]);
        self.heat = wait_for::<[f32; 4]>(gpu, self.flow.speed()).unwrap();
        let [a, b, c] = self.n;
        let parts = (time * self.spreads / 0.15).ceil();
        let by = (time * self.spreads / parts) as f32;
        let mut came = 0.0;
        for _ in 0..parts as usize {
            let was: Vec<f32> = self.heat.iter().map(|u| u[3]).collect();
            for k in 1..c - 1 {
                for j in 0..b {
                    for i in 1..a - 1 {
                        let q = i + a * (j + b * k);
                        let own = was[q];
                        let left = if i == 1 { 2.0 * (2.0 - own) } else { was[q - 1] - own };
                        let right = if i == a - 2 { 2.0 * (1.0 - own) } else { was[q + 1] - own };
                        let below = if k == 1 { 0.0 } else { was[q - a * b] - own };
                        let above = if k == c - 2 { 0.0 } else { was[q + a * b] - own };
                        self.heat[q][3] += by * (left + right + below + above);
                        if i == 1 {
                            came += (by * left) as f64;
                        }
                    }
                }
            }
        }
        gpu.queue.write_buffer(self.flow.speed(), 0, bytemuck::cast_slice(&self.heat));
        self.seconds += time;
        // Standing still, the whole difference lies across all cubes of the width.
        [came / (time * self.spreads * (b * (c - 2)) as f64) * (a - 2) as f64, time]
    }
}

/// De Vahl Davis, Int. J. Numer. Methods Fluids 3, 249 (1983): a square between a warm and a cold wall, air.
#[test]
fn a_box_warmed_from_the_side_carries_as_much_heat_as_it_should() {
    let (_one, gpu) = card();
    let p = FlowPrograms::new(&gpu);
    for (rayleigh, cubes, known, allowed, lasts) in [
        (1e3, 24, 1.118, 0.02, 0.5),
        (1e4, 32, 2.243, 0.03, 0.3),
        (1e5, 48, 4.519, 0.03, 0.2),
        (1e6, 64, 8.800, 0.05, 0.1),
    ] {
        // Without a graphics card the largest takes as long as all others together, several times.
        if gpu.basic() && cubes > 32 {
            continue;
        }
        let mut cell = Cell::new(&gpu, &p, cubes, rayleigh);
        let whole = lasts * (cubes * cubes) as f64 / cell.spreads;
        let (mut sum, mut time, mut steps) = (0.0, 0.0, 0);
        let clock = std::time::Instant::now();
        while cell.seconds < whole {
            let two = Slow { seconds: 2.0 * cell.stride(), steps: 2 };
            let [came, dt] = cell.go(&gpu, &p, two);
            steps += 2;
            if cell.seconds > 0.75 * whole {
                sum += came * dt;
                time += dt;
            }
        }
        let fast =
            cell.heat.iter().map(|u| u[2].abs()).fold(0.0, f32::max) as f64 * cell.step / cell.flow.beat;
        let fast = fast * SIDE / (cell.spreads * cell.step * cell.step);
        println!(
            "Ra {rayleigh:.0e}, {cubes} cubes: Nu {:.3}, known {known}; fastest up {fast:.1}; {steps} steps in {:.1} s",
            sum / time,
            clock.elapsed().as_secs_f64()
        );
        assert!((sum / time / known - 1.0).abs() < allowed);
    }
}

/// Pictures never follow each other evenly, least of all on a card that has other work as well. That must not change how much
/// heat a liquid carries.
#[test]
fn uneven_pictures_do_not_stir_it() {
    let (_one, gpu) = card();
    let p = FlowPrograms::new(&gpu);
    let mut cell = Cell::new(&gpu, &p, 24, 1e5);
    let whole = 0.3 * (24 * 24) as f64 / cell.spreads;
    while cell.seconds < whole {
        let two = Slow { seconds: 2.0 * cell.stride(), steps: 2 };
        cell.go(&gpu, &p, two);
    }
    let mut means = vec![];
    // In the longest steps that the flow could take now.
    for pictures in
        [&[1.0][..], &[0.4, 0.4, 3.0, 0.1, 0.002, 1.2, 0.03], &[0.02, 0.02, 0.02, 0.02, 0.02, 2.5]]
    {
        let (mut pace, mut sum, mut time) = (Pace::default(), 0.0, 0.0);
        let (mut due, began) = (0.0, cell.seconds);
        let mut all = pictures.iter().cycle();
        while time < 0.15 * whole {
            let stride = cell.stride();
            let gone = all.next().expect("for ever") * stride;
            due += gone;
            if let Some(slow) = pace.on(gone, stride, gone) {
                let [came, dt] = cell.go(&gpu, &p, slow);
                (sum, time) = (sum + came * dt, time + dt);
            }
        }
        // Nothing of the time is left out.
        assert!((due - (cell.seconds - began)).abs() < 8.0 * cell.stride());
        means.push(sum / time);
    }
    println!("heat across, by even pictures and two kinds of uneven ones: {means:.3?}");
    assert!(means.iter().all(|m| (m / means[0] - 1.0).abs() < 0.01));
}

/// A warm ball of water rises through a small tank: with long steps under a lid that lies still much as with short ones under
/// a surface that may move. What `flow.wgsl` does against waves two cubes long in every one of its steps holds back such
/// small eddies too.
#[test]
fn long_steps_go_where_short_ones_do() {
    let (_one, gpu) = card();
    let p = FlowPrograms::new(&gpu);
    let (n, step, density) = ([32usize, 32, 32], 0.5e-3, 1000.0);
    let pool = Pool {
        n,
        step,
        liquid: Liquid { density, tension: 0.07, viscosity: 1e-3 },
        solid: density,
        cast: density,
        gravity: 9.81,
        speed: 0.01,
        angles: [90.0; 2],
        floor: true,
        held: false,
    };
    let places: Vec<[f32; 3]> =
        (0..32 * 32 * 32).map(|i| [i % 32, i / 32 % 32, i / 1024].map(|v| v as f32)).collect();
    let phi: Vec<f32> = places.iter().map(|q| q[2] - 27.7).collect();
    let walls: Vec<f32> =
        places.iter().map(|q| -q[..2].iter().map(|v| (v - 1.5).min(29.5 - v)).fold(9.0, f32::min)).collect();
    let warm = |q: &[f32; 3]| {
        let far = [q[0] - 15.5, q[1] - 15.5, q[2] - 8.0].iter().map(|v| v * v).sum::<f32>().sqrt();
        0.1 * (0.5 * (6.5 - far)).clamp(0.0, 1.0)
    };
    let speed: Vec<[f32; 4]> = places.iter().map(|q| [0.0, 0.0, 0.0, 1.2 + warm(q)]).collect();
    let mut rose = vec![];
    for long in [true, false] {
        let mut f = Flow::new(&gpu, &p, pool, &phi, &speed, &walls);
        f.floats(&gpu, &p, Floats::of([1.0, 2.0], |h| [density * (1.0 - 0.05 * (h - 1.2)), 1e-3]));
        let mut seconds = 0.0;
        while seconds < 0.6 {
            let mut e = gpu.device.create_command_encoder(&Default::default());
            if long {
                f.drift(&gpu, &p, &mut e, 0.02, 2);
                seconds += 0.02;
            } else {
                f.lift(&gpu, 20);
                f.run(&p, &mut e, 20, 1);
                seconds += 20.0 * f.beat;
            }
            gpu.queue.submit([e.finish()]);
        }
        let now: Vec<[f32; 4]> = wait_for(&gpu, f.speed()).unwrap();
        let (mut sum, mut high) = (0.0, 0.0);
        for (q, u) in places.iter().zip(&now).filter(|(q, _)| q[2] < 27.0 && q[0] > 1.5 && q[0] < 29.5) {
            let heat = (u[3] - 1.2).max(0.0) as f64;
            (sum, high) = (sum + heat, high + heat * q[2] as f64);
        }
        let fast = now.iter().map(|u| u[2]).fold(0.0, f32::max) as f64 * step / f.beat;
        println!(
            "long {long}: middle of the heat at {:.2} cubes, {:.1} mm/s, {sum:.1} in all",
            high / sum,
            1e3 * fast
        );
        rose.push([high / sum - 8.0, fast]);
    }
    assert!(rose[0][0] > 4.0, "it stays where it was");
    for (long, short) in rose[0].into_iter().zip(rose[1]) {
        assert!((1.0..1.35).contains(&(long / short)), "{rose:?}");
    }
}
