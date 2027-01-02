//! What the laser's camera sees, worked out once more the long way: every way of light by itself, the movement straight from
//! the body's own tones, and the mean over time step by step.
use gnostic_engine::{
    World,
    chime::Chime,
    choir::{Choir, Swing},
    gpu::*,
    vec::*,
};
use std::{
    f64::consts::PI,
    sync::{Mutex, MutexGuard},
};

/// The card, for one test at a time: Windows' own software card breaks when several programs open it at once.
fn card() -> Option<(MutexGuard<'static, ()>, Gpu)> {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let g = pollster::block_on(Gpu::alone()).ok();
    if g.is_none() {
        eprintln!("no card here: nothing was checked");
    }
    g.map(|g| (one, g))
}
const SIZE: [usize; 2] = [60, 40];

struct Lit {
    world: World,
    camera: Camera,
    choir: Choir,
}
impl Lit {
    fn new(text: &str, eye: V, wide: f64) -> Self {
        let mut world = World::read(text).unwrap();
        world.bodies.iter_mut().for_each(|b| b.part.edge = 0.0);
        let mut choir = Choir::new(&world, 48e3);
        while choir.tones(0).is_empty() && choir.work() {}
        let (target, _) = world.extent();
        let camera = Camera { eye: add(target, eye), target, wide, lens: 0.0 };
        Self { world, camera, choir }
    }
    fn picture(&self, gpu: &Gpu, now: Vec<Swing>, drifts: Vec<Drift>) -> Vec<f64> {
        let heater = Heater::new(gpu, &self.world, 4000);
        let mut eye = Eye::new(gpu, &self.world, &heater, wgpu::TextureFormat::Rgba8Unorm);
        let shapes = now.iter().map(|n| ((n.body, n.tone), self.choir.pattern(n.body, n.tone).unwrap()));
        eye.swings = Swings { shapes: shapes.collect(), now };
        eye.drifts = drifts;
        let f = Frame {
            size: SIZE.map(|v| v as u32),
            samples: 32,
            bounces: 1,
            band: Band::Laser,
            memory: 1e6,
            smooth: 0,
            moves: false,
            stirs: [0.0; 4],
            brief: f32::MAX,
            parts: 1,
        };
        for _ in 0..24 {
            let mut e = gpu.device.create_command_encoder(&Default::default());
            eye.frame(gpu, &mut e, &heater, &self.camera, &f, false);
            gpu.queue.submit([e.finish()]);
        }
        eye.light(gpu).unwrap().iter().map(|l| l[1] as f64).collect()
    }
    /// For every pixel that shows nothing but the first body: the share of its light that is left, by `left`, which is told
    /// the place in the body's own directions, and how much the phase grows for each metre along the room's.
    fn slowly(&self, left: impl Fn(V, V) -> f64) -> Vec<Option<f64>> {
        const FINE: usize = 6;
        let c = &self.camera;
        let into = unit(sub(c.target, c.eye));
        let right = unit(cross(into, [0.0, 0.0, 1.0]));
        let up = cross(right, into);
        let (right, up) = (mul(right, c.wide), mul(up, c.wide * SIZE[1] as f64 / SIZE[0] as f64));
        let source = stand(c.eye, c.target, right, up);
        let b = &self.world.bodies[0];
        let one = |i: usize| {
            let (mut sum, mut all) = (0.0, 0.0);
            for k in 0..FINE * FINE {
                let part = |k: usize, i: usize, n: usize| {
                    (i as f64 + (k as f64 + 0.5) / FINE as f64) / n as f64 * 2.0 - 1.0
                };
                let (x, y) = (part(k % FINE, i % SIZE[0], SIZE[0]), part(k / FINE, i / SIZE[0], SIZE[1]));
                let d = unit(add(into, add(mul(right, x), mul(up, -y))));
                let (o, way) = (b.pose.inner(c.eye), b.pose.inner_way(d));
                let m = b.part.solid.meet(o, way, 0.0, false)?;
                let p = mad(o, way, m.t);
                let l = unit(sub(b.pose.inner(source), p));
                let n = if dot(m.normal, way) > 0.0 { mul(m.normal, -1.0) } else { m.normal };
                // In the shadow of itself, or nearly: the edge is no place for a fair comparison.
                if dot(n, l) < 0.05 || b.part.solid.meet(mad(p, n, 1e-6), l, 0.0, false).is_some() {
                    return None;
                }
                let grows = mul(sub(b.pose.outer_way(l), d), 2.0 * PI / (LASER * 1e-9));
                sum += dot(n, l) * left(p, grows);
                all += dot(n, l);
            }
            Some(sum / all)
        };
        (0..SIZE[0] * SIZE[1]).map(one).collect()
    }
}
/// How far two pictures of what is left differ: rms and worst, over how many pixels, and the darkest of them.
fn apart(with: &[f64], without: &[f64], right: &[Option<f64>]) -> [f64; 4] {
    let all: Vec<_> =
        right.iter().zip(with.iter().zip(without)).filter_map(|(r, (a, b))| Some([(*r)?, a / b])).collect();
    let off = all.iter().map(|[r, a]| (r - a).abs());
    let rms = (off.clone().map(|x| x * x).sum::<f64>() / all.len() as f64).sqrt();
    [rms, off.fold(0.0, f64::max), all.len() as f64, all.iter().map(|x| x[0]).fold(1.0, f64::min)]
}

#[test]
fn what_swings_covers_itself_with_rings() {
    let Some((_one, gpu)) = card() else { return };
    // A block has polynomials, the others are slices around each of the three directions. Both halves of a tone swing, each at
    // its own moment.
    for (text, eye, wide, tone, far) in [
        ("block 120 x 80 x 3 mm aluminium fixed at 0 0 50 turn 20 z", [0.05, -0.25, 0.4], 0.16, 3, 0.5),
        ("cup 70 x 90 x 1.5 mm glass fixed at 0 0 40 turn 30 z", [-0.1, -0.4, 0.25], 0.13, 1, 0.8),
        ("tube 40 x 36 x 120 mm copper fixed at 0 0 50 turn 40 z", [0.1, -0.4, 0.2], 0.15, 1, 0.7),
        ("lens 80 x 90 mm glass fixed at 0 0 60 turn 50 z", [0.2, -0.3, 0.1], 0.13, 0, 0.6),
        ("disc 90 x 4 mm iron fixed at 0 0 60 turn 70 x", [0.05, -0.4, 0.1], 0.13, 2, 0.6),
    ] {
        let mut it = Lit::new(text, eye, wide);
        let b = &it.world.bodies[0];
        let [e, poisson] = b.part.material.springs(b.kelvin).unwrap();
        let quick = (e / b.part.material.density).sqrt();
        let chime = Chime::of(&b.part.solid, poisson, 20e3 / quick).unwrap();
        let t = &chime.tones[tone];
        let one = far * 1e-6 / chime.far(&b.part.solid, t);
        let ways = [[0.8 * one, 0.0], [0.2 * one, 0.4 * one]];
        let pose = b.pose;
        let right = it.slowly(|p, grows| {
            let s = chime.spot(p);
            let g = [false, true].map(|turned| {
                if turned && t.waves == 0 { 0.0 } else { dot(grows, pose.outer_way(chime.at(t, &s, turned))) }
            });
            let z = [0, 1].map(|k| g[0] * ways[0][k] + g[1] * ways[1][k]);
            let n = 96;
            let mut mean = [0.0; 2];
            for i in 0..n {
                let (s, c) = (2.0 * PI * i as f64 / n as f64).sin_cos();
                let (y, x) = (z[0] * c + z[1] * s).sin_cos();
                mean = [mean[0] + x / n as f64, mean[1] + y / n as f64];
            }
            mean[0] * mean[0] + mean[1] * mean[1]
        });
        let off = apart(
            &it.picture(&gpu, vec![Swing { body: 0, tone, ways }], vec![]),
            &it.picture(&gpu, vec![], vec![]),
            &right,
        );
        println!(
            "{text}: tone {tone} with {} waves, {:.2} % rms, worst {:.2} %, {} pixels, darkest {:.4}",
            t.waves,
            100.0 * off[0],
            100.0 * off[1],
            off[2],
            off[3]
        );
        assert!(off[2] > 250.0 && off[3] < 0.05, "{text} fills too little of the picture, or has no ring");
        assert!(off[0] < 0.012 && off[1] < 0.06, "{text}: {off:?}");
        _ = it.choir.work();
    }
}

#[test]
fn what_moves_smears_its_light_out() {
    let Some((_one, gpu)) = card() else { return };
    let it = Lit::new("block 60 x 40 x 10 mm iron fixed at 0 0 50", [0.03, -0.3, 0.25], 0.13);
    // Some millionths of a metre in a second, and a little turning.
    let at = it.world.bodies[0].pose.at;
    let (speed, spin) = ([2e-6, 0.0, 6e-6], [0.0, 1.5e-4, 0.0]);
    let right = it.slowly(|p, grows| {
        let v = add(speed, cross(spin, sub(it.world.bodies[0].pose.outer(p), at)));
        let n = 200;
        let mean = (0..n).fold([0.0; 2], |m, i| {
            let (y, x) = (dot(grows, v) * SHUTTER * (i as f64 + 0.5) / n as f64).sin_cos();
            [m[0] + x / n as f64, m[1] + y / n as f64]
        });
        mean[0] * mean[0] + mean[1] * mean[1]
    });
    let off =
        apart(&it.picture(&gpu, vec![], vec![[at, speed, spin]]), &it.picture(&gpu, vec![], vec![]), &right);
    println!(
        "{:.2} % rms, worst {:.2} %, {} pixels, darkest {:.4}",
        100.0 * off[0],
        100.0 * off[1],
        off[2],
        off[3]
    );
    assert!(off[2] > 250.0 && off[3] < 0.05 && off[0] < 0.012 && off[1] < 0.06, "{off:?}");
}
#[test]
fn a_long_bar_stands_still_where_theory_says() {
    // A thin free bar that bends in its deepest tone rests 22.42 % of its length from each end; in the next at 13.21 % and in
    // the middle (Euler and Bernoulli).
    let world = World::read("block 200 x 12 x 2 mm aluminium fixed at 0 0 50").unwrap();
    let mut choir = Choir::new(&world, 48e3);
    while choir.tones(0).is_empty() && choir.work() {}
    let b = &world.bodies[0];
    let [e, poisson] = b.part.material.springs(b.kelvin).unwrap();
    let chime = Chime::of(&b.part.solid, poisson, 20e3 / (e / b.part.material.density).sqrt()).unwrap();
    for (tone, right) in [(0, vec![0.2242, 0.7758]), (1, vec![0.1321, 0.5, 0.8679])] {
        let up = |x: f64| chime.at(&chime.tones[tone], &chime.spot([0.2 * (x - 0.5), 0.0, 0.0]), false)[2];
        let n = 4000;
        let still: Vec<f64> = (0..n)
            .map(|i| i as f64 / n as f64)
            .filter(|x| (up(*x) > 0.0) != (up(x + 1.0 / n as f64) > 0.0))
            .collect();
        println!("tone {tone}: still at {still:.4?}, theory {right:?}");
        assert_eq!(still.len(), right.len());
        assert!(still.iter().zip(&right).all(|(a, b)| (a - b).abs() < 0.003));
    }
}
