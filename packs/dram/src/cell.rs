//! The access device and its capacitor as solids that touch. All lengths in metres, z up from the silicon surface.
use crate::design::Design;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const VACUUM_F_M: f64 = 8.8541878188e-12;
const NM: f64 = 1e-9;
/// Cells repeat at this distance along the bit line and along the word line.
pub const PITCH: [f64; 2] = [300.0 * NM, 140.0 * NM];
/// Lower corner of one cell's own area, seen from its origin.
pub const CORNER: [f64; 2] = [-140.0 * NM, -80.0 * NM];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Box {
        min: [f64; 3],
        max: [f64; 3],
    },
    /// A tube standing on `z0`. A rod has no inner radius.
    Tube {
        x: f64,
        y: f64,
        inner: f64,
        outer: f64,
        z0: f64,
        z1: f64,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solid {
    pub id: String,
    pub material: String,
    /// Conductors with the same net are one piece of wiring. Insulators and the channel have none.
    pub net: Option<String>,
    pub shape: Shape,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub solids: Vec<Solid>,
    pub dielectric_constant: f64,
}

impl Cell {
    /// The storage rod is made as tall as the design's capacitance needs.
    pub fn of(d: &Design) -> Self {
        let (rod, film, constant) = (40.0 * NM, 6.0 * NM, 40.0);
        let height = d.cell_f * ((rod + film) / rod).ln() / (2.0 * PI * VACUUM_F_M * constant);
        let block = |id: &str, material: &str, net: Option<&str>, min: [f64; 3], max: [f64; 3]| Solid {
            id: id.into(),
            material: material.into(),
            net: net.map(Into::into),
            shape: Shape::Box { min: min.map(|v| v * NM), max: max.map(|v| v * NM) },
        };
        let tube = |id: &str, material: &str, net: Option<&str>, inner, outer| Solid {
            id: id.into(),
            material: material.into(),
            net: net.map(Into::into),
            shape: Shape::Tube {
                x: 100.0 * NM,
                y: 0.0,
                inner,
                outer,
                z0: 160.0 * NM,
                z1: 160.0 * NM + height,
            },
        };
        let (bl, sn, wl) = (Some("BL"), Some("cell"), Some("WL"));
        Self {
            dielectric_constant: constant,
            solids: vec![
                // Along x, across the word line, and beside the storage contact.
                block("bit line", "tungsten", bl, [-140.0, -75.0, 60.0], [160.0, -35.0, 90.0]),
                block("bit line contact", "tungsten", bl, [-120.0, -75.0, 0.0], [-80.0, 20.0, 60.0]),
                block("source", "n+ silicon", bl, [-130.0, -25.0, -40.0], [-30.0, 25.0, 0.0]),
                block("channel", "p silicon", None, [-30.0, -25.0, -40.0], [30.0, 25.0, 0.0]),
                block("drain", "n+ silicon", sn, [30.0, -25.0, -40.0], [130.0, 25.0, 0.0]),
                block("gate oxide", "silicon dioxide", None, [-30.0, -25.0, 0.0], [30.0, 25.0, 5.0]),
                block("word line", "tungsten", wl, [-30.0, -80.0, 5.0], [30.0, 60.0, 45.0]),
                block("storage contact", "tungsten", sn, [75.0, -25.0, 0.0], [125.0, 25.0, 160.0]),
                tube("storage rod", "titanium nitride", sn, 0.0, rod),
                tube("dielectric", "zirconium dioxide", None, rod, rod + film),
                tube("plate", "titanium nitride", Some("plate"), rod + film, rod + film + 10.0 * NM),
            ],
        }
    }
    pub fn solid(&self, id: &str) -> &Solid {
        self.solids.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no solid '{id}'"))
    }
    /// Capacitance between rod and plate, from the solids and nothing else. End effects are left out.
    pub fn capacitance(&self) -> f64 {
        let Shape::Tube { inner, outer, z0, z1, .. } = self.solid("dielectric").shape else {
            return f64::NAN;
        };
        2.0 * PI * VACUUM_F_M * self.dielectric_constant * (z1 - z0) / (outer / inner).ln()
    }
    /// Pairs of conductors on different nets that touch. There must be none.
    pub fn shorts(&self) -> Vec<(String, String)> {
        let mut out = vec![];
        for (k, a) in self.solids.iter().enumerate() {
            for b in &self.solids[k + 1..] {
                if let (Some(x), Some(y)) = (&a.net, &b.net)
                    && x != y
                    && contact(&a.shape, &b.shape) > 0.0
                {
                    out.push((a.id.clone(), b.id.clone()));
                }
            }
        }
        out
    }
    /// Conductors of one net that cannot be reached from its first piece through touching faces.
    pub fn loose(&self) -> Vec<String> {
        let mut out = vec![];
        let nets: std::collections::BTreeSet<_> = self.solids.iter().filter_map(|s| s.net.clone()).collect();
        for net in nets {
            let of: Vec<_> = self.solids.iter().filter(|s| s.net.as_ref() == Some(&net)).collect();
            let mut reached = vec![0];
            let mut next = 0;
            while next < reached.len() {
                let here = of[reached[next]];
                for (k, s) in of.iter().enumerate() {
                    if !reached.contains(&k) && contact(&here.shape, &s.shape) > 0.0 {
                        reached.push(k);
                    }
                }
                next += 1;
            }
            out.extend((0..of.len()).filter(|k| !reached.contains(k)).map(|k| of[k].id.clone()));
        }
        out
    }
}

/// Shared face area of two solids in square metres, 0 when they are apart or meet only at an edge.
pub fn contact(a: &Shape, b: &Shape) -> f64 {
    const CLOSE: f64 = 1e-13;
    let bounds = |s: &Shape| match *s {
        Shape::Box { min, max } => (min, max),
        Shape::Tube { x, y, outer, z0, z1, .. } => ([x - outer, y - outer, z0], [x + outer, y + outer, z1]),
    };
    let ((p, q), (r, s)) = (bounds(a), bounds(b));
    let overlap = |k: usize| q[k].min(s[k]) - p[k].max(r[k]);
    match (a, b) {
        (Shape::Box { .. }, Shape::Box { .. }) => (0..3)
            .find(|&k| overlap(k).abs() < CLOSE)
            .map_or(0.0, |k| overlap((k + 1) % 3).max(0.0) * overlap((k + 2) % 3).max(0.0)),
        (Shape::Tube { inner, outer, .. }, Shape::Tube { inner: i, outer: o, .. }) => {
            // Coaxial tubes share a wall when one's outside is the other's inside.
            if (outer - i).abs() < CLOSE || (o - inner).abs() < CLOSE {
                2.0 * PI * outer.min(*o) * overlap(2).max(0.0)
            } else {
                0.0
            }
        }
        _ => {
            let (tube, lid) = if matches!(a, Shape::Tube { .. }) { (a, b) } else { (b, a) };
            let (Shape::Tube { x, y, inner, outer, .. }, Shape::Box { min, max }) = (tube, lid) else {
                return 0.0;
            };
            if overlap(2).abs() > CLOSE {
                return 0.0;
            }
            // Count small squares of the ring that lie on the box.
            let n = 200;
            let side = 2.0 * outer / n as f64;
            let mut count = 0;
            for i in 0..n * n {
                let (u, v) = ((i % n) as f64 + 0.5, (i / n) as f64 + 0.5);
                let (dx, dy) = (u * side - outer, v * side - outer);
                let r = dx.hypot(dy);
                let on = (min[0]..max[0]).contains(&(x + dx)) && (min[1]..max[1]).contains(&(y + dy));
                count += (r >= *inner && r < *outer && on) as u32;
            }
            count as f64 * side * side
        }
    }
}
