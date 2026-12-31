//! Magnets against formulas, against measurements by others, and against themselves.
use gnostic_engine::{
    World,
    magnet::{Field, Mover, Pole, Push},
    motion::Motion,
    vec::*,
};
use gnostic_matter::MU;
use std::f64::consts::PI;

fn close(got: f64, want: f64, by: f64, what: &str) {
    println!("{what}: {got:.6} for {want:.6}");
    assert!((got / want - 1.0).abs() < by, "{what}: {got} for {want}");
}
/// Everything at rest where the world puts it.
fn still(w: &World) -> Vec<Mover> {
    let m = Motion::new(w);
    (0..w.bodies.len())
        .map(|i| Mover {
            pose: m.pose(i),
            at: m.pose(i).outer(w.bodies[i].part.solid.weight()[0]),
            speed: [0.0; 3],
            whirl: [0.0; 3],
            light: 1.0 / (w.bodies[i].part.solid.size()[0] * w.bodies[i].part.material.density),
            easy: [1.0; 3],
        })
        .collect()
}
fn pushes(text: &str) -> Vec<Push> {
    let w = World::read(text).unwrap();
    Field::fine(&w, 1500, 1000).unwrap().pushes(&still(&w), f64::INFINITY)
}

/// H of the poles added up one by one.
fn summed(p: Pole, at: V) -> V {
    let n = 400;
    let mut h = [0.0; 3];
    let mut put = |q: V, a: f64| {
        let d = sub(at, q);
        h = add(h, mul(d, a / (4.0 * PI * len(d).powi(3))));
    };
    match p {
        Pole::Round([r, half, hole]) => {
            for i in 0..n {
                let s = hole + (r - hole) * (i as f64 + 0.5) / n as f64;
                for k in 0..n {
                    let (y, x) = (2.0 * PI * (k as f64 + 0.5) / n as f64).sin_cos();
                    let a = s * (r - hole) / n as f64 * 2.0 * PI / n as f64;
                    put([s * x, s * y, half], a);
                    put([s * x, s * y, -half], -a);
                }
            }
        }
        Pole::Block(b) => {
            for i in 0..n {
                for k in 0..n {
                    let [x, y] = [i, k].map(|i| 2.0 * (i as f64 + 0.5) / n as f64 - 1.0);
                    let a = 4.0 * b[0] * b[1] / (n * n) as f64;
                    put([b[0] * x, b[1] * y, b[2]], a);
                    put([b[0] * x, b[1] * y, -b[2]], -a);
                }
            }
        }
        Pole::Ball(_) => unreachable!(),
    }
    h
}
#[test]
fn fields_are_those_of_their_poles() {
    for p in [Pole::Round([5.0, 3.0, 0.0]), Pole::Round([5.0, 3.0, 2.5]), Pole::Block([4.0, 2.0, 1.0])] {
        for at in [
            [0.0, 0.0, 4.5],
            [1.0, 2.0, 5.0],
            [6.5, -3.0, 0.7],
            [0.3, 7.0, -4.0],
            [-3.0, 2.0, -5.0],
            [40.0, 10.0, 25.0],
        ] {
            let (got, want) = (p.field(at), summed(p, at));
            let off = len(sub(got, want)) / len(want);
            assert!(off < 2e-3, "{p:?} at {at:?}: {got:?} for {want:?}");
        }
        // Far away all magnets are alike.
        let (d, m) = (300.0, p.volume());
        close(p.field([0.0, 0.0, d])[2], 2.0 * m / (4.0 * PI * f64::powi(d, 3)), 2e-3, "far on the axis");
        close(p.field([0.0, d, 0.0])[2], -m / (4.0 * PI * f64::powi(d, 3)), 2e-3, "far beside it");
    }
    // In the middle of an end face of a disc.
    let b = Pole::Round([6.35, 3.175, 0.0]).field([1e-9, 0.0, 3.175 + 1e-9])[2];
    close(b, 0.5 * 6.35 / 6.35f64.hypot(6.35), 1e-6, "end face");
}
#[test]
fn two_magnets_push_as_measured() {
    // Repulsion of two rods, 25 mm wide and 75 mm long, against weights: Eureka: Physics and Engineering 4 (2021), figure 2,
    // read off by eye. How strong they were is unknown and is the only thing fitted.
    let seen = [
        (4.1, 195.0),
        (4.6, 186.0),
        (5.0, 176.0),
        (6.1, 151.0),
        (7.0, 137.0),
        (8.1, 122.0),
        (9.0, 107.0),
        (11.0, 97.0),
        (12.0, 88.0),
        (13.0, 78.0),
        (15.0, 68.0),
        (17.0, 58.0),
        (18.0, 49.0),
        (21.0, 39.0),
        (25.0, 30.0),
        (30.5, 20.0),
        (37.0, 12.5),
    ];
    let got: Vec<f64> = seen
        .iter()
        .map(|(x, _)| {
            let p = pushes(&format!(
                "disc 25 x 75 mm neodymium at 0 0 0\ndisc 25 x 75 mm neodymium north bottom at 0 0 {}",
                75.0 + x
            ));
            assert!((p[0].0[2] + p[1].0[2]).abs() < 1e-9 && p[1].0[0].abs() < 1e-6);
            p[1].0[2]
        })
        .collect();
    let fit = got.iter().zip(&seen).map(|(g, s)| g * s.1 / (s.1 * s.1)).sum::<f64>() / seen.len() as f64;
    let strong = 1.3 / fit.sqrt();
    let rms = (got.iter().zip(&seen).map(|(g, s)| (g / fit / s.1 - 1.0).powi(2)).sum::<f64>()
        / seen.len() as f64)
        .sqrt();
    for (g, s) in got.iter().zip(&seen) {
        println!("{:4.1} mm: {:6.1} N for {:6.1} N", s.0, g / fit, s.1);
    }
    println!("they were {strong:.3} T strong; off by {rms:.3}");
    assert!((1.2..1.45).contains(&strong) && rms < 0.15);
}
#[test]
fn magnets_hold_on_to_iron() {
    // A magnet on a thick plate feels its own mirror image. The poles of these two, added up in 640,000 pieces, pull with
    // 378.23 g at 1.33 T; the maker of such a magnet promises 350 g on steel.
    let image = pushes("block 5 x 2.5 x 1 mm neodymium at 0 0 0\nblock 5 x 2.5 x 1 mm neodymium at 0 0 1");
    close(image[0].0[2] / 9.80665 * 1e3 * (1.33f64 / 1.3).powi(2), 378.23, 1e-3, "g, by its mirror image");
    let image = pushes("disc 20 x 8 mm neodymium at 0 0 0\ndisc 20 x 8 mm neodymium at 0 0 8");
    let plate = pushes("block 40 x 40 x 10 mm iron at 0 0 0\ndisc 20 x 8 mm neodymium at 0 0 10");
    close(-plate[1].0[2], image[0].0[2], 0.1, "N, on a real plate");
    // 50.8 x 16.51 mm of grade N35, 1.19 T, on two inches of steel: 499 N by its seller's account.
    let big = pushes("disc 90 x 30 mm iron at 0 0 0\ndisc 50.8 x 16.51 mm neodymium at 0 0 30");
    close(-big[1].0[2] * (1.19f64 / 1.3).powi(2), 499.0, 0.12, "N on thick steel");
    // Far away an iron ball is as magnetic as three times its volume of the field.
    // The steps of its boxes make it a tenth too eager.
    let far = pushes("ball 10 mm iron at 0 0 0\nball 10 mm neodymium at 0 0 60");
    let (v, d) = (PI * 1e-6 / 6.0, 0.060);
    let h = |z: f64| 2.0 * 1.3 / MU * v / (4.0 * PI * z.powi(3));
    let want = 0.5 * MU * 3.0 * v * (h(d - 1e-5).powi(2) - h(d + 1e-5).powi(2)) / 2e-5;
    close(far[0].0[2] / want, 1.0, 0.12, "of the pull on a far iron ball");
    // What the bench itself reckons with is coarser.
    for (text, by) in [
        ("block 40 x 40 x 10 mm iron at 0 0 0\ndisc 20 x 8 mm neodymium at 0 0 10", 0.16),
        ("block 40 x 40 x 10 mm iron at 0 0 0\ndisc 20 x 8 mm neodymium at 0 0 15", 0.05),
        ("nut 13 x 6.8 x 6.5 mm iron at 0 0 0\ndisc 12 x 6 mm neodymium at 0 0 6.5", 0.1),
        ("ball 10 mm iron at 0 0 0\ndisc 12 x 6 mm neodymium at 0 0 10", 0.05),
    ] {
        let w = World::read(text).unwrap();
        let quick = Field::new(&w).unwrap().pushes(&still(&w), f64::INFINITY);
        close(quick[0].0[2], pushes(text)[0].0[2], by, "N, on the bench");
    }
}
/// Two magnets fly past each other and turn each other. What they have in their field and in their motion stays the same.
#[test]
fn magnets_give_back_what_they_take() {
    for text in [
        "ball 10 mm neodymium at 0 -9 0\nball 10 mm neodymium moving 1.5 0 0 at -80 9 0",
        "cube 9 mm neodymium north left at 0 -12 0\nball 10 mm neodymium moving 1.5 0 0 at -80 12 0",
        "disc 12 x 5 mm neodymium at 0 -10 0\nball 10 mm iron moving 1.5 0 0 at -80 10 0",
    ] {
        let read = |t: &str| World::read(&format!("vacuum\nfloating\n{t}")).unwrap();
        let w = read(text);
        let mut m = Motion::new(&w);
        m.field.as_mut().unwrap().currents = false;
        let first = Field::new(&read(text.lines().next().unwrap())).unwrap();
        let sum = |m: &Motion| (0..2).fold([0.0; 3], |s, i| mad(s, m.speed(i).0, m.mass(i)));
        // A ball in a field feels only what is in its middle.
        let volume = PI * 1e-6 / 6.0;
        let stored = |m: &Motion| {
            let b = first.at(m.pose(1).at, &[m.pose(0)]);
            if w.bodies[1].part.north.is_some() {
                -1.3 / MU * volume * dot(m.pose(1).axes[2], b)
            } else {
                -0.5 * 3.0 * volume / MU * dot(b, b)
            }
        };
        let (start, push) = (m.energy() + stored(&m), sum(&m));
        let (mut most, mut off) = (0.0f64, 0.0f64);
        for _ in 0..80 {
            m.go(0.002, 100_000);
            if !m.bumps.is_empty() {
                break;
            }
            most = most.max(stored(&m).abs());
            // Close by, an iron ball is not magnetised evenly.
            if w.bodies[1].part.north.is_some() || len(sub(m.pose(0).at, m.pose(1).at)) > 0.04 {
                off = off.max((m.energy() + stored(&m) - start).abs());
            }
        }
        println!(
            "{:.4} mJ; up to {:.4} mJ in the field, never off by more than {:.5}; {} bumps",
            1e3 * start,
            1e3 * most,
            1e3 * off,
            m.bumps.len()
        );
        assert!(off < 0.02 * most, "{off} J of {most}");
        assert!(len(sub(sum(&m), push)) < 1e-9 * len(push));
    }
}
/// Force per speed on a round magnet of 1 T that falls along the axis of a pipe with a conductivity of one: rings of
/// current, added up. Lengths in metres.
fn pipe(r: f64, half: f64, inner: f64, outer: f64) -> f64 {
    let pole = Pole::Round([r, half, 0.0]);
    let (n, m, far) = (40, 1200, 0.1);
    let mut sum = 0.0;
    for i in 0..n {
        let a = inner + (outer - inner) * (i as f64 + 0.5) / n as f64;
        for k in 0..m {
            let z = far * ((k as f64 + 0.5) / m as f64 * 2.0 - 1.0);
            let b = pole.field([a, 0.0, z])[0];
            sum += 2.0 * PI * a * b * b * (outer - inner) / n as f64 * 2.0 * far / m as f64;
        }
    }
    sum
}
#[test]
fn a_magnet_falls_through_a_pipe_as_slowly_as_measured() {
    // Derby and Olbert, Am. J. Phys. 78, 229 (2010), arXiv 0909.3880: copper tube, 14.5 mm inside and 0.7 mm thick, 56.0e6 S/m
    // by their own measurement. Six magnets, half an inch wide: length over width, grams, A m², and m/s over 1.478 m.
    let seen = [
        (1.0, 12.1, 1.76, 0.0687),
        (1.5, 17.9, 2.36, 0.1045),
        (2.0, 23.8, 3.23, 0.1275),
        (3.0, 36.4, 5.00, 0.1825),
        (4.0, 48.2, 6.37, 0.2473),
        (1.0, 12.9, 1.17, 0.1513),
    ];
    let mut off = 0.0;
    for (n, grams, moment, speed) in seen {
        let (r, h) = (6.35e-3, 12.7e-3 * n);
        let text = format!(
            "vacuum\ntube 15.9 x 14.5 x 150 mm copper stand fixed\ndisc 12.7 x {} mm neodymium at 0 0 {}",
            1e3 * h,
            80.0 - 500.0 * h
        );
        let w = World::read(&text).unwrap();
        let mut m = Motion::new(&w);
        m.go(0.12, 100_000);
        let v = -m.speed(1).0[2];
        let copper = 1.0 / w.bodies[0].part.material.resistivity(w.bodies[0].kelvin).unwrap();
        let sum = m.mass(1) * 9.80665 / (1.3f64.powi(2) * copper * pipe(r, 0.5 * h, 7.25e-3, 7.95e-3));
        // As heavy and as strong as theirs, in their copper.
        let mine = 1.3 / MU * PI * r * r * h;
        let alike = 1e-3 * grams / m.mass(1) * (mine / moment).powi(2) * copper / 56.0e6;
        println!(
            "{n} long: {:.4} m/s for {speed:.4} measured; rings of current give {:.4}",
            v * alike,
            sum * alike
        );
        assert!((v / sum - 1.0).abs() < 0.03, "{v} for {sum}");
        assert!((v * alike / speed - 1.0).abs() < 0.09, "{v} for {speed}");
        off += (v * alike / speed - 1.0) / 6.0;
    }
    println!("on average off by {off:.3}");
}
/// Iron that flies past a magnet is pulled along and held back by the same amount: it leaves as fast as it came, but for the
/// heat of the currents in it.
#[test]
fn iron_leaves_as_fast_as_it_came() {
    for (text, v) in [
        ("floating\nball 8 mm iron at -80 10 moving 1.4 0 0\ndisc 12 x 6 mm neodymium fixed at 0 -6", 1.4),
        (
            "floating\ncube 7 mm iron at -80 11 turn 20 moving 1.8 0 0\ndisc 12 x 6 mm neodymium fixed at 0 -6",
            1.8,
        ),
    ] {
        let w = World::read(text).unwrap();
        let mut m = Motion::new(&w);
        let mass = m.mass(0);
        let energy = |m: &Motion| {
            let (v, turn) = m.speed(0);
            0.5 * (mass * dot(v, v) + dot(m.angular_momentum(0), turn))
        };
        let warmth = |m: &Motion| m.field.as_ref().unwrap().heat[0];
        let (from, mut most) = (energy(&m), 0.0f64);
        while m.pose(0).at[0] < 0.08 && m.time < 1.0 {
            m.go(1e-3, 100_000);
            most = most.max(energy(&m));
        }
        println!(
            "{v} m/s: {:.4} mJ, at most {:.4}, in the end {:.4}; {} bumps, {:.2} s",
            from * 1e3,
            most * 1e3,
            energy(&m) * 1e3,
            m.bumps.len(),
            m.time
        );
        assert!(m.bumps.is_empty() && most > 1.04 * from);
        // The currents that its changing magnetisation drives in it take a little.
        println!("{:.2} uJ went into heat", 1e6 * warmth(&m));
        assert!(warmth(&m) > 0.0 && warmth(&m) < 0.01 * from);
        close(energy(&m) + warmth(&m), from, 5e-4, "of its energy");
    }
}
/// An iron ball that turns in a field is braked by the currents in it. In a ball magnetised evenly they take
/// conductivity x (change of B)² x radius² / 10 from every m³.
#[test]
fn iron_that_turns_in_a_field_is_braked() {
    for turns in [2.0, 10.0, 50.0] {
        let magnet = "block 60 x 60 x 30 mm neodymium fixed at 0 0 60";
        let w =
            World::read(&format!("floating\n{magnet}\nball 12 mm iron at 0 0 spinning {turns} x")).unwrap();
        let alone = World::read(&format!("floating\n{magnet}")).unwrap();
        let mut m = Motion::new(&w);
        let (mass, r) = (m.mass(1), 0.006);
        // In a ball that follows easily B is three times what it was before.
        let outer = len(Field::new(&alone).unwrap().at(m.pose(1).at, &[m.pose(0)]));
        let volume = 4.0 / 3.0 * PI * r * r * r;
        let leads = 1.0 / w.bodies[1].part.material.resistivity(w.bodies[1].kelvin).unwrap();
        let energy = |m: &Motion| 0.2 * mass * r * r * dot(m.speed(1).1, m.speed(1).1);
        m.go(0.002, 100_000);
        let (from, a) = (energy(&m), m.time);
        m.go(0.002, 100_000);
        let lost = (from - energy(&m)) / (m.time - a);
        let turn = len(m.speed(1).1);
        let due = leads * (3.0 * outer * turn).powi(2) * r * r / 10.0 * volume;
        println!("{turns} turns/s in {outer:.4} T: {:.3e} W for {:.3e} W", lost, due);
        // The rough ball on the bench is magnetised 9 % too strongly, and that counts twice.
        close(lost, 1.18 * due, 0.06, "W");
    }
}

/// Two pieces of iron that touch are as good as one, and what they do to each other does not hang on the boxes much.
#[test]
fn iron_holds_on_to_iron() {
    let sum = |p: &[Push], which: &[usize]| which.iter().fold([0.0; 3], |s, i| add(s, p[*i].0));
    let magnet = "floating\ndisc 24 x 10 mm neodymium fixed at 0 0 40";
    let one = pushes(&format!("{magnet}\nblock 12 x 12 x 24 mm iron at 0 0 14"));
    let two = pushes(&format!("{magnet}\ncube 12 mm iron at 0 0 26\ncube 12 mm iron at 0 0 14"));
    close(sum(&two, &[1, 2])[2], one[1].0[2], 0.03, "N on two cubes for one bar as long as both");
    // A chain of two balls: how hard the magnet holds both, and how hard the first one holds the second.
    let balls = |fine: usize, n: usize| {
        let w =
            World::read(&format!("{magnet}\nball 12 mm iron at 0 0 28\nball 12 mm iron at 0 0 16")).unwrap();
        let mut f = Field::fine(&w, fine, 1000).unwrap();
        let mut all = still(&w);
        let (mut both, mut low, mut off) = (0.0, 0.0, 0.0f64);
        for i in 0..n {
            for (k, one) in all.iter_mut().enumerate().skip(1) {
                let (a, b) = (0.37 * i as f64 + k as f64, 0.61 * i as f64 * k as f64);
                let (x, z) = ([a.cos(), 0.0, -a.sin()], [a.sin() * b.cos(), b.sin(), a.cos() * b.cos()]);
                one.pose.axes = [x, cross(z, x), z];
            }
            let p = f.pushes(&all, f64::INFINITY);
            both += (p[1].0[2] + p[2].0[2]) / n as f64;
            low += p[2].0[2] / n as f64;
            off = off.max(p[2].0[0].hypot(p[2].0[1]));
        }
        println!("{fine} boxes: {both:.2} N on both, {low:.2} N on the lower one, up to {off:.2} N sideways");
        (both, low, off)
    };
    let (rough, fine) = (balls(300, 12), balls(2000, 4));
    close(rough.0, fine.0, 0.07, "N on both");
    close(rough.1, fine.1, 0.2, "N on the lower one");
    assert!(rough.2 < 0.1 * rough.1);
}
/// Iron that jumps to a magnet, bounces, rolls and comes to rest never has more than it started with, and it does come to
/// rest. A cube as high as the magnet presses its edge along the magnet's rim, where it must not slip in.
#[test]
fn iron_gains_nothing_from_a_magnet() {
    for text in [
        "disc 24 x 10 mm neodymium fixed at 0 0 46\nball 12 mm iron at 0 0 33.9\nball 12 mm iron at 0.4 0.2 21.8",
        "disc 24 x 10 mm neodymium at 0 0\ncube 10 mm iron at 4 -26 turn 20\nball 10 mm iron at -24 6",
    ] {
        let w = World::read(text).unwrap();
        let mut m = Motion::new(&w);
        let sum = |m: &Motion| {
            let poses: Vec<_> = (0..w.bodies.len()).map(|i| m.pose(i)).collect();
            let f = m.field.as_ref().unwrap();
            (m.energy() + f.stored(&poses), f.heat.iter().sum::<f64>())
        };
        let (start, mut most) = (sum(&m).0, f64::MIN);
        while m.moving() && m.time < 3.0 {
            m.go(0.01, 100_000);
            most = most.max(sum(&m).0 + sum(&m).1);
        }
        let (end, heat) = sum(&m);
        println!(
            "{:.3} mJ at first, never more than {:.3}, {:.3} in the end and {:.3} of heat, at rest after {:.2} s",
            1e3 * start,
            1e3 * most,
            1e3 * end,
            1e3 * heat,
            m.time
        );
        assert!(most - start < 0.01 * end.abs() && end < start);
        assert!(!m.moving(), "still moving");
    }
}

#[test]
fn what_magnets_jam_comes_to_rest() {
    // Pictures do not come in whole steps. The pushes that hold a heap together must not depend on how a step is cut.
    let w = World::read(
        "disc 22 x 6 mm neodymium at -30 0
block 34 x 12 x 6 mm neodymium at 14 6 turn 20 north right
ring 20 x 10 x 6 mm neodymium at 44 -16
block 110 x 62 x 1 mm glass fixed at 0 0 6.4
nut 13 x 6.8 x 6 mm iron at 20 -14",
    )
    .unwrap();
    for slice in [1.196e-3, 2.703e-3, 13.82e-3] {
        let mut m = Motion::new(&w);
        while m.time < 2.5 && m.moving() {
            m.go(slice, u64::MAX);
        }
        println!("{:.2} ms at a time: still after {:.2} s, {} steps", 1e3 * slice, m.time, m.steps);
        assert!(!m.moving(), "something still creeps after {:.1} s in slices of {slice} s", m.time);
    }
}
