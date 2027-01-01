//! The heat law against cases that have been solved on paper.
use gnostic_engine::{heat::*, shape::Solid, vec::*, world::*};
use gnostic_matter::{Material, STEFAN};
use std::f64::consts::PI;

fn body(solid: Solid, material: &'static Material, kelvin: f64) -> Body {
    Body {
        name: "test".into(),
        part: Part {
            solid,
            material,
            skin: None,
            oxide: None,
            north: None,
            film: false,
            rough: 0.0,
            edge: 0.0,
            dyed: 0.0,
        },
        pose: Pose::default(),
        kelvin,
        drives: vec![],
        current: 0.0,
        fixed: true,
        speed: [0.0; 3],
        spin: [0.0; 3],
        line: 0,
        blob: None,
        worn: 0,
        ghost: false,
    }
}
#[track_caller]
fn near(what: &str, got: f64, want: f64, by: f64) {
    println!("{what}: {got:.5}, on paper {want:.5}");
    assert!((got - want).abs() <= by, "{what}: {got} instead of {want}");
}

/// A ball in a stream that takes heat in proportion to the difference (Carslaw and Jaeger, section 9.4).
#[test]
fn a_ball_cools_as_fourier_worked_out() {
    // k = 50, cp = 500, density 8000: spreading 1.25e-5 m²/s. Radius 10 mm and 5000 W/m²/K: Biot number 1.
    let m = Material::ideal(8000.0, 500.0, 50.0, None);
    let mut h = Heat::new(&body(Solid::ball(0.02), m, 1000.0), &World::default(), 32 * 32 * 32);
    h.instead = Some(|t| 5000.0 * (t - 300.0));
    let (alpha, r) = (1.25e-5, 0.01);
    for _ in 0..16 {
        h.step(0.25);
    }
    let fo = alpha * 4.0 / (r * r);
    // With Biot number 1 the roots of 1 - z cot z = 1 are the odd multiples of pi/2.
    let exact = |x: f64| {
        (0..40)
            .map(|i| {
                let z = (i as f64 + 0.5) * PI;
                let c = 4.0 * (z.sin() - z * z.cos()) / (2.0 * z - (2.0 * z).sin());
                let s = if x == 0.0 { 1.0 } else { (z * x).sin() / (z * x) };
                c * s * (-z * z * fo).exp()
            })
            .sum::<f64>()
    };
    let mut worst = 0.0f64;
    for c in (0..h.content.len()).filter(|c| h.grid.boxes[*c].fill > 0.99) {
        let x = len(h.grid.middle(c)) / r;
        worst = worst.max(((h.kelvin(c) - 300.0) / 700.0 - exact(x)).abs());
    }
    near("largest miss of any full box, share of the drop", worst, 0.0, 0.006);
    let mean = (h.total() / (8000.0 * 4.0 / 3.0 * PI * 1e-6) / 500.0 + 293.15 - 300.0) / 700.0;
    let shells = 2000;
    let known = (0..shells)
        .map(|i| (i as f64 + 0.5) / shells as f64)
        .map(|x| exact(x) * 3.0 * x * x / shells as f64)
        .sum::<f64>();
    near("mean", mean, known, 0.004);
}
/// A front of melting that starts at a hot wall (Neumann's solution of Stefan's problem).
#[test]
fn ice_like_matter_melts_as_neumann_worked_out() {
    let (rho, cp, k, latent, tm, wall) = (1000.0, 2000.0, 2.0, 200_000.0, 300.0, 360.0);
    let m = Material::ideal(rho, cp, k, Some([tm, latent]));
    let mut b = body(Solid::block([0.04, 0.002, 0.002]), m, tm - 1e-6);
    b.drives.push(Drive::Hold { end: End { axis: 0, far: false }, kelvin: wall });
    let mut h = Heat::new(&b, &World::default(), 200 * 36);
    h.instead = Some(|_| 0.0);
    println!("{:?}", h.grid.n);
    let time = 100.0;
    for _ in 0..400 {
        h.step(time / 400.0);
    }
    // Stefan number 0.6: solve l exp(l²) erf(l) = Ste / sqrt(pi).
    let ste = cp * (wall - tm) / latent;
    let erf = |x: f64| {
        (0..2000).map(|i| (-((i as f64 + 0.5) / 2000.0 * x).powi(2)).exp()).sum::<f64>() * x / 2000.0 * 2.0
            / PI.sqrt()
    };
    let (mut lo, mut hi) = (0.0, 2.0);
    for _ in 0..60 {
        let l = 0.5 * (lo + hi);
        if l * f64::exp(l * l) * erf(l) < ste / PI.sqrt() { lo = l } else { hi = l }
    }
    let front = 2.0 * lo * (k / (rho * cp) * time).sqrt();
    // How far it has melted, from the share of each slice that is liquid.
    let melted: f64 = (0..h.grid.n[0])
        .map(|i| {
            let j = h.content[h.grid.at([i, 1, 1])];
            ((j - m.enthalpy(tm - 1e-6).unwrap()) / latent).clamp(0.0, 1.0) * h.grid.step[0]
        })
        .sum();
    near("front, mm", melted * 1e3, front * 1e3, 0.02 * front * 1e3);
}
/// A fin: one end hot, heat lost along its length.
#[test]
fn a_fin_settles_as_its_formula_says() {
    let m = Material::ideal(8000.0, 500.0, 100.0, None);
    let (d, l) = (0.004, 0.06);
    let mut b = body(Solid::rod(d, l), m, 293.0);
    b.drives.push(Drive::Hold { end: End { axis: 0, far: false }, kelvin: 373.0 });
    let mut h = Heat::new(&b, &World::default(), 60 * 10 * 10);
    h.instead = Some(|t| 40.0 * (t - 293.0));
    for _ in 0..200 {
        h.step(5.0);
    }
    // With the loss at its tip counted, too.
    let q = (4.0 * 40.0 / (100.0 * d)).sqrt();
    let g = 40.0 / (100.0 * q);
    let exact =
        |x: f64| ((q * (l - x)).cosh() + g * (q * (l - x)).sinh()) / ((q * l).cosh() + g * (q * l).sinh());
    for i in [5, h.grid.n[0] / 2, h.grid.n[0] - 1] {
        let c = h.grid.at([i, h.grid.n[1] / 2, h.grid.n[2] / 2]);
        let x = (i as f64 + 0.5) * h.grid.step[0];
        near("share of the end's warmth", (h.kelvin(c) - 293.0) / 80.0, exact(x), 0.005);
    }
}
#[test]
fn no_heat_gets_lost_on_the_way() {
    let w = World::read("ball 20 mm iron 1300 C\nwire 1 x 50 mm copper current 60 A").unwrap();
    for b in &w.bodies {
        let mut h = Heat::new(b, &w, 6000);
        let start = h.total();
        for _ in 0..20 {
            h.step(1.0);
        }
        let miss = (h.total() - start - h.taken + h.lost).abs() / (h.lost + h.taken);
        println!(
            "{}: from {start:.1} J to {:.1} J, took {:.1}, lost {:.1}, off by {miss:.1e}",
            b.name,
            h.total(),
            h.taken,
            h.lost
        );
        assert!(miss < 1e-9);
    }
}
/// The balance of a hot wire: what the current makes, the surface throws out.
#[test]
fn a_glowing_wire_balances_current_and_light() {
    let w = World::read("vacuum\nwire 0.2 x 60 mm tungsten current 4 A").unwrap();
    let mut h = Heat::new(&w.bodies[0], &w, 4000);
    for _ in 0..200 {
        h.step(0.1);
    }
    let c = h.grid.at([h.grid.n[0] / 2, 1, 2]);
    let t = h.kelvin(c);
    let m = w.bodies[0].part.material;
    // Per metre of wire.
    let made = 16.0 * m.resistivity(t).unwrap() / (PI * 1e-8);
    let gone = PI
        * 2e-4
        * STEFAN
        * (m.total_emittance(t, t, 1.0) * t.powi(4) - m.total_emittance(t, w.room, 1.0) * w.room.powi(4));
    println!("{t:.0} K, {made:.1} W/m made, {gone:.1} W/m gone");
    near("balance", made / gone, 1.0, 0.01);
}
/// A sphere in still air: Churchill, in the Heat Exchanger Design Handbook (1983).
#[test]
fn still_air_cools_a_ball_as_churchill_found() {
    for (d, t) in [(0.01, 400.0), (0.02, 900.0), (0.05, 330.0)] {
        let b = body(Solid::ball(d), Material::find("iron").unwrap(), t);
        let film = 0.5 * (t + 293.15);
        let (k, nu) = air(film);
        let ra = 9.80665 / film * (t - 293.15) * d.powi(3) * 0.71 / (nu * nu);
        let known =
            (2.0 + 0.589 * ra.powf(0.25) / (1.0 + (0.469f64 / 0.71).powf(9.0 / 16.0)).powf(4.0 / 9.0)) * k
                / d;
        let got = still_air(&b, t, 293.15);
        println!("{d} m at {t} K: {got:.1}, Churchill {known:.1} W/m²/K");
        assert!((got / known - 1.0).abs() < 0.06);
    }
    // Dry air at 300 K: 0.0263 W/m/K, and 18.46e-6 Pa s over 1.1766 kg/m³.
    let (k, nu) = air(300.0);
    near("conduction of air", k, 0.0263, 0.0003);
    near("viscosity of air", nu * 1e6, 15.69, 0.05);
}

#[test]
fn a_torch_brings_all_its_heat() {
    // 200 W on one spot of a copper block for 5 s: that much more heat must be in it, less what it lost, and most of it near the spot.
    let w = World::read("vacuum\nblock 40 x 40 x 10 mm copper").unwrap();
    let mut h = Heat::new(&w.bodies[0], &w, 8000);
    h.point(Some(Torch {
        body: 0,
        at: [0.012, 0.012, 0.005],
        wide: 0.004,
        watts: 200.0,
        flame: f64::INFINITY,
    }));
    let start = h.total();
    for _ in 0..50 {
        h.step(0.1);
    }
    let got = h.total() - start + h.lost;
    assert!((got / 1000.0 - 1.0).abs() < 1e-9 && (h.taken / 1000.0 - 1.0).abs() < 1e-9, "{got}");
    let near = h.kelvin(h.grid.at([h.grid.n[0] - 4, h.grid.n[1] - 4, h.grid.n[2] - 1]));
    let far = h.kelvin(h.grid.at([1, 1, 0]));
    assert!(near > far + 5.0, "{near} {far}");
}

#[test]
fn nothing_gets_hotter_than_it_boils() {
    // A beam of 2 kW on a small copper cube: it warms, melts, boils, and there it stays. In a vacuum it never gets that hot,
    // because everything that comes off is gone at once.
    let mut last = 0.0;
    for (air, text) in [
        (true, "cube 5 mm copper 1500 C"),
        (false, "vacuum\ncube 5 mm copper 1500 C"),
        (true, "cube 5 mm ice -5 C"),
    ] {
        let w = World::read(text).unwrap();
        let mut h = Heat::new(&w.bodies[0], &w, 300);
        h.point(Some(Torch {
            body: 0,
            at: [0.0, 0.0, 0.0025],
            wide: 0.002,
            watts: 2000.0,
            flame: f64::INFINITY,
        }));
        for _ in 0..30 {
            h.step(0.1);
        }
        let hot = (0..h.content.len())
            .filter(|c| h.grid.boxes[*c].fill > 0.0)
            .map(|c| h.kelvin(c))
            .fold(0.0, f64::max);
        let boils = w.bodies[0].part.material.boils().unwrap();
        println!("{text} under 2 kW: {hot:.0} K at most, boils at {boils:.0} K");
        assert!(if air { hot > boils - 20.0 && hot < boils + 260.0 } else { hot < last }, "{hot}");
        // Water leads heat badly. What a torch brings has to go off as steam right where it arrives.
        assert!(boils > 400.0 || hot < boils + 5.0, "{hot}");
        last = hot;
    }
}
/// The tables know a few thicknesses of oxide. Between them they have to say what the film's own optics say.
#[test]
fn oxide_makes_iron_glow_more() {
    let iron = Material::find("iron").unwrap();
    let w = World::default();
    let b = body(Solid::ball(0.01), iron, 900.0);
    let law = Law::new(&b, &w);
    for t in [400.0, 900.0, 1500.0] {
        let sends = |nm: f64| law.glow_under(nm, t) / STEFAN / (t.powi(4) - w.room.powi(4));
        for nm in [2.0, 15.0, 50.0, 170.0, 540.0, 1700.0, 5000.0, 2e4] {
            // What the room sends is taken a little less well than the surface's own heat would be.
            let [own, into] = [t, w.room].map(|s| iron.total_emittance_under(nm, t, s));
            let want = (own * t.powi(4) - into * w.room.powi(4)) / (t.powi(4) - w.room.powi(4));
            let got = sends(nm);
            println!("{t} K, {nm} nm: {got:.3} of a black body, {want:.3} by the film itself");
            assert!((got - want).abs() < 0.04, "{t} K, {nm} nm");
            assert!((law.takes_under(nm, t, 900.0) - iron.total_emittance_under(nm, t, 900.0)).abs() < 0.04);
        }
        assert!(sends(1e4) > 2.0 * sends(2.0));
    }
}

/// Whether a box is all in or all out is read from its corners. A fine raster has to say the same.
#[test]
fn corners_settle_a_box() {
    let mm = 1e-3;
    let solids = [
        Solid::ball(20.0 * mm),
        Solid::block([20.0 * mm, 12.0 * mm, 6.0 * mm]),
        Solid::rod(12.0 * mm, 20.0 * mm),
        Solid::disc(20.0 * mm, 5.0 * mm),
        Solid::tube(20.0 * mm, 12.0 * mm, 18.0 * mm),
        Solid::ring(20.0 * mm, 9.0 * mm, 6.0 * mm),
        Solid::cup(20.0 * mm, 20.0 * mm, 2.0 * mm),
        Solid::cone(18.0 * mm, 20.0 * mm),
        Solid::prism(16.0 * mm, 20.0 * mm),
        Solid::lens(20.0 * mm, 30.0 * mm),
        Solid::nut(18.0 * mm, 8.0 * mm, 9.0 * mm),
    ];
    let mut seed = 7u64;
    let mut roll = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    for (n, s) in solids.iter().enumerate() {
        let (mut settled, mut open) = (0, 0);
        for _ in 0..4000 {
            let size = [0, 1, 2].map(|_| 2.0 * mm * roll());
            let lo =
                [0, 1, 2].map(|k| s.lo[k] - 3.0 * mm + (s.hi[k] - s.lo[k] + 6.0 * mm - size[k]) * roll());
            let hi = [0, 1, 2].map(|k| lo[k] + size[k]);
            let Some(all) = s.whole(lo, hi) else {
                open += 1;
                continue;
            };
            settled += 1;
            for i in 0..343 {
                let p = [i % 7, i / 7 % 7, i / 49];
                let p = [0, 1, 2].map(|k| lo[k] + size[k] * p[k] as f64 / 6.0);
                assert_eq!(s.holds(p), all, "solid {n}: {p:?} in {lo:?} to {hi:?}");
            }
        }
        assert!(10 * settled > open, "solid {n}: {settled} boxes settled, {open} left open");
    }
}
