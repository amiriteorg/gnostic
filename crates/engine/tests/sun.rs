//! Sunlight through an opening, followed forwards on the card, against formulas on paper.
use gnostic_engine::{World, desk::Desk, gpu::*, vec::*};
use gnostic_matter::{Index, Material, daylight, fresnel, observer};
use std::sync::{Mutex, MutexGuard};

/// The card, for one test at a time.
fn card() -> (MutexGuard<'static, ()>, Gpu) {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    (one, pollster::block_on(Gpu::alone()).expect("a graphics card"))
}
/// The light on the bench below its gloss, in kilolux: X, Y, Z in every cell, a corner, and how wide a cell is.
struct Bench {
    cells: Vec<[f32; 4]>,
    corner: [f64; 2],
    cell: f64,
}
/// Without a graphics card only the first test runs, with fewer photons: the others would take many minutes.
fn slow(gpu: &Gpu) -> bool {
    if gpu.basic() {
        eprintln!("no graphics card here: nothing was checked");
    }
    gpu.basic()
}
impl Bench {
    /// What lands there from some `millions` of photons, or from about one without a graphics card.
    fn of(gpu: &Gpu, text: &str, millions: usize) -> Self {
        let (cells, [x, y, cell]) = lit(gpu, text, millions).1.sun.on_bench(gpu).unwrap();
        Self { cells, corner: [x, y], cell }
    }
    /// Place of the middle of a cell, and the light there.
    fn all(&self) -> impl Iterator<Item = ([f64; 2], V)> + '_ {
        self.cells.iter().enumerate().map(|(i, c)| {
            let at = [i % 1024, i / 1024].map(|k| (k as f64 + 0.5) * self.cell);
            ([self.corner[0] + at[0], self.corner[1] + at[1]], [c[0] as f64, c[1] as f64, c[2] as f64])
        })
    }
    /// Lumens of all of it.
    fn lumens(&self) -> f64 {
        1e3 * self.cells.iter().map(|c| c[1] as f64).sum::<f64>() * self.cell * self.cell
    }
}
/// A world in the sun after some `millions` of photons, and the eye that saw it from where the camera stands.
fn lit(gpu: &Gpu, text: &str, millions: usize) -> (Camera, Eye) {
    let mut w = World::read(text).unwrap();
    w.bodies.iter_mut().for_each(|b| b.part.edge = 0.0);
    let heater = Heater::new(gpu, &w, 4000);
    let mut eye = Eye::new(gpu, &w, &heater, wgpu::TextureFormat::Rgba8Unorm);
    let c = Camera::of(&w);
    let (size, samples) = if gpu.basic() { ([512, 512], 1) } else { ([1024, 1024], 4) };
    let f = Frame {
        size,
        samples,
        bounces: 1,
        band: Band::Light,
        memory: 1e6,
        smooth: 0,
        moves: false,
        stirs: [0.0; 4],
        brief: f32::MAX,
        parts: 1,
    };
    // What the first pictures leave is blended out again later.
    for _ in 0..millions + 14 {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        eye.frame(gpu, &mut e, &heater, &c, &f, false);
        gpu.queue.submit([e.finish()]);
    }
    (c, eye)
}
fn near(what: &str, got: f64, want: f64, by: f64) {
    println!("{what}: {got:.5}, on paper {want:.5}");
    assert!((got - want).abs() <= by, "{what}: {got} instead of {want}");
}
fn gloss(c: f64) -> f64 {
    fresnel(1.0, Index { n: 1.5, k: 0.0 }, c)
}

#[test]
fn no_light_gets_lost() {
    let (_one, gpu) = card();
    // Slanted onto the bare bench: all that comes through the opening lands there, but for what the gloss throws back.
    let b = Bench::of(&gpu, "sun 20 mm from -60 -50 80 to 0 0 0\ncube 1 mm iron at 0 60", 8);
    let c = 80.0 / f64::sqrt(60.0 * 60.0 + 50.0 * 50.0 + 80.0 * 80.0);
    let all = 1e5 * std::f64::consts::PI * 1e-4 * (1.0 - gloss(c));
    near("lumens", b.lumens(), all, 2e-3 * all);
    let mid: Vec<f64> = b.all().filter(|(p, _)| p[0].hypot(p[1]) < 5e-3).map(|c| c.1[1]).collect();
    let want = 100.0 * c * (1.0 - gloss(c));
    let by = if gpu.basic() { 0.02 } else { 3e-3 };
    near("kilolux in the middle", mid.iter().sum::<f64>() / mid.len() as f64, want, by * want);
    // Through a plate of glass, with everything that runs to and fro in it.
    let n = Material::find("silica").unwrap().index(0.55, 293.0).n;
    let b = Bench::of(&gpu, "sun 4 mm from 0 0 80 to 0 0 0\nblock 30 x 30 x 5 mm silica fixed at 0 0 20", 8);
    let r = fresnel(1.0, Index { n, k: 0.0 }, 1.0);
    let all = 1e5 * std::f64::consts::PI * 4e-6 * (1.0 - gloss(1.0)) * (1.0 - r) / (1.0 + r);
    near("lumens behind a plate", b.lumens(), all, 3e-3 * all);
}

type P = [f64; 2];
fn dot2(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn on(o: P, d: P, t: f64) -> P {
    [o[0] + d[0] * t, o[1] + d[1] * t]
}
/// Where a way seen from above goes on behind a border that stands upright and looks along `n`, if matter behind it is so
/// many times as dense for light. What also runs down by a part of its way turns as in matter that is a little denser.
fn bent(d: P, n: P, ratio: f64) -> P {
    let c = -dot2(d, n);
    let (n, c) = if c < 0.0 { ([-n[0], -n[1]], -c) } else { (n, c) };
    let e = 1.0 / ratio;
    let k = e * c - (1.0 - e * e * (1.0 - c * c)).sqrt();
    [e * d[0] + k * n[0], e * d[1] + k * n[1]]
}
/// An index as it counts for a way that falls by this angle, seen from above.
fn steep(n: f64, falls: f64) -> f64 {
    (n * n - falls.sin().powi(2)).sqrt() / falls.cos()
}
/// X, Y and Z of all daylight between this wavelength and the next one, with the share of all its light for the eye.
fn hues() -> Vec<(f64, V)> {
    let all: f64 = (0..400).map(|i| observer(380.5 + i as f64)[1] * daylight(380.5 + i as f64)).sum();
    (0..400).map(|i| 380.5 + i as f64).map(|nm| (1e-3 * nm, mul(observer(nm), daylight(nm) / all))).collect()
}

#[test]
fn every_colour_leaves_a_prism_where_snell_sends_it() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    let text = "sun 0.3 x 20 mm from -84 -31 10.5 to -10 0 3.5 wide 0
        prism 30 x 24 mm polycarbonate fixed at 0 0 stand turn 30";
    let b = Bench::of(&gpu, text, 24);
    let m = Material::find("polycarbonate").unwrap();
    let falls = (7.0 / f64::hypot(74.0, 31.0)).atan();
    let far = f64::hypot(74.0, 31.0);
    // Its three corners, seen from above, in millimetres.
    let corner = |k: usize| {
        let a = (210.0 + 120.0 * k as f64).to_radians();
        [f64::sqrt(300.0) * a.cos(), f64::sqrt(300.0) * a.sin()]
    };
    // Where it comes out, which way it goes on, and how many millimetres it ran inside.
    let through = |mut o: P, mut d: P, n: f64| {
        let mut ran = 0.0;
        for inside in [false, true] {
            // The nearest side in the way.
            let (mut best, mut out) = (f64::MAX, [0.0; 2]);
            for k in 0..3 {
                let (a, b) = (corner(k), corner(k + 1));
                let n = [b[1] - a[1], a[0] - b[0]].map(|v| v / 30.0);
                let t = dot2([a[0] - o[0], a[1] - o[1]], n) / dot2(d, n);
                let p = on(o, d, t);
                let s = dot2([p[0] - a[0], p[1] - a[1]], [b[0] - a[0], b[1] - a[1]]) / 900.0;
                if t > 1e-6 && t < best && (0.0..1.0).contains(&s) {
                    (best, out) = (t, n);
                }
            }
            o = on(o, d, best);
            ran = best / falls.cos();
            d = bent(d, out, if inside { 1.0 / n } else { n });
        }
        (o, d, ran)
    };
    let way = [74.0 / far, 31.0 / far];
    // Along a line across the colours, 55 mm from the middle of the prism.
    let out = (-22.9f64).to_radians();
    let (along, across) = ([out.cos(), out.sin()], [-out.sin(), out.cos()]);
    let (mut got, mut want, mut sums) = ([0.0; 3], [0.0; 3], [[0.0; 2]; 3]);
    for (um, xyz) in hues() {
        let i = m.index(um, 293.0);
        let (o, d, ran) = through([-84.0, -31.0], way, steep(i.n, falls));
        // The plastic keeps more of the violet.
        let xyz = mul(xyz, (-4e3 * std::f64::consts::PI * i.k / um * ran).exp());
        let p = on(o, d, (55.0 - dot2(o, along)) / dot2(d, along));
        for k in 0..3 {
            want[k] += xyz[k] * dot2(p, across);
            sums[k][0] += xyz[k];
        }
    }
    for (p, xyz) in b.all() {
        let p = p.map(|v| 1e3 * v);
        let off = dot2(p, across);
        if (dot2(p, along) - 55.0).abs() < 1.5 && (off - 3.2).abs() < 2.5 {
            for k in 0..3 {
                got[k] += xyz[k] * off;
                sums[k][1] += xyz[k];
            }
        }
    }
    for k in 0..3 {
        let what = ["millimetres aside, X", "millimetres aside, Y", "millimetres aside, Z"][k];
        near(what, got[k] / sums[k][1], want[k] / sums[k][0], 0.01);
    }
}

#[test]
fn a_glass_of_water_turns_light_as_snell_says() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    // Beside the middle, and falling a little, so that it comes down behind the glass.
    let text = "sun 0.3 x 6 mm from -60 8 40.5 to -20 8 26 wide 0
        cup 40 x 40 x 2 mm silica fixed at 0 0
        disc 35.9 x 32 mm water at 0 0 2.05";
    // The water has to run up to the wall first: with air in between, light would land some hundredths further aside.
    let mut d = Desk::new(gpu, wgpu::TextureFormat::Rgba8Unorm, text).unwrap();
    let target = d.gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 64, height: 40, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    d.beat = Some(0.02);
    let began = std::time::Instant::now();
    for _ in 0..400 {
        while !d.ready() && began.elapsed().as_secs() < 100 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        d.frame(&view, [64, 40]);
    }
    let (cells, [x, y, cell]) = d.sun_on_bench().unwrap();
    let b = Bench { cells, corner: [x, y], cell };
    let [glass, water] = ["silica", "water"].map(|m| Material::find(m).unwrap());
    let falls = f64::atan(14.5 / 40.0);
    // Into the wall, into the water, into the wall on the other side and out of it.
    let lands = |um: f64| {
        let [g, w] = [glass, water].map(|m| steep(m.index(um, 293.0).n, falls));
        let (mut o, mut d) = ([-60.0, 8.0], [1.0, 0.0]);
        for (r, ratio, leaves) in
            [(20.0, g, false), (18.0, w / g, false), (18.0, g / w, true), (20.0, 1.0 / g, true)]
        {
            let (half, c) = (dot2(o, d), dot2(o, o) - r * r);
            let root = (half * half - c).sqrt();
            o = on(o, d, if leaves { root - half } else { -root - half });
            d = bent(d, o.map(|v| v / r), ratio);
        }
        o[1] + d[1] / d[0] * (65.0 - o[0])
    };
    let (mut got, mut want) = ([[0.0; 2]; 3], [0.0; 3]);
    for (um, xyz) in hues() {
        (0..3).for_each(|k| want[k] += xyz[k] * lands(um));
    }
    let all = hues().iter().fold([0.0; 3], |a, h| [0, 1, 2].map(|k| a[k] + h.1[k]));
    for (p, xyz) in b.all() {
        let [x, y] = p.map(|v| 1e3 * v);
        if (x - 65.0).abs() < 1.5 && (y - want[1] / all[1]).abs() < 2.5 {
            (0..3).for_each(|k| got[k] = [got[k][0] + xyz[k] * y, got[k][1] + xyz[k]]);
        }
    }
    for k in 0..3 {
        near(["X, millimetres aside", "Y", "Z"][k], got[k][0] / got[k][1], want[k] / all[k], 0.01);
    }
}

#[test]
fn light_in_a_ring_gathers_along_the_curve_of_huygens() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    let text =
        "sun 56 x 80 mm from -60 0 74 to 0 0 14 wide 0\nring 60 x 54 x 30 mm silver at 0 0 finish mirror";
    let b = Bench::of(&gpu, text, 24);
    let all: Vec<_> = b.all().map(|(p, c)| (p.map(|v| 1e3 * v), c[1])).collect();
    // How bright it is along a line that runs with the light, this far aside: on the card, and by following single ways on
    // paper. Each is thrown back once; how steeply it falls makes no difference seen from above.
    let (step, half) = (0.5, 0.3);
    let row = |y: f64| {
        let mut got = vec![[0.0; 2]; 24];
        let mut want = vec![0.0; 24];
        let at = |x: f64| ((x - 11.0) / step) as usize;
        for (p, v) in all.iter().filter(|(p, _)| (p[1] - y).abs() < half && (11.0..23.0).contains(&p[0])) {
            got[at(p[0])] = [got[at(p[0])][0] + v, got[at(p[0])][1] + 1.0];
        }
        for i in 0..40_000 {
            let a = (-1.0 + 2.0 * (i as f64 + 0.5) / 40_000.0f64).asin();
            let (from, way) = ([27.0 * a.cos(), 27.0 * a.sin()], [-(2.0 * a).cos(), -(2.0 * a).sin()]);
            for t in 0..1000 {
                let p = on(from, way, 0.03 * t as f64);
                if (p[1] - y).abs() < half && (11.0..23.0).contains(&p[0]) {
                    want[at(p[0])] += 54.0 / 40_000.0 * 0.03 / (step * 2.0 * half);
                }
            }
        }
        (got.iter().map(|g| g[0] / g[1]).collect::<Vec<_>>(), want)
    };
    // What falls in straight, and how much of it silver throws back.
    let c = 0.5f64.sqrt();
    let straight = 100.0 * c * (1.0 - gloss(c));
    for y in [0.0, 1.0, 4.0, 8.0] {
        let (got, want) = row(y);
        let want: Vec<f64> = want.iter().map(|w| straight * (1.0 + 0.95 * w)).collect();
        let most = |v: &[f64]| (0..v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap();
        let (top, k) = (most(&want), most(&got));
        let x = |k: usize| 11.0 + step * (k as f64 + 0.5);
        near(&format!("brightest, {y} mm aside, at"), x(k), x(top), 1.01 * step);
        // Around the brightest place a tenth of a millimetre counts. Behind it the light thins out evenly.
        let (a, b) = (got[top + 2..].iter().sum::<f64>(), want[top + 2..].iter().sum::<f64>());
        near("kilolux behind it", a / (22 - top) as f64, b / (22 - top) as f64, 0.06 * b / (22 - top) as f64);
    }
}

#[test]
fn a_rod_of_glass_sends_a_rainbow_back() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    let text = "sun 20 x 30 mm from -110 -12 17 to 0 -12 5 wide 0\nrod 42 x 40 mm silica at 0 0 stand fixed";
    let b = Bench::of(&gpu, text, 40);
    let m = Material::find("silica").unwrap();
    let falls = f64::atan(12.0 / 110.0);
    // Along a line 70 mm behind the middle, across light that is thrown back by 26.7 degrees from straight on.
    let back = (180.0f64 - 26.7).to_radians();
    let (along, across) = ([back.cos(), back.sin()], [-back.sin(), back.cos()]);
    let (wide, first) = (0.5, -36.0);
    let mut want = vec![[0.0; 3]; 64];
    let steps = 20_000;
    for (um, xyz) in hues() {
        let n = m.index(um, 293.0).n;
        let to = steep(n, falls);
        for i in 0..steps {
            let y = -22.0 + 20.0 * (i as f64 + 0.5) / steps as f64;
            if y.abs() >= 21.0 {
                continue;
            }
            let o = [-(441.0 - y * y).sqrt(), y];
            let out = |p: P| p.map(|v| v / 21.0);
            let r = |c: f64| fresnel(1.0, Index { n, k: 0.0 }, c * falls.cos());
            let c0 = -dot2([1.0, 0.0], out(o));
            // What the front throws back, and what comes out again after one turn inside.
            let front = [2.0 * c0 * out(o)[0] + 1.0, 2.0 * c0 * out(o)[1]];
            let d = bent([1.0, 0.0], out(o), to);
            let p = on(o, d, -2.0 * dot2(o, d));
            let n1 = out(p);
            let e = [d[0] - 2.0 * dot2(d, n1) * n1[0], d[1] - 2.0 * dot2(d, n1) * n1[1]];
            let q = on(p, e, -2.0 * dot2(p, e));
            let last = bent(e, out(q), 1.0 / to);
            for (o, d, k) in [(o, front, r(c0)), (q, last, r(c0) * (1.0 - r(c0)).powi(2))] {
                if dot2(d, along) < 0.3 {
                    continue;
                }
                let at = on(o, d, (70.0 - dot2(o, along)) / dot2(d, along));
                let j = (dot2(at, across) - first) / wide;
                if (0.0..64.0).contains(&j) {
                    // Across the line, not across the way.
                    let more = k * 20.0 / steps as f64 / wide / dot2(d, along);
                    want[j as usize] = mad(want[j as usize], xyz, more);
                }
            }
        }
    }
    // Kilolux on the bench, which the light only grazes.
    let c = falls.sin();
    want.iter_mut().for_each(|w| *w = mul(*w, 100.0 * c * (1.0 - gloss(c))));
    let mut got = vec![[0.0; 3]; 64];
    let mut n = vec![0.0; 64];
    for (p, xyz) in b.all() {
        let p = p.map(|v| 1e3 * v);
        let j = (dot2(p, across) - first) / wide;
        if (dot2(p, along) - 70.0).abs() < 1.0 && (0.0..64.0).contains(&j) {
            got[j as usize] = add(got[j as usize], xyz);
            n[j as usize] += 1.0;
        }
    }
    got.iter_mut().zip(&n).for_each(|(g, n)| *g = mul(*g, 1.0 / n));
    // Each colour piles up at an edge of its own, red outermost. Beside it there is nothing, and inside it thins out.
    for (k, what) in ["X", "Y", "Z"].into_iter().enumerate() {
        let most = |v: &[V]| (0..64).max_by(|a, b| v[*a][k].total_cmp(&v[*b][k])).unwrap();
        let (top, j) = (most(&want), most(&got));
        let at = |j: usize| first + wide * (j as f64 + 0.5);
        near(&format!("millimetres aside, brightest {what}"), at(j), at(top), 1.01 * wide);
        let sum = |v: &[V], from: usize, to: usize| v[from..to].iter().map(|c| c[k]).sum::<f64>();
        let all = sum(&want, 0, 60);
        near(&format!("light within 30 mm, {what}"), sum(&got, 0, 60), all, 0.05 * all);
        near("light beyond the edge", sum(&got, 0, top - 3), 0.0, 1e-3 * all);
    }
}

#[test]
fn mist_weakens_a_beam_and_makes_it_visible() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    // Straight down through 6 cm of thick mist. On paper: single ways, each turned aside where chance says.
    let (wide, high, per_cm) = (0.2, 6.0, 0.12);
    let b = Bench::of(
        &gpu,
        "mist 12\nsun 4 mm from 0 0 60 to 0 0 0 wide 0\ncube 1 mm iron at 60 60\ncube 1 mm iron at -60 -60",
        40,
    );
    let rings = [0.0, 0.26, 0.5, 1.0, 2.0, 4.0];
    let ring = |r: f64| rings.windows(2).position(|w| (w[0]..w[1]).contains(&r));
    let mut seed = 7u64;
    let mut roll = || {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let a = (seed ^ (seed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let a = (a ^ (a >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((a ^ (a >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let (ways, g) = (3_000_000, 0.75f64);
    let mut want = [0.0; 5];
    for _ in 0..ways {
        let (r, a) = (wide * roll().sqrt(), std::f64::consts::TAU * roll());
        let (mut o, mut d) = ([r * a.cos(), r * a.sin(), high], [0.0, 0.0, -1.0]);
        loop {
            let t = -(1.0 - roll()).ln() / per_cm;
            if d[2] < 0.0 && t > -o[2] / d[2] {
                o = mad(o, d, -o[2] / d[2]);
                if let Some(k) = ring(o[0].hypot(o[1])) {
                    want[k] += 1.0 - gloss(-d[2]);
                }
                break;
            }
            o = mad(o, d, t);
            if o[2] > 1.1 * (high + wide) {
                break;
            }
            let k = (1.0 - g * g) / (1.0 - g + 2.0 * g * roll());
            let c = (1.0 + g * g - k * k) / (2.0 * g);
            let (s, a) = ((1.0 - c * c).max(0.0).sqrt(), std::f64::consts::TAU * roll());
            let u = unit(cross(d, if d[0].abs() < 0.5 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
            let v = cross(d, u);
            d = unit(add(mul(d, c), add(mul(u, s * a.cos()), mul(v, s * a.sin()))));
        }
    }
    let all = 1e5 * std::f64::consts::PI * 4e-6;
    let mut got = [0.0; 5];
    for (p, xyz) in b.all() {
        if let Some(k) = ring(100.0 * p[0].hypot(p[1])) {
            got[k] += 1e3 * xyz[1] * b.cell * b.cell;
        }
    }
    let calm = all * (-per_cm * high).exp() * (1.0 - gloss(1.0));
    println!("lumens that were never turned aside: {calm:.5}");
    for k in 0..5 {
        let want = all * want[k] / ways as f64;
        let what = format!("lumens from {} to {} mm", 10.0 * rings[k], 10.0 * rings[k + 1]);
        near(&what, got[k], want, 0.02 * want);
    }
    // From the side, in mist so thin that hardly any light is turned aside twice: a centimetre of it is as bright as what it
    // turns aside towards the eye (Henyey and Greenstein 1941).
    let text = "mist 0.5\nsun 20 mm from -60 0 40 to 60 0 40 wide 0\ncube 1 mm iron at 0 60";
    let (c, eye) = lit(&gpu, text, 24);
    for x in [-0.03, 0.0, 0.03] {
        let p = [x, 0.0, 0.04];
        let to = unit(sub(c.eye, p))[0];
        let phase = (1.0 - g * g) / (4.0 * std::f64::consts::PI * (1.0 + g * g - 2.0 * g * to).powf(1.5));
        let want = 100.0 * 0.005 * phase * (-0.005 * 100.0 * (x + 0.06)).exp();
        let got = eye.sun.in_mist(&gpu, p).unwrap()[1];
        near(&format!("kcd/m2 per centimetre, {} mm along", 1e3 * x), got, want, 0.04 * want);
    }
}

/// The camera and the sharp map look where a prism sends the light, not where it would run without one.
#[test]
fn the_picture_follows_light_that_glass_turns() {
    let sun = "sun 1.2 x 20 mm from -84 -31 10.5 to -10 0 3.5\n";
    let far = |thing: &str| {
        let all = World::read(&format!("{sun}{thing}")).unwrap().sunlit();
        let p = all.iter().map(|(p, _)| *p).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
        (len(p), p[1].atan2(p[0]).to_degrees(), all.len())
    };
    let (r, way, many) = far("prism 30 x 24 mm polycarbonate fixed at 0 0 stand turn 30");
    assert!(many > 9 && (0.06..0.14).contains(&r) && (way + 22.9).abs() < 3.0, "{r} {way} {many}");
    // Iron lets nothing through: then it is the shadow that counts.
    let (_, way, many) = far("prism 30 x 24 mm iron fixed at 0 0 stand turn 30");
    assert!(many < 9 && (way - 22.7).abs() < 6.0, "{way} {many}");
}

/// Light on rough metal and on white stone: the same through a pane of glass as without it, but for what the pane throws back. Without it the
/// eye finds the sun from there by itself, behind it the light is followed forwards.
#[test]
fn light_through_a_pane_falls_on_other_things() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    let n = Material::find("silica").unwrap().index(0.55, 293.0).n;
    // Aslant, so that hardly any of what the copper throws back meets the pane once more.
    let r = fresnel(1.0, Index { n, k: 0.0 }, 15.0 / f64::hypot(15.0, 9.0));
    for thing in ["copper finish matte", "copper finish satin", "marble finish satin"] {
        // How bright the whole picture is, with the sun and without it: nothing else changes.
        let bright = |sun: &str, pane: &str| {
            let text = format!(
                "light 1 lux\n{sun}\nblock 50 x 50 x 10 mm {thing} fixed at 0 0\n\
                 cube 1 mm iron at 0 90\n{pane}"
            );
            let w = World::read(&text).unwrap();
            let heater = Heater::new(&gpu, &w, 4000);
            let mut eye = Eye::new(&gpu, &w, &heater, wgpu::TextureFormat::Rgba8Unorm);
            let c = Camera { eye: [0.05, -0.25, 0.1], target: [0.0, 0.0, 0.01], wide: 0.06, lens: 0.0 };
            let f = Frame {
                size: [160, 100],
                samples: 32,
                bounces: 8,
                band: Band::Light,
                memory: 1e6,
                smooth: 0,
                moves: false,
                stirs: [0.0; 4],
                brief: f32::MAX,
                parts: 1,
            };
            for _ in 0..150 {
                let mut e = gpu.device.create_command_encoder(&Default::default());
                eye.frame(&gpu, &mut e, &heater, &c, &f, false);
                gpu.queue.submit([e.finish()]);
            }
            eye.light(&gpu).unwrap().iter().map(|l| l[1] as f64).sum::<f64>() / 16_000.0
        };
        let sun = "sun 16 mm from 90 0 160 to 0 0 10";
        let pane = "block 30 x 30 x 3 mm silica fixed at 60 0 108";
        let bare = bright(sun, "") - bright("", "");
        let behind = bright(sun, pane) - bright("", pane);
        near(&format!("share through a pane onto {thing}"), behind / bare, (1.0 - r) / (1.0 + r), 0.01);
    }
}

/// What mist throws aside lands on other things as it does on the bench. Seen from so near that hardly any mist is in between.
#[test]
fn light_from_mist_falls_on_other_things() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    let sun = "sun 6 mm from 12 0 100 to 12 0 0";
    let corners = "cube 1 mm iron at 7.5 29.5\ncube 1 mm iron at -7.5 -29.5";
    // What lands on the bench, by what was counted there, in thousands of lux.
    let b = Bench::of(&gpu, &format!("light 1 lux\n{sun}\nmist 3\n{corners}"), 120);
    let here: Vec<f64> = b.all().filter(|(p, _)| f64::hypot(p[0], p[1]) < 2e-3).map(|(_, l)| l[1]).collect();
    let here = here.iter().sum::<f64>() / here.len() as f64;
    for (name, things, high) in [
        ("marble", "block 16 x 60 x 1 mm marble fixed at 0 0 finish matte", 0.001),
        ("the bench", corners, 0.0),
    ] {
        let bright = |more: &str| {
            let w = World::read(&format!("light 1 lux\n{things}\n{more}")).unwrap();
            let heater = Heater::new(&gpu, &w, 4000);
            let mut eye = Eye::new(&gpu, &w, &heater, wgpu::TextureFormat::Rgba8Unorm);
            let c =
                Camera { eye: [0.0, -0.002, high + 0.002], target: [0.0, 0.0, high], wide: 0.4, lens: 0.0 };
            let f = Frame {
                size: [64, 64],
                samples: 16,
                bounces: 8,
                band: Band::Light,
                memory: 1e6,
                smooth: 0,
                moves: false,
                stirs: [0.0; 4],
                brief: f32::MAX,
                parts: 1,
            };
            for _ in 0..600 {
                let mut e = gpu.device.create_command_encoder(&Default::default());
                eye.frame(&gpu, &mut e, &heater, &c, &f, false);
                gpu.queue.submit([e.finish()]);
            }
            eye.light(&gpu).unwrap().iter().map(|l| l[1] as f64).sum::<f64>() / 4096.0
        };
        // How bright it is for a thousand lux straight from above.
        let for_one = (bright("sun 30 mm from 0 0 100 to 0 0 0") - bright("")) / 100.0;
        let beside = bright(&format!("{sun}\nmist 3")) - bright("mist 3");
        near(&format!("what mist throws onto {name}"), beside / for_one, here, 0.05);
    }
}

/// Where nothing moves, a slow card draws only some tiles of a picture at a time. It has to become the same picture.
#[test]
fn a_picture_in_parts_is_the_same_picture() {
    let (_one, gpu) = card();
    if slow(&gpu) {
        return;
    }
    let w = World::read(
        "light 300 lux
sun 14 mm from 60 -30 120 to 0 0 6
block 40 x 40 x 6 mm marble fixed at 0 0
ball 10 mm copper fixed at 12 10 6
block 12 x 12 x 3 mm silica fixed at 10 -6 30",
    )
    .unwrap();
    let heater = Heater::new(&gpu, &w, 4000);
    const N: u32 = 300;
    let drawn = |parts: u32| {
        let mut eye = Eye::new(&gpu, &w, &heater, wgpu::TextureFormat::Rgba8Unorm);
        let c = Camera { eye: [0.05, -0.2, 0.12], target: [0.0, 0.0, 0.004], wide: 0.2, lens: 0.0 };
        let f = Frame {
            size: [320, 200],
            samples: 1,
            bounces: 8,
            band: Band::Light,
            memory: 1e6,
            smooth: 0,
            moves: false,
            stirs: [0.0; 4],
            brief: f32::MAX,
            parts,
        };
        // The first two are always whole.
        for _ in 0..2 + N * parts {
            let mut e = gpu.device.create_command_encoder(&Default::default());
            eye.frame(&gpu, &mut e, &heater, &c, &f, false);
            gpu.queue.submit([e.finish()]);
        }
        eye.light(&gpu).unwrap()
    };
    // Means over squares of 20 pixels, which cut the tiles in every way.
    let squares = |l: &[[f32; 4]]| -> Vec<f64> {
        let mut all = vec![0.0; 160];
        l.iter()
            .enumerate()
            .for_each(|(i, v)| all[i % 320 / 20 + 16 * (i / 320 / 20)] += v[1] as f64 / 400.0);
        all
    };
    let whole = squares(&drawn(1));
    for parts in [2, 8] {
        let light = drawn(parts);
        // Every pixel has seen as much as any other.
        assert!(light.iter().all(|l| l[3] == (N + 2) as f32));
        let mut off: Vec<f64> = squares(&light).iter().zip(&whole).map(|(a, b)| a / b - 1.0).collect();
        off.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        // A single lucky way by glass and copper can bring as much light as all others to a square: leave out some of them.
        let off = &off[..150];
        let sum = |of: fn(f64) -> f64| off.iter().map(|v| of(*v)).sum::<f64>() / 150.0;
        println!("{parts} parts: {:+.5} brighter, a square is off by {:.4}", sum(|v| v), sum(f64::abs));
        assert!(sum(|v| v).abs() < 0.002 && sum(f64::abs) < 0.01);
    }
}
