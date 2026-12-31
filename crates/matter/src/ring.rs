//! How long a thing rings.
use crate::Material;
use serde::Deserialize;
use std::sync::OnceLock;

/// Share of the energy in a vibration that turns into heat while it moves on by one radian. It depends on how the piece was
/// made and treated: two coins of the same silver can differ by five times.
#[derive(Debug, Deserialize)]
pub struct Loss {
    of: String,
    pub loss: f64,
    /// Nothing where it is only assumed.
    #[serde(default)]
    pub sources: Vec<String>,
}

impl Material {
    pub fn ringing(&self) -> Option<&'static Loss> {
        static ALL: OnceLock<Vec<Loss>> = OnceLock::new();
        ALL.get_or_init(|| serde_json::from_str(include_str!("../data/ring.json")).expect("ring.json"))
            .iter()
            .find(|l| l.of == self.id)
    }
}
