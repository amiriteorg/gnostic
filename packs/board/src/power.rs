//! Numbers for the circuit and heat models, worked out from the drawn geometry. Formulas that stand in for a field
//! solution are named, so that nobody takes them for one.
use crate::{
    copper::PLATING,
    kicad::Board,
    package::Package,
    shape::{Shape, apart},
    sheet::{COPPER_OHM_M, Drop, resistance},
};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const MU0: f64 = 1.25663706127e-6;
const EPS0: f64 = 8.8541878188e-12;
const MM: f64 = 1e-3;

/// Grid step near the vias when nothing else is asked for. Half of it changes the resistance by 0.1%.
pub const GRID: f64 = 1e-4;

/// What the board file calls the small capacitors beside the memory.
pub const NEAR: &str = "1uF-0603";

/// A capacitor part: its value, its own resistance and inductance.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reservoir {
    pub farads: f64,
    pub ohms: f64,
    pub henries: f64,
}
/// The supply network between the connector and the memory, as a ladder.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Path {
    /// Both directions together, at 300 K.
    pub ohms: f64,
    pub henries: f64,
    pub plane_f: f64,
    pub bulk: Reservoir,
    pub near: Reservoir,
    pub package_ohms: f64,
    pub package_henries: f64,
}
/// Two barrels carrying opposite currents over `length` (thin parallel wires).
fn pair(length: f64, apart: f64, radius: f64) -> f64 {
    MU0 / PI * length * (apart / radius).ln()
}
impl Path {
    pub fn of(b: &Board, p: &Package, fine: f64) -> Result<(Self, [Drop; 2]), String> {
        let one = |net| move || resistance(b, net, "J1", "U1", fine);
        let drops = std::thread::scope(|s| {
            let both = [s.spawn(one("VDD")), s.spawn(one("GND"))];
            both.map(|t| t.join().unwrap_or_else(|_| Err("the solver panicked".into())))
        });
        let [a, z] = drops;
        let drops = [a?, z?];
        let supply = b.copper.iter().find(|c| c.net == "VDD" && matches!(c.shape, Shape::Area(_)));
        let supply = supply.ok_or("there is no supply plane")?;
        let below = |k: &str| b.layer(k);
        // Return planes above and below the supply plane share the current in inverse proportion to their distance.
        let (up, down) = (below("dielectric 2"), below("dielectric 3"));
        let height = up.thickness * down.thickness / (up.thickness + down.thickness);
        let squares = drops[0].planes * below(&supply.layer).thickness / COPPER_OHM_M;
        let per = |l: &crate::kicad::Layer| EPS0 * l.permittivity * supply.shape.area() / l.thickness;
        let depth = -below(&supply.layer).top;
        let part = |r: &str, farads, ohms, henries| -> Result<Reservoir, String> {
            let ends: Vec<_> = b
                .barrels
                .iter()
                .filter(|v| {
                    b.on("F.Cu").any(|c| {
                        matches!(c.shape, Shape::Track { b, .. } if apart(b, v.hole.at) < 1e-6)
                            && b.on("F.Cu")
                                .any(|p| p.id.starts_with(&format!("{r}.")) && p.shape.touches(&c.shape))
                    })
                })
                .collect();
            let [x, y] = ends[..] else { return Err(format!("{r} has {} vias, not two", ends.len())) };
            let loops = pair(depth, apart(x.hole.at, y.hole.at), x.hole.diameter / 2.0 + PLATING);
            Ok(Reservoir { farads, ohms, henries: henries + loops })
        };
        // Data-sheet-like values for the two parts themselves. They are assumptions, not measurements.
        let bulk = part("C2", 10e-6, 5e-3, 0.9e-9)?;
        // The small parts around the memory are alike, and work side by side.
        let mut near = Reservoir { farads: 0.0, ohms: 0.0, henries: 0.0 };
        for r in b.parts.iter().filter(|r| r.value == NEAR) {
            let one = part(&r.reference, 1e-6, 10e-3, 0.5e-9)?;
            near.farads += one.farads;
            near.ohms += 1.0 / one.ohms;
            near.henries += 1.0 / one.henries;
        }
        (near.ohms, near.henries) = (1.0 / near.ohms, 1.0 / near.henries);
        let pairs = p.balls.iter().filter(|c| c.net == "VDD").count() as f64;
        let pitch = p.pitch() * MM;
        let radius = b.barrels.iter().map(|v| v.hole.diameter).fold(f64::MAX, f64::min) / 2.0 + PLATING;
        let under = pair(depth, pitch, radius) / pairs;
        let trace = |net: &str| {
            let one = |x: &crate::package::Contact| {
                let (width, long) = p.route(&x.id).map_or((f64::NAN, 1.0), |r| (r.width, r.length()));
                width * p.traces.thickness * MM / (COPPER_OHM_M * long)
            };
            1.0 / p.balls.iter().filter(|x| x.net == net).map(one).sum::<f64>()
        };
        let width = p.visited().map_or(Err("no supply ball".into()), |c| p.route(&c.id))?.width;
        let rise = (p.ball.height + p.substrate.thickness + p.bump.height) * MM;
        Ok((
            Self {
                ohms: drops[0].ohms + drops[1].ohms,
                henries: MU0 * height * squares + under,
                plane_f: per(up) + per(down),
                bulk,
                near,
                package_ohms: trace("VDD") + trace("GND"),
                package_henries: pair(rise, pitch, 0.5 * p.ball.pad_diameter * MM) / pairs
                    + pair(0.4 * MM, 2.0 * p.substrate.thickness * MM, 0.5 * width * MM) / pairs,
            },
            drops,
        ))
    }
    /// Smallest eigenvalue of the real part of the two-port admittance over a frequency sweep, in siemens.
    /// A network that never gives out more energy than it took has none below zero.
    pub fn least_loss(&self) -> f64 {
        let mut least = f64::MAX;
        for k in 0..=400 {
            let w = 2.0 * PI * 10f64.powf(3.0 + 7.0 * k as f64 / 400.0);
            let real = |r: f64, x: f64| r / (r * r + x * x);
            let branch = |c: &Reservoir| real(c.ohms, w * c.henries - 1.0 / (w * c.farads));
            let (a, b, s) = (branch(&self.bulk), branch(&self.near), real(self.ohms, w * self.henries));
            let (p, q) = (a + s, b + s);
            least = least.min(0.5 * (p + q) - (0.25 * (p - q).powi(2) + s * s).sqrt());
        }
        least
    }
}
