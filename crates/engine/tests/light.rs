//! The card's pictures against exact answers, and against a slow tracer that shares nothing with it but the shapes, the
//! measured indices and the room: double precision, one wavelength at a time, never looking for a lamp on purpose.
use gnostic_engine::{World, desk::Desk, gpu::*, magnet::Field, motion::Motion, room::*, vec::*};
use gnostic_matter::*;
use std::{
    f64::consts::{PI, TAU},
    sync::{Mutex, MutexGuard},
};

struct Dice(u64);
impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}
fn around(n: V, c: f64, a: f64) -> V {
    let s = (1.0 - c * c).max(0.0).sqrt();
    let x = unit(cross(if n[0].abs() < 0.7 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, n));
    let y = cross(n, x);
    add(mul(n, c), add(mul(x, s * a.cos()), mul(y, s * a.sin())))
}
/// Reflectance of a flat surface with refraction index n + ik for unpolarised light.
fn mirror(n: f64, k: f64, c: f64) -> f64 {
    let s2 = 1.0 - c * c;
    // The complex cosine behind the surface times the index, p + iq.
    let (re, im) = (n * n - k * k - s2, 2.0 * n * k);
    let m = re.hypot(im);
    let (p, q) = ((0.5 * (m + re)).max(0.0).sqrt(), (0.5 * (m - re)).max(0.0).sqrt());
    let rs = ((c - p).powi(2) + q * q) / ((c + p).powi(2) + q * q);
    let (a, b) = (n * n - k * k, 2.0 * n * k);
    let rp = ((a * c - p).powi(2) + (b * c - q).powi(2)) / ((a * c + p).powi(2) + (b * c + q).powi(2));
    0.5 * (rs + rp)
}
/// The same with a film on it, `thick` waves in air deep: the fields on both of its sides, tied by its matrix (Abelès).
fn filmed(film: Index, thick: f64, below: Index, c: f64) -> f64 {
    type Z = [f64; 2];
    let mul = |a: Z, b: Z| [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]];
    let div = |a: Z, b: Z| mul(a, [b[0] / (b[0] * b[0] + b[1] * b[1]), -b[1] / (b[0] * b[0] + b[1] * b[1])]);
    let add = |a: Z, b: Z| [a[0] + b[0], a[1] + b[1]];
    let root = |z: Z| {
        let m = z[0].hypot(z[1]);
        [(0.5 * (m + z[0])).max(0.0).sqrt(), (0.5 * (m - z[0])).max(0.0).sqrt()]
    };
    let (n1, n2) = ([film.n, film.k], [below.n, below.k]);
    let along = |n: Z| {
        let e = mul(n, n);
        root([e[0] - (1.0 - c * c), e[1]])
    };
    let (q1, q2) = (along(n1), along(n2));
    let d = [TAU * thick * q1[0], TAU * thick * q1[1]];
    // Cosine and sine of a complex number.
    let (cos, sin) = (
        [d[0].cos() * d[1].cosh(), -d[0].sin() * d[1].sinh()],
        [d[0].sin() * d[1].cosh(), d[0].cos() * d[1].sinh()],
    );
    // Light that goes on is written as exp(+ikz) here, so the matrix has -i.
    let i = [0.0, -1.0];
    let back = |own: f64, y1: Z, y2: Z| {
        let b = add(cos, mul(mul(i, div(sin, y1)), y2));
        let e = add(mul(mul(i, sin), y1), mul(cos, y2));
        let r = div(add([own * b[0], own * b[1]], [-e[0], -e[1]]), add([own * b[0], own * b[1]], e));
        r[0] * r[0] + r[1] * r[1]
    };
    0.5 * (back(c, q1, q2) + back(1.0 / c, div(mul(n1, n1), q1), div(mul(n2, n2), q2)))
}
/// Share that small mirrors with this mean slope throw from `v` towards `l`, times the cosine of `l`, without Fresnel.
fn small_mirrors(n: V, v: V, l: V, a: f64) -> (f64, f64) {
    let h = unit(add(v, l));
    let (nh, nv, nl) = (dot(n, h), dot(n, v), dot(n, l));
    let a2 = a * a;
    let d = a2 / (PI * (nh * nh * (a2 - 1.0) + 1.0).powi(2));
    let shade = |c: f64| 0.5 * ((1.0 + a2 * (1.0 / (c * c) - 1.0)).sqrt() - 1.0);
    (d / (4.0 * nv * (1.0 + shade(nv) + shade(nl))), dot(h, v))
}
/// Where light goes on from something that shines and also throws light back from below, and how likely that was, per steradian.
/// Half of all ways follow the one, half the other.
fn onward(n: V, v: V, a: f64, dice: &mut Dice) -> (V, f64) {
    let (u, turn) = (dice.roll(), TAU * dice.roll());
    let l = if dice.roll() < 0.5 {
        around(n, u.sqrt(), turn)
    } else {
        let h = around(n, ((1.0 - u) / (1.0 + u * (a * a - 1.0))).sqrt(), turn);
        unit(sub(mul(h, 2.0 * dot(v, h)), v))
    };
    let h = unit(add(v, l));
    let lean = a * a / (PI * (dot(n, h).powi(2) * (a * a - 1.0) + 1.0).powi(2));
    (l, 0.5 * dot(n, l).max(0.0) / PI + 0.5 * lean * dot(n, h) / (4.0 * dot(v, h)))
}
/// A cloud of flakes that lie along `f`, in the general form of Heitz and others (2015), under a foil of index 1.5: what one
/// flake throws from `l` to `v`, averaged over all depths, per steradian.
fn flakes(n: V, v: V, l: V, f: V, a2: f64, um: f64) -> f64 {
    let under = |d: V| {
        let flat = mul(sub(d, mul(n, dot(d, n))), 1.0 / 1.5);
        add(flat, mul(n, (1.0 - dot(flat, flat)).sqrt()))
    };
    let (v, l) = (under(v), under(l));
    // S has the values 1, 1 and a² along two ways across `f` and along it.
    let x = unit(cross(f, if f[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    let y = cross(f, x);
    let form = |d: V, along: f64| dot(d, x).powi(2) + dot(d, y).powi(2) + along * dot(d, f).powi(2);
    let shade = |d: V| form(d, a2).sqrt();
    let many = 1.0 / (PI * a2.sqrt() * form(unit(add(v, l)), 1.0 / a2).powi(2));
    // Depth by depth.
    let (cv, cl) = (dot(v, n), dot(l, n));
    let deep: f64 = (0..400)
        .map(|i| 2.0 * (i as f64 + 0.5) / 400.0)
        .map(|t| (-t * (shade(v) / cv + shade(l) / cl)).exp() * 2.0 / 400.0)
        .sum();
    let green = 0.06 + 0.94 * (-((um - 0.545) / 0.05).powi(2)).exp();
    green * (0.6 * many / 4.0 * deep / (cv * cl) + 0.02)
}
/// Radiance along a way, in W/m²/sr/µm.
fn trace(w: &World, room: &Room, field: Option<&Field>, mut o: V, mut d: V, um: f64, dice: &mut Dice) -> f64 {
    let poses: Vec<Pose> = w.bodies.iter().map(|b| b.pose).collect();
    let nm = um * 1e3;
    let mut gain = 1.0;
    let mut sum = 0.0;
    let mut inside: Option<usize> = None;
    for _ in 0..40 {
        let floor = if d[2] < 0.0 && inside.is_none() && !w.bare { -o[2] / d[2] } else { f64::MAX };
        let lamp = room
            .lamps
            .iter()
            .filter_map(|l| l.meet(o, d).map(|t| (t, l.bright)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(usize, f64, V)> = None;
        for (i, b) in w.bodies.iter().enumerate() {
            if inside.is_some_and(|j| j != i) {
                continue;
            }
            if let Some(m) = b.part.solid.meet(b.pose.inner(o), b.pose.inner_way(d), 1e-7, inside.is_some())
                && best.is_none_or(|b| m.t < b.1)
            {
                best = Some((i, m.t, unit(b.pose.outer_way(m.normal))));
            }
        }
        let body = best.map_or(f64::MAX, |b| b.1);
        let far = lamp.map_or(f64::MAX, |l| l.0);
        // The sun, if this way happens to lead to it through the opening.
        if let Some(s) = w.sun.filter(|s| inside.is_none() && -dot(d, s.along) > (0.5 * s.wide).cos()) {
            let t = dot(sub(s.from, o), s.along) / dot(d, s.along);
            let p = sub(mad(o, d, t), s.from);
            let [x, y] = s.across().map(|a| dot(p, a).abs());
            let open = if s.round {
                x.hypot(y) < 0.5 * s.size[0]
            } else {
                x < 0.5 * s.size[0] && y < 0.5 * s.size[1]
            };
            if t > 0.0 && t < body.min(floor) && open {
                let day: f64 =
                    (0..81).map(|i| 380.0 + 5.0 * i as f64).map(|nm| daylight(nm) * observer(nm)[1]).sum();
                sum +=
                    gain * s.lux / (day * 5e-3 * LUMENS) * daylight(nm) / (PI * (0.5 * s.wide).sin().powi(2));
            }
        }
        if inside.is_none() && far < body.min(floor) {
            return sum + gain * lamp.unwrap().1 * daylight(nm);
        }
        if body == f64::MAX && floor == f64::MAX {
            return if inside.is_some() { sum } else { sum + gain * room.walls * walls(d) * daylight(nm) };
        }
        let v = mul(d, -1.0);
        if floor < body {
            // The bench: gloss of index 1.5 over grey.
            let n = [0.0, 0.0, 1.0];
            let (l, chance) = onward(n, v, GLOSS, dice);
            if l[2] <= 0.0 {
                return sum;
            }
            let (s, c) = small_mirrors(n, v, l, GLOSS);
            o = mad(o, d, floor);
            let grey = (1.0 - mirror(1.5, 0.0, v[2]))
                * (1.0 - mirror(1.5, 0.0, l[2]))
                * room.bench
                * grain(o[0], o[1])
                / PI
                * l[2];
            gain *= (s * mirror(1.5, 0.0, c) + grey) / chance;
            d = l;
            continue;
        }
        let (i, t, mut n) = best.unwrap();
        let b = &w.bodies[i];
        let m = b.part.face();
        let x = m.index(um, b.kelvin);
        let nm = b.part.film();
        let over = b.part.grows().map(|o| o.matter().index(um, b.kelvin)).filter(|_| nm > 0.0);
        let mirror = |n: f64, k: f64, c: f64| match over {
            Some(film) => filmed(film, nm * 1e-3 / um, Index { n, k }, c),
            None => mirror(n, k, c),
        };
        o = mad(o, d, t);
        let top = b.part.film && b.pose.inner(o)[2] > b.part.solid.hi[2] - 1e-7;
        let (m, x) =
            if b.part.film && !top { (b.part.material, b.part.material.index(um, b.kelvin)) } else { (m, x) };
        if top {
            let l = around(n, dice.roll().sqrt(), TAU * dice.roll());
            let (s, c) = small_mirrors(n, v, l, b.part.rough);
            let h = field.map_or([0.0; 3], |f| f.at(mad(o, n, 1e-5), &poses));
            // Every capsule has flakes of its own.
            let a2 = (0.05 + 0.95 * (-len(h) / 1e-3).exp()) * (0.7 + 0.6 * dice.roll());
            let below = (1.0 - mirror(x.n, x.k, dot(n, v)))
                * (1.0 - mirror(x.n, x.k, dot(n, l)))
                * flakes(n, v, l, unit(add(h, [1e-12; 3])), a2, um);
            gain *= PI * (s * mirror(x.n, x.k, c) / dot(n, l) + below);
            d = l;
            continue;
        }
        if m.opaque() || b.part.skin.is_some() {
            let hot = planck(um * 1e-6, b.kelvin) * 1e-6;
            // What the surface itself does with one way, and where it sends it.
            let (f, l) = if b.part.rough < 0.004 {
                (mirror(x.n, x.k, dot(n, v)), sub(d, mul(n, 2.0 * dot(n, d))))
            } else {
                // One of the small mirrors, as often as their surface points that way (Walter and others, 2007).
                let a = b.part.rough;
                let u = dice.roll();
                let h = around(n, ((1.0 - u) / (1.0 + u * (a * a - 1.0))).sqrt(), TAU * dice.roll());
                let l = sub(mul(h, 2.0 * dot(v, h)), v);
                let f = if dot(l, n) > 0.0 && dot(v, h) > 0.0 {
                    let (s, c) = small_mirrors(n, v, l, a);
                    let nh = dot(n, h);
                    let chance = a * a / (PI * (nh * nh * (a * a - 1.0) + 1.0).powi(2)) * nh / (4.0 * c);
                    s * mirror(x.n, x.k, c) / chance
                } else {
                    0.0
                };
                (f, unit(l))
            };
            // White stone: what gets in comes back from below, the same towards everywhere.
            let out = |c: f64| 1.0 - mirror(x.n, x.k, c);
            let white = if m.metal { 0.0 } else { m.white(um) };
            let up = if white > 0.0 {
                let all = (0..40).map(|i| out(((i as f64 + 0.5) / 40.0).sqrt())).sum::<f64>() / 40.0;
                out(dot(n, v)) * white * all
            } else {
                0.0
            };
            // Kirchhoff: what light from outside would lose here is what the surface sends out.
            sum += gain * (1.0 - f - up) * hot;
            if white > 0.0 {
                let (l, chance) = onward(n, v, b.part.rough, dice);
                if dot(n, l) <= 0.0 {
                    return sum;
                }
                let (s, c) = small_mirrors(n, v, l, b.part.rough);
                let below = out(dot(n, v)) * out(dot(n, l)) * white / PI * dot(n, l);
                gain *= (s * mirror(x.n, x.k, c) + below) / chance;
                d = l;
                continue;
            }
            gain *= f;
            if gain <= 0.0 {
                return sum;
            }
            d = l;
        } else {
            let mut ratio = x.n;
            if inside.is_some() {
                n = mul(n, -1.0);
                gain *= (-4.0 * PI * x.k / (um * 1e-6) * t - Dye::blue().fades(um) * b.part.dyed * t).exp();
                ratio = 1.0 / x.n;
            }
            let c = dot(n, v);
            let s2 = (1.0 - c * c) / (ratio * ratio);
            let f = if s2 >= 1.0 { 1.0 } else { mirror(ratio, 0.0, c) };
            if dice.roll() < f {
                d = add(d, mul(n, 2.0 * c));
            } else {
                d = unit(add(mul(d, 1.0 / ratio), mul(n, c / ratio - (1.0 - s2).sqrt())));
                inside = if inside.is_some() { None } else { Some(i) };
            }
        }
        if gain < 0.02 {
            if dice.roll() > 0.2 {
                return sum;
            }
            gain *= 5.0;
        }
    }
    sum
}
/// Luminance in cd/m² of every pixel, from ways spread evenly over the visible range.
fn slow(w: &World, c: &Camera, [wide, high]: [usize; 2], samples: usize) -> Vec<f64> {
    let room = Room::of(w);
    let still = Motion::new(w);
    let into = unit(sub(c.target, c.eye));
    let right = unit(cross(into, [0.0, 0.0, 1.0]));
    let up = cross(right, into);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows: Vec<std::sync::Mutex<Vec<f64>>> = (0..high).map(|_| Default::default()).collect();
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                loop {
                    let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if y >= high {
                        return;
                    }
                    let mut dice = Dice(y as u64 * 7_919_113);
                    let row = (0..wide).map(|x| {
                        let mut sum = 0.0;
                        for i in 0..samples {
                            let p = (x as f64 + dice.roll()) / wide as f64 * 2.0 - 1.0;
                            let q = 1.0 - (y as f64 + dice.roll()) / high as f64 * 2.0;
                            let d = unit(add(
                                into,
                                add(mul(right, p * c.wide), mul(up, q * c.wide * high as f64 / wide as f64)),
                            ));
                            // The lens sees sharply what is as far away as its target.
                            let (r, a) = (c.lens * dice.roll().sqrt(), TAU * dice.roll());
                            let off = add(mul(right, r * a.cos()), mul(up, r * a.sin()));
                            let sharp = mad(c.eye, d, len(sub(c.target, c.eye)) / dot(d, into));
                            let o = add(c.eye, off);
                            let d = unit(sub(sharp, o));
                            let um = 0.38 + 0.4 * (i as f64 + dice.roll()) / samples as f64;
                            sum += trace(w, &room, still.field.as_ref(), o, d, um, &mut dice)
                                * observer(um * 1e3)[1];
                        }
                        sum * 0.4 * LUMENS / samples as f64
                    });
                    *rows[y].lock().unwrap() = row.collect();
                }
            });
        }
    });
    rows.into_iter().flat_map(|r| r.into_inner().unwrap()).collect()
}
fn quick(gpu: &Gpu, w: &World, c: &Camera, size: [usize; 2], samples: u32, band: Band) -> Vec<f64> {
    pictures(gpu, w, c, size, samples, band).iter().map(|l| l[1] as f64).collect()
}
fn pictures(gpu: &Gpu, w: &World, c: &Camera, size: [usize; 2], samples: u32, band: Band) -> Vec<[f32; 4]> {
    let heater = Heater::new(gpu, w, 4000);
    let mut eye = Eye::new(gpu, w, &heater, wgpu::TextureFormat::Rgba8Unorm);
    let still = Motion::new(w);
    while eye.films.develop(gpu, w, still.field.as_ref()) || !eye.films.sharp() {}
    let f = Frame {
        size: size.map(|v| v as u32),
        samples: 16,
        bounces: 24,
        band,
        memory: 1e6,
        smooth: 0,
        moves: false,
        stirs: [0.0; 4],
        brief: f32::MAX,
        parts: 1,
    };
    for _ in 0..samples.div_ceil(16) {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        eye.frame(gpu, &mut e, &heater, c, &f, false);
        gpu.queue.submit([e.finish()]);
    }
    eye.light(gpu).unwrap()
}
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
fn sharp(text: &str) -> World {
    let mut w = World::read(text).unwrap();
    for b in &mut w.bodies {
        b.part.edge = 0.0;
    }
    w
}
const SIZE: [usize; 2] = [64, 40];

#[test]
fn everything_vanishes_in_a_furnace() {
    // Bodies as warm as the room send out and throw back just what the room does: nobody could see them.
    let Some((_one, gpu)) = card() else { return };
    let w = sharp(
        "room 700 K\nball 20 mm iron 700 K at -30 0\nball 20 mm gold 700 K finish mirror\ncube 16 mm silica glass 700 K at 28 0 turn 20\n\
         tube 16 x 12 x 30 mm copper 700 K at 0 30\ndisc 20 x 3 mm diamond 700 K at 0 -30\nball 14 mm marble 700 K at -24 26\ncup 20 x 20 x 2 mm graphite 700 K at 30 30 finish rough",
    );
    let want = heat_radiance(700.0);
    let got = quick(&gpu, &w, &Camera::of(&w), SIZE, 8192, Band::Heat);
    let most = |v: &[f64]| v.iter().map(|g| (g / want - 1.0).abs()).fold(0.0, f64::max);
    let patches: Vec<f64> = (0..160)
        .map(|i| (0..16).map(|k| got[(i / 16 * 4 + k / 4) * 64 + i % 16 * 4 + k % 4]).sum::<f64>() / 16.0)
        .collect();
    println!(
        "furnace: worst pixel {:.2} %, worst patch of 4 x 4 {:.2} %",
        most(&got) * 100.0,
        most(&patches) * 100.0
    );
    assert!(most(&got) < 0.02 && most(&patches) < 0.004);
}
#[test]
fn a_black_ball_is_as_bright_as_planck_says() {
    let Some((_one, gpu)) = card() else { return };
    for t in [900.0, 1500.0, 2500.0] {
        let w = sharp(&format!("light off\nfloating\nball 20 mm tungsten {t} K finish mirror"));
        // Straight at it, where the reflectance is that of a perpendicular look.
        let c = Camera { eye: [0.0, -1.0, 0.0], target: w.extent().0, wide: 1e-4, lens: 0.0 };
        let c = Camera { eye: [c.target[0], -1.0, c.target[2]], ..c };
        let m = Material::find("tungsten").unwrap();
        let want: f64 = (0..400)
            .map(|i| 380.5 + i as f64)
            .map(|nm| {
                (1.0 - m.reflectance(nm * 1e-3, t, 1.0))
                    * planck(nm * 1e-9, t)
                    * 1e-6
                    * observer(nm)[1]
                    * 1e-3
                    * LUMENS
            })
            .sum();
        let got = quick(&gpu, &w, &c, [16, 16], 256, Band::Light);
        let got = got.iter().sum::<f64>() / got.len() as f64;
        println!("tungsten at {t} K: {got:.4e} cd/m², expected {want:.4e}");
        assert!((got / want - 1.0).abs() < 0.005, "{got} {want}");
    }
}
#[test]
fn x_rays_fade_by_the_measured_law() {
    let Some((_one, gpu)) = card() else { return };
    let w = sharp("floating\nblock 40 x 6 x 40 mm aluminium");
    let c = Camera { eye: [0.0, -1.0, w.extent().0[2]], target: w.extent().0, wide: 1e-3, lens: 0.0 };
    for kev in [30.0, 80.0, 200.0] {
        // The block's own lines are placed for 80 keV, so the others are asked for on purpose.
        let heater = Heater::new(&gpu, &w, 4000);
        let mut eye = Eye::new(&gpu, &w, &heater, wgpu::TextureFormat::Rgba8Unorm);
        eye.place(&gpu, &w, &heater, None, kev);
        let mut e = gpu.device.create_command_encoder(&Default::default());
        eye.frame(
            &gpu,
            &mut e,
            &heater,
            &c,
            &Frame {
                size: [8, 8],
                samples: 4,
                bounces: 1,
                band: Band::Xray(kev),
                memory: 0.0,
                smooth: 0,
                moves: false,
                stirs: [0.0; 4],
                brief: f32::MAX,
                parts: 1,
            },
            false,
        );
        gpu.queue.submit([e.finish()]);
        let got = eye.light(&gpu).unwrap()[20][1] as f64;
        let want = (-0.006 * Material::find("aluminium").unwrap().xray(kev)).exp();
        assert!((got / want - 1.0).abs() < 1e-3, "{kev} keV: {got} {want}");
    }
}
#[test]
fn the_bench_gets_the_light_that_was_asked_for() {
    let w = sharp("light 800 lux\nball 20 mm iron");
    let room = Room::of(&w);
    let day: f64 =
        (0..401).map(|i| 380.0 + i as f64).map(|nm| daylight(nm) * observer(nm)[1] * 1e-3 * LUMENS).sum();
    let lux = room.falls([0.0; 3]) * day;
    assert!((lux / 800.0 - 1.0).abs() < 2e-3, "{lux}");
}
/// Seen along the bench, its grain is kilometres away. It once left all bounds there, and single pixels came out
/// brighter than any lamp.
#[test]
fn the_bench_stays_grey_to_the_horizon() {
    let Some((_one, gpu)) = card() else { return };
    let w = sharp("light 800 lux\nball 2 mm iron at 0 400");
    let c = Camera { eye: [0.0, 0.0, 1e-3], target: [0.0, -1.0, 1e-3], wide: 1e-6, lens: 0.0 };
    let l = quick(&gpu, &w, &c, [128, 80], 64, Band::Light);
    let day: f64 =
        (0..401).map(|i| 380.0 + i as f64).map(|nm| daylight(nm) * observer(nm)[1] * 1e-3 * LUMENS).sum();
    let lamp = Room::of(&w).lamps.iter().map(|l| l.bright).fold(0.0, f64::max) * day;
    let most = l[128 * 40..].iter().fold(0.0, |a: f64, b| a.max(*b));
    println!("bench at the horizon: up to {most:.1} cd/m², lamps {lamp:.0} cd/m²");
    assert!(l.iter().all(|v| (0.0..lamp).contains(v)), "{most} cd/m² against {lamp} from the lamps");
}
/// Means over patches of 8 × 8 pixels, both ways.
fn compare(gpu: &Gpu, name: &str, text: &str, samples: usize) {
    compare_to(gpu, name, text, samples, 0.02);
}
fn compare_to(gpu: &Gpu, name: &str, text: &str, samples: usize, far: f64) {
    let w = sharp(text);
    let c = Camera::of(&w);
    let began = std::time::Instant::now();
    let a = slow(&w, &c, SIZE, samples);
    let took = began.elapsed().as_secs_f64();
    let b = quick(gpu, &w, &c, SIZE, 4096, Band::Light);
    weigh(name, &a, &b, took, far);
}
/// `b` by `a`: in patches it may be off by this share, and by half of it on the whole.
fn weigh(name: &str, a: &[f64], b: &[f64], took: f64, far: f64) {
    let patch = |v: &[f64], x: usize, y: usize| {
        (0..64).map(|i| v[(y * 8 + i / 8) * SIZE[0] + x * 8 + i % 8]).sum::<f64>() / 64.0
    };
    let miss: Vec<f64> = (0..SIZE[0] / 8 * (SIZE[1] / 8))
        .map(|i| (i % (SIZE[0] / 8), i / (SIZE[0] / 8)))
        .map(|(x, y)| patch(b, x, y) / patch(a, x, y) - 1.0)
        .collect();
    let whole = b.iter().sum::<f64>() / a.iter().sum::<f64>() - 1.0;
    let rms = (miss.iter().map(|m| m * m).sum::<f64>() / miss.len() as f64).sqrt();
    let worst = miss.iter().fold(0.0f64, |a, m| a.max(m.abs()));
    println!(
        "{name}: whole picture {:+.2} %, patches {:.2} % rms, worst {:.2} % (slow way {took:.1} s)",
        whole * 100.0,
        rms * 100.0,
        worst * 100.0
    );
    assert!(whole.abs() < 0.5 * far && rms < far, "{name}: {miss:.3?}");
}
#[test]
fn metals_match_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    compare(
        &gpu,
        "metals",
        "light 800 lux\nball 20 mm gold at -24 0 finish satin\ncube 16 mm copper at 0 6 turn 25 finish matte\ntube 18 x 12 x 24 mm iron at 28 0 finish mirror",
        3000,
    );
}
/// White stone, which throws light back from below its surface: by lamps, polished and not, and glowing by itself.
#[test]
fn marble_matches_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    let text = "light 400 lux\nball 20 mm marble at -13 0\ncube 16 mm marble at 12 6 turn 25 finish polished\nball 10 mm copper at 2 -14 finish satin";
    compare_to(&gpu, "marble", text, 12_000, 0.03);
    let text = "light 4 lux\nvacuum\nball 20 mm marble 1150 K at -11 0\nblock 16 x 16 x 12 mm marble at 10 4 turn 25";
    compare_to(&gpu, "hot marble", text, 20_000, 0.04);
}
/// Straw, blue and the second blue, from everywhere at once.
#[test]
fn tempered_iron_matches_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    compare(
        &gpu,
        "tempered",
        "light 800 lux\nball 20 mm iron oxide 9 nm at -24 0 finish satin\nball 20 mm iron oxide 42 nm at 0 6 finish mirror\nrod 16 x 24 mm iron oxide 156 nm at 28 0 turn 70 finish matte",
        3000,
    );
}
/// Dark over a pole, bright where the field runs along it; and by just as much as the flakes in it say.
#[test]
fn a_viewing_film_matches_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    let text = "light 700 lux\ndisc 20 x 6 mm neodymium at -12 0\nblock 24 x 10 x 6 mm neodymium at 14 0 north right\n\
                block 60 x 40 x 1 mm glass film fixed at 0 0 6.5";
    compare(&gpu, "viewing film", text, 24_000);
    let w = sharp(text);
    // From straight above, along a line across the disc.
    let c = Camera { eye: [-0.012, 0.0, 0.2], target: [-0.012, 0.001, 0.0], wide: 0.08, lens: 0.0 };
    let all = quick(&gpu, &w, &c, [64, 4], 2048, Band::Light);
    let row = &all[128..192];
    let most = |r: std::ops::Range<usize>| row[r].iter().fold(0.0f64, |a, v| a.max(*v));
    let (left, pole, right) = (most(0..20), most(24..38), most(44..60));
    println!("over the pole {pole:.1}, over the rim {left:.1} and {right:.1} cd/m²");
    assert!(left > 2.0 * pole && right > 2.0 * pole, "{row:.1?}");
}
#[test]
fn a_film_of_oxide_has_its_own_colour() {
    let Some((_one, gpu)) = card() else { return };
    for nm in [4.0, 17.0, 41.0, 90.0, 270.0, 5000.0] {
        let w = sharp(&format!(
            "vacuum\nlight off\nfloating\nball 20 mm iron 1100 K oxide {nm} nm finish mirror"
        ));
        let at = w.extent().0;
        let c = Camera { eye: [at[0], -1.0, at[2]], target: at, wide: 1e-4, lens: 0.0 };
        let iron = Material::find("iron").unwrap();
        let film = iron.oxide().unwrap().matter();
        let mut want = [0.0; 3];
        for l in (0..400).map(|i| 380.5 + i as f64) {
            let um = l * 1e-3;
            let r = filmed(film.index(um, 1100.0), nm / l, iron.index(um, 1100.0), 1.0);
            for (w, eye) in want.iter_mut().zip(observer(l)) {
                *w += (1.0 - r) * planck(l * 1e-9, 1100.0) * 1e-6 * eye * 1e-3 * LUMENS;
            }
        }
        let all = pictures(&gpu, &w, &c, [16, 16], 1024, Band::Light);
        let got = [0, 1, 2].map(|k| all.iter().map(|l| l[k] as f64).sum::<f64>() / all.len() as f64);
        println!("{nm} nm: {got:.4?} for {want:.4?}");
        assert!((0..3).all(|k| (got[k] / want[k] - 1.0).abs() < 0.01), "{nm} nm");
    }
}
#[test]
fn glowing_bodies_match_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    compare(
        &gpu,
        "glowing",
        "light 40 lux\nball 20 mm iron 1300 K at -14 0 skin magnetite finish matte\ncube 16 mm copper 1200 K at 12 6 turn 25 finish satin\ndisc 20 x 4 mm silver at 4 -20",
        3000,
    );
}
#[test]
fn glass_matches_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    compare(
        &gpu,
        "glass",
        "light 800 lux\nball 20 mm silica glass at -14 0\nprism 18 x 26 mm window glass at 16 4 turn 20\ncube 9 mm diamond at 4 -20 turn 10",
        3000,
    );
}
/// Ice with methylene blue in it: every colour fades on its way through as it was measured to.
#[test]
fn dyed_ice_matches_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    compare(
        &gpu,
        "dyed ice",
        "light 800 lux\nball 20 mm ice -5 C dyed 8 at -14 0\ncube 15 mm ice -5 C dyed 60 at 12 4 turn 20",
        3000,
    );
}
/// The same for water, which has no formula but cubes, and its ink others again.
#[test]
fn inked_water_matches_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    for strength in [0.0, 15.0] {
        let text = format!("light 800 lux\nfloating\nball 20 mm water dyed {strength}");
        let mut d = Desk::new(gpu.clone(), wgpu::TextureFormat::Rgba8Unorm, &text).unwrap();
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: SIZE[0] as u32, height: SIZE[1] as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        d.beat = Some(1.0 / 60.0);
        let mut n = 0;
        while d.stage().2 < 3000.0 && n < 20_000 {
            // Long enough for it to get its cubes.
            d.running = d.time < 0.1;
            if d.ready() {
                d.frame(&view, SIZE.map(|v| v as u32));
                n += 1;
            }
        }
        let b: Vec<f64> = d.light().unwrap().iter().map(|l| l[1] as f64).collect();
        let a = slow(&World::read(&text).unwrap(), &d.camera(), SIZE, 3000);
        weigh("inked water", &a, &b, 0.0, 0.03);
    }
}

/// Light followed forwards from the sun against light followed backwards to it. The slow tracer finds the sun only by chance,
/// so it is twenty times as wide here as the real one, and where it is seen on metal the slow picture keeps some grain.
#[test]
fn sunlight_matches_the_slow_tracer() {
    let Some((_one, gpu)) = card() else { return };
    let sun = "light 2000 lux\nsun 40 mm from -60 -50 80 to 0 0 8 wide 10\n";
    let high = "light 2000 lux\nsun 24 mm from -40 -30 110 to 0 0 42 wide 10\n";
    // Without a graphics card each of them takes some minutes: then two have to do.
    for (name, thing, samples, far) in [
        ("sun and nothing else", "cube 1 mm iron at 0 60", 10_000, 0.03),
        ("sun and glass", "ball 22 mm silica glass at 0 0", 20_000, 0.05),
        ("sun and a ring", "ring 30 x 26 x 9 mm gold at 0 0 finish polished", 40_000, 0.06),
        ("sun and rough metal", "cube 16 mm copper at 0 0 turn 25 finish matte", 30_000, 0.12),
    ] {
        if !gpu.basic() || ["sun and a ring", "off a gold ring onto marble"].contains(&name) {
            compare_to(&gpu, name, &format!("{sun}{thing}"), samples, far);
        }
    }
    for (name, thing, samples, far) in [
        (
            "through a ball onto copper",
            "ball 24 mm silica fixed at 0 0 30\nblock 50 x 50 x 8 mm copper fixed at 8 6 finish matte",
            30_000,
            0.08,
        ),
        (
            "off a mirror onto iron",
            "block 4 x 40 x 40 mm silver fixed at 12 9 20 turn 37 finish mirror\nblock 70 x 70 x 8 mm iron fixed at 0 0 finish matte",
            30_000,
            0.08,
        ),
        (
            "off a gold ring onto marble",
            "ring 24 x 20 x 9 mm gold fixed at 0 0 9 finish polished\nblock 50 x 50 x 8 mm marble fixed at 4 2 finish matte",
            60_000,
            0.06,
        ),
        (
            "through a ball onto marble",
            "ball 24 mm silica fixed at 0 0 30\nblock 50 x 50 x 8 mm marble fixed at 8 6 finish matte",
            60_000,
            0.06,
        ),
    ] {
        if !gpu.basic() || ["sun and a ring", "off a gold ring onto marble"].contains(&name) {
            compare_to(&gpu, name, &format!("{high}{thing}"), samples, far);
        }
    }
}
