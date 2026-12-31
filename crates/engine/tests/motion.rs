//! Motion against what can be worked out on paper, and bounces against what others measured.
use gnostic_engine::{motion::*, vec::*, world::World};

fn world(text: &str) -> (World, Motion) {
    let w = World::read(text).unwrap();
    let m = Motion::new(&w);
    (w, m)
}
#[track_caller]
fn near(what: &str, got: f64, want: f64, by: f64) {
    println!("{what}: {got:.6}, on paper {want:.6}");
    assert!((got - want).abs() <= by, "{what}: {got} instead of {want}");
}

#[test]
fn a_thrown_ball_flies_on_a_parabola() {
    let (_, mut m) = world("ball 20 mm iron at 0 0 500 moving 1 0 2 spinning 7 y");
    let from = m.pose(0).at;
    m.go(0.4, 10_000);
    let to = m.pose(0).at;
    near("along", to[0] - from[0], 0.4, 1e-12);
    near("up", to[2] - from[2], 2.0 * 0.4 - 0.5 * EARTH * 0.16, 1e-12);
}

#[test]
fn a_block_flips_in_free_flight_and_keeps_its_momentum() {
    // Spinning around its middle axis, almost: the flip that Euler's equations ask for.
    let (_, mut m) = world("floating\nblock 10 x 30 x 60 mm titanium spinning 5 y spinning 0.01 x");
    let (e, l) = (m.energy(), m.angular_momentum(0));
    let (mut least, mut most) = (1.0f64, -1.0f64);
    for _ in 0..800 {
        m.go(0.005, 1000);
        let up = m.pose(0).axes[1][1];
        (least, most) = (least.min(up), most.max(up));
    }
    println!("its middle axis went from {most:.3} to {least:.3}");
    assert!(least < -0.99 && most > 0.99);
    near("energy, as a share", m.energy() / e, 1.0, 1e-6);
    assert!(len(sub(m.angular_momentum(0), l)) < 1e-15);
}

#[test]
fn round_things_roll_down_a_slope_as_their_weight_is_spread() {
    // A tenth of a radian steep.
    let slope = 0.1f64;
    for (what, spread) in
        [("ball 20 mm", 0.4), ("rod 20 x 30 mm", 0.5), ("tube 20 x 18 x 30 mm", 0.5 * (1.0 + 0.81))]
    {
        let (_, mut m) = world(&format!("friction 0.6\n{what} iron turn 90"));
        m.pulled([EARTH * slope.sin(), 0.0, -EARTH * slope.cos()]);
        let from = m.pose(0).at[0];
        m.go(1.0, 10_000);
        // Rolling costs a thousandth of its weight.
        let a = EARTH * (slope.sin() - slope.cos() * 1e-3) / (1.0 + spread);
        near(what, m.pose(0).at[0] - from, 0.5 * a, 1e-3 * a);
    }
}

#[test]
fn a_block_slides_until_friction_has_eaten_its_speed() {
    let (_, mut m) = world("friction 0.3\nblock 40 x 40 x 10 mm iron moving 1 0 0");
    m.go(1.0, 10_000);
    near("distance in m", m.pose(0).at[0], 1.0 / (2.0 * 0.3 * EARTH), 1e-3);
    assert!(!m.moving(), "it lies still");
    // And stays where the slope is gentler than its friction.
    let (_, mut m) = world("friction 0.3\nblock 40 x 40 x 10 mm iron");
    m.pulled([EARTH * 0.28f64.sin(), 0.0, -EARTH * 0.28f64.cos()]);
    m.go(1.0, 10_000);
    near("creep in m", m.pose(0).at[0], 0.0, 1e-5);
}

#[test]
fn balls_bounce_as_king_measured_them() {
    // Balls of 9.4 mm on a thick steel plate, read from the figures of King, White, Maxwell and Menon (2011): speed in m/s
    // and the share that is left. Copper and brass as hard as worked metal gets.
    let steel = 211e9 / (1.0 - 0.29f64.powi(2));
    let mass = |rho: f64| rho * 4.0 / 3.0 * std::f64::consts::PI * 0.0047f64.powi(3);
    for (name, v, measured) in [("copper", 0.13, 0.79), ("copper", 0.26, 0.74), ("copper", 0.64, 0.67)] {
        let m = gnostic_matter::Material::find(name).unwrap();
        let stiff = 1.0 / (1.0 / steel + 1.0 / m.stiffness(293.0).unwrap());
        let e = 0.94 * rebound(v, stiff, m.hardness(293.0, true).unwrap(), 0.0047, mass(m.density));
        println!("{name} at {v} m/s: {e:.3}, measured {measured}");
        assert!((e / measured - 1.0).abs() < 0.2);
    }
}

#[test]
fn a_ball_comes_back_as_high_as_its_bounce_says() {
    let (_, mut m) = world("ball 20 mm iron at 0 0 100");
    let mut top = 0.0f64;
    while m.bumps.len() < 2 {
        m.go(1e-3, 100);
        if m.bumps.len() == 1 {
            top = top.max(m.pose(0).at[2] - 0.01);
        }
    }
    let b = m.bumps[0];
    near("speed at the bench", b.speed, (2.0 * EARTH * 0.1).sqrt(), 1e-6);
    near("height after it", top, 0.1 * b.back * b.back, 2e-5);
    near("speed at the second", m.bumps[1].speed, b.speed * b.back, 1e-5);
}

#[test]
fn a_push_runs_through_a_row_of_balls() {
    let (_, mut m) = world(
        "friction 0\nball 20 mm sapphire at -60 0 moving 0.3 0 0\nball 20 mm sapphire at 0 0\nball 20 mm sapphire at 20 0\nball 20 mm sapphire at 40 0\nball 20 mm sapphire at 60 0",
    );
    m.go(0.4, 10_000);
    let v: Vec<f64> = (0..5).map(|i| m.speed(i).0[0]).collect();
    // Each ball hands on (1 + e) / 2 of its speed.
    let share: f64 = m.bumps[..4].iter().map(|b| 0.5 * (1.0 + b.back)).product();
    near("speed of the last one", v[4], 0.3 * share, 1e-9);
    assert!(v[4] > 0.85 * 0.3 && v[..4].iter().all(|v| *v < 0.02));
    near("momentum", v.iter().sum::<f64>(), 0.3, 1e-9);
}

#[test]
fn a_ball_swings_in_a_hollow() {
    // In a wide tube lying on the bench, held: it rolls back and forth like a pendulum.
    let (_, mut m) = world("friction 1\ntube 90 x 80 x 40 mm iron fixed turn 90\nball 20 mm iron at 0 0 5");
    m.roll = 0.0;
    let at = m.pose(1);
    // Two degrees up the wall.
    let (r, a) = (0.03, 0.035f64);
    let middle = [at.at[0], at.at[1], 0.045];
    m.place(1, &Pose { at: [middle[0] + r * a.sin(), middle[1], middle[2] - r * a.cos()], ..at });
    let mut crossings = vec![];
    let mut was = 1.0;
    let mut swing = 0.0f64;
    for i in 0..4000 {
        m.go(5e-4, 1000);
        let x = m.pose(1).at[0] - middle[0];
        if was * x < 0.0 {
            crossings.push(i as f64 * 5e-4);
        }
        was = x;
        if i > 3500 {
            swing = swing.max(x.abs());
        }
    }
    let n = crossings.len();
    let period = 2.0 * (crossings[n - 1] - crossings[0]) / (n - 1) as f64;
    near("seconds per swing", period, 2.0 * std::f64::consts::PI * (1.4 * r / EARTH).sqrt(), 2e-4);
    near("how far it swings after 2 s, as a share", swing / (r * a.sin()), 1.0, 2e-3);
}

#[test]
fn a_round_trip_around_a_hole_keeps_its_speed() {
    // Without weight and friction a ball follows the wall of a ring for ever: nothing may be lost or gained.
    let (_, mut m) =
        world("gravity 0\nfriction 0\nring 100 x 80 x 40 mm iron fixed\nball 20 mm iron at 0 0 10");
    let mut at = m.pose(1);
    at.at[0] += 0.03;
    m.place(1, &at);
    let (_, mut n) = world(
        "gravity 0\nfriction 0\nring 100 x 80 x 40 mm iron fixed\nball 20 mm iron at 30 0 10 moving 0 0.5 0",
    );
    n.go(2.0, 100_000);
    let p = n.pose(1).at;
    near("distance from the middle", p[0].hypot(p[1]), 0.03, 1e-5);
    near("speed after five times round", len(n.speed(1).0), 0.5, 1e-3);
}

#[test]
fn a_tower_stands_and_a_leaning_one_falls() {
    let (_, mut m) = world(
        "cube 20 mm iron\ncube 20 mm copper at 2 1 20\ncube 20 mm iron at -1 2 40\ncube 20 mm aluminium at 1 0 60\ncube 20 mm gold at 0 0 80",
    );
    let from: Vec<V> = (0..5).map(|i| m.pose(i).at).collect();
    m.go(1.5, 10_000);
    for (i, f) in from.iter().enumerate() {
        assert!(len(sub(m.pose(i).at, *f)) < 2e-5, "{i}: {:?} {f:?}", m.pose(i).at);
    }
    assert!(!m.moving());
    // More than half of it hangs over the edge.
    let (_, mut m) = world("cube 20 mm iron\nblock 60 x 20 x 10 mm iron at 10.5 0 20");
    m.go(1.0, 10_000);
    assert!(m.pose(1).axes[0][2].abs() > 0.2, "{:?}", m.pose(1));
    let (_, mut m) = world("cube 20 mm iron\nblock 60 x 20 x 10 mm iron at 9.5 0 20");
    m.go(1.0, 10_000);
    assert!(m.pose(1).axes[0][2].abs() < 1e-3, "{:?}", m.pose(1));
}

#[test]
fn a_leaning_disc_rolls_around_its_own_middle() {
    // Euler's disc: while its middle stands still, the place where it touches runs round with Ω² = 4 g / r sin α.
    let lean = 0.4f64;
    let mut w = World::read("friction 1\ndisc 60 x 0.2 mm iron at 0 0 turn 22.918312 y").unwrap();
    let round = (4.0 * EARTH / (0.03 * lean.sin())).sqrt();
    w.bodies[0].spin = mul([-lean.cos(), 0.0, lean.sin()], round * lean.sin());
    let mut m = Motion::new(&w);
    m.roll = 0.0;
    let from = m.pose(0).at;
    let mut turned = 0.0;
    let mut was = 0.0f64;
    for _ in 0..500 {
        m.go(1e-3, 1000);
        let n = m.pose(0).axes[2];
        let a = n[1].atan2(n[0]);
        turned += (a - was + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        was = a;
    }
    let (p, n) = (m.pose(0).at, m.pose(0).axes[2]);
    println!(
        "its middle moved {:.3} mm, it leans {:.4} instead of {lean}",
        1e3 * len(sub(p, from)),
        n[2].acos()
    );
    near(
        "rounds per second",
        turned / 0.5 / std::f64::consts::TAU,
        round / std::f64::consts::TAU,
        2e-3 * round / std::f64::consts::TAU,
    );
    assert!((n[2].acos() - lean).abs() < 1e-3);
}

#[test]
fn a_falling_rod_turns_its_height_into_speed() {
    // Leaning by a tenth of a radian, on a bench that lets nothing slide.
    let (_, mut m) = world("friction 2\nrod 4 x 100 mm iron stand turn 5.73 y");
    let from = m.energy();
    let mut least = f64::MAX;
    for _ in 0..1000 {
        m.go(1e-3, 100);
        // Later it slips however rough the bench is, since it hardly presses on it for a moment.
        if m.pose(0).axes[0][2].abs() < 0.6 {
            break;
        }
        least = least.min(m.energy());
    }
    let w = len(m.speed(0).1);
    println!("turns with {w:.3} per second half way down, after {:.3} s; energy {:.6}", m.time, least / from);
    near("energy, as a share", least / from, 1.0, 2e-3);
}

#[test]
fn things_land_inside_each_other() {
    let (_, mut m) = world(
        "cup 40 x 40 x 2 mm iron\nball 16 mm copper at 0 3 90\nball 12 mm gold at 4 -3 130\ncube 8 mm iron at -5 0 160\nring 30 x 20 x 5 mm iron at 60 0\nrod 10 x 60 mm iron stand at 61 1 40",
    );
    let mut most = 0;
    let t = std::time::Instant::now();
    for _ in 0..3000 {
        let s = m.steps;
        m.go(1e-3, 1000);
        most = most.max(m.steps - s);
    }
    println!(
        "{} steps for 3 s, {most} at most in a millisecond, {:.0} µs each; {} bumps",
        m.steps,
        t.elapsed().as_secs_f64() * 1e6 / m.steps as f64,
        m.bumps.len()
    );
    let cup = m.pose(0);
    for i in 1..4 {
        let p = cup.inner(m.pose(i).at);
        println!("{i}: {p:.4?} {:?}", m.speed(i).0);
        assert!(p[0].hypot(p[1]) < 0.018 && p[2] > -0.02 && p[2] < 0.02, "{i} {p:?}");
    }
}

#[test]
fn a_hand_carries_a_cup_and_what_is_in_it() {
    let (_, mut m) =
        world("cup 40 x 20 x 1 mm iron\nball 12 mm gold at 5 0 1.5\ncube 10 mm copper at -8 0 1.5");
    m.go(0.5, 10_000);
    let from = [0, 1, 2].map(|i| m.pose(i).at);
    // By its middle, 60 mm up and 80 mm to the side, slowly enough that nothing falls out.
    let grip = m.pose(0).inner(from[0]);
    for k in 1..=100 {
        let f = k as f64 / 100.0;
        let to = add(from[0], [0.08 * (2.0 * f - 1.0).max(0.0), 0.0, 0.06 * (2.0 * f).min(1.0)]);
        m.hold(Some(Pull { body: 0, at: grip, to }));
        m.go(0.01, 10_000);
    }
    m.go(1.0, 10_000);
    let gone = sub(m.pose(0).at, from[0]);
    near("carried to the side", gone[0], 0.08, 2e-3);
    near("lifted", gone[2], 0.06, 2e-3);
    for (i, was) in from.iter().enumerate().skip(1) {
        let (a, c) = (m.pose(i).at, m.pose(0).at);
        assert!((a[0] - c[0]).hypot(a[1] - c[1]) < 0.02, "{i} fell out: {a:?}");
        near("lifted along", a[2] - was[2], gone[2], 2e-3);
    }
    m.hold(None);
    m.go(1.0, 10_000);
    near("back on the bench", m.pose(0).at[2], from[0][2], 1e-4);
}
