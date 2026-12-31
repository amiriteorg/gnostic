//! What air does to a metal: a film of oxide that grows with time and heat. While it is thinner than a wave of light, light
//! thrown back by its top and by the metal below meets out of step, and that gives hot iron its straw, purple and blue.
use crate::{Index, Material};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
pub struct Oxide {
    on: String,
    /// What it is made of, and which share of its volume.
    of: Vec<(String, f64)>,
    /// Nanometres that a bare surface gets within moments, even in a cold room.
    pub first: f64,
    /// K, seconds until it is 100 nm thick, and the power of its thickness that the time goes by: 2 where what feeds it has to
    /// wander through it, more where it is thin and cool.
    law: Vec<[f64; 3]>,
    pub sources: Vec<String>,
    #[serde(skip)]
    matter: OnceLock<Material>,
}
/// Nanometres to which the times in the law belong.
const DEEP: f64 = 100.0;

impl Material {
    /// The film that grows on it in air, if that was measured.
    pub fn oxide(&self) -> Option<&'static Oxide> {
        static ALL: OnceLock<Vec<Oxide>> = OnceLock::new();
        ALL.get_or_init(|| serde_json::from_str(include_str!("../data/oxide.json")).expect("oxide.json"))
            .iter()
            .find(|o| o.on == self.id)
    }
}
impl Oxide {
    /// The film as something of its own: the mean of what it is made of.
    pub fn matter(&self) -> &Material {
        self.matter.get_or_init(|| {
            let parts: Vec<(&Material, f64)> =
                self.of.iter().map(|(m, s)| (Material::find(m).expect("a known oxide"), *s)).collect();
            let nk = parts[0].0.wavelengths().map(|um| {
                let all = parts.iter().map(|(m, s)| (m.index(um, 300.0), s));
                let i = all
                    .fold(Index { n: 0.0, k: 0.0 }, |a, (i, s)| Index { n: a.n + s * i.n, k: a.k + s * i.k });
                [um, i.n, i.k]
            });
            Material::film(&format!("{} oxide", self.on), nk.collect())
        })
    }
    /// The logarithm of the seconds until 100 nm at this temperature, and the power.
    pub fn pace(&self, kelvin: f64) -> [f64; 2] {
        let t = &self.law;
        let i = t.partition_point(|r| r[0] <= kelvin).clamp(1, t.len() - 1);
        let (a, b) = (t[i - 1], t[i]);
        // Straight over one over the temperature, as everything that has to jump out of its place.
        let f = (1.0 / kelvin - 1.0 / a[0]) / (1.0 / b[0] - 1.0 / a[0]);
        [a[1].ln() + (b[1] / a[1]).ln() * f, (a[2] + (b[2] - a[2]) * f).min(4.0)]
    }
    /// Seconds until a bare surface has so many nanometres.
    pub fn until(&self, nm: f64, kelvin: f64) -> f64 {
        let [wait, power] = self.pace(kelvin);
        wait.exp() * (nm / DEEP).powf(power)
    }
    /// How thick a film becomes that has been so thick, after some time at one temperature. What came before does not matter
    /// besides: a film that grew cold goes on when hot as if it had always been hot.
    pub fn grown(&self, nm: f64, kelvin: f64, seconds: f64) -> f64 {
        let [wait, power] = self.pace(kelvin);
        let more = seconds * (-wait).exp() * (nm / DEEP).powf(-power);
        nm * (more.ln_1p() / power).exp()
    }
}
