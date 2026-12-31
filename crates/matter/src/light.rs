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
