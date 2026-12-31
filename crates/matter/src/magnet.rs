//! What is a magnet, and what becomes one next to it.
use crate::{Material, ROOM};
use serde::Deserialize;
use std::sync::OnceLock;

/// Of empty space, in T m/A.
pub const MU: f64 = 1.256_637_062_12e-6;

/// Magnetised once and for all, as long as it stays cool.
#[derive(Debug, Deserialize)]
pub struct Hard {
    of: String,
    /// Tesla at room temperature, and the share of it that goes with every kelvin and comes back in the cold.
    remanence: f64,
    loses: f64,
    /// A/m against its own direction that it withstands at room temperature, and the share of it that goes with every kelvin.
    holds: f64,
    yields: f64,
    pub curie: f64,
    pub sources: Vec<String>,
}
/// Follows the field around it, up to a limit.
#[derive(Debug, Deserialize)]
pub struct Soft {
    of: String,
    /// A m²/kg at room temperature when all of it points one way.
    moment: f64,
    /// Kuz'min's two numbers for how that falls with heat.
    shape: [f64; 2],
    pub curie: f64,
    /// How many times stronger than the field inside it gets magnetised, before the limit.
    pub eases: f64,
    pub sources: Vec<String>,
}
#[derive(Deserialize)]
struct Magnets {
    hard: Vec<Hard>,
    soft: Vec<Soft>,
}
fn all() -> &'static Magnets {
    static ALL: OnceLock<Magnets> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../data/magnet.json")).expect("magnet.json"))
}

/// As far as the maker measured, in kelvins.
const FAR: f64 = 393.15;
impl Hard {
    /// Tesla that are left at this temperature, if nothing worked against them.
    pub fn remanence(&self, kelvin: f64) -> f64 {
        // Straight as far as it was measured; from there to nothing at the Curie temperature as the others go.
        let line = |t: f64| self.remanence * (1.0 - self.loses * (t - ROOM));
        if kelvin <= FAR {
            return line(kelvin);
        }
        line(FAR) * ((self.curie - kelvin).max(0.0) / (self.curie - FAR)).cbrt()
    }
    /// A/m against its direction from which on it loses strength for good.
    pub fn holds(&self, kelvin: f64) -> f64 {
        // Again straight as far as it was measured. From there it bends, without a kink, to nothing at the Curie temperature.
        let line = |t: f64| self.holds * (1.0 - self.yields * (t - ROOM));
        if kelvin <= FAR {
            return line(kelvin);
        }
        let left = self.curie - FAR;
        let bend = self.holds * self.yields * left / line(FAR);
        line(FAR) * ((self.curie - kelvin).max(0.0) / left).powf(bend)
    }
}
impl Soft {
    /// A/m when all of it points one way.
    pub fn most(&self, density: f64, kelvin: f64) -> f64 {
        let [s, p] = self.shape;
        let share = |t: f64| {
            let t = (t / self.curie).min(1.0);
            (1.0 - s * t.powf(1.5) - (1.0 - s) * t.powf(p)).max(0.0).cbrt()
        };
        self.moment * density * share(kelvin) / share(ROOM)
    }
}
impl Material {
    pub fn hard(&self) -> Option<&'static Hard> {
        all().hard.iter().find(|m| m.of == self.id)
    }
    pub fn soft(&self) -> Option<&'static Soft> {
        all().soft.iter().find(|m| m.of == self.id)
    }
    /// The papers that this comes from.
    pub fn magnetism(&self) -> &'static [String] {
        self.hard().map(|h| &h.sources[..]).or(self.soft().map(|s| &s.sources[..])).unwrap_or_default()
    }
}
