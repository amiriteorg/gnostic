//! Direct current through planes and barrels: how much voltage a net loses on the way, and how the current spreads.
use crate::{
    copper::PLATING,
    grid::{Network, lines},
    kicad::Board,
    shape::{Shape, apart},
};
use std::f64::consts::PI;

/// Copper at 300 K (NIST SRD values for pure copper), and its change per kelvin there.
pub const COPPER_OHM_M: f64 = 1.725e-8;
pub const COPPER_TCR: f64 = 3.93e-3;

/// Resistance of a plated barrel between two depths.
pub fn barrel(finished: f64, length: f64) -> f64 {
    let (a, b) = (finished / 2.0, finished / 2.0 + PLATING);
    COPPER_OHM_M * length / (PI * (b * b - a * a))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    /// From the first terminal to the second, at 300 K.
    pub ohms: f64,
    /// The part of it lost in planes, in barrels and in the short tracks at the terminals.
    pub planes: f64,
    pub barrels: f64,
    pub tracks: f64,
    pub nodes: usize,
}
/// One ampere enters net `net` at part `from` and leaves it at part `to`, whose pads share one voltage.
pub fn resistance(b: &Board, net: &str, from: &str, to: &str, fine: f64) -> Result<Drop, String> {
    let planes: Vec<_> =
        b.copper.iter().filter(|c| c.net == net && matches!(c.shape, Shape::Area(_))).collect();
    let barrels: Vec<_> = b.barrels.iter().filter(|v| v.net == net).collect();
    if planes.is_empty() {
        return Err(format!("{net} has no plane"));
    }
    let window = |k: usize| -> Vec<(f64, f64, f64)> {
        barrels
            .iter()
            .map(|v| {
                let r = v.hole.diameter / 2.0 + PLATING;
                (v.hole.at[k] - r, v.hole.at[k] + r, r / (r / fine.max(r / 8.0)).ceil())
            })
            .collect()
    };
    let axis = |k: usize| lines(b.outline[0][k], b.outline[1][k], &window(k), 1.25);
    let (x, y) = (axis(0), axis(1));
    let (nx, ny) = (x.len() - 1, y.len() - 1);
    let middle = |g: &[f64], k: usize| 0.5 * (g[k] + g[k + 1]);
    let mut nodes = 0u32;
    let mut new = || {
        nodes += 1;
        nodes - 1
    };
    let (mut links, mut kind) = (vec![], vec![]);
    let mut touch = vec![vec![]; barrels.len()];
    for p in &planes {
        let layer = b.layer(&p.layer);
        let sheet = layer.thickness / COPPER_OHM_M;
        let mut rings: Vec<Option<u32>> = vec![None; barrels.len()];
        let mut cell = vec![u32::MAX; nx * ny];
        // Row by row, with the outline's crossings sorted once, so that a big plane costs little.
        let Shape::Area(outline) = &p.shape else { unreachable!() };
        for j in 0..ny {
            let v = middle(&y, j);
            let mut cuts: Vec<f64> = (0..outline.len())
                .filter_map(|k| {
                    let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
                    ((a[1] > v) != (b[1] > v)).then(|| a[0] + (b[0] - a[0]) * (v - a[1]) / (b[1] - a[1]))
                })
                .collect();
            cuts.sort_by(f64::total_cmp);
            for i in 0..nx {
                let u = middle(&x, i);
                if cuts.partition_point(|c| *c <= u) % 2 == 0 {
                    continue;
                }
                // Copper inside a barrel's outer wall is part of the barrel and has one voltage.
                let inside = barrels
                    .iter()
                    .position(|v2| apart(v2.hole.at, [u, v]) <= v2.hole.diameter / 2.0 + PLATING);
                cell[i * ny + j] = match inside {
                    Some(k) => *rings[k].get_or_insert_with(&mut new),
                    None => new(),
                };
            }
        }
        for i in 0..nx {
            for j in 0..ny {
                let here = cell[i * ny + j];
                let mut link = |other: u32, across: f64, along: f64| {
                    if here != u32::MAX && other != u32::MAX && here != other {
                        links.push((here, other, sheet * across / along));
                        kind.push(0);
                    }
                };
                if i + 1 < nx {
                    link(cell[(i + 1) * ny + j], y[j + 1] - y[j], middle(&x, i + 1) - middle(&x, i));
                }
                if j + 1 < ny {
                    link(cell[i * ny + j + 1], x[i + 1] - x[i], middle(&y, j + 1) - middle(&y, j));
                }
            }
        }
        for (k, r) in rings.iter().enumerate() {
            if let Some(n) = r {
                touch[k].push((0.5 * (layer.top + layer.bottom()), *n));
            }
        }
    }
    let ends = [new(), new()];
    let mut joined = [false; 2];
    for (k, v) in barrels.iter().enumerate() {
        let top = new();
        let mut last = (-0.5 * b.layer("F.Cu").thickness, top);
        touch[k].sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(z, n) in &touch[k] {
            // A sheet on the top layer meets the barrel where it begins.
            links.push((last.1, n, 1.0 / barrel(v.hole.diameter, last.0 - z).max(1e-9)));
            kind.push(1);
            last = (z, n);
        }
        for (e, part) in [from, to].into_iter().enumerate() {
            let mine = |id: &str| id.split_once('.').is_some_and(|(p, _)| p == part);
            if mine(&v.id) {
                links.push((top, ends[e], 1e9));
                kind.push(2);
                joined[e] = true;
            }
            // A track from one of the part's pads to this barrel.
            for t in b.copper.iter().filter(|c| c.net == net && c.layer == "F.Cu") {
                let Shape::Track { a, b: z, r } = t.shape else { continue };
                let pad = |p: [f64; 2]| {
                    b.copper.iter().any(|c| mine(&c.id) && c.layer == "F.Cu" && c.shape.holds(p))
                };
                let (near, far) = if apart(z, v.hole.at) < 1e-6 { (a, z) } else { (z, a) };
                if apart(far, v.hole.at) < 1e-6 && pad(near) {
                    let ohms = COPPER_OHM_M * apart(a, z) / (2.0 * r * b.layer("F.Cu").thickness);
                    links.push((top, ends[e], 1.0 / ohms));
                    kind.push(2);
                    joined[e] = true;
                }
            }
        }
    }
    for (e, part) in [from, to].iter().enumerate() {
        if !joined[e] {
            return Err(format!("{part} has no connection to {net}"));
        }
    }
    let network = Network { links, nodes: nodes as usize };
    let v = network.solve(&[(ends[1], 0.0)], &[(ends[0], 1.0)])?;
    let heat = |k: u8| network.heat(&v, |l| kind[l] == k);
    Ok(Drop {
        ohms: v[ends[0] as usize],
        planes: heat(0),
        barrels: heat(1),
        tracks: heat(2),
        nodes: network.nodes,
    })
}
