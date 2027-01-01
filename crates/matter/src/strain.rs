//! What stress does to clear things, and what heat does to their size.
use crate::{Material, hold};
use serde::Deserialize;
use std::sync::OnceLock;

/// Light that swings along the pull goes through at another speed than light that swings across it. The difference grows with
/// the stress, and how much of it there is for each pascal was measured.
#[derive(Debug, Deserialize)]
pub struct Strained {
    of: String,
    /// Share by which it gets longer for each kelvin.
    pub grows: f64,
    /// Kelvin from which on it flows before it bears anything for long.
    pub soft: f64,
    /// Pa of pull that it bears.
    pub breaks: f64,
    /// Micrometres, and how much slower light gets that swings along the push, in parts of its speed in empty space for each
    /// TPa.
    turns: Vec<[f64; 2]>,
    pub sources: Vec<String>,
}
impl Strained {
    /// For each Pa, at a wavelength in micrometres.
    pub fn turns(&self, um: f64) -> f64 {
        1e-12 * hold(&self.turns, um)
    }
}

impl Material {
    /// Known for what is clear and the same in all directions. Crystals have a number for each direction.
    pub fn strained(&self) -> Option<&'static Strained> {
        static ALL: OnceLock<Vec<Strained>> = OnceLock::new();
        ALL.get_or_init(|| serde_json::from_str(include_str!("../data/strain.json")).expect("strain.json"))
            .iter()
            .find(|s| s.of == self.id)
    }
}
