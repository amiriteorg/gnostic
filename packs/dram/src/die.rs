//! The test die as drawn: its layout file and its layer stack, in metres.
//!
//! The drawing looks at the wiring side. Mounted, that side faces the board, so the die is turned by half a turn
//! about x: the drawing's x stays, its y and its heights change sign.
use crate::{
    cell::{self, Cell, Shape},
    gds::{Item, Layout},
};
use serde::Deserialize;

const NM: f64 = 1e-9;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Level {
    name: String,
    layer: [i16; 2],
    material: String,
    net: Option<String>,
    bottom: f64,
    top: f64,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stack {
    schema: u32,
    id: String,
    unit: String,
    note: String,
    front: f64,
    outline: [i16; 2],
    window: [i16; 2],
    bumps: [i16; 2],
    marks: [i16; 2],
    pitch: [f64; 2],
    corner: [f64; 2],
    placement: String,
    layers: Vec<Level>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Die {
    pub size: [f64; 2],
    /// From the silicon surface to the face that meets the bumps.
    pub front: f64,
    /// Lower and upper corner of the array, in the drawing.
    pub window: [[f64; 2]; 2],
    /// Lower corner of the first cell, in the drawing.
    pub first: [f64; 2],
    pub pitch: [f64; 2],
    /// Word lines along x, bit lines along y.
    pub count: [u32; 2],
    /// One cell, counted from its own origin and the silicon surface.
    pub cell: Cell,
    pub corner: [f64; 2],
    /// Centres of the bump lands and of the four alignment crosses, in the drawing.
    pub bumps: Vec<[f64; 2]>,
    pub marks: Vec<[f64; 2]>,
}

/// A rectangle as (low, high), or a circle as (centre, radius).
enum Outline {
    Rect([f64; 2], [f64; 2]),
    Disc([f64; 2], f64),
}
fn outline(corners: &[[i32; 2]], unit: f64) -> Result<Outline, String> {
    let p: Vec<[f64; 2]> = corners.iter().map(|c| c.map(|v| v as f64 * unit)).collect();
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for c in &p {
        for k in 0..2 {
            (low[k], high[k]) = (low[k].min(c[k]), high[k].max(c[k]));
        }
    }
    if p.len() == 4 && p.iter().all(|c| (0..2).all(|k| c[k] == low[k] || c[k] == high[k])) {
        return Ok(Outline::Rect(low, high));
    }
    let centre = [0, 1].map(|k| 0.5 * (low[k] + high[k]));
    let radius = 0.5 * (high[0] - low[0]);
    // Corners lie on whole drawing units.
    let round = p.iter().all(|c| ((c[0] - centre[0]).hypot(c[1] - centre[1]) - radius).abs() < 1.5 * unit);
    if p.len() >= 16 && round {
        Ok(Outline::Disc(centre, radius))
    } else {
        Err(format!("an outline of {} corners that is neither a rectangle nor round", p.len()))
    }
}

impl Die {
    pub fn read(gds: &[u8], stack: &str, dielectric_constant: f64) -> Result<Self, String> {
        let s: Stack = serde_json::from_str(stack).map_err(|e| format!("die-stack.json: {e}"))?;
        if (s.schema, s.unit.as_str()) != (1, "nm") {
            return Err(format!("{}: schema {} in {} is not supported", s.id, s.schema, s.unit));
        }
        let l = Layout::read(gds)?;
        let top = l.cells.get("DIE").ok_or("the layout has no cell DIE")?;
        let on = |layer: [i16; 2]| {
            top.iter().filter_map(move |i| match i {
                Item::Polygon { layer: own, corners } if *own == layer => Some(outline(corners, l.unit)),
                _ => None,
            })
        };
        let rect = |layer: [i16; 2], what: &str| match on(layer).next() {
            Some(Ok(Outline::Rect(a, b))) => Ok([a, b]),
            _ => Err(format!("the layout has no {what}")),
        };
        let edge = rect(s.outline, "die outline")?;
        let window = rect(s.window, "array window")?;
        let mut bumps = vec![];
        for b in on(s.bumps) {
            match b? {
                Outline::Disc(at, _) => bumps.push(at),
                Outline::Rect(..) => return Err("a bump land that is not round".into()),
            }
        }
        // Two bars to a cross.
        let mut marks: Vec<[f64; 2]> = vec![];
        for b in on(s.marks) {
            let Outline::Rect(a, b) = b? else { return Err("an alignment mark that is not a bar".into()) };
            let at = [0, 1].map(|k| 0.5 * (a[k] + b[k]));
            if !marks.contains(&at) {
                marks.push(at);
            }
        }
        let copies: Vec<_> = top.iter().filter(|i| matches!(i, Item::Copies { .. })).collect();
        let [Item::Copies { of, at, pitch, count }] = copies[..] else {
            return Err("the die must hold exactly one array".into());
        };
        let pitch = pitch.map(|p| p * l.unit);
        let corner = s.corner.map(|c| c * NM);
        if (0..2).any(|k| (pitch[k] - s.pitch[k] * NM).abs() > 1e-15) {
            return Err("the layout and the stack disagree about the pitch".into());
        }
        let mut solids = vec![];
        for i in l.cells.get(of).ok_or(format!("the layout has no cell {of}"))? {
            let Item::Polygon { layer, corners } = i else { return Err("a cell inside a cell".into()) };
            let level = s.layers.iter().find(|v| v.layer == *layer);
            let level = level.ok_or(format!("layer {}/{} is not in the stack", layer[0], layer[1]))?;
            let (z0, z1) = (level.bottom * NM, level.top * NM);
            solids.push(cell::Solid {
                id: level.name.clone(),
                material: level.material.clone(),
                net: level.net.clone(),
                shape: match outline(corners, l.unit)? {
                    Outline::Rect(a, b) => Shape::Box { min: [a[0], a[1], z0], max: [b[0], b[1], z1] },
                    // Drawn solid; what is inside a tube is drawn over it.
                    Outline::Disc([x, y], outer) => Shape::Tube { x, y, inner: 0.0, outer, z0, z1 },
                },
            });
        }
        Ok(Self {
            size: [0, 1].map(|k| edge[1][k] - edge[0][k]),
            front: s.front * NM,
            window,
            first: [0, 1].map(|k| at[k] as f64 * l.unit + corner[k]),
            pitch,
            count: *count,
            cell: Cell { solids, dielectric_constant },
            corner,
            bumps,
            marks,
        })
    }
    /// Largest distance in metres between a face drawn here and the same face of the cell the circuit was made for.
    pub fn apart(&self, from: &Cell) -> f64 {
        let faces = |s: &Shape| match *s {
            Shape::Box { min, max } => [min, max].concat(),
            Shape::Tube { x, y, outer, z0, z1, .. } => vec![x, y, outer, z0, z1],
        };
        if self.cell.solids.len() != from.solids.len() {
            return f64::INFINITY;
        }
        from.solids.iter().fold(0.0, |worst, s| {
            let Some(own) = self.cell.solids.iter().find(|o| o.id == s.id && o.net == s.net) else {
                return f64::INFINITY;
            };
            let (a, b) = (faces(&own.shape), faces(&s.shape));
            if a.len() != b.len() {
                return f64::INFINITY;
            }
            a.iter().zip(&b).fold(worst, |w, (a, b)| w.max((a - b).abs()))
        })
    }
}
