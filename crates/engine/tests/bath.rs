//! Things in water, against what can be worked out on paper and what others measured.
use gnostic_engine::{
    bath::{Bath, afloat, ball, cushioned, lamb},
    motion::{EARTH, Motion},
    world::World,
};
use gnostic_matter::Liquid;

const WATER: Liquid = Liquid { density: 998.2, tension: 0.0728, viscosity: 1.002e-3 };
fn world(text: &str) -> (World, Motion) {
    let w = World::read(text).unwrap();
    let m = Motion::new(&w);
    (w, m)
}
#[track_caller]
fn near(what: &str, got: f64, want: f64, by: f64) {
    println!("{what}: {got:.6}, expected {want:.6}");
    assert!((got - want).abs() <= by, "{what}: {got} instead of {want}");
}

#[test]
fn an_ellipsoid_takes_along_what_lamb_worked_out() {
    let [along, around] = lamb([1.0; 3]);
    near("ball", along[0], 0.5, 1e-4);
    near("ball, turned", around[0], 0.0, 1e-9);
    // Lamb's own table, §115: long ones of 1.5 : 1, 2.99 : 1 and 6.01 : 1, along and across; turning, as a share of the
    // moment that the liquid would have as a solid.
    for (long, k1, k2, turned) in
        [(1.5, 0.305, 0.621, 0.094), (2.99, 0.122, 0.803, 0.465), (6.01, 0.045, 0.918, 0.764)]
    {
        let [along, around] = lamb([long, 1.0, 1.0]);
        near("along", along[0], k1, 1.5e-3);
        near("across", along[1], k2, 1.5e-3);
        near("turned", around[1] / (0.2 * (long * long + 1.0)), turned, 2e-3);
    }
    // A thin disc of radius a: 8/3 a³ across, 16/45 a⁵ about its diameter.
    let thin = 1e-3;
    let [along, around] = lamb([1.0, 1.0, thin]);
    let ball = 4.0 / 3.0 * std::f64::consts::PI * thin;
    near("disc", along[2] * ball, 8.0 / 3.0, 5e-3);
    near("disc, turned", around[0] * ball, 16.0 / 45.0, 2e-3);
}

/// A ball of iron in a liquid so much lighter, as thick as `nu` says, after so many seconds or metres: how fast it sinks.
fn sinks(mm: f64, heavier: f64, nu: f64, seconds: f64, metres: f64) -> f64 {
    let (w, mut m) = world(&format!("floating\ngravity {EARTH}\nball {mm} mm iron"));
    let density = w.bodies[0].part.material.density / heavier;
    m.pulled([0.0, 0.0, -EARTH]);
    m.pour(&w, Bath::endless(Liquid { density, tension: 0.07, viscosity: nu * density }, 1e3));
    let from = m.pose(0).at[2];
    let mut gone = 0.0;
    while gone < seconds && from - m.pose(0).at[2] < metres {
        gone += m.go((0.002f64).min(seconds - gone).max(1e-9), 100);
    }
    println!("    {:.3} m in {gone:.3} s", from - m.pose(0).at[2]);
    -m.speed(0).0[2]
}
const FAR: f64 = 1e9;
#[test]
fn balls_sink_as_fast_as_was_measured() {
    // N. Mordant and J.-F. Pinton, Eur. Phys. J. B 18, 343 (2000): 2.56 times as heavy as the water, Galileo number 255.35.
    let nu = 1e-6f64;
    let d = ((255.35 * nu).powi(2) / (1.56 * EARTH)).cbrt();
    near("Reynolds number of a glass ball", sinks(1e3 * d, 2.56, nu, 3.0, FAR) * d / nu, 367.0, 0.03 * 367.0);
    // T. Hagemeier, D. Thévenin and T. Richter, arXiv:2009.02250: teflon and steel in water with as much glycerol, 1141 kg/m³ and 8 mPa s. The highest speeds on the
    // way to the ground, which steel reaches with 1.2 m/s after a little more than 0.2 s: 16 cm.
    let nu = 0.008 / 1141.0;
    for (what, mm, density, want) in [
        ("teflon", 6.0, 2122.0, 0.33),
        ("teflon", 10.0, 2158.0, 0.47),
        ("teflon", 20.0, 2170.0, 0.67),
        ("steel", 14.4, 7604.0, 1.26),
        ("steel", 16.7, 7729.0, 1.29),
    ] {
        let got = sinks(mm, density / 1141.0, nu, 5.0, 0.16);
        near(&format!("{what} of {mm} mm"), got, want, 0.07 * want);
    }
    // Creeping, after Stokes.
    let (nu, d) = (1e-2, 2e-2);
    let stokes = 0.1 * EARTH * d * d / (18.0 * nu);
    near("Stokes", sinks(20.0, 1.1, nu, 1.0, FAR), stokes, 0.01 * stokes);
    near("drag of a ball at 10 000", ball(1e4), 0.41, 0.03);
}
#[test]
fn a_ball_starts_as_if_it_carried_half_its_water() {
    let v = sinks(20.0, 2.0, 1e-9, 0.002, FAR);
    near("m/s² at the start", v / 0.002, EARTH * (1.0 - 0.5) / (1.0 + 0.25), 0.02);
}
#[test]
fn ice_floats_as_archimedes_says() {
    let (w, mut m) = world("cube 20 mm ice -10 C at 0 0 45 turn 12 x turn 9 y");
    m.pour(&w, Bath::endless(WATER, 0.05));
    m.go(8.0, 100_000);
    let share = 917.0 / 998.2;
    println!("under {:.4}, rests {}", m.under(0), m.rests(0));
    near("under water", m.under(0), share, 2e-3);
    assert!(m.rests(0));
    // Flat, not on an edge: so light a cube has to lie that way (E. N. Gilbert, Am. Math. Mon. 98, 201, 1991).
    let up = m.pose(0).axes.map(|a| a[2].abs()).into_iter().fold(0.0, f64::max);
    near("one side up", up, 1.0, 2e-4);
    near("its middle", m.pose(0).at[2], 0.05 + 0.02 * (0.5 - share), 1e-4);
}
#[test]
fn what_floats_swings_as_was_measured() {
    // Discs of polyethylene, 950 kg/m³, in S. Kuchly, W. Reino and others, arXiv:2501.04857: their formula, which fits what they
    // measured, 2 to 6 Hz, and that swings die down by 2 to 4 per second.
    near(
        "the same as the formula there",
        1.5 * afloat(0.5),
        (3f64.sqrt() - 0.5f64.acos()) / (0.5f64.acos() - 0.5 * 0.75f64.sqrt()),
        1e-12,
    );
    for (wide, high) in [(15.0, 5.0), (30.0, 10.0), (40.0, 10.0), (60.0, 15.0)] {
        let rho = 917.0 / 0.95;
        let (r, h) = (0.5e-3 * wide, 1e-3 * high);
        let floats = 0.05 + h * (0.5 - 0.95);
        let start = floats + 0.03 * h;
        let (w, mut m) =
            world(&format!("disc {wide} x {high} mm ice -10 C at 0 0 {}", 1e3 * (start - 0.5 * h)));
        m.pour(&w, Bath::endless(Liquid { density: rho, ..WATER }, 0.05));
        let (mut last, mut tops) = ([m.pose(0).at[2] - floats; 2], vec![]);
        for i in 0..2000 {
            m.go(0.0005, 10);
            let now = m.pose(0).at[2] - floats;
            if last[1] > last[0] && last[1] >= now && now > 0.0 {
                tops.push((i as f64 * 0.0005, last[1]));
            }
            last = [last[1], now];
        }
        let deep = 0.95 * h;
        let paper = (EARTH / (deep + deep * afloat(deep / r))).sqrt() / std::f64::consts::TAU;
        let (one, two) = (tops[0], tops[1]);
        let often = 1.0 / (two.0 - one.0);
        let calms = (one.1 / two.1).ln() * often;
        near(&format!("{wide} x {high} mm, Hz"), often, paper, 0.04 * paper);
        println!("    calms down by {calms:.2} per second");
        assert!((1.5..5.0).contains(&calms) && (2.0..6.5).contains(&often));
    }
}
#[test]
fn a_glass_fills_up_by_what_falls_in() {
    let (w, mut m) = world("ball 20 mm copper at 0 0 80\nball 20 mm ice -5 C at 0 0 120");
    let r = 0.03f64;
    let area = std::f64::consts::PI * r * r;
    let bath = Bath::within(9, WATER, area * 0.04, [0.0; 2], r, [0.0, 0.09], |_| area);
    m.pour(&w, bath);
    near("level before", m.baths[0].level, 0.04, 1e-9);
    m.go(5.0, 100_000);
    let ball = 4.0 / 3.0 * std::f64::consts::PI * 1e-6;
    near("level after", m.baths[0].level, 0.04 + ball * (1.0 + 917.0 / 998.2) / area, 2e-5);
    println!("copper at {:?}, ice at {:?}", m.pose(0).at, m.pose(1).at);
    near("copper on the ground", m.pose(0).at[2], 0.01, 2e-5);
    assert!(m.rests(0) && m.rests(1));
}
#[test]
fn a_bounce_under_water_is_softer() {
    // Master curve of all measurements: nothing below a Stokes number of 10 to 20, nearly everything above 1000.
    assert!(cushioned(15.0) == 0.0 && cushioned(1000.0) > 0.94);
    let bounce = |liquid: Option<Liquid>| {
        let (w, mut m) = world("ball 5 mm iron at 0 0 5.2 moving 0 0 -0.3");
        if let Some(l) = liquid {
            m.pour(&w, Bath::endless(l, 1.0));
        }
        m.go(0.05, 10_000);
        let b = m.bumps[0];
        println!("met at {:.3} m/s, came back with {:.3}", b.speed, b.back);
        b.back
    };
    let (dry, wet) = (bounce(None), bounce(Some(WATER)));
    let thick = bounce(Some(Liquid { viscosity: 0.1, density: 1200.0, ..WATER }));
    assert!(wet < dry && wet > 0.9 * dry && thick < 0.5 * dry);
}
#[test]
fn a_coin_turns_its_flat_side_to_the_stream() {
    let (w, mut m) = world("floating\ndisc 24 x 2 mm copper turn 40 x");
    m.pulled([0.0, 0.0, -EARTH]);
    m.pour(&w, Bath::endless(WATER, 1e3));
    let (mut least, mut sum) = (1.0f64, 0.0);
    for _ in 0..300 {
        m.go(0.01, 1000);
        let flat = m.pose(0).axes[2][2].abs();
        (least, sum) = (least.min(flat), sum + flat / 300.0);
    }
    println!("flat {sum:.3} on average, {least:.3} at least, sinks at {:.3} m/s", -m.speed(0).0[2]);
    assert!(sum > 0.8);
}
