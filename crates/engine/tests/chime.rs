//! How things ring, against measurements and against what mathematics knows exactly.
use gnostic_engine::{
    World,
    chime::Chime,
    choir::{Choir, Drive, News},
    motion::Motion,
    shape::Solid,
};
use gnostic_matter::Material;
use std::f64::consts::PI;

/// All pitches up to `most`, for a speed of sound along a thin rod in m/s.
fn pitches(s: &Solid, poisson: f64, speed: f64, most: f64) -> Vec<f64> {
    let c = Chime::of(s, poisson, most / speed).expect("a form that rings");
    c.tones.iter().map(|t| t.pitch * speed).collect()
}
#[track_caller]
fn near(what: &str, mine: f64, right: f64, percent: f64) {
    let off = (mine / right - 1.0) * 100.0;
    println!("{what}: {mine:.5} for {right}, {off:+.2} %");
    assert!(off.abs() < percent, "{what}: {mine} for {right}");
}
/// Struck discs that were turned on a lathe and measured, with nothing fitted: S. Dong and T. Liu, arXiv 2610.29194.
#[test]
fn aluminium_discs_sound_as_measured() {
    let m = Material::all().iter().find(|x| x.id == "aluminium").unwrap();
    let [e, poisson] = m.springs(293.0).unwrap();
    for (wide, thick, hertz) in [
        (25.05, 3.181, 24821.2),
        (34.0, 6.581, 25953.9),
        (48.0, 6.581, 13728.9),
        (68.0, 3.163, 3525.1),
        (68.0, 6.579, 7111.3),
    ] {
        let all = pitches(&Solid::disc(wide * 1e-3, thick * 1e-3), poisson, (e / m.density).sqrt(), 30e3);
        near(&format!("disc of {wide} x {thick} mm"), all[0], hertz, 1.2);
    }
}
/// Two bars on threads, struck and measured, with the stiffness that was found for them: arXiv 2104.14128. The theory of
/// bending beams in that paper is as far off as we are.
#[test]
fn bars_sound_as_measured() {
    let v = (67.42e9f64 / 2699.0).sqrt();
    let all = pitches(&Solid::block([0.5, 0.0504, 0.0252]), 67.42 / (2.0 * 26.92) - 1.0, v, 14e3);
    for f in [1021.1, 2659.4, 4846.2, 7387.8, 10163.0] {
        // Bent the wide way. The other movements that lie between were not measured.
        let mine =
            *all.iter().min_by(|a, b| (*a - 0.983 * f).abs().total_cmp(&(*b - 0.983 * f).abs())).unwrap();
        near("aluminium bar", mine, f, 2.1);
    }
}
#[test]
fn forms_that_are_known_exactly() {
    // A cube: the first of the movements that Lamé found, at any stiffness.
    let cube = pitches(&Solid::block([1.0; 3]), 0.3, 1.0, 0.6);
    let lame = (0.5f64 / 1.3).sqrt() / 2f64.sqrt();
    assert!(cube.iter().any(|f| (f / lame - 1.0).abs() < 1e-3), "{cube:?} without {lame}");
    // A ball: H. Lamb, 1882, in the counting where the speed of shear waves and the radius are one.
    let ball = pitches(&Solid::ball(1.0), 0.25, PI / 0.4f64.sqrt(), 4.0);
    for f in [2.5011, 2.6399, 3.4245, 3.8647, 3.9163] {
        assert!(ball.iter().any(|x| (x / f - 1.0).abs() < 2e-3), "{ball:?} without {f}");
    }
    // A thin square plate with free edges: A. Porter's table. Ours is not quite thin: a hundredth of its width.
    let k = 2.0 * PI * (12.0f64 * (1.0 - 0.225 * 0.225)).sqrt() / 0.01 * 0.25;
    let plate: Vec<_> =
        pitches(&Solid::block([1.0, 1.0, 0.01]), 0.225, k, 0.2 * k).iter().map(|x| x * x).collect();
    for f in [12.455, 25.990, 35.650, 80.934, 235.50, 269.44] {
        assert!(plate.iter().any(|x| (x / f - 1.0).abs() < 0.012), "{plate:?} without {f}");
    }
}

/// A bar in the air and a ball that hits it once and flies on: one that comes to rest on it would soon silence it.
const BAR: &str =
    "block 120 x 25 x 5 mm aluminium fixed at 0 0 60\nball 10 mm iron at 0 -22 105 moving 0 0.25 0";
/// Listen to a world from 60 cm away, `some` samples at a time and with news of it only 60 times a second: the sound, and
/// the most energy that was in the tones.
fn hear(text: &str, seconds: f64, some: usize, speed: f64) -> (Vec<f32>, f64) {
    let w = World::read(text).unwrap();
    let (mut m, mut c) = (Motion::new(&w), Choir::new(&w, 48e3));
    while c.work() {}
    let (mut all, mut told, mut most) = (vec![], 0, 0.0f64);
    while (all.len() as f64) < seconds * 48e3 {
        while told * 800 <= all.len() + some {
            if m.moving() {
                m.go(speed / 60.0, 100_000);
            } else {
                m.time += speed / 60.0;
            }
            c.hear(News::of(&w, &mut m, [0.0, -0.5, 0.35], [1.0, 0.0, 0.0], speed, |i| {
                [w.bodies[i].kelvin, 0.0]
            }));
            told += 1;
        }
        let mut one = vec![[0.0f32; 2]; some];
        c.play(&mut one);
        most = most.max((0..w.bodies.len()).map(|i| c.stored(i)).sum());
        all.extend(one.iter().map(|x| x[0]));
    }
    (all, most)
}
/// How strong one tone is in a piece of sound, in Pa.
fn strength(s: &[f32], hertz: f64) -> f64 {
    let n = s.len() as f64;
    let sum = s.iter().enumerate().fold([0.0; 2], |a, (i, x)| {
        let window = 0.5 - 0.5 * (2.0 * PI * i as f64 / n).cos();
        let (s, c) = (2.0 * PI * hertz * i as f64 / 48e3).sin_cos();
        [a[0] + window * f64::from(*x) * c, a[1] + window * f64::from(*x) * s]
    });
    4.0 / n * sum[0].hypot(sum[1])
}
#[test]
fn a_blow_sounds_the_same_however_the_sound_is_cut() {
    let pitch = {
        let mut c = Choir::new(&World::read(BAR).unwrap(), 48e3);
        while c.work() {}
        c.tones(0)[0].0
    };
    let mut heard = vec![];
    for some in [64, 256, 480, 1024] {
        let (s, _) = hear(BAR, 0.6, some, 1.0);
        let (rings, beside) = (strength(&s[14400..], pitch), strength(&s[14400..], 1.07 * pitch));
        println!("{some} at a time: {rings:.4} Pa at {pitch:.0} Hz, {beside:.6} beside it");
        assert!(rings > 0.02 && beside < 0.01 * rings);
        heard.push(rings);
    }
    assert!(heard.iter().all(|h| (h / heard[0] - 1.0).abs() < 0.05), "{heard:?}");
}
#[test]
fn slow_motion_sounds_deeper_and_a_vacuum_is_silent() {
    let (s, _) = hear(BAR, 0.9, 256, 0.5);
    let late = &s[28800..];
    let (deep, high) = (strength(late, 907.0), strength(late, 1814.0));
    println!("at half speed {deep:.4} Pa at 907 Hz, {high:.5} at 1814 Hz");
    assert!(deep > 0.02 && high < 0.02 * deep);
    let (s, _) = hear(&format!("vacuum\n{BAR}"), 0.4, 256, 1.0);
    assert!(s.iter().all(|x| *x == 0.0));
}
#[test]
fn tones_never_hold_more_than_the_blow_brought() {
    for (text, joules) in [
        (BAR, 4.12e-3 * 9.81 * 0.04),
        ("block 60 x 60 x 3 mm glass at 0 0 120 turn 20 y", 0.027 * 9.81 * 0.13),
        ("tube 22 x 20 x 100 mm copper at 0 0 150 turn 10 y", 0.0591 * 9.81 * 0.15),
    ] {
        let (s, most) = hear(text, 0.5, 256, 1.0);
        let top = s.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        println!("{text}: {:.2} of {:.1} mJ, up to {top:.2} Pa", most * 1e3, joules * 1e3);
        assert!(most > 1e-3 * joules && most < 0.6 * joules && top > 0.05 && top < 60.0);
    }
}
#[test]
fn what_is_known_stays_known() {
    let mut c = Choir::new(&World::read(BAR).unwrap(), 48e3);
    let mut pieces = 0;
    while c.work() {
        pieces += 1;
    }
    let before = c.tones(0);
    c.again(&World::read(&BAR.replace("0 -22 105", "20 -22 205")).unwrap());
    assert!(pieces > 3 && !c.work());
    assert_eq!(before, c.tones(0));
    c.again(&World::read(&BAR.replace("aluminium", "silver")).unwrap());
    assert!(c.work());
}
/// Ice that is just about to melt gives way without pushing back. A blow on it never ends, and the ears must not wait for that.
#[test]
fn a_blow_on_melting_ice_comes_to_an_end() {
    let text = |ice: f64| {
        format!(
            "block 40 x 40 x 20 mm ice {ice} C at 0 0\nblock 12 x 50 x 2 mm aluminium at 0 0 60 turn 20 y"
        )
    };
    let loud = |ice: f64| hear(&text(ice), 0.3, 256, 1.0).0.iter().fold(0.0f32, |a, x| a.max(x.abs()));
    let (cold, soft) = (loud(-20.0), loud(0.0));
    println!("onto ice at -20 °C up to {cold:.3} Pa, at 0 °C {soft:.3} Pa");
    assert!(cold > 0.01 && soft.is_finite());
}
/// A bench on which nothing moves by itself, listened to for so many hundredths of a second.
fn listen(w: &World, m: &mut Motion, c: &mut Choir, times: usize) {
    for _ in 0..times {
        m.time += 0.01;
        c.hear(News::of(w, m, [0.0, -0.4, 0.25], [1.0, 0.0, 0.0], 1.0, |_| [293.15, 0.0]));
        c.play(&mut [[0.0; 2]; 480]);
    }
}
#[test]
fn a_tap_wakes_the_wall_of_a_glass() {
    let w = World::read("cup 70 x 90 x 1.5 mm glass fixed at 0 0 40").unwrap();
    let (mut m, mut c) = (Motion::new(&w), Choir::new(&w, 48e3));
    while c.work() {}
    listen(&w, &mut m, &mut c, 20);
    m.tap(0);
    listen(&w, &mut m, &mut c, 100);
    let now = c.swings(6);
    println!("a second after the tap: {now:?}");
    assert!(now.first().is_some_and(|s| c.tones(0)[s.tone].1 == 2));
}
#[test]
fn another_tone_is_driven_alone() {
    let w = World::read("block 160 x 160 x 2 mm aluminium fixed at 0 0 40").unwrap();
    let (mut m, mut c) = (Motion::new(&w), Choir::new(&w, 48e3));
    while c.work() {}
    for tone in [2, 0] {
        c.drive(Some(Drive { body: 0, tone, far: 5e-7 }));
        listen(&w, &mut m, &mut c, 100);
        let now = c.swings(6);
        println!("driving {tone}: {now:?}");
        assert!(now.len() == 1 && now[0].tone == tone);
    }
}
