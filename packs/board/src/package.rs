//! The memory package on its pads: every contact from the board's copper to the die, in nested frames.
use crate::{
    kicad::Board,
    shape::{Shape, apart},
};
use gnostic_frames::{FrameError, FrameId, FramePoint, FrameTree, Transform};
use serde::{Deserialize, Serialize};

const MM: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub id: String,
    pub net: String,
    pub at: [f64; 2],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ball {
    pub material: String,
    pub pad_diameter: f64,
    pub diameter: f64,
    pub height: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Substrate {
    pub material: String,
    pub size: [f64; 2],
    pub thickness: f64,
    pub pad_thickness: f64,
    pub via_diameter: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bump {
    pub material: String,
    pub diameter: f64,
    pub height: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    #[serde(rename = "along x, then along y")]
    XThenY,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Traces {
    pub material: String,
    pub width: f64,
    pub thickness: f64,
    /// The only route known here: along x to above the bump, then along y.
    pub route: Route,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slab {
    pub material: String,
    pub size: [f64; 2],
    pub thickness: f64,
}
/// As stored, in millimetres from the centre of the ball grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub schema: u32,
    pub id: String,
    pub unit: String,
    pub note: String,
    pub balls: Vec<Contact>,
    pub ball: Ball,
    pub substrate: Substrate,
    pub bumps: Vec<Contact>,
    pub bump: Bump,
    pub traces: Traces,
    pub die: Slab,
    pub mould: Slab,
}
impl Package {
    pub fn read(text: &str) -> Result<Self, String> {
        let p: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if (p.schema, p.unit.as_str()) != (1, "mm") {
            return Err(format!("{}: schema {} in {} is not supported", p.id, p.schema, p.unit));
        }
        Ok(p)
    }
}

impl Package {
    /// The two legs of the trace that joins a ball's via to its bump.
    pub fn fan(&self, id: &str) -> Option<[[[f64; 2]; 2]; 2]> {
        let find = |list: &[Contact]| list.iter().find(|c| c.id == id).map(|c| c.at);
        let (ball, bump) = (find(&self.balls)?, find(&self.bumps)?);
        let corner = [bump[0], ball[1]];
        Some([[ball, corner], [corner, bump]])
    }
}

/// Board, package, die and cell array, each in its own frame. Lengths are metres in all of them.
pub struct Assembly {
    pub frames: FrameTree,
    pub board: FrameId,
    pub package: FrameId,
    pub die: FrameId,
    pub array: FrameId,
}
/// Largest offset between things that should meet, in metres, and contacts that miss or join two nets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fit {
    pub worst: f64,
    pub wrong: Vec<String>,
    pub contacts: usize,
}

impl Assembly {
    pub fn new(b: &Board, p: &Package, reference: &str) -> Result<Self, String> {
        let place = b.part(reference).ok_or(format!("the board has no part {reference}"))?;
        let (s, c) = (place.angle / 2.0).sin_cos();
        let (mut frames, board) = FrameTree::root("board");
        let say = |e: FrameError| e.to_string();
        let up = |z: f64| Transform::at([0.0, 0.0, z * MM], 1.0);
        let seat = Transform {
            origin: [place.at[0], place.at[1], p.ball.height * MM],
            rotation: [0.0, 0.0, s, c],
            scale: 1.0,
        };
        // The package's origin is the underside of its substrate. The die lies face down above it.
        let package = frames.add(reference, board, seat).map_err(say)?;
        let face = p.substrate.thickness + p.traces.thickness + p.bump.height;
        let die = frames.add("die", package, up(face)).map_err(say)?;
        // Lines run along x, columns are counted towards -y, and heights above the silicon point down to the board.
        let array = Transform {
            rotation: [1.0, 0.0, 0.0, 0.0],
            ..Transform::at([-0.55 * MM, 0.57344 * MM, 0.0], 1.0)
        };
        let array = frames.add("array", die, array).map_err(say)?;
        Ok(Self { frames, board, package, die, array })
    }
    /// Does every ball sit on the pad of its own name and net, and every bump on the end of its trace?
    pub fn fit(&self, b: &Board, p: &Package, reference: &str) -> Result<Fit, String> {
        let mut out = Fit::default();
        for ball in &p.balls {
            let at = FramePoint {
                frame: self.package,
                at: [ball.at[0] * MM, ball.at[1] * MM, -p.ball.height * MM],
            };
            let on = self.frames.convert(at, self.board).map_err(|e| e.to_string())?;
            let id = format!("{reference}.{}", ball.id);
            let pad = b.on("F.Cu").find(|c| c.id == id);
            match pad.map(|c| (&c.shape, &c.net)) {
                Some((Shape::Disc { at, .. }, net)) if *net == ball.net => {
                    out.worst = out.worst.max(apart(*at, [on[0], on[1]])).max(on[2].abs());
                    out.contacts += 1;
                }
                _ => out.wrong.push(id),
            }
            match p.bumps.iter().find(|x| x.id == ball.id) {
                Some(x) if x.net == ball.net => {
                    let inside = (0..2).all(|k| x.at[k].abs() + p.bump.diameter / 2.0 <= p.die.size[k] / 2.0);
                    if inside { out.contacts += 1 } else { out.wrong.push(format!("bump {}", x.id)) }
                }
                _ => out.wrong.push(format!("bump {}", ball.id)),
            }
        }
        Ok(out)
    }
}

/// What a laser wrote on the package, in millimetres from its centre. Nothing but the eye reads it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marking {
    pub schema: u32,
    pub unit: String,
    pub note: String,
    pub width: f64,
    /// From x, y to x, y.
    pub strokes: Vec<[f64; 4]>,
    pub dot: Dot,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dot {
    pub at: [f64; 2],
    pub diameter: f64,
}
impl Marking {
    pub fn read(text: &str) -> Result<Self, String> {
        let m: Self = serde_json::from_str(text).map_err(|e| format!("the marking: {e}"))?;
        if m.schema != 1 || m.unit != "mm" {
            return Err("the marking has another schema or unit".into());
        }
        Ok(m)
    }
}
