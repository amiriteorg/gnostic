//! Display colour. Everything here is a choice about the screen, never a measurement.

/// Screen colour for one vacuum wavelength: linear sRGB, brightest channel 1.
///
/// CIE 1931 2° colour matching through the multi-lobe fit of Wyman, Sloan and Shirley (2013). A single
/// wavelength lies outside sRGB, so white is added until no channel is negative. Relative brightness between
/// wavelengths is not represented.
pub fn spectral_rgb(wavelength: f64) -> [f64; 3] {
    let nm = wavelength * 1e9;
    let lobe = |mean: f64, below: f64, above: f64| {
        let t = (nm - mean) * if nm < mean { below } else { above };
        libm::exp(-0.5 * t * t)
    };
    let x = 0.362 * lobe(442.0, 0.0624, 0.0374) + 1.056 * lobe(599.8, 0.0264, 0.0323)
        - 0.065 * lobe(501.1, 0.0490, 0.0382);
    let y = 0.821 * lobe(568.8, 0.0213, 0.0247) + 0.286 * lobe(530.9, 0.0613, 0.0322);
    let z = 1.217 * lobe(437.0, 0.0845, 0.0278) + 0.681 * lobe(459.0, 0.0385, 0.0725);
    let rgb = [
        3.2406 * x - 1.5372 * y - 0.4986 * z,
        -0.9689 * x + 1.8758 * y + 0.0415 * z,
        0.0557 * x - 0.2040 * y + 1.0570 * z,
    ];
    let low = rgb.iter().fold(0.0f64, |a, b| a.min(*b));
    let high = rgb.iter().fold(f64::MIN_POSITIVE, |a, b| a.max(b - low));
    rgb.map(|c| (c - low) / high)
}

/// A computed quantity drawn as colour: what it is, its unit, its range and the ramp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldMap {
    pub quantity: &'static str,
    pub unit: &'static str,
    pub range: [f64; 2],
}

pub const STOPS: usize = 9;

impl FieldMap {
    /// Ramp in linear sRGB from near-black through plum and rose to near-white, with evenly rising lightness.
    /// No single wavelength of light is purple or pink, so the ramp cannot be read as the colour of the light.
    pub fn stops() -> [[f64; 3]; STOPS] {
        std::array::from_fn(|i| {
            let t = i as f64 / (STOPS - 1) as f64;
            let (l, c) = (0.17 + 0.79 * t, 0.62 * t * (1.0 - t));
            let hue = (305.0 + 60.0 * t).to_radians();
            oklab(l, c * libm::cos(hue), c * libm::sin(hue))
        })
    }
    pub fn colour(&self, value: f64) -> [f64; 3] {
        let t =
            ((value - self.range[0]) / (self.range[1] - self.range[0])).clamp(0.0, 1.0) * (STOPS - 1) as f64;
        let (i, stops) = ((t as usize).min(STOPS - 2), Self::stops());
        std::array::from_fn(|c| stops[i][c] + (stops[i + 1][c] - stops[i][c]) * (t - i as f64))
    }
}

/// OKLab to linear sRGB, clipped to the gamut.
fn oklab(l: f64, a: f64, b: f64) -> [f64; 3] {
    let cube = |v: f64| v * v * v;
    let (l, m, s) = (
        cube(l + 0.396_337_777_4 * a + 0.215_803_757_3 * b),
        cube(l - 0.105_561_345_8 * a - 0.063_854_172_8 * b),
        cube(l - 0.089_484_177_5 * a - 1.291_485_548_0 * b),
    );
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_700_9 * s,
    ]
    .map(|v| v.clamp(0.0, 1.0))
}

/// Linear light to an 8-bit sRGB pixel.
pub fn srgb8(rgb: [f64; 3]) -> [u8; 3] {
    rgb.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let e = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * libm::pow(v, 1.0 / 2.4) - 0.055 };
        (e * 255.0).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectral_colours_are_in_gamut_and_in_order() {
        for nm in (400..=700).step_by(10) {
            let c = spectral_rgb(nm as f64 * 1e-9);
            assert!(c.iter().all(|v| (0.0..=1.0).contains(v)) && c.contains(&1.0), "{nm} nm gives {c:?}");
        }
        assert_eq!(
            [450e-9, 550e-9, 650e-9].map(|w| spectral_rgb(w).iter().position(|v| *v == 1.0)),
            [Some(2), Some(1), Some(0)]
        );
    }
    #[test]
    fn field_ramp_rises_steadily() {
        let luminance: Vec<f64> =
            FieldMap::stops().iter().map(|c| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).collect();
        assert!(luminance.windows(2).all(|w| w[1] > w[0]), "{luminance:?}");
    }
}
