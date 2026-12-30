//! The signal traces: from which ball to which finger each one leads, and what it is as a line.
use crate::{
    kicad::Board,
    section::{Section, Strip},
    shape::{Shape, apart},
};
use serde::{Deserialize, Serialize};

/// What the board file calls the connector on which the signals end.
pub const CONNECTOR: &str = "edge-31";
const LIGHT: f64 = 299_792_458.0;
/// Two ends of copper that lie closer than this are one point.
const SAME: f64 = 1e-9;

/// One straight piece of a trace, as seen from the memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub width: f64,
}
/// One trace, from its ball to its finger. Metres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Way {
    pub net: String,
    pub ball: String,
    pub finger: String,
    /// Places in the list of strips and lengths, in the order in which a bit passes them.
    pub parts: Vec<(usize, f64)>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signals {
    /// One for each width that is used.
    pub strips: Vec<Strip>,
    /// Loss tangent of the dielectric below.
    pub tangent: f64,
    pub ways: Vec<Way>,
}

/// The pieces of one net on the top layer, one behind the other, from the memory to the connector.
/// Refused if they do not make one way.
pub fn legs(b: &Board, net: &str) -> Result<(String, String, Vec<Leg>), String> {
    let part = |is: &dyn Fn(&str) -> bool, what: &str| {
        let p = b.parts.iter().find(|p| is(&p.value)).ok_or(format!("the board has no {what}"))?;
        let mine = format!("{}.", p.reference);
        let pad = b.on("F.Cu").find(|c| c.net == net && c.id.starts_with(&mine));
        pad.ok_or(format!("{net} does not reach the {what}"))
    };
    let start = part(&|v| v.starts_with("memory"), "memory")?;
    let end = part(&|v| v == CONNECTOR, "connector")?;
    let mut left: Vec<Leg> = b
        .on("F.Cu")
        .filter(|c| c.net == net)
        .filter_map(|c| match c.shape {
            Shape::Track { a, b, r } => Some(Leg { from: a, to: b, width: 2.0 * r }),
            _ => None,
        })
        .collect();
    let mut out: Vec<Leg> = vec![];
    while !left.is_empty() {
        let joins = |p: [f64; 2]| match out.last() {
            Some(l) => apart(l.to, p) < SAME,
            None => start.shape.holds(p),
        };
        let next = left.iter().position(|l| joins(l.from) || joins(l.to));
        let k = next.ok_or(format!("{net} is not one way from ball to finger"))?;
        let l = left.swap_remove(k);
        out.push(if joins(l.from) { l } else { Leg { from: l.to, to: l.from, ..l } });
    }
    if !out.last().is_some_and(|l| end.shape.holds(l.to)) {
        return Err(format!("{net} does not end on its finger"));
    }
    Ok((start.id.clone(), end.id.clone(), out))
}
/// Every net that leads from the memory to the connector and is no supply.
pub fn nets(b: &Board) -> Vec<String> {
    let of = |is: &dyn Fn(&str) -> bool| -> Vec<&String> {
        let refs = b.parts.iter().filter(|p| is(&p.value)).map(|p| format!("{}.", p.reference));
        let refs: Vec<_> = refs.collect();
        b.on("F.Cu").filter(|c| refs.iter().any(|r| c.id.starts_with(r))).map(|c| &c.net).collect()
    };
    let there = of(&|v| v == CONNECTOR);
    let mut out: Vec<String> =
        of(&|v| v.starts_with("memory")).into_iter().filter(|n| there.contains(n)).cloned().collect();
    out.retain(|n| n != "GND" && n != "VDD");
    out.sort();
    out.dedup();
    out
}
/// How much of a trace has no copper of the return plane below it, sampled along its middle and both edges.
pub fn uncovered(b: &Board, legs: &[Leg]) -> Result<f64, String> {
    let plane =
        b.on("In1.Cu").find(|c| matches!(c.shape, Shape::Area(_))).ok_or("there is no return plane")?;
    let (mut gone, mut all) = (0, 0);
    for l in legs {
        let long = apart(l.from, l.to);
        let n = (long / 0.1e-3).ceil().max(1.0) as usize;
        let along = [0, 1].map(|k| (l.to[k] - l.from[k]) / long);
        for i in 0..=n {
            let t = long * i as f64 / n as f64;
            for side in [-0.5, 0.0, 0.5] {
                let s = side * l.width;
                let p = [l.from[0] + along[0] * t - along[1] * s, l.from[1] + along[1] * t + along[0] * s];
                all += 1;
                gone += !plane.shape.holds(p) as usize;
            }
        }
    }
    Ok(gone as f64 / all as f64)
}

impl Signals {
    pub fn of(b: &Board, cells: u32) -> Result<Self, String> {
        let under = b.layer("dielectric 1");
        let mut widths: Vec<f64> = vec![];
        let mut ways = vec![];
        for net in nets(b) {
            let (ball, finger, legs) = legs(b, &net)?;
            let mut parts: Vec<(usize, f64)> = vec![];
            for l in &legs {
                let k = widths.iter().position(|w| (w - l.width).abs() < SAME).unwrap_or_else(|| {
                    widths.push(l.width);
                    widths.len() - 1
                });
                match parts.last_mut() {
                    Some(p) if p.0 == k => p.1 += apart(l.from, l.to),
                    _ => parts.push((k, apart(l.from, l.to))),
                }
            }
            ways.push(Way { net, ball, finger, parts });
        }
        let strips = widths.into_iter().map(|width| {
            let s = Section {
                width,
                height: under.thickness,
                thickness: b.layer("F.Cu").thickness,
                permittivity: under.permittivity,
            };
            s.strip(cells)
        });
        Ok(Self { strips: strips.collect::<Result<_, _>>()?, tangent: under.loss_tangent, ways })
    }
    /// Every number in it, to compare two of them.
    pub fn numbers(&self) -> impl Iterator<Item = f64> + '_ {
        let strips = self
            .strips
            .iter()
            .flat_map(|s| [s.width, s.ohms, s.effective, s.henries, s.farads, s.rest, s.skin, s.filled]);
        strips.chain([self.tangent]).chain(self.ways.iter().flat_map(|w| w.parts.iter().map(|p| p.1)))
    }
    pub fn way(&self, net: &str) -> Option<&Way> {
        self.ways.iter().find(|w| w.net == net)
    }
    fn sum(&self, w: &Way, of: impl Fn(&Strip) -> f64) -> f64 {
        w.parts.iter().map(|(k, long)| of(&self.strips[*k]) * long).sum()
    }
    pub fn length(&self, w: &Way) -> f64 {
        self.sum(w, |_| 1.0)
    }
    /// Seconds from end to end for a wave that is not weakened.
    pub fn delay(&self, w: &Way) -> f64 {
        self.sum(w, |s| s.effective.sqrt() / LIGHT)
    }
    /// Ohms of the trace alone at rest, at 300 K.
    pub fn ohms(&self, w: &Way) -> f64 {
        self.sum(w, |s| s.rest)
    }
    /// Decibels lost on the way at this frequency, in copper and dielectric.
    pub fn loss(&self, w: &Way, hertz: f64) -> f64 {
        let neper = |s: &Strip| {
            let copper = s.skin * hertz.sqrt() / (2.0 * s.ohms);
            copper + std::f64::consts::PI * hertz * s.effective.sqrt() / LIGHT * s.filled * self.tangent
        };
        self.sum(w, neper) * 20.0 / std::f64::consts::LN_10
    }
}
