//! The cross-section of a track over its return plane: capacitance with and without the dielectric gives the line.
use crate::grid::{Network, lines};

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
impl Section {
    /// Farads per metre, from the energy of the field at 1 V. Half the section is solved, up to 30 heights away.
    fn capacitance(&self, permittivity: f64, cells: u32) -> Result<f64, String> {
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
        for i in 0..nx {
            for j in 0..ny {
                if i + 1 < nx {
                    let face = 0.5 * (before(&y, j) * eps(j.saturating_sub(1)) + size(&y, j) * eps(j));
                    links.push((id(i, j), id(i + 1, j), face / size(&x, i)));
                }
                if j + 1 < ny {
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
        Ok(2.0 * EPS0 * net.heat(&v, |_| true))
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
