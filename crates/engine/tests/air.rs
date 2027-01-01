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
        for _ in 0..(seconds * 60.0).round() as usize {
            let (world, heater, glow, eye) = (&self.world, &self.heater, &self.glow, &self.eye);
            let mut e = self.gpu.device.create_command_encoder(&Default::default());
            self.air.run(&self.gpu, &mut e, 1.0 / 60.0, &Around { world, heater, glow, eye, moves: None });
            self.gpu.queue.submit([e.finish()]);
            self.air.ask();
            self.gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            self.air.hear();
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
/// A thin thread of air over something small and warm, against the exact solution for a point (the equations of Yih for this
/// Prandtl number, solved by a program that knows nothing of the engine): in the middle it rises at 0.3751 · √(B / ν),
/// equally fast at every height, and its lightness times g is 0.0777 · B / (ν z). B is g times the heat over what makes air
/// twice as warm.
#[test]
fn a_thin_plume_rises_as_it_should() {
    let (_one, gpu) = card();
    if gpu.basic() {
        println!("left out: Windows' software card would take too long");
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
        println!("left out: Windows' software card would take too long");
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
