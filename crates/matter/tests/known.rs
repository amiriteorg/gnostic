//! What follows from the stored measurements, held against other measurements that are not stored.
use gnostic_matter::*;
use std::collections::BTreeMap;

fn m(id: &str) -> &'static Material {
    Material::find(id).unwrap()
}
#[track_caller]
fn near(what: &str, got: f64, want: f64, share: f64) {
    println!("{what}: {got:.4}, known {want}");
    assert!((got / want - 1.0).abs() <= share, "{what}: {got} is not within {share} of {want}");
}

#[test]
fn a_black_body_obeys_stefan_and_wien() {
    for t in [300.0, 1200.0, 3000.0] {
        let n = 40_000;
        let sum: f64 = (0..n)
            .map(|i| {
                let l = 1e-7 * (1e4_f64).powf((i as f64 + 0.5) / n as f64);
                planck(l, t) * l * 1e4_f64.ln() / n as f64
            })
            .sum();
        near("radiance", sum * std::f64::consts::PI, STEFAN * t.powi(4), 1e-3);
    }
}
#[test]
fn a_lamp_at_2856_kelvin_has_the_colour_of_illuminant_a() {
    let [x, y, z] = colour(|l| planck(l, 2856.0));
    near("x", x / (x + y + z), 0.4476, 1e-3);
    near("y", y / (x + y + z), 0.4074, 1e-3);
}
#[test]
fn daylight_is_white_on_a_screen() {
    let [r, g, b] = screen(colour(|l| daylight(l * 1e9)));
    near("green", g / r, 1.0, 2e-3);
    near("blue", b / r, 1.0, 2e-3);
}
/// Straight out of a smooth surface, over all wavelengths of a black body as hot as the metal.
fn straight(m: &Material, t: f64) -> f64 {
    let (mut sum, mut all) = (0.0, 0.0);
    for i in 0..160 {
        let um = 300.0 / t * 200_f64.powf((i as f64 + 0.5) / 160.0);
        let w = planck(um * 1e-6, t) * um;
        sum += w * (1.0 - m.reflectance(um, t, 1.0));
        all += w;
    }
    sum / all
}
/// Every bound says how well a metal does, not how well it should do. In the infrared, films made in ultrahigh vacuum
/// throw back more than the stored data say (0.995 for 0.99) and polished plating less. Tungsten glows a tenth too bright.
#[test]
fn smooth_metals_glow_and_shine_as_others_measured() {
    let mut sets: BTreeMap<(&str, &str), (Vec<f64>, f64)> = BTreeMap::new();
    for l in include_str!("measured.txt").lines().filter(|l| !l.starts_with('#')) {
        let w: Vec<&str> = l.split_whitespace().collect();
        let f = |i: usize| w[i].parse::<f64>().unwrap();
        let (a, t, um) = (m(w[0]), f(1), f(2));
        let got = match (um, w[3]) {
            (0.0, "1") => a.total_emittance(t, t, 1.0),
            (0.0, _) => straight(a, t),
            _ => 1.0 - a.reflectance(um, t, 1.0),
        };
        let (ratios, off) = sets.entry((w[0], w[5])).or_default();
        ratios.push(got / f(4));
        *off = off.max((got - f(4)).abs());
    }
    let mut seen = 0;
    for ((metal, who), (mut r, off)) in sets {
        r.sort_by(f64::total_cmp);
        let middle = r[r.len() / 2];
        println!(
            "{metal:10} {who:15} {:3} values, ratio {middle:.2} ({:.2} to {:.2}), largest gap {off:.3}",
            r.len(),
            r[0],
            r[r.len() - 1]
        );
        let (lo, hi, gap) = match (metal, who) {
            ("tungsten", "Langmuir1916") => (0.98, 1.04, 0.04),
            ("tungsten", "DeVos1954") => (1.05, 1.16, 0.085),
            ("tungsten", "Wahlin1936" | "Deadmore1964") => (1.0, 1.08, 0.04),
            ("tungsten", _) => (1.1, 1.25, 0.075),
            ("iron", _) => (0.95, 1.05, 0.01),
            ("platinum", _) => (1.0, 1.15, 0.065),
            ("titanium", "Michels1949") => (0.65, 0.8, 0.28), // The same at 300 and 1000 K: wire with a skin, not bare metal.
            ("titanium", _) => (0.9, 1.05, 0.035),
            ("nickel", "Jain1967" | "Wahlin1942" | "Sully1952") => (0.95, 1.1, 0.02),
            ("nickel", "Seban1965") => (0.7, 0.85, 0.065),
            ("nickel", _) => (0.85, 0.95, 0.17),
            ("chromium", _) => (0.9, 1.1, 0.03),
            ("aluminium", _) => (0.8, 1.0, 0.035),
            ("copper", "Roberts1960") => (0.95, 1.1, 0.032),
            ("copper" | "gold" | "silver", "Zimmermann1955") => (0.3, 0.65, 0.015),
            ("gold", "Davey1965" | "Worthing1926") => (0.9, 1.0, 0.19),
            ("gold" | "silver", "Bennett1965") => (1.4, 1.75, 0.013),
            _ => panic!("{metal} by {who} has no bounds"),
        };
        assert!((lo..=hi).contains(&middle), "{metal} by {who}: {middle}");
        assert!(off < gap, "{metal} by {who}: {off}");
        seen += r.len();
    }
    assert_eq!(seen, 466);
}
#[test]
fn clear_glass_throws_back_four_percent_and_lets_the_rest_through() {
    let g = m("glass");
    near("reflectance", g.reflectance(0.55, ROOM, 1.0), 0.0426, 0.03);
    // A 6 mm pane of clear float glass passes 88 to 89 percent of green light.
    let r = g.reflectance(0.55, ROOM, 1.0);
    let t = (-g.absorption(0.55, ROOM) * 0.006).exp();
    near("6 mm pane", (1.0 - r) * (1.0 - r) * t / (1.0 - r * r * t * t), 0.885, 0.02);
    // And nothing at all of what a heat camera sees.
    assert!((-g.absorption(10.0, ROOM) * 0.001).exp() < 1e-6);
}
#[test]
fn heat_content_agrees_with_tables() {
    // J/kg/K at 298 K, and the heat of melting in kJ/kg.
    for (id, cp, melt) in [
        ("gold", 129.0, Some(63.7)),
        ("silver", 235.0, Some(104.6)),
        ("copper", 385.0, Some(206.0)),
        ("aluminium", 897.0, Some(397.0)),
        ("iron", 449.0, Some(247.0)),
        ("tungsten", 132.0, None),
        ("platinum", 133.0, Some(113.6)),
        ("silicon", 712.0, None),
        ("silica", 740.0, None),
    ] {
        near(id, m(id).heat_capacity(298.15).unwrap(), cp, 0.03);
        if let Some(l) = melt {
            let t = m(id).melts().unwrap();
            let jump = m(id).enthalpy(t + 0.01).unwrap() - m(id).enthalpy(t - 0.01).unwrap();
            near("  melting", jump / 1e3, l, 0.03);
        }
    }
}
#[test]
fn temperature_and_heat_content_undo_each_other() {
    for a in Material::all().iter().filter(|a| a.heat_table().is_some()) {
        let top = a.hottest().unwrap();
        let mut t = 250.0;
        while t < top - 10.0 {
            let (back, _) = a.temperature(a.enthalpy(t).unwrap()).unwrap();
            assert!((back - t).abs() < 0.05, "{}: {t} came back as {back}", a.id);
            t += 7.3;
        }
        let mut last = f64::MIN;
        for r in a.heat_table().unwrap() {
            assert!(r[1] >= last, "{} loses heat while it warms up at {} K", a.id, r[0]);
            last = r[1];
        }
    }
}
#[test]
fn half_of_the_xrays_get_through_a_known_thickness() {
    // ln 2 over the attenuation that NIST lists for 100 keV.
    near("aluminium, mm", 693.147 / m("aluminium").xray(100.0), 15.07, 0.01);
    near("iron, mm", 693.147 / m("iron").xray(100.0), 2.368, 0.01);
    near("water, mm", 693.147 / m("water").xray(100.0), 40.7, 0.01);
}
#[test]
fn nothing_reflects_more_than_all_light() {
    for a in Material::all() {
        for t in [300.0, 900.0, 1800.0] {
            for i in 0..200 {
                let um = 0.26 * 380_f64.powf(i as f64 / 199.0);
                for c in [0.01, 0.3, 1.0] {
                    let r = a.reflectance(um, t, c);
                    assert!((0.0..=1.0).contains(&r), "{} at {um} µm, {t} K, {c}: {r}", a.id);
                }
            }
        }
    }
}

#[test]
fn things_boil_where_handbooks_say() {
    // Nothing about boiling was entered: it follows from the heat and the order of solid, liquid and gas. CRC Handbook values,
    // as listed in Wikipedia's "Boiling points of the elements (data page)".
    for (id, kelvin) in [
        ("silver", 2435.0),
        ("copper", 2835.0),
        ("aluminium", 2792.0),
        ("iron", 3134.0),
        ("chromium", 2944.0),
        ("nickel", 3186.0),
        ("titanium", 3560.0),
        ("silicon", 3538.0),
    ] {
        near(id, m(id).boils().unwrap(), kelvin, 0.025);
    }
    // From an equation that was fitted at lower temperatures.
    near("gold", m("gold").boils().unwrap(), 3129.0, 0.04);
}

#[test]
fn liquid_metals_are_as_the_tables_say() {
    // Aluminium 100 K above where it melts: 2378 - 31 kg/m³ and 0.914 - 0.035 N/m.
    let m = Material::find("aluminium").unwrap();
    let l = m.liquid(m.melts().unwrap() + 100.0).unwrap();
    assert!((l.density - 2346.9).abs() < 0.1 && (l.tension - 0.879).abs() < 1e-3, "{l:?}");
    // The same table gives viscosity a second time, as a factor in mPa s before the exponential. The two differ by up to 19 %,
    // which is about how well such numbers are known.
    for (id, factor, energy) in [
        ("silver", 0.4532, 22200.0),
        ("aluminium", 0.185, 15400.0),
        ("gold", 1.132, 15900.0),
        ("copper", 0.3009, 30500.0),
        ("iron", 0.191, 51500.0),
        ("nickel", 0.1663, 50200.0),
    ] {
        let m = Material::find(id).unwrap();
        for t in [m.melts().unwrap(), m.melts().unwrap() + 200.0] {
            let (here, there) = (1e3 * m.liquid(t).unwrap().viscosity, factor * f64::exp(energy / 8.314 / t));
            println!("{id} at {t:.0} K: {here:.3} mPa s, for {there:.3}");
            assert!((here / there - 1.0).abs() < 0.2, "{id}");
        }
    }
    for m in Material::all().iter().filter(|m| m.metal && m.melts().is_some()) {
        let l = m.liquid(m.melts().unwrap()).unwrap_or_else(|| panic!("{} never flows", m.name));
        assert!(l.density < m.density * 1.2 && l.tension > 0.3 && l.viscosity < 0.02, "{} {l:?}", m.name);
    }
}
/// The nanometres of oxide under which iron looks most like a measured one, and how far off it still is, in per cent of the
/// light. Nothing else is free.
fn tempered(colour: &str) -> (f64, f64) {
    let iron = m("iron");
    let row =
        include_str!("oxide.txt").lines().find_map(|l| l.strip_prefix(&format!("light {colour} "))).unwrap();
    let all: Vec<f64> = row.split_whitespace().map(|w| w.parse().unwrap()).collect();
    let off = |nm: f64| {
        let sum: f64 =
            all.chunks(2).map(|p| (100.0 * iron.tarnished(p[0], ROOM, 1.0, nm) - p[1]).powi(2)).sum();
        (sum / (all.len() / 2) as f64).sqrt()
    };
    (0..900).map(|i| 0.1 * i as f64).map(|nm| (nm, off(nm))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}
#[test]
fn hot_iron_turns_straw_brown_and_blue_as_measured() {
    for (colour, most) in [("straw", 1.8), ("brown", 2.6), ("blue", 2.8)] {
        let (nm, off) = tempered(colour);
        println!("{colour}: {nm:.1} nm, {off:.1} of 100 off");
        assert!(off < most && nm > 3.0, "{colour} is {off} of 100 off");
    }
}
#[test]
fn oxide_grows_as_colours_and_scales_say() {
    let iron = m("iron");
    let film = iron.oxide().unwrap();
    let blue = tempered("blue").0;
    // Later blues: where 633 nm comes back least once more.
    let r = |nm: f64| iron.tarnished(0.633, ROOM, 1.0, nm);
    let lows: Vec<f64> = (20..800)
        .map(|i| 0.5 * i as f64)
        .filter(|nm| r(*nm) < r(nm - 0.5) && r(*nm) <= r(nm + 0.5))
        .map(|nm| nm + blue)
        .collect();
    let thick = |colour: &str| match colour {
        "blue2" => lows[1] - lows[0] + blue,
        "blue3" => lows[2] - lows[0] + blue,
        c => tempered(c).0,
    };
    // Milligrams of oxygen in a cubic centimetre of such a film.
    let oxygen = 0.5 * (5175.0 * 64.0 / 231.53 + 5250.0 * 48.0 / 159.69);
    let mut off = vec![];
    for l in include_str!("oxide.txt").lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        let f = |i: usize| w[i].parse::<f64>().unwrap();
        // Kelvin, seconds, nanometres.
        let all: Vec<[f64; 3]> = match w.first() {
            Some(&"time") => {
                (3..w.len()).map(|i| [f(2) + 273.15, 60.0 * (f(i) - 1.3), thick(w[1])]).collect()
            }
            Some(&"weight") => {
                let t = 260.0 * 3600.0;
                vec![[f(1) + 273.15, t, (10f64.powf(f(2)) * t).sqrt() / oxygen * 1e7]]
            }
            _ => continue,
        };
        for [kelvin, seconds, nm] in &all {
            // It gets there in many small steps too.
            let steps = (0..50).fold(film.first, |x, _| film.grown(x, *kelvin, seconds / 50.0));
            println!("{l}: {nm:.0} nm, here {steps:.0}");
            off.push(((steps / nm).ln().powi(2), 1.0 / all.len() as f64));
        }
    }
    let share: f64 = off.iter().map(|o| o.1).sum();
    let typical = (off.iter().map(|o| o.0 * o.1).sum::<f64>() / share).sqrt().exp();
    println!("typically {typical:.2} times too thick or too thin, from {} pieces", off.len());
    assert!(typical < 1.4);
}
/// All ways through a film one after another, each as a wave with its own size and lag, instead of Airy's sum.
#[test]
fn a_film_adds_up_all_waves_in_it() {
    let (film, below) = (Index { n: 2.4, k: 0.12 }, Index { n: 2.9, k: 3.1 });
    let border = |a: [f64; 2], b: [f64; 2]| {
        let d = (a[0] + b[0]).powi(2) + (a[1] + b[1]).powi(2);
        let (u, v) = ([a[0] - b[0], a[1] - b[1]], [a[0] + b[0], a[1] + b[1]]);
        [(u[0] * v[0] + u[1] * v[1]) / d, (u[1] * v[0] - u[0] * v[1]) / d]
    };
    let mul = |a: [f64; 2], b: [f64; 2]| [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]];
    let (air, top, metal) = ([1.0, 0.0], [film.n, film.k], [below.n, below.k]);
    let (r1, r2) = (border(air, top), border(top, metal));
    for thick in [0.0, 0.03, 0.1, 0.4] {
        let p = 4.0 * std::f64::consts::PI * thick;
        let (e, lag) = ((-p * film.k).exp(), p * film.n);
        let around = [e * lag.cos(), e * lag.sin()];
        // Through the top, down, up and through the top again: 1 - r² of the light's field for both crossings.
        let pass = [1.0 - mul(r1, r1)[0], -mul(r1, r1)[1]];
        let mut wave = mul(mul(pass, r2), around);
        let mut sum = r1;
        for _ in 0..60 {
            sum = [sum[0] + wave[0], sum[1] + wave[1]];
            let next = mul(mul(wave, around), mul(r2, r1));
            wave = [-next[0], -next[1]];
        }
        let want = sum[0] * sum[0] + sum[1] * sum[1];
        assert!((coated(film, thick, below, 1.0) - want).abs() < 1e-9, "{thick}: {want}");
    }
    for cos in [0.1, 0.5, 0.9] {
        // None at all, one that is the same as what is below, and one that no light gets through.
        let bare = fresnel(1.0, below, cos);
        assert!((coated(film, 0.0, below, cos) - bare).abs() < 1e-9);
        assert!((coated(below, 0.2, below, cos) - bare).abs() < 1e-9);
        assert!((coated(film, 60.0, below, cos) - fresnel(1.0, film, cos)).abs() < 1e-9);
    }
}

/// Iron and nickel lose their magnetism with heat as Crangle and Goodman measured it.
#[test]
fn heat_takes_magnetism_away() {
    let mut worst = 0.0f64;
    for line in include_str!("magnet.txt").lines().filter(|l| !l.starts_with('#')) {
        let [name, t, m] = line.split_whitespace().collect::<Vec<_>>()[..] else { panic!("{line}") };
        let (t, m): (f64, f64) = (t.parse().unwrap(), m.parse().unwrap());
        let metal = Material::find(name).unwrap();
        let soft = metal.soft().unwrap();
        let got = soft.most(metal.density, t * soft.curie) / soft.most(metal.density, 0.0);
        println!("{name} at {t:.2} of its Curie temperature: {got:.3} for {m:.3}");
        worst = worst.max((got - m).abs());
    }
    assert!(worst < 0.035, "{worst}");
    // 221.7 A m²/kg near absolute zero (Behrendt and Hegland, 1972).
    let iron = Material::find("iron").unwrap();
    let cold = iron.soft().unwrap().most(1.0, 0.0);
    assert!((cold / 221.7 - 1.0).abs() < 3e-3, "{cold}");
    let neo = Material::find("neodymium").unwrap().hard().unwrap();
    assert!((neo.remanence(393.15) / 1.144 - 1.0).abs() < 1e-3 && neo.remanence(600.0) == 0.0);
}
/// Methylene blue takes the red out of light and leaves the blue. Through a centimetre of water with one milligram of it in a
/// litre come six tenths of the deepest red that it takes, and all but a hundredth of blue.
#[test]
fn a_dye_takes_the_red() {
    let d = Dye::blue();
    let through = |um: f64| (-0.01 * d.fades(um)).exp();
    assert!((through(0.664) - 0.59).abs() < 0.02, "{}", through(0.664));
    assert!(through(0.45) > 0.985 && through(0.45) < 1.0, "{}", through(0.45));
    let most =
        (380..780).max_by(|a, b| d.fades(*a as f64 * 1e-3).total_cmp(&d.fades(*b as f64 * 1e-3))).unwrap();
    assert!((660..672).contains(&most), "{most} nm");
    assert!(d.fades(0.2) == 0.0 && d.fades(10.0) == 0.0);
}
/// Marble throws back daylight and swallows warmth. What the surface and the grains below it throw back together is what was
/// measured from 10° off the vertical, though the two are kept apart.
#[test]
fn marble_is_white_to_the_eye_and_black_to_warmth() {
    let m = m("marble");
    let cos = 10_f64.to_radians().cos();
    for (um, back) in
        [(0.45, 0.6907), (0.55, 0.7921), (0.65, 0.8203), (1.0, 0.8425), (9.0, 0.0693), (11.0, 0.0589)]
    {
        let out = |c: f64| 1.0 - m.reflectance(um, ROOM, c);
        let all = (0..200).map(|i| out(((i as f64 + 0.5) / 200.0).sqrt())).sum::<f64>() / 200.0;
        near(&format!("{um} µm"), 1.0 - out(cos) + out(cos) * m.white(um) * all, back, 0.02);
        assert!(m.white(um) < 1.0);
    }
    // White marble at 38 °C in the usual tables: 0.95, straight out of the surface. Aslant a smooth surface holds more back.
    near("warmth it sends straight out", straight(m, 311.0), 0.95, 0.02);
    assert!(m.total_emittance(311.0, 311.0, 0.01) < straight(m, 311.0));
    assert!(m.opaque() && !m.metal && m.conducts());
    assert!(Material::all().iter().filter(|m| m.opaque() && !m.metal).count() == 1);
}
