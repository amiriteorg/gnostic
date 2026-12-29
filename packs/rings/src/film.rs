//! The closed-form optics and geometry, in SI units and f64. Everything on screen is checked against this.
use gnostic_observe::{
    Patch,
    footprint::{cos_turns, sin_turns},
};
use std::ops::RangeInclusive;

/// Terms of the cosine series that are kept. `Film::tail` bounds the rest.
pub const HARMONICS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Film {
    pub wavelength: f64,
    pub n_gap: f64,
    pub n_glass: f64,
    pub sphere: f64,
    pub clear: f64,
    pub lift: f64,
}

impl Film {
    /// Distance from the plate up to the lens at radial distance `r`.
    pub fn gap(&self, r: f64) -> f64 {
        self.lift + r * r / (self.sphere + (self.sphere * self.sphere - r * r).sqrt())
    }
    /// Half waves that fit in a gap: whole at a dark ring, half-odd at a bright one.
    pub fn order(&self, gap: f64) -> f64 {
        2.0 * self.n_gap * gap / self.wavelength
    }
    /// Amplitude reflected at one glass-to-gap surface.
    pub fn interface(&self) -> f64 {
        (self.n_glass - self.n_gap) / (self.n_glass + self.n_gap)
    }
    pub fn reflected_by(&self, gap: f64) -> f64 {
        let rho = self.interface().powi(2);
        let finesse = 4.0 * rho / (1.0 - rho).powi(2);
        // delta/2 = 2 pi n h / lambda, which is half the order in turns.
        let s = finesse * sin_turns(0.5 * self.order(gap)).powi(2);
        s / (1.0 + s)
    }
    /// Reflected fraction at a point, before any aperture, exposure or display step.
    pub fn reflected(&self, r: f64) -> f64 {
        self.reflected_by(self.gap(r))
    }
    pub fn brightest(&self) -> f64 {
        self.reflected_by(0.25 * self.wavelength / self.n_gap)
    }
    /// Reflected fraction averaged over a square of side `width` centred on (x, y).
    ///
    /// The transmitted fraction is (1-ρ)/(1+ρ) · (1 + 2 Σ ρ^k cos kδ), so each term is averaged in closed form.
    pub fn reflected_over(&self, x: f64, y: f64, width: f64) -> f64 {
        let patch = self.patch(x, y, width);
        1.0 - self.passed_on_average() * (1.0 + 2.0 * self.series(|k| patch.mean_cos(k)))
    }
    /// Bound on the error of `reflected_over`, worst case over the aperture.
    pub fn over_error(&self, width: f64) -> f64 {
        let patch = self.patch(self.clear, 0.0, width);
        1e-10 + self.tail() + 2.0 * self.series(|k| patch.neglected(k))
    }
    fn passed_on_average(&self) -> f64 {
        let rho = self.interface().powi(2);
        (1.0 - rho) / (1.0 + rho)
    }
    fn series(&self, term: impl Fn(u32) -> f64) -> f64 {
        let rho = self.interface().powi(2);
        (1..=HARMONICS).map(|k| rho.powi(k as i32) * term(k)).sum()
    }
    /// Interference order across a square pixel, in turns.
    fn patch(&self, x: f64, y: f64, width: f64) -> Patch {
        let r2 = x * x + y * y;
        let root = (self.sphere * self.sphere - r2).sqrt();
        let turns = 2.0 * self.n_gap / self.wavelength;
        Patch {
            turns: self.order(self.gap(r2.sqrt())),
            slope: [x, y].map(|c| turns * width * c / root),
            bend: [0.5 * turns * width * width / root; 2],
        }
    }
    /// Bound on the series terms left out.
    pub fn tail(&self) -> f64 {
        let rho = self.interface().powi(2);
        2.0 * rho.powi(HARMONICS as i32 + 1) / (1.0 + rho)
    }
    /// Radius where exactly `order` half waves fit in the gap. `None` if the gap never takes that value.
    pub fn dark_radius(&self, order: u32) -> Option<f64> {
        let sag = 0.5 * order as f64 * self.wavelength / self.n_gap - self.lift;
        let r = (sag * (2.0 * self.sphere - sag)).sqrt();
        (sag >= 0.0 && r <= self.clear).then_some(r)
    }
    pub fn dark_orders(&self) -> RangeInclusive<u32> {
        let first = self.order(self.lift).ceil() as u32;
        first..=self.order(self.gap(self.clear)).floor() as u32
    }
    /// The dark order whose ring lies closest to `r`.
    pub fn nearest_dark(&self, r: f64) -> Option<(u32, f64)> {
        let m = self.order(self.gap(r)).floor() as u32;
        [m, m + 1]
            .into_iter()
            .filter_map(|m| Some((m, self.dark_radius(m)?)))
            .min_by(|a, b| (a.1 - r).abs().total_cmp(&(b.1 - r).abs()))
    }
    /// Squared electric field amplitude at height `z` above the plate, relative to the light coming down.
    pub fn intensity(&self, r: f64, z: f64) -> f64 {
        let (gap, a) = (self.gap(r), self.interface());
        let passed = 1.0 - self.reflected_by(gap);
        let ratio2 = (self.n_glass / self.n_gap).powi(2);
        if z <= 0.0 {
            passed
        } else if z <= gap {
            passed * 0.5 * (1.0 + ratio2 + (1.0 - ratio2) * cos_turns(self.order(z)))
        } else {
            // Reflected amplitude at the lens surface, a (1 - e) / (1 - a² e) with e = exp(i delta).
            let (c, s) = (cos_turns(self.order(gap)), sin_turns(self.order(gap)));
            let (nr, ni, dr, di) = (a * (1.0 - c), -a * s, 1.0 - a * a * c, -a * a * s);
            let d = dr * dr + di * di;
            let (re, im) = ((nr * dr + ni * di) / d, (ni * dr - nr * di) / d);
            let turns = 2.0 * self.n_glass * (z - gap) / self.wavelength;
            1.0 + re * re + im * im + 2.0 * (re * cos_turns(turns) - im * sin_turns(turns))
        }
    }
    /// Largest value `intensity` can take: an antinode in the gap at full transmission.
    pub fn intensity_ceiling(&self) -> f64 {
        (self.n_glass / self.n_gap).powi(2)
    }
}
