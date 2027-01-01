//! The air over what is warm: it takes along all the heat that it gets, and rises as fast as it should.
use gnostic_engine::{World, gpu::*, heat::air};
use std::sync::{Mutex, MutexGuard};

/// The card, for one test at a time.
fn card() -> (MutexGuard<'static, ()>, Gpu) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (one, pollster::block_on(Gpu::alone()).expect("a graphics card"))
}
/// A world that does not change, and the air in it.
struct Still {
    gpu: Gpu,
    world: World,
    heater: Heater,
    eye: Eye,
    glow: Glow,
    air: Air,
}
impl Still {
    fn new(gpu: Gpu, text: &str, cubes: f64) -> Self {
        let world = World::read(text).unwrap();
        let heater = Heater::new(&gpu, &world, 4000);
        let eye = Eye::new(&gpu, &world, &heater, wgpu::TextureFormat::Rgba8Unorm);
        let glow = Glow::new(&gpu, &GlowPrograms::new(&gpu), &world, &heater, &eye);
        let mut air = Air::with(&gpu, &AirPrograms::new(&gpu), &world, &heater, cubes);
        air.draught = 0.0;
        println!("{:?} cubes of {:.3} mm", air.n, 1e3 * air.step);
        Self { gpu, world, heater, eye, glow, air }
    }
    fn run(&mut self, seconds: f64) {
        self.go(seconds, &[1.0 / 60.0], true);
    }
    /// Goes on in pictures of so many seconds, one after the other and over again, and hears how fast the air is by now, or does
    /// not.
    fn go(&mut self, seconds: f64, pictures: &[f64], hears: bool) {
        let mut left = seconds;
        for dt in pictures.iter().cycle() {
            if left < 1e-4 {
                break;
            }
            left -= dt;
            let (world, heater, glow, eye) = (&self.world, &self.heater, &self.glow, &self.eye);
            let mut e = self.gpu.device.create_command_encoder(&Default::default());
            let around = Around { world, heater, glow, eye, moves: None, span: 0.0, feeds: true };
            self.air.run(&self.gpu, &mut e, *dt, None, &around);
            self.gpu.queue.submit([e.finish()]);
            self.air.ask();
            self.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if hears {
                self.air.hear();
            }
        }
    }
}
/// What a cubic metre of air of any warmth takes for each share by which it gets lighter, J.
const SWELLS: f64 = 101_325.0 * 1006.0 / 287.05;

/// Watts that go up through every layer of faces, and that are in the air below it.
fn rises(a: &Air, speed: &[[f32; 4]], thin: &[f32], z: usize) -> (f64, f64) {
    let [nx, ny, _] = a.n;
    let (mut up, mut there) = (0.0, 0.0);
    for y in 0..ny {
        for x in 0..nx {
            let c = |z: usize| f64::from(thin[x + nx * (y + ny * z)]);
            let u = f64::from(speed[x + (nx + 1) * (y + (ny + 1) * z)][2]);
            up += u * 0.5 * (c(z) + c(z - 1)) * a.step.powi(2) * SWELLS;
            there += (0..z).map(c).sum::<f64>() * a.step.powi(3) * SWELLS;
        }
    }
    (up, there)
}
/// A few steps in few cubes, which a processor can do as well: every program has to run on every card.
#[test]
fn it_runs_everywhere() {
    let (_one, gpu) = card();
    let text = "ball 20 mm iron 400 C fixed at 0 0 20
disc 24 x 0.5 mm iron fixed turn 20 y at 0 0 46";
    let mut s = Still::new(gpu.clone(), text, 2e4);
    s.go(0.1, &[0.02], true);
    let (v, b) = s.air.all(&gpu).unwrap();
    let up = v.iter().map(|v| v[2]).fold(0f32, f32::max);
    let warm = 293.15 / (1.0 - f64::from(b.iter().copied().fold(0f32, f32::max)));
    println!("{up:.3} m/s, {warm:.0} K");
    assert!(v.iter().flatten().chain(&b).all(|v| v.is_finite()));
    assert!((0.05..1.0).contains(&up) && warm > 350.0 && warm < 680.0);
}
/// A thin thread of air over something small and warm, against the exact solution for a point (the equations of Yih for this
/// Prandtl number, solved by a program that knows nothing of the engine): in the middle it rises at 0.3751 · √(B / ν),
/// equally fast at every height, and its lightness times g is 0.0777 · B / (ν z). B is g times the heat over what makes air
/// twice as warm.
#[test]
fn a_thin_plume_rises_as_it_should() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let mut s = Still::new(gpu, "ball 4 mm copper 60 C fixed at 0 0 15", 4.2e5);
    s.run(0.25);
    let watts = s.air.watts(&s.gpu).unwrap();
    let (speed, thin) = s.air.all(&s.gpu).unwrap();
    let (_, there) = rises(&s.air, &speed, &thin, s.air.n[2] - 1);
    println!("{watts:.5} W, {:.3} mJ in it after 0.25 s", 1e3 * there);
    let law: f64 = s.heater.fields[0]
        .as_ref()
        .map(|f| f.grid.skin.iter().map(|p| p.area).sum::<f64>() * f.law.warmth(333.15))
        .unwrap();
    println!("by the law of the ball {law:.5} W");
    // Where the air is nearly as warm as the ball it takes a little less.
    assert!((watts / law - 1.0).abs() < 0.02);
    assert!((there / (0.25 * watts) - 1.0).abs() < 0.03);
    s.run(3.0);
    let (speed, thin) = s.air.all(&s.gpu).unwrap();
    let (a, nu) = (&s.air, air(s.world.room).1);
    let b = 9.80665 * watts / SWELLS;
    let [nx, ny, _] = a.n;
    let want = 0.37514 * (b / nu).sqrt();
    println!("should rise at {want:.4} m/s");
    let mut all = vec![];
    for z in (a.n[2] / 4..a.n[2] - 8).step_by(12) {
        let high = z as f64 * a.step;
        let (up, _) = rises(a, &speed, &thin, z);
        // The middle of the ball is a corner of four cubes.
        let (mut u, mut light) = (0.0, 0.0);
        for (x, y) in [(nx / 2, ny / 2), (nx / 2 - 1, ny / 2), (nx / 2, ny / 2 - 1), (nx / 2 - 1, ny / 2 - 1)]
        {
            u += 0.25 * f64::from(speed[x + (nx + 1) * (y + (ny + 1) * z)][2]);
            light += 0.125 * f64::from(thin[x + nx * (y + ny * z)] + thin[x + nx * (y + ny * (z - 1))]);
        }
        let far = 0.07773 * b / nu / (9.80665 * light);
        println!(
            "{:5.1} mm: {up:.5} W go up, {u:.4} m/s, as light as {:.1} mm above a point",
            1e3 * high,
            1e3 * far
        );
        // No heat gets lost on the way.
        assert!((up / watts - 1.0).abs() < 0.04, "{up} W of {watts}");
        all.push([high, u, far]);
    }
    let (first, last) = (all[0], all[all.len() - 1]);
    assert!((last[1] / want - 1.0).abs() < 0.03, "{} m/s for {want}", last[1]);
    let slope = (last[2] - first[2]) / (last[0] - first[0]);
    println!("its warmth falls off {slope:.3} times as fast as it should");
    assert!((slope - 1.0).abs() < 0.05);
}
/// Next to something that glows air gets three times as wide and more. All of its heat is there afterwards.
#[test]
fn hot_air_takes_all_heat_along() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    for kelvin in [873.15, 1373.15] {
        let text = format!("ball 20 mm iron {} C fixed at 0 0 14", kelvin - 273.15);
        let mut s = Still::new(gpu.clone(), &text, 3e5);
        let law = s.heater.fields[0].as_ref().unwrap();
        let law = law.grid.skin.iter().map(|p| p.area).sum::<f64>() * law.law.warmth(kelvin);
        let mut put = 0.0;
        for _ in 0..9 {
            s.run(1.0 / 60.0);
            put += s.air.watts(&s.gpu).unwrap() / 60.0;
        }
        let (speed, thin) = s.air.all(&s.gpu).unwrap();
        let (_, there) = rises(&s.air, &speed, &thin, s.air.n[2] - 1);
        let most = 293.15 / (1.0 - f64::from(thin.iter().fold(0f32, |a, b| a.max(*b))));
        println!("{law:.3} W by its law; {put:.4} J went in, {there:.4} J are there; up to {most:.0} K");
        assert!((there / put - 1.0).abs() < 0.01 && most < 1.03 * kelvin);
        s.run(2.0);
        let watts = s.air.watts(&s.gpu).unwrap();
        let (speed, thin) = s.air.all(&s.gpu).unwrap();
        let layer = (s.air.n[0] + 1) * (s.air.n[1] + 1);
        for z in (s.air.n[2] / 3..s.air.n[2] - 8).step_by(16) {
            let (up, _) = rises(&s.air, &speed, &thin, z);
            let fast = speed[layer * z..layer * (z + 1)].iter().fold(0f32, |a, b| a.max(b[2]));
            println!("{:.1} mm: {up:.3} W of {watts:.3}, {fast:.3} m/s", 1e3 * s.air.step * z as f64);
            assert!((up / watts - 1.0).abs() < 0.03, "{up} W of {watts}");
        }
    }
}
/// What a picture costs.
#[test]
#[ignore]
fn how_long_it_takes() {
    let (_one, gpu) = card();
    for cubes in [2.5e5, 4.2e5] {
        let mut s = Still::new(gpu.clone(), "ball 20 mm iron 600 C at 0 0", cubes);
        s.run(1.0);
        let began = std::time::Instant::now();
        s.run(1.0);
        let took = began.elapsed().as_secs_f64() * 1e3 / 60.0;
        println!("{took:.2} ms for each picture, steps of {:.2} ms", 1e3 * s.air.stride());
    }
}

/// The warm air of one tube reaches another one above it: it takes less heat from that, as it is warm already, and more, as
/// it streams by. Tokura and others (1981) measured with tubes of 28.5 mm, 50 K warmer than the room, what the upper one
/// loses for what it would alone; Sparrow and Niethammer (1981) two that were not equally warm, two diameters apart.
#[test]
fn warm_air_reaches_what_is_above() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    for (apart, kelvin, want) in [
        (2.0, [50.0, 50.0], 0.85),
        (3.0, [50.0, 50.0], 0.985),
        (5.0, [50.0, 50.0], 1.145),
        (2.0, [50.0, 25.0], 0.39),
    ] {
        let d = 28.5;
        let text = format!(
            "rod {d} x 150 mm copper {} C fixed at 0 0 30\nrod {d} x 150 mm copper {} C fixed at 0 0 {}",
            20.0 + kelvin[0],
            20.0 + kelvin[1],
            30.0 + apart * d
        );
        let mut s = Still::new(gpu.clone(), &text, 9e5);
        s.run(5.0);
        // The middle half of both, as their ends were warmed in the experiment.
        let mut share = [1.0; 2];
        for _ in 0..10 {
            s.run(0.1);
            let [_, more] = s.air.more(&s.gpu).unwrap();
            let mut first = 0;
            for (i, share) in share.iter_mut().enumerate() {
                let f = s.heater.fields[i].as_ref().unwrap();
                let (mut area, mut watts) = (0.0, 0.0);
                for (p, more) in f.grid.skin.iter().zip(&more[first..]).filter(|p| p.0.at[0].abs() < 0.0375) {
                    area += p.area;
                    watts += p.area * f64::from(*more);
                }
                first += f.grid.skin.len();
                *share += 0.1 * watts / area / f.law.warmth(s.world.bodies[i].kelvin);
            }
        }
        println!(
            "{apart} diameters, {kelvin:?} K: {:.3} and {:.3}, measured 1 and {want}",
            share[0], share[1]
        );
        assert!((share[0] - 1.0).abs() < 0.02 && (share[1] - want).abs() < 0.07);
    }
}
/// Nothing gets lost between bodies and the air: what the one below gives is in the upper one or goes up above it.
#[test]
fn what_one_gives_the_other_gets() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let text = "ball 20 mm iron 200 C fixed at 0 0 20\nball 20 mm copper fixed at 0 0 55";
    let joules = |s: &Still| -> f64 {
        let all: Vec<f32> = wait_for(&s.gpu, s.heater.content()).unwrap();
        let f = s.heater.fields[1].as_ref().unwrap();
        let kg = f.law.density * f.grid.volume();
        f.grid
            .boxes
            .iter()
            .zip(&all[f.first as usize..])
            .filter(|b| b.0.fill > 0.0)
            .map(|(b, j)| b.fill * kg * f64::from(*j))
            .sum()
    };
    let mut gained = [0.0; 2];
    let mut brought = 0.0;
    for (airy, gained) in [false, true].into_iter().zip(&mut gained) {
        let mut s = Still::new(gpu.clone(), text, 3e5);
        if airy {
            s.run(2.0);
        }
        let before = joules(&s);
        for _ in 0..40 {
            if airy {
                s.run(0.05);
                brought -= 0.05 * s.air.takes[1];
            }
            let mut e = s.gpu.device.create_command_encoder(&Default::default());
            s.heater.run(&s.gpu, &mut e, 0.05);
            s.gpu.queue.submit([e.finish()]);
        }
        *gained = joules(&s) - before;
        if airy {
            let (speed, thin) = s.air.all(&s.gpu).unwrap();
            let (up, _) = rises(&s.air, &speed, &thin, s.air.n[2] - 12);
            let f = s.heater.fields[0].as_ref().unwrap();
            let law = f.grid.skin.iter().map(|p| p.area).sum::<f64>() * f.law.warmth(473.15);
            println!(
                "{law:.3} W by the law of the lower one, {:.3} W go over, {up:.3} W go on up",
                -s.air.takes[1]
            );
            assert!((up / (law + s.air.takes[0] + s.air.takes[1]) - 1.0).abs() < 0.03);
        }
    }
    println!("{brought:.4} J brought by the air, {:.4} J more in the ball", gained[1] - gained[0]);
    assert!(brought > 1.0 && ((gained[1] - gained[0]) / brought - 1.0).abs() < 0.02);
}
/// The air finds its way around everything, however it stands between the cubes: what goes into a cube comes out of it, and
/// nothing blows faster than warm air can rise, or gets warmer than what is hot. Walls thinner than a cube, a bore of one
/// millimetre, things on a slant, a lid.
#[test]
fn it_goes_around_everything() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let all = [
        ("cup", "cup 64 x 70 x 1.5 mm iron 500 C at 0 0"),
        ("thin cup in the air", "cup 40 x 30 x 0.4 mm iron 500 C fixed at 0 0 20"),
        ("plate on a slant", "disc 40 x 0.5 mm iron 400 C fixed turn 37 y turn 28 x at 0 0 20"),
        ("steep plate", "disc 40 x 0.3 mm iron 400 C fixed turn 80 y at 0 0 20"),
        ("upright tube with a bore of 1 mm", "tube 20 x 1 x 60 mm iron 400 C fixed turn 90 y at 0 0 10"),
        ("upright tube with a bore of 17 mm", "tube 20 x 17 x 60 mm iron 400 C fixed turn 90 y at 0 0 10"),
        (
            "three plates",
            "disc 30 x 0.5 mm iron 400 C fixed at 0 0 10
disc 30 x 0.5 mm iron 100 C fixed at 0 0 22
disc 30 x 0.5 mm iron 20 C fixed at 0 0 33",
        ),
        (
            "wires",
            "rod 1 x 60 mm iron 900 C fixed at 0 0 20
rod 1 x 60 mm iron 900 C fixed turn 90 z at 0 0 26
rod 0.5 x 60 mm iron 20 C fixed at 0 0 32",
        ),
        (
            "cubes",
            "cube 12 mm iron 400 C fixed at 0 0 0
cube 12 mm iron 20 C fixed turn 30 z at 2 1 13
cube 12 mm iron 300 C fixed turn 45 x at 18 1 20",
        ),
        (
            "cup with a lid",
            "cup 40 x 40 x 1 mm iron 200 C fixed at 0 0
disc 44 x 0.5 mm iron 20 C fixed at 0 0 41.3",
        ),
        (
            "without a bench",
            "floating
gravity 9.81 m/s²
ball 20 mm iron 400 C fixed at 0 0 0
disc 30 x 0.3 mm iron 20 C fixed turn 15 x at 0 0 30",
        ),
    ];
    for (name, text) in all {
        for cubes in [3e4, 1e5, 3e5, 1e6] {
            // In fine cubes it is the corners inside something hot that are hard.
            if cubes > 5e5 && !name.contains("cup") {
                continue;
            }
            let mut s = Still::new(gpu.clone(), text, cubes);
            s.run(0.1);
            let hot = s.world.bodies.iter().map(|b| b.kelvin).fold(0.0, f64::max);
            let (mut worst, mut fast, mut most) = (0f64, 0f32, 0f32);
            for _ in 0..4 {
                s.run(0.2);
                let [had, left] = s.air.unbalanced(&gpu).unwrap();
                worst = worst.max(left / had);
                let (v, b) = s.air.all(&gpu).unwrap();
                let most_of = |m: f32, v: f32| if v.is_finite() { m.max(v.abs()) } else { f32::MAX };
                fast = v.into_iter().flatten().fold(fast, most_of);
                most = b.into_iter().fold(most, most_of);
            }
            let warm = s.world.room / (1.0 - f64::from(most));
            println!("{name}: {fast:.2} m/s, {warm:.0} of {hot:.0} K, {:.0} % left over", 100.0 * worst);
            assert!((0.02..2.0).contains(&fast) && worst < 0.5, "{name}, {cubes} cubes");
            assert!(warm > s.world.room && warm < 1.05 * hot, "{name}, {cubes} cubes: {warm} K");
        }
    }
}
/// A card that has something else to do may not say for a while how fast the air is by now. Then it goes on with care, and
/// neither blows up nor burns anything.
#[test]
fn it_goes_on_with_care_when_it_hears_nothing() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let text = "ball 20 mm iron 400 C fixed at 0 0 20 skin magnetite finish matte
disc 24 x 0.5 mm iron fixed at 0 0 54 skin magnetite finish matte";
    let mut s = Still::new(gpu.clone(), text, 3e5);
    for k in 1..=4 {
        s.go(0.25, &[1.0 / 60.0], false);
        let (v, b) = s.air.all(&gpu).unwrap();
        let [_, more] = s.air.more(&gpu).unwrap();
        let most = |all: &mut dyn Iterator<Item = f32>| {
            all.fold(0f32, |m, v| if v.is_finite() { m.max(v.abs()) } else { f32::MAX })
        };
        let (fast, thin) = (most(&mut v.into_iter().flatten()), most(&mut b.into_iter()));
        let more = most(&mut more.into_iter());
        println!("{:.2} s: {fast:.2} m/s, up to {thin:.3} lighter, {more:.0} W/m²", 0.25 * k as f64);
        assert!(fast < 1.0 && thin < 1.0 - 293.15 / 673.15 + 0.02 && more < 2e4);
    }
}
/// Pictures come as they can: a short one after a long one, again and again. The air does not get restless from that.
#[test]
fn it_does_not_mind_uneven_pictures() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: a processor would take too long");
        return;
    }
    let text = "ball 20 mm iron 400 C fixed at 0 0 20 skin magnetite finish matte
disc 24 x 0.5 mm iron fixed at 0 0 54 skin magnetite finish matte";
    // As one window had them while the card was busy, and worse.
    for all in
        [&[31.5, 1.3, 50.8, 3.1, 54.2, 4.3][..], &[1.0, 45.0], &[0.3, 20.0], &[1.0, 6.0], &[2.0, 3.0, 9.0]]
    {
        let all: Vec<f64> = all.iter().map(|ms| 1e-3 * ms).collect();
        let mut s = Still::new(gpu.clone(), text, 1e5);
        let (mut worst, mut fast) = (0f64, 0f32);
        for _ in 0..15 {
            s.go(0.1, &all, true);
            worst = worst.max(s.air.unbalanced(&gpu).unwrap()[1]);
            let v = s.air.all(&gpu).unwrap().0;
            fast = v
                .into_iter()
                .flatten()
                .fold(fast, |m, v| if v.is_finite() { m.max(v.abs()) } else { f32::MAX });
        }
        println!("{all:?} s: {:.2} s, {fast:.2} m/s, {worst:.3} m/s left over", s.air.age);
        assert!(s.air.age > 1.3 && (0.2..0.8).contains(&fast) && worst < 0.06);
    }
}
