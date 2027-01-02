//! What things are made of: measured properties with their sources, and what follows from them.
//!
//! A material stores only what somebody measured: refractive index and absorption from ultraviolet to far infrared, heat
//! content, heat conduction, electrical resistance, density, X-ray attenuation, stiffness and hardness. Colour, gloss, glow,
//! how well it radiates heat, how it looks to a heat camera and how it bounces are computed from those numbers and are never
//! entered by hand.
mod dye;
mod light;
mod magnet;
mod optics;
mod oxide;
mod ring;
mod strain;
mod table;

pub use dye::*;
pub use light::*;
pub use magnet::*;
pub use optics::*;
pub use oxide::*;
pub use ring::*;
pub use strain::*;
pub use table::*;

use serde::Deserialize;
use std::sync::OnceLock;

/// Pressure of the air in Pa.
pub const ATMOSPHERE: f64 = 101_325.0;
/// Kelvin of a room, where most of the optical constants were measured.
pub const ROOM: f64 = 293.15;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Sources {
    #[serde(default)]
    pub optics: Vec<String>,
    #[serde(default)]
    pub heat: Vec<String>,
    #[serde(default)]
    pub conductivity: Vec<String>,
    #[serde(default)]
    pub resistivity: Vec<String>,
    #[serde(default)]
    pub xray: Vec<String>,
    #[serde(default)]
    pub stiffness: Vec<String>,
    #[serde(default)]
    pub melt: Vec<String>,
    #[serde(default)]
    pub density: Vec<String>,
}

/// How a liquid moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Liquid {
    /// kg/m³.
    pub density: f64,
    /// N/m between it and a gas.
    pub tension: f64,
    /// Pa s.
    pub viscosity: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Material {
    pub id: String,
    pub name: String,
    pub formula: String,
    /// kg/m³ at room temperature.
    pub density: f64,
    pub metal: bool,
    /// Wavelength in micrometres, refractive index, extinction coefficient.
    nk: Vec<[f64; 3]>,
    /// Wavelength in micrometres, and how much of the light that gets into a white stone comes back to its surface from below.
    #[serde(default)]
    white: Vec<[f64; 2]>,
    /// Plasma frequency and damping of the free electrons at room temperature, both per second.
    drude: Option<[f64; 2]>,
    /// K, J/kg above room temperature. A temperature that comes twice is a change of phase.
    enthalpy: Option<Vec<[f64; 2]>>,
    /// Name, from K, to K.
    #[serde(default)]
    pub phases: Vec<(String, f64, f64)>,
    /// K, Pa of the saturated vapour, kg/m²/s that leave a clean surface in a vacuum, J/kg that they take along.
    vapour: Option<Vec<[f64; 4]>>,
    conductivity: Option<Vec<[f64; 2]>>,
    resistivity: Option<Vec<[f64; 2]>>,
    /// keV, m²/kg.
    #[serde(default)]
    xray: Vec<[f64; 2]>,
    /// Young's modulus in GPa, Poisson's ratio, hardness in GPa when worked and when annealed.
    stiff: Option<[f64; 4]>,
    /// Share of its stiffness that it loses on the way to its melting point.
    #[serde(default)]
    fades: f64,
    /// How fast it gets softer on that way, before and after half of it, as powers of e.
    #[serde(default)]
    softens: [f64; 2],
    /// As a liquid: kg/m³ where it melts and what of it goes per K, N/m and what of it goes per K, mPa s and J/mol.
    #[serde(default)]
    melt: Option<[f64; 6]>,
    /// The same as a table, where a formula is not good enough: K, kg/m³, N/m, mPa s.
    #[serde(default)]
    flows: Vec<[f64; 4]>,
    /// The angles inside its liquid, in degrees, at which its surface meets what it lies on: while its edge draws back, and
    /// while it creeps on.
    #[serde(default)]
    wets: Option<[f64; 2]>,
    /// What it looks like once it has melted, if that is another material here.
    #[serde(default)]
    molten: Option<String>,
    #[serde(default)]
    pub note: String,
    pub sources: Sources,
}

impl Material {
    pub fn all() -> &'static [Material] {
        static ALL: OnceLock<Vec<Material>> = OnceLock::new();
        ALL.get_or_init(|| serde_json::from_str(include_str!("../data/matter.json")).expect("matter.json"))
    }
    /// Something that does not exist, with properties that never change: for checking a solver against a formula.
    /// `melt` is a temperature and the heat it takes there.
    pub fn ideal(density: f64, cp: f64, k: f64, melt: Option<[f64; 2]>) -> &'static Material {
        let h = |t: f64| cp * (t - ROOM);
        let mut heat = vec![[1.0, h(1.0)]];
        let mut phases = vec![("solid".to_owned(), 1.0, 10_000.0)];
        if let Some([t, l]) = melt {
            heat.extend([[t, h(t)], [t, h(t) + l], [10_000.0, h(10_000.0) + l]]);
            phases = vec![("solid".to_owned(), 1.0, t), ("liquid".to_owned(), t, 10_000.0)];
        } else {
            heat.push([10_000.0, h(10_000.0)]);
        }
        Box::leak(Box::new(Material {
            id: "ideal".into(),
            name: "Ideal".into(),
            formula: String::new(),
            density,
            metal: false,
            nk: vec![[0.25, 1.0, 1.0], [100.0, 1.0, 1.0]],
            white: vec![],
            drude: None,
            enthalpy: Some(heat),
            phases,
            vapour: None,
            conductivity: Some(vec![[1.0, k], [10_000.0, k]]),
            resistivity: None,
            xray: vec![],
            stiff: None,
            fades: 0.0,
            softens: [0.0; 2],
            melt: None,
            flows: vec![],
            wets: None,
            molten: None,
            note: String::new(),
            sources: Sources::default(),
        }))
    }
    /// The stone of the bench: Westerly granite. Heat conduction after Morgan and West, ORNL/TM-7052 (1980), measured from
    /// 370 to 533 K; heat capacity after Robertson and Hemingway, USGS Open-File Report 95-622 (1995), measured to 1000 K and
    /// kept from there on. To heat radiation it is black.
    pub fn stone() -> &'static Material {
        static STONE: OnceLock<Material> = OnceLock::new();
        STONE.get_or_init(|| {
            let cp = |t: f64| {
                let t = t.min(1000.0);
                1e3 * (2.293_54 - 1.9986e-4 * t + 2.0526e4 / (t * t) - 29.3049 / t.sqrt())
            };
            let rows = (0..=66).map(|i| 150.0 + 20.0 * i as f64);
            let mut sum = 0.0;
            let mut heat: Vec<[f64; 2]> = rows
                .clone()
                .map(|t| {
                    let row = [t, sum];
                    sum += (0..20).map(|k| cp(t + 0.5 + k as f64)).sum::<f64>();
                    row
                })
                .collect();
            let room = along(&heat, ROOM);
            heat.iter_mut().for_each(|r| r[1] -= room);
            Material {
                id: "stone".into(),
                name: "Granite".into(),
                density: 2640.0,
                enthalpy: Some(heat),
                phases: vec![("solid".into(), 1.0, 1470.0)],
                conductivity: Some(rows.map(|t| [t, 1.157 + 450.1 / t]).collect()),
                ..Self::ideal(1.0, 1.0, 1.0, None).clone()
            }
        })
    }
    /// Something that only light meets.
    pub(crate) fn film(name: &str, nk: Vec<[f64; 3]>) -> Material {
        Material {
            id: name.into(),
            name: name.into(),
            nk,
            enthalpy: None,
            conductivity: None,
            phases: vec![],
            ..Self::ideal(1.0, 1.0, 1.0, None).clone()
        }
    }
    /// By id, name or formula.
    pub fn find(word: &str) -> Option<&'static Material> {
        let w = word.to_lowercase();
        Self::all().iter().find(|m| m.id == w || m.name.to_lowercase() == w || m.formula.to_lowercase() == w)
    }
    /// Whether no light gets through it, whatever its thickness: metals, and stones that throw it back out.
    pub fn opaque(&self) -> bool {
        self.metal || !self.white.is_empty()
    }
    /// Whether its temperature can be computed: heat content and conduction are both known.
    pub fn conducts(&self) -> bool {
        self.enthalpy.is_some() && self.conductivity.is_some()
    }
    /// J/kg above room temperature. `None` without a measurement.
    pub fn enthalpy(&self, kelvin: f64) -> Option<f64> {
        self.enthalpy.as_deref().map(|t| along(t, kelvin))
    }
    /// K, and how far the change of phase has gone that is under way at this heat content, from 0 to 1.
    pub fn temperature(&self, joules: f64) -> Option<(f64, f64)> {
        self.enthalpy.as_deref().map(|t| back(t, joules))
    }
    /// J/kg/K, without the latent heats.
    pub fn heat_capacity(&self, kelvin: f64) -> Option<f64> {
        self.enthalpy.as_deref().map(|t| slope(t, kelvin))
    }
    /// W/m/K.
    pub fn conductivity(&self, kelvin: f64) -> Option<f64> {
        self.conductivity.as_deref().map(|t| hold(t, kelvin))
    }
    /// Ohm metres.
    pub fn resistivity(&self, kelvin: f64) -> Option<f64> {
        self.resistivity.as_deref().map(|t| hold(t, kelvin))
    }
    /// Heat conduction added up from absolute zero to this temperature, W/m: its differences drive the flow of heat even
    /// where conduction changes with temperature.
    pub fn conduction(&self, kelvin: f64) -> Option<f64> {
        let t = self.conductivity.as_deref()?;
        let mut sum = t[0][1] * t[0][0].min(kelvin);
        for w in t.windows(2) {
            let ([a, u], [b, v]) = (w[0], w[1]);
            if kelvin <= a || a == b {
                continue;
            }
            let e = kelvin.min(b);
            sum += (e - a) * (u + 0.5 * (v - u) * (e - a) / (b - a));
        }
        let [end, last] = t[t.len() - 1];
        Some(sum + last * (kelvin - end).max(0.0))
    }
    pub fn conductivity_table(&self) -> Option<&[[f64; 2]]> {
        self.conductivity.as_deref()
    }
    /// The heat table as it was measured, for the solver.
    pub fn heat_table(&self) -> Option<&[[f64; 2]]> {
        self.enthalpy.as_deref()
    }
    /// K where it melts, if that lies within the measured range.
    pub fn melts(&self) -> Option<f64> {
        self.phases.iter().find(|p| p.0 == "liquid").map(|p| p.1)
    }
    /// Heat content of the solid where it melts, and how much more the melt has there, J/kg.
    pub fn fusion(&self) -> Option<[f64; 2]> {
        let (t, melts) = (self.enthalpy.as_deref()?, self.melts()?);
        let i = t.windows(2).position(|w| w[0][0] == w[1][0] && (w[0][0] - melts).abs() < 1.0)?;
        Some([t[i][1], t[i + 1][1] - t[i][1]]).filter(|f| f[1] > 0.0)
    }
    /// Pressure of the saturated vapour in Pa, how much leaves a clean surface in a vacuum in kg/m²/s (Hertz, Knudsen and
    /// Langmuir), and the heat that takes in J/kg.
    pub fn vapour(&self, kelvin: f64) -> Option<[f64; 3]> {
        let t = self.vapour.as_deref()?;
        let i = t.partition_point(|r| r[0] <= kelvin).clamp(1, t.len() - 1);
        let (a, b) = (t[i - 1], t[i]);
        // Straight lines over one over the temperature, as Clausius and Clapeyron have it.
        let f = (1.0 / kelvin - 1.0 / a[0]) / (1.0 / b[0] - 1.0 / a[0]);
        let log = |k: usize| (a[k].ln() + (b[k] / a[k]).ln() * f).exp();
        Some([log(1), log(2), a[3] + (b[3] - a[3]) * f.clamp(0.0, 1.0)])
    }
    /// K where the vapour pushes back the air. Graphite does not melt before that.
    pub fn boils(&self) -> Option<f64> {
        let t = self.vapour.as_deref()?;
        let (mut lo, mut hi) = (t[0][0], t[t.len() - 1][0]);
        if self.vapour(hi)?[0] < ATMOSPHERE {
            return None;
        }
        for _ in 0..50 {
            let mid = 0.5 * (lo + hi);
            if self.vapour(mid)?[0] < ATMOSPHERE { lo = mid } else { hi = mid }
        }
        Some(lo)
    }
    /// Highest temperature with a measured heat content.
    pub fn hottest(&self) -> Option<f64> {
        self.enthalpy.as_deref().and_then(|t| t.last()).map(|r| r[0])
    }
    pub fn phase(&self, kelvin: f64) -> Option<&str> {
        self.phases.iter().rfind(|p| kelvin >= p.1).or(self.phases.first()).map(|p| p.0.as_str())
    }
    /// Young's modulus in Pa and Poisson's ratio.
    pub fn springs(&self, kelvin: f64) -> Option<[f64; 2]> {
        let [_, nu, ..] = self.stiff?;
        Some([self.stiffness(kelvin)? * (1.0 - nu * nu), nu])
    }
    /// How hard it is to dent for a moment, in Pa: Young's modulus over 1 − Poisson's ratio squared, as Hertz needs it.
    pub fn stiffness(&self, kelvin: f64) -> Option<f64> {
        let [e, nu, ..] = self.stiff?;
        let way = (kelvin - 300.0) / self.melts().unwrap_or(f64::MAX);
        Some(e * 1e9 / (1.0 - nu * nu) * (1.0 - self.fades * way).clamp(0.02, 1.2))
    }
    /// Pressure in Pa that dents it for good. Worked metal, as it comes from a lathe or a drawing die, is harder than metal
    /// that was hot enough to grow new crystals. Nothing once it melts.
    pub fn hardness(&self, kelvin: f64, worked: bool) -> Option<f64> {
        let [.., hard, soft] = self.stiff?;
        let cold = 1e9 * if worked { hard } else { soft };
        let Some(melt) = self.melts() else { return Some(cold) };
        if kelvin >= melt {
            return Some(0.0);
        }
        let [a, b] = self.softens;
        let (from, way) = (ROOM / melt, kelvin / melt);
        Some(cold * (a * (from - way.min(0.5)) - b * (way - 0.5).max(0.0)).exp())
    }
    /// K from which on it is known how much of it evaporates.
    pub fn dries(&self) -> Option<f64> {
        self.vapour.as_ref().map(|t| t[0][0])
    }
    /// kg/m³ when it is frozen. For what is a liquid in a room, `density` is that of the liquid.
    pub fn frozen(&self) -> f64 {
        let ice = Self::all().iter().find(|m| m.molten.as_deref() == Some(self.id.as_str()));
        ice.map_or(self.density, |m| m.density)
    }
    /// The angles inside its liquid at which its surface meets what it lies on, in degrees, if it wets. See `wets`.
    pub fn wets(&self) -> Option<[f64; 2]> {
        self.wets
    }
    /// The material that shows how it looks as a liquid.
    pub fn melted(&self) -> &Material {
        self.molten.as_deref().and_then(Self::find).unwrap_or(self)
    }
    /// As a liquid at this temperature; no cooler than where it freezes.
    pub fn liquid(&self, kelvin: f64) -> Option<Liquid> {
        if let [first, .., last] = self.flows.as_slice() {
            let t = kelvin.clamp(first[0], last[0]);
            let i = self.flows.partition_point(|r| r[0] <= t).clamp(1, self.flows.len() - 1);
            let (a, b) = (self.flows[i - 1], self.flows[i]);
            let f = (t - a[0]) / (b[0] - a[0]);
            return Some(Liquid {
                density: a[1] + (b[1] - a[1]) * f,
                tension: a[2] + (b[2] - a[2]) * f,
                viscosity: 1e-3 * a[3] * (b[3] / a[3]).powf(f),
            });
        }
        let ([rho, thins, tension, loses, viscosity, energy], melts) = (self.melt?, self.melts()?);
        let over = (kelvin - melts).max(0.0);
        Some(Liquid {
            density: rho - thins * over,
            tension: (tension - loses * over).max(0.05 * tension),
            viscosity: 1e-3 * viscosity * (energy / 8.314 * (1.0 / (melts + over) - 1.0 / melts)).exp(),
        })
    }
    /// K from which on worked metal grows new crystals within moments and stays soft: about half its melting point.
    pub fn anneals(&self) -> Option<f64> {
        self.melts().filter(|_| self.metal).map(|t| 0.5 * t)
    }
    /// Share of X-rays taken out per metre, for photons of this many keV.
    pub fn xray(&self, kev: f64) -> f64 {
        self.density * log_log(&self.xray, kev)
    }
}
