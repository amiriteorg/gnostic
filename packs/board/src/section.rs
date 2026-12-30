//! The cross-section of a track over its return plane: capacitance with and without the dielectric gives the line.
use crate::{
    grid::{Network, lines},
    sheet::COPPER_OHM_M,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const MU0: f64 = 1.25663706127e-6;
const EPS0: f64 = 8.8541878188e-12;
const LIGHT: f64 = 299_792_458.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub permittivity: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub ohms: f64,
    pub effective: f64,
}
impl Line {
    pub fn delay(&self, metres: f64) -> f64 {
        metres * self.effective.sqrt() / LIGHT
    }
}
/// Everything about a track that a signal on it notices, per metre.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strip {
    pub width: f64,
    pub ohms: f64,
    pub effective: f64,
    pub henries: f64,
    pub farads: f64,
    /// Resistance of the track at rest, at 300 K.
    pub rest: f64,
    /// What skin effect in track and plane adds, over the square root of the frequency. Smooth copper.
    pub skin: f64,
    /// Share of the field's energy that lies in the dielectric, which alone loses some of it.
    pub filled: f64,
}
impl Section {
    /// Farads per metre, from the energy of the field at 1 V. Half the section is solved, up to 30 heights away.
    fn capacitance(&self, permittivity: f64, cells: u32) -> Result<f64, String> {
        Ok(self.field(permittivity, cells)?.0)
    }
    /// The same, and the share of the energy below the track's lower face.
    fn field(&self, permittivity: f64, cells: u32) -> Result<(f64, f64), String> {
        let (h, w, t) = (self.height, self.width / 2.0, self.thickness);
        // The conductor's own size sets the finest cell, or a thin line high above its plane would be resolved badly.
        let (fine, far) = (h.min(2.0 * w) / cells as f64, 30.0 * h);
        // Finest at the conductor's edges, where the field is strongest.
        let x = lines(0.0, far, &[(w, w, fine / 8.0)], 1.12);
        let y = lines(0.0, far, &[(h, h, fine / 8.0), (h + t, h + t, fine / 8.0)], 1.12);
        let (nx, ny) = (x.len(), y.len());
        let id = |i: usize, j: usize| (i * ny + j) as u32;
        let size = |g: &[f64], k: usize| if k + 1 < g.len() { g[k + 1] - g[k] } else { 0.0 };
        let before = |g: &[f64], k: usize| if k > 0 { g[k] - g[k - 1] } else { 0.0 };
        let eps = |j: usize| if 0.5 * (y[j] + y[(j + 1).min(ny - 1)]) < h { permittivity } else { 1.0 };
        let mut links = vec![];
        // Of each link, the part that lies in the dielectric.
        let mut inside = vec![];
        for i in 0..nx {
            for j in 0..ny {
                if i + 1 < nx {
                    let (low, high) = (before(&y, j) * eps(j.saturating_sub(1)), size(&y, j) * eps(j));
                    let (under, over) = (y[j] <= h + 1e-12, y[j] < h - 1e-12);
                    let part = under as u8 as f64 * low + over as u8 as f64 * high;
                    inside.push(part / (low + high));
                    links.push((id(i, j), id(i + 1, j), 0.5 * (low + high) / size(&x, i)));
                }
                if j + 1 < ny {
                    inside.push((y[j] < h - 1e-12) as u8 as f64);
                    links.push((
                        id(i, j),
                        id(i, j + 1),
                        0.5 * (before(&x, i) + size(&x, i)) * eps(j) / size(&y, j),
                    ));
                }
            }
        }
        let net = Network { links, nodes: nx * ny };
        let near = 1e-12;
        let mut held = vec![];
        for (i, x) in x.iter().enumerate() {
            for (j, y) in y.iter().enumerate() {
                if j == 0 || i + 1 == nx || j + 1 == ny {
                    held.push((id(i, j), 0.0));
                } else if *x <= w + near && *y >= h - near && *y <= h + t + near {
                    held.push((id(i, j), 1.0));
                }
            }
        }
        let v = net.solve(&held, &[])?;
        let all = net.heat(&v, |_| true);
        let share = net
            .links
            .iter()
            .zip(&inside)
            .map(|((a, b, g), part)| g * part * (v[*a as usize] - v[*b as usize]).powi(2));
        Ok((2.0 * EPS0 * all, share.sum::<f64>() / all))
    }
    /// The line with its losses. A current that keeps to the skin of its conductors stores as much as if every wall
    /// stood back by half the skin depth, and loses as much as that adds to the reactance (Wheeler's rule).
    pub fn strip(&self, cells: u32) -> Result<Strip, String> {
        const BACK: f64 = 1e-6;
        let moved = |by: f64| Self {
            width: self.width - 2.0 * by,
            height: self.height + 2.0 * by,
            thickness: self.thickness - 2.0 * by,
            ..*self
        };
        let henries = |s: Self| s.capacitance(1.0, cells).map(|c| 1.0 / (LIGHT * LIGHT * c));
        let (full, bare, near, far) = std::thread::scope(|s| {
            let full = s.spawn(|| self.field(self.permittivity, cells));
            let [bare, near, far] = [0.0, -BACK, BACK].map(|by| s.spawn(move || henries(moved(by))));
            let all = |r: std::thread::Result<Result<f64, String>>| {
                r.unwrap_or_else(|_| Err("the solver panicked".into()))
            };
            let full = full.join().unwrap_or_else(|_| Err("the solver panicked".into()));
            (full, all(bare.join()), all(near.join()), all(far.join()))
        });
        let ((farads, filled), henries) = (full?, bare?);
        Ok(Strip {
            width: self.width,
            ohms: (henries / farads).sqrt(),
            effective: LIGHT * LIGHT * henries * farads,
            henries,
            farads,
            rest: COPPER_OHM_M / (self.width * self.thickness),
            skin: (PI * MU0 * COPPER_OHM_M).sqrt() / MU0 * (far? - near?) / (2.0 * BACK),
            filled,
        })
    }
    pub fn solve(&self, cells: u32) -> Result<Line, String> {
        let (c, bare) = std::thread::scope(|s| {
            let filled = s.spawn(|| self.capacitance(self.permittivity, cells));
            (
                filled.join().unwrap_or_else(|_| Err("the solver panicked".into())),
                self.capacitance(1.0, cells),
            )
        });
        let (c, bare) = (c?, bare?);
        Ok(Line { ohms: 1.0 / (LIGHT * (c * bare).sqrt()), effective: c / bare })
    }
}
