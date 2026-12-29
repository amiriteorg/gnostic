//! Averages over one square pixel of a cosine whose phase varies smoothly across it.
//!
//! A quantity that is a short cosine series in some phase can be averaged term by term, with no sampling, so
//! fringes finer than a pixel fade to their mean instead of turning into false rings.
use std::f64::consts::{PI, TAU};

/// Phase across one pixel, in turns: `turns + slope·p + bend·p²`, with each axis of `p` running from -1/2 to 1/2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub turns: f64,
    pub slope: [f64; 2],
    pub bend: [f64; 2],
}

/// cos(2 pi t), with whole turns removed first. Removing them is exact in floating point.
pub fn cos_turns(t: f64) -> f64 {
    libm::cos(TAU * (t - t.round()))
}
pub fn sin_turns(t: f64) -> f64 {
    libm::sin(TAU * (t - t.round()))
}

impl Patch {
    pub fn point(turns: f64) -> Self {
        Self { turns, slope: [0.0; 2], bend: [0.0; 2] }
    }
    /// Bound on what `mean_cos` leaves out: the second-order term in the bend.
    pub fn neglected(&self, k: u32) -> f64 {
        (TAU * k as f64 * (self.bend[0].abs() + self.bend[1].abs())).powi(2) / 160.0
    }
    /// Mean of cos(2 pi k phase) over the pixel, to first order in the bend.
    pub fn mean_cos(&self, k: u32) -> f64 {
        let k = k as f64;
        let [(ar, ai), (br, bi)] = [0, 1].map(|i| axis(k * self.slope[i], k * self.bend[i]));
        let (re, im) = (ar * br - ai * bi, ar * bi + ai * br);
        re * cos_turns(k * self.turns) - im * sin_turns(k * self.turns)
    }
}

/// Mean of exp(2 pi i (g x + c x²)) for x in [-1/2, 1/2].
fn axis(g: f64, c: f64) -> (f64, f64) {
    let half = PI * g;
    let q = half * half;
    // Mean of cos(2 pi g x) and of x² cos(2 pi g x); the closed forms cancel badly near zero.
    let (flat, second) = if half.abs() < 0.3 {
        (
            1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0)),
            1.0 / 12.0 - q / 40.0 + q * q / 672.0 - q * q * q / 25_920.0,
        )
    } else {
        let (s, co) = (sin_turns(0.5 * g), cos_turns(0.5 * g));
        (s / half, s / (4.0 * half) + co / (2.0 * q) - s / (2.0 * q * half))
    };
    (flat, TAU * c * second)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_sampling(p: &Patch, k: f64, n: usize) -> f64 {
        let at = |i: usize| (i as f64 + 0.5) / n as f64 - 0.5;
        let phase = |x: f64, y: f64| {
            p.turns + p.slope[0] * x + p.slope[1] * y + p.bend[0] * x * x + p.bend[1] * y * y
        };
        (0..n * n).map(|i| (TAU * k * phase(at(i % n), at(i / n))).cos()).sum::<f64>() / (n * n) as f64
    }
    #[test]
    fn closed_average_matches_dense_sampling() {
        for slope in [[0.0, 0.0], [0.05, -0.2], [0.0955, 0.0954], [0.7, 1.9], [-3.3, 0.01]] {
            let p = Patch { turns: 0.31, slope, bend: [0.002, 0.003] };
            for k in 1..4 {
                let (a, b) = (p.mean_cos(k), by_sampling(&p, k as f64, 600));
                assert!((a - b).abs() < p.neglected(k) + 2e-6, "{slope:?} harmonic {k}: {a} against {b}");
            }
        }
    }
    #[test]
    fn a_whole_fringe_per_pixel_averages_to_nothing() {
        let p = Patch { turns: 0.2, slope: [1.0, 0.0], bend: [0.0; 2] };
        assert!(p.mean_cos(1).abs() < 1e-15);
    }
}
