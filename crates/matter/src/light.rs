//! Light itself: what a hot body sends out, and what an eye makes of a spectrum.
use serde::Deserialize;
use std::sync::OnceLock;

pub const PLANCK: f64 = 6.626_070_15e-34;
pub const LIGHT: f64 = 299_792_458.0;
pub const BOLTZMANN: f64 = 1.380_649e-23;
/// W/m²/K⁴.
pub const STEFAN: f64 = 5.670_374_419e-8;
/// Lumens in a watt at 555 nm.
pub const LUMENS: f64 = 683.0;

/// Wavelengths in nanometres between which the light that comes straight from the sun carries an equal part of its energy each:
/// worked out from the spectrum of ASTM G173-03, direct and circumsolar, at the ground under one and a half atmospheres.
pub const SUNSHINE: [f64; 129] = [
    300.0, 347.0, 366.8, 381.4, 396.2, 405.2, 413.1, 420.6, 427.8, 435.7, 442.2, 448.2, 453.8, 459.2, 464.5,
    470.0, 475.2, 480.4, 485.6, 491.1, 496.3, 501.6, 506.8, 512.0, 517.3, 522.8, 528.1, 533.2, 538.3, 543.6,
    548.7, 553.9, 559.1, 564.3, 569.6, 574.8, 580.1, 585.3, 590.7, 596.1, 601.4, 606.7, 612.0, 617.4, 622.7,
    628.3, 633.8, 639.2, 644.6, 650.1, 655.7, 661.5, 667.1, 672.5, 678.1, 683.6, 690.0, 696.2, 702.2, 708.2,
    714.1, 721.1, 728.1, 734.8, 741.2, 747.4, 753.7, 761.5, 770.7, 777.3, 783.8, 790.6, 797.5, 804.6, 811.7,
    820.2, 828.5, 836.6, 844.1, 851.8, 859.8, 867.7, 875.6, 883.7, 891.8, 902.0, 912.7, 923.6, 941.3, 962.3,
    975.1, 986.4, 996.5, 1006.7, 1017.1, 1027.9, 1038.8, 1050.0, 1061.6, 1073.7, 1086.1, 1099.7, 1121.0,
    1160.2, 1177.9, 1194.9, 1212.0, 1228.3, 1244.2, 1260.6, 1279.2, 1297.2, 1318.7, 1455.5, 1508.7, 1536.3,
    1563.1, 1592.5, 1623.0, 1654.8, 1688.7, 1725.8, 1771.6, 2035.1, 2122.8, 2209.5, 2313.7, 3115.7, 4000.0,
];
/// Watts that come with one lumen of that light.
pub const WATTS: f64 = 900.14 / 97_139.0;

/// Radiance of a black body, W/m²/sr per metre of wavelength.
pub fn planck(metres: f64, kelvin: f64) -> f64 {
    let x = PLANCK * LIGHT / (metres * BOLTZMANN * kelvin);
    2.0 * PLANCK * LIGHT * LIGHT / (metres.powi(5) * x.exp_m1())
}

#[derive(Deserialize)]
struct Eye {
    rows: Vec<[f64; 5]>,
}
fn eye() -> &'static [[f64; 5]] {
    static EYE: OnceLock<Eye> = OnceLock::new();
    &EYE.get_or_init(|| serde_json::from_str(include_str!("../data/light.json")).expect("light.json")).rows
}
fn row(nm: f64) -> Option<[f64; 5]> {
    let t = eye();
    let at = (nm - t[0][0]) / 5.0;
    if at < 0.0 || at > (t.len() - 1) as f64 {
        return None;
    }
    let i = (at as usize).min(t.len() - 2);
    let f = at - i as f64;
    Some(std::array::from_fn(|k| t[i][k] * (1.0 - f) + t[i + 1][k] * f))
}
/// The three responses of the standard observer of 1931.
pub fn observer(nm: f64) -> [f64; 3] {
    row(nm).map_or([0.0; 3], |r| [r[1], r[2], r[3]])
}
/// Daylight of a clear sky with sun, 100 at 560 nm.
pub fn daylight(nm: f64) -> f64 {
    row(nm).map_or(0.0, |r| r[4])
}
/// Colour of a spectral radiance in W/m²/sr/m: X, Y, Z, with Y in candela per square metre.
pub fn colour(radiance: impl Fn(f64) -> f64) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for r in eye() {
        let l = radiance(r[0] * 1e-9) * 5e-9 * LUMENS;
        for k in 0..3 {
            sum[k] += l * r[k + 1];
        }
    }
    sum
}
/// Linear light of a screen with the primaries of sRGB. Colours outside its range come out negative.
pub fn screen([x, y, z]: [f64; 3]) -> [f64; 3] {
    [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ]
}
