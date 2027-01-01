//! Something dissolved in water that swallows light, and so gives it a colour.
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
pub struct Dye {
    pub id: String,
    /// g/mol
    pub mass: f64,
    /// By how many grams a gram of it makes the water heavier in which it is dissolved, without making it more.
    pub heavier: f64,
    /// Nanometres, and L/(mol cm): powers of ten that one mole in a litre swallows on a centimetre.
    absorbs: Vec<[f64; 2]>,
    pub sources: Vec<String>,
}
impl Dye {
    /// Methylene blue. A few milligrams colour a litre.
    pub fn blue() -> &'static Dye {
        static BLUE: OnceLock<Dye> = OnceLock::new();
        BLUE.get_or_init(|| serde_json::from_str(include_str!("../data/dye.json")).expect("dye.json"))
    }
    /// How fast light of this wavelength fades, per metre, where a litre holds one milligram of it.
    pub fn fades(&self, um: f64) -> f64 {
        let (nm, t) = (1e3 * um, &self.absorbs);
        if nm < t[0][0] || nm > t[t.len() - 1][0] {
            return 0.0;
        }
        let i = t.partition_point(|r| r[0] <= nm).clamp(1, t.len() - 1);
        let (a, b) = (t[i - 1], t[i]);
        let per_mole = a[1] + (b[1] - a[1]) * (nm - a[0]) / (b[0] - a[0]);
        100.0 * std::f64::consts::LN_10 * per_mole * 1e-3 / self.mass
    }
}
