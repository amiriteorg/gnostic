//! Heat between things that lie close together, against cases that can be solved on paper.
use gnostic_engine::{blob::*, heat::*, room::GLOSS, share::*, world::*};
use gnostic_matter::Material;
use std::f64::consts::PI;

#[track_caller]
fn near(what: &str, got: f64, want: f64, by: f64) {
    println!("{what}: {got:.5}, on paper {want:.5}");
    assert!((got - want).abs() <= by, "{what}: {got} instead of {want}");
}
/// All that the bodies of a world share, on a bench or not.
fn all_of(w: &World, heats: &[Heat]) -> Shared {
    let mut first = 0;
    let pieces: Vec<Piece> = heats
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let p = match w.bodies.get(i) {
                Some(b) => Piece::of(b, &h.grid, first, b.kelvin, w),
                None => Piece::bench(&h.grid, first, w.room, w),
            };
            first += h.grid.boxes.len() as u32;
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
fn spent(h: &Heat) -> f64 {
    h.lost - h.taken
}

/// Two blocks of different metals become one piece. Where they meet, both have the temperature that their effusivities
/// decide, from the first moment on, until the far ends feel it (Carslaw and Jaeger, section 2.15).
#[test]
fn two_blocks_that_become_one_meet_at_the_right_temperature() {
    // They reach 0.05 mm into each other.
    let mut w = World::read(
        "vacuum\nfloating\nblock 40 x 6 x 6 mm copper 900 K at -19.975 0 0\nblock 40 x 6 x 6 mm iron 300 K at 19.975 0 0",
    )
    .unwrap();
    let rho = [8000.0, 7000.0];
    let (cp, k) = ([400.0, 500.0], [200.0, 40.0]);
    for i in 0..2 {
        w.bodies[i].part.material = Material::ideal(rho[i], cp[i], k[i], None);
    }
    let mut h: Vec<Heat> = w.bodies.iter().map(|b| Heat::new(b, &w, 12_000)).collect();
    h.iter_mut().for_each(|h| h.instead = Some(|_| 0.0));
    let shared = all_of(&w, &h);
    let before: f64 = h.iter().map(Heat::total).sum();
    for _ in 0..100 {
        together(&mut h, &shared, 0.01);
    }
    let sum = |h: &[Heat]| h.iter().map(Heat::total).sum::<f64>();
    near("heat of both, share that is missing", (sum(&h) - before) / before, 0.0, 1e-12);
    let e = [0, 1].map(|i| (rho[i] * cp[i] * k[i]).sqrt());
    let meet = (e[0] * 900.0 + e[1] * 300.0) / (e[0] + e[1]);
    let (a, b) = (&h[0].grid, &h[1].grid);
    let mid = |g: &Grid, i: usize| g.at([i, g.n[1] / 2, g.n[2] / 2]);
    // Straight on from the last two boxes to the face.
    let ends = [
        1.5 * h[0].kelvin(mid(a, a.n[0] - 1)) - 0.5 * h[0].kelvin(mid(a, a.n[0] - 2)),
        1.5 * h[1].kelvin(mid(b, 0)) - 0.5 * h[1].kelvin(mid(b, 1)),
    ];
    near("the copper's face, K", ends[0], meet, 1.5);
    near("the iron's face, K", ends[1], meet, 1.5);
    // And one place in the iron, 5 mm deep after a second.
    let c = mid(b, (0.005 / b.step[0]) as usize);
    let x = b.middle(c)[0] - b.lo[0];
    let q = x / (2.0 * (k[1] / (rho[1] * cp[1])).sqrt());
    let erfc = 1.0
        - (0..2000).map(|i| (-((i as f64 + 0.5) / 2000.0 * q).powi(2)).exp()).sum::<f64>() * q
            / 1000.0
            / PI.sqrt();
    near("5 mm deep in the iron, K", h[1].kelvin(c), 300.0 + (meet - 300.0) * erfc, 1.5);
    for _ in 0..40 {
        together(&mut h, &shared, 10.0);
    }
    let heat = [0, 1].map(|i| rho[i] * cp[i]);
    near("in the end, K", h[0].kelvin(0), (heat[0] * 900.0 + heat[1] * 300.0) / (heat[0] + heat[1]), 0.05);
    near("and the other, K", h[1].kelvin(0), h[0].kelvin(0), 0.01);
}

/// The air under a ball: thin at the touch, thicker with the square of the distance from there.
#[test]
fn the_air_under_a_ball_counts_as_its_shape_says() {
    for (text, boxes) in [
        ("ball 20 mm iron 800 C", 30_000),
        ("ball 20 mm iron 800 C", 6_000),
        ("ball 6 mm copper 200 C finish polished", 20_000),
    ] {
        let w = World::read(text).unwrap();
        let (b, room) = (&w.bodies[0], w.room);
        let h = [Heat::new(b, &w, boxes), Heat::stone(Grid::stone([-0.02, -0.02], [0.02, 0.02], 20_000), &w)];
        let shared = all_of(&w, &h);
        let got: f64 = shared.ties.iter().map(|t| t.thin * t.area).sum();
        let pieces = [Piece::of(b, &h[0].grid, 0, b.kelvin, &w), Piece::bench(&h[1].grid, 0, room, &w)];
        let far = reach(&pieces[0], &pieces[1]);
        let rest = joint([b.part.rough, GLOSS], 0.5 * (b.kelvin + room));
        let r = 0.5 * (b.part.solid.hi[0] - b.part.solid.lo[0]);
        // Rings around the touch, seen straight out from the ball.
        const N: usize = 200_000;
        let want: f64 = (0..N)
            .map(|i| (i as f64 + 0.5) / N as f64 * 1.36)
            .map(|a| {
                let gap = r * (1.0 - a.cos()) / a.cos();
                2.0 * PI * r * r * a.sin() * (1.0 - gap / far).max(0.0) / (gap + rest)
            })
            .sum::<f64>()
            * 1.36
            / N as f64;
        println!(
            "{text}, {} ties, air of {:.1} µm at the touch, counted as far as {:.1} mm: {:.4} W/K at 500 K",
            shared.ties.len(),
            rest * 1e6,
            far * 1e3,
            got * air(500.0).0
        );
        near("metres of air", got, want, 0.04 * want);
    }
}
/// Flat on flat: one thickness everywhere.
#[test]
fn a_cube_on_the_bench_lies_on_a_thin_sheet_of_air() {
    let w = World::read("cube 14 mm copper 300 C at 3 2 turn 20").unwrap();
    let mut h = [
        Heat::new(&w.bodies[0], &w, 8000),
        Heat::stone(Grid::stone([-0.02, -0.02], [0.026, 0.024], 30_000), &w),
    ];
    let shared = all_of(&w, &h);
    let rest = joint([w.bodies[0].part.rough, GLOSS], 0.5 * (w.bodies[0].kelvin + w.room));
    let got: f64 = shared.ties.iter().map(|t| t.thin * t.area).sum();
    near("metres of air", got, 0.014 * 0.014 / rest, 1e-3 * got);
    let covered: f64 = shared.covers.iter().map(|c| c.air).sum();
    near("covered, both sides, cm²", covered * 1e4, 2.0 * 1.96, 0.01);
    // Nothing of the heat gets lost between the two.
    let sum = |h: &[Heat]| h.iter().map(|h| h.total() + spent(h)).sum::<f64>();
    let (before, start) = (sum(&h), h[0].total());
    let mut lone = Heat::new(&w.bodies[0], &w, 8000);
    for s in 1..=60 {
        together(&mut h, &shared, 1.0);
        lone.step(1.0);
        if s % 20 == 0 {
            let top = (0..h[1].grid.n[0] * h[1].grid.n[1]).map(|c| h[1].kelvin(c)).fold(0.0, f64::max);
            println!(
                "after {s} s: {:.0} K, {:.0} K if nothing lay below; the stone took {:.0} of {:.0} J and is up to {top:.0} K warm",
                h[0].kelvin(h[0].grid.at([5, 5, 5])),
                lone.kelvin(lone.grid.at([5, 5, 5])),
                h[1].total(),
                start - h[0].total(),
            );
        }
    }
    near("heat that is missing, share", (sum(&h) - before) / before, 0.0, 1e-10);
}
/// A thin hot plate warms the stone below as a plane source of heat does.
#[test]
fn stone_warms_as_deep_as_its_diffusivity_says() {
    let w = World::read("vacuum\ncube 5 mm copper").unwrap();
    let mut h = [Heat::stone(Grid::stone([0.0, 0.0], [0.01, 0.01], 12 * 16), &w)];
    // A flow of 20 kW/m² into the face for 20 s; warming at the face is 2 q sqrt(t / (pi k rho c)).
    h[0].instead = Some(|_| -20_000.0);
    for _ in 0..80 {
        together(&mut h, &Shared::default(), 0.25);
    }
    let m = Material::stone();
    let t = 340.0;
    let e = (m.conductivity(t).unwrap() * m.density * m.heat_capacity(t).unwrap()).sqrt();
    println!(
        "granite at 340 K: {:.2} W/m/K, {:.0} J/kg/K",
        m.conductivity(t).unwrap(),
        m.heat_capacity(t).unwrap()
    );
    let top = h[0].kelvin(0);
    let q = 20_000.0;
    // From the middle of the first layer up to the face.
    let face = top + q * 0.15e-3 / m.conductivity(top).unwrap();
    near("warming of the face, K", face - w.room, 2.0 * q * (20.0 / PI).sqrt() / e, 3.0);
}
/// Heat capacity of Westerly granite as the measurements have it (USGS Open-File Report 95-622, table 4).
#[test]
fn the_bench_is_granite() {
    for (t, cp) in [(300.0, 769.7), (400.0, 876.6), (500.0, 965.2), (700.0, 1088.0), (950.0, 1176.0)] {
        near("J/kg/K", Material::stone().heat_capacity(t).unwrap(), cp, 6.0);
    }
    near("W/m/K at 373 K", Material::stone().conductivity(373.0).unwrap(), 2.36, 0.01);
}

/// Metres of air that stand for the joint of two surfaces that rest on each other.
fn joint(rough: [f64; 2], kelvin: f64) -> f64 {
    let [a, b] = rough.map(|r| uneven(r)[1]);
    apart(a.hypot(b), 1e-6, kelvin, 1.0)
}

#[test]
fn heat_crosses_a_joint_as_hegazy_measured() {
    // By how much the measured values differ from what is worked out here, for each pair of steel blocks.
    let mut sets: Vec<(String, Vec<f64>)> = vec![];
    for line in include_str!("joints.txt").lines().filter(|l| !l.starts_with('#')) {
        let v: Vec<f64> = line.split(' ').map(|x| x.parse().unwrap()).collect();
        let [height, slope, torr, share, warm, steel, measured] = v[..] else { panic!("{line}") };
        // Nitrogen conducts this well, by the same thesis.
        let gas = 2.502e-2 + 5.844e-5 * warm;
        let air =
            if torr > 0.0 { gas / apart(1e-6 * height, share, warm + 273.15, torr / 760.0) } else { 0.0 };
        let here = air + steel * peaks(slope, 1e-6 * height, share);
        let name = format!("{height} µm, {}", if torr > 0.0 { "nitrogen" } else { "vacuum" });
        if sets.last().is_none_or(|s| s.0 != name) {
            sets.push((name, vec![]));
        }
        sets.last_mut().unwrap().1.push(here / measured - 1.0);
    }
    for (name, off) in &sets {
        let n = off.len() as f64;
        let mean = off.iter().sum::<f64>() / n;
        let rms = (off.iter().map(|o| o * o).sum::<f64>() / n).sqrt();
        let most = off.iter().fold(0.0f64, |m, o| if o.abs() > m.abs() { *o } else { m });
        println!(
            "{name}: {n} values, {:+.1} % on average, rms {:.1} %, worst {:+.1} %",
            100.0 * mean,
            100.0 * rms,
            100.0 * most
        );
        assert!(mean.abs() < 0.15 && most.abs() < 0.25, "{name}");
    }
    assert_eq!(sets.iter().map(|s| s.1.len()).sum::<usize>(), 86);
}

/// Ice on something warm rests on a film of its own water, which Stefan's law makes thin under a heavy block. The more of the
/// ice the water around it carries, the thicker the film, until it only fills the gap under something that floats.
#[test]
fn the_film_under_ice_grows_until_the_ice_floats() {
    let ice = Material::find("ice").unwrap();
    let water = ice.liquid(278.15).unwrap();
    let (area, over) = (2e-4, 10.0);
    let lifts = 9.81 * water.density * area;
    let film = |newton: f64| squeezed(ice, area, newton, lifts, over).unwrap();
    // By hand for half a newton, which the little that the gap itself lifts does not change.
    let flows = 0.569 * over / (water.density * 333.5e3);
    let [thick, sinks, holds] = film(0.5);
    let warms = 4200.0 * 0.5 * over / 333.5e3;
    let h = (1.5 / PI * water.viscosity * flows / (1.0 + warms) * area * area / 0.5).powf(0.25);
    near("film under half a newton, µm", 1e6 * thick, 1e6 * h * (1.0 + warms), 1.5);
    near("sinks, mm/s", 1e3 * sinks, 1e3 * flows / (1.0 + warms) * water.density / ice.density / h, 0.03);
    near("holds it back, mN s/m", 1e3 * holds, 1e3 * water.viscosity * area / thick, 1e-6);
    // Lifted off by as much as half a millimetre of water carries.
    let floats = film(-0.5e-3 * lifts)[0];
    assert!((0.5e-3..0.6e-3).contains(&floats), "{floats} m under what floats half a millimetre high");
    let all: Vec<f64> = [1.0, 0.1, 0.01, 1e-3, 0.0, -1e-3].map(|n| film(n)[0]).to_vec();
    println!("films: {all:.6?} m");
    assert!(all.is_sorted(), "{all:?}");
    assert!(squeezed(ice, area, 0.0, 0.0, over).is_none() && squeezed(ice, area, 1.0, lifts, -1.0).is_none());
}
/// What only just reaches the water has nothing in common with it, rather than a contact without any area: the card divides
/// by that.
#[test]
fn whatever_touches_water_touches_it_somewhere() {
    let (mut dry, mut wet) = (0, 0);
    // The water in cubes, and its surface at several heights between them.
    for k in 0..8 {
        let high = 50.0 + 0.3 * k as f64;
        let mut w = World::read(&format!(
            "cup 64 x 70 x 2 mm silica\ndisc 59.8 x {high} mm water at 0 0 2.1\nball 8 mm copper 400 C at 3 1 60"
        ))
        .unwrap();
        let liquid = w.bodies[1].part.material.liquid(w.room).unwrap();
        let blob = Blob::cast(&w, 1, Basin::around(&w, &w.bodies[1], &liquid, 4100.0).unwrap());
        let grids = [blob.grid(0.15, liquid.density), Grid::new(&w.bodies[2], 6000)];
        for i in 0..50 {
            // From three millimetres above it to one below.
            w.bodies[2].pose.at[2] = 1e-3 * (2.1 + high + 4.0 + 3.0 - 4.0 * i as f64 / 49.0);
            let pool = Piece { blob: Some(&blob), ..Piece::of(&w.bodies[1], &grids[0], 0, w.room, &w) };
            let ball = Piece::of(&w.bodies[2], &grids[1], grids[0].boxes.len() as u32, 673.0, &w);
            let all = soaked(&[ball, pool], 0, 1);
            for t in &all.ties {
                assert!(
                    t.area > 1e-12 && t.thin.is_finite() && t.way.iter().all(|w| *w > 0.0),
                    "{high} mm of water, step {i}: {t:?}"
                );
            }
            *if all.ties.is_empty() { &mut dry } else { &mut wet } += 1;
        }
    }
    println!("{dry} times dry, {wet} times wet");
    assert!(dry > 100 && wet > 100);
}
