//! What the assembly looks like: its solids, the studio they stand in, and the views worth returning to.
use crate::states::{OPEN, Pattern};
use gnostic_board::{
    Reference,
    scene::{Entity, Faces, Model, Stuff, matters, model},
};
use gnostic_dram::{cell::Shape, design::Design, die::Die};
use gnostic_frames::Vec3;
use gnostic_navigation::Orbit;
use gnostic_reference::{Camera, Clip, Hole, Kind, Light, Scene, Sky, Solid};
use gnostic_store::Fixtures;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI};

const MM: f64 = 1e-3;
/// Nearly black, so that the assembly stands out.
const CURTAIN: Vec3 = [0.0035, 0.0034, 0.0032];

/// A soft box, square, at a fixed distance from the middle of the board and facing it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoftBox {
    /// Direction it stands in: turn about z and height above the horizon, radians. Below the board is allowed.
    pub turn: f64,
    pub height: f64,
    /// Half its width in metres, and its radiance in units of display white.
    pub half: f64,
    pub power: f64,
}
/// Two soft boxes and an even glow from all around.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Studio {
    pub key: SoftBox,
    pub fill: SoftBox,
    pub glow: f64,
}
impl Studio {
    /// The usual set for an eye at this turn and tilt that looks at a level face, or at an upright cut.
    pub fn around(o: &Orbit, cut: Option<Cut>) -> Self {
        // Where the eye stands, as turn and height.
        let (at, high) = (o.turn - FRAC_PI_2, FRAC_PI_2 - o.tilt);
        match cut {
            Some(c) if c.normal[2] == 0.0 => {
                let face = c.normal[1].atan2(c.normal[0]);
                Self {
                    // Beside the direction in which the polished cut mirrors the eye, so that metal shines.
                    fill: SoftBox {
                        turn: 2.0 * face - at + 0.20,
                        height: 0.22 - high,
                        half: 0.12,
                        power: 1.15,
                    },
                    key: SoftBox { turn: at + 0.75, height: 0.95, half: 0.13, power: 4.0 },
                    glow: 0.55,
                }
            }
            // A level cut is a polished face too. It mirrors the eye to the far side at the same height: a wide, weak
            // box stands there, and the key lamp well away from it, or its image would burn out one half of the metal.
            Some(_) => Self {
                key: SoftBox { turn: at + 1.25, height: 0.62 * high.signum(), half: 0.13, power: 3.4 },
                fill: SoftBox { turn: at + PI + 0.34, height: high, half: 0.13, power: 1.05 },
                glow: 0.40,
            },
            None => {
                let side = high.signum();
                Self {
                    key: SoftBox { turn: at + 2.3, height: 0.80 * side, half: 0.15, power: 4.6 },
                    fill: SoftBox { turn: at + 3.6, height: high + 0.12 * side, half: 0.16, power: 0.8 },
                    glow: 0.42,
                }
            }
        }
    }
}
/// Where the solids are cut open. The side the normal points to is taken away.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    pub at: Vec3,
    pub normal: Vec3,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Anchor {
    pub name: &'static str,
    pub orbit: Orbit,
    pub cut: Option<Cut>,
    /// The entity at the focus, and the row and column if it belongs to a memory cell.
    pub entity: String,
    pub cell: Option<[u32; 2]>,
}
/// The cell array, as it lies in the assembly.
pub struct Array {
    /// Lower corner in the board's frame, and the height of the silicon surface.
    pub low: [f64; 2],
    pub silicon: f64,
    pub die: Die,
    parts: Vec<Solid>,
}
impl Array {
    /// Row and column of a copy. The die hangs upside down, so columns run against y.
    pub fn address(&self, copy: [u32; 2]) -> [u32; 2] {
        [copy[0], self.die.count[1] - 1 - copy[1]]
    }
    /// Origin of a cell, on the silicon surface.
    pub fn origin(&self, [row, column]: [u32; 2]) -> Vec3 {
        let [i, j] = self.address([row, column]);
        let (p, c) = (self.die.pitch, self.die.corner);
        [self.low[0] + i as f64 * p[0] - c[0], self.low[1] + (j as f64 + 1.0) * p[1] + c[1], self.silicon]
    }
    /// Middle of one part of one cell. `id` is the part's entity.
    pub fn part(&self, id: u32, address: [u32; 2]) -> Option<Vec3> {
        let [i, j] = self.address(address);
        let p = self.parts.iter().find(|p| p.id == id)?.centre;
        let pitch = self.die.pitch;
        Some([self.low[0] + i as f64 * pitch[0] + p[0], self.low[1] + j as f64 * pitch[1] + p[1], p[2]])
    }
}
pub struct Stage {
    pub model: Model,
    pub array: Array,
    pub anchors: Vec<Anchor>,
    pub centre: Vec3,
    pub faces: Faces,
}
impl Stage {
    pub fn read(f: &Fixtures) -> Result<Self, String> {
        let film = gnostic_dram::cell::Cell::of(&Design::default()).dielectric_constant;
        let stack = f.text("board-read-01/die-stack.json")?;
        Self::new(&Reference::read(f)?, Die::read(&f.read("board-read-01/die.gds")?, &stack, film)?)
    }
    pub fn new(r: &Reference, die: Die) -> Result<Self, String> {
        let mut model = model(&r.board, &r.package)?;
        let [a, b] = r.board.outline;
        let centre = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.0];
        let faces = Faces::of(&r.package);
        let chip = r.board.part("U1").ok_or("no U1")?.at;
        let array = wire(&mut model, die, chip, &faces)?;
        let pad = r.board.barrels.iter().find(|v| v.id == "J1.1").ok_or("no J1.1")?.hole.at;
        // The board via that carries ball C1.
        let ball = r.package.balls.iter().find(|c| c.id == "C1").ok_or("no ball C1")?;
        let ball = [chip[0] + ball.at[0] * MM, chip[1] + ball.at[1] * MM];
        let near = r.board.barrels.iter().filter(|v| v.net == "VDD" && !v.id.contains('.'));
        let via = near
            .min_by(|p, q| {
                let d = |v: &gnostic_board::kicad::Barrel| gnostic_board::shape::apart(v.hole.at, ball);
                d(p).total_cmp(&d(q))
            })
            .ok_or("no via")?;
        let at = via.hole.at;
        let view = |focus: Vec3, distance: f64, turn: f64, tilt: f64| Orbit {
            focus,
            distance,
            turn: turn.rem_euclid(2.0 * PI),
            tilt,
            wide: 0.62,
        };
        // Cuts face the viewer at turn 0, whose eye is at smaller y.
        let front = |y: f64| Some(Cut { at: [0.0, y, 0.0], normal: [0.0, -1.0, 0.0] });
        let (w, n) = (array.die.window, array.die.count);
        let mid = [chip[0] + 0.5 * (w[0][0] + w[1][0]), chip[1] - 0.5 * (w[0][1] + w[1][1])];
        // In the row that the workload opens, the first cell past the middle that holds a one.
        let pattern = Pattern { rows: n[0], columns: n[1], ones: n[1] / 2 };
        let column = (n[1] / 2..n[1]).find(|c| pattern.one(OPEN, *c)).ok_or("a row without ones")?;
        let address = [OPEN, column];
        let cell = array.origin(address);
        let anchors = vec![
            Anchor {
                name: "Board",
                orbit: view([centre[0], centre[1], 0.0], 0.225, -0.25, 0.80),
                cut: None,
                entity: "F.Mask".into(),
                cell: None,
            },
            Anchor {
                name: "Supply pad",
                orbit: view([pad[0], pad[1], 0.0], 0.0085, 0.3, 0.75),
                cut: None,
                entity: "J1.1 barrel".into(),
                cell: None,
            },
            Anchor {
                name: "Via",
                orbit: view([at[0], at[1], -0.77 * MM], 4.4 * MM, 0.12, 1.38),
                cut: front(at[1]),
                entity: format!("{} barrel", via.id),
                cell: None,
            },
            Anchor {
                name: "Return plane from below",
                orbit: view([at[0], at[1], -0.2525 * MM], 7.0 * MM, 0.5, 2.45),
                cut: Some(Cut { at: [0.0, 0.0, -0.2525 * MM], normal: [0.0, 0.0, -1.0] }),
                entity: "plane In1.Cu".into(),
                cell: None,
            },
            Anchor {
                name: "Package contact",
                orbit: view([ball[0], ball[1], 0.13 * MM], 3.0 * MM, 0.22, 1.42),
                cut: front(ball[1]),
                entity: "U1.C1 ball".into(),
                cell: None,
            },
            Anchor {
                name: "Memory array",
                orbit: view([mid[0], mid[1], faces.die[0]], 2.6 * MM, 0.35, 2.55),
                cut: Some(Cut { at: [0.0, 0.0, faces.die[0]], normal: [0.0, 0.0, -1.0] }),
                entity: "storage rod".into(),
                cell: None,
            },
            Anchor {
                name: "Memory cell",
                orbit: view([cell[0] + 0.02e-6, cell[1], cell[2] - 0.5e-6], 4.2e-6, 0.30, 1.72),
                cut: front(cell[1]),
                entity: "storage rod".into(),
                cell: Some(address),
            },
        ];
        Ok(Self { model, array, anchors, centre, faces })
    }
    pub fn entity(&self, id: u32) -> Option<&Entity> {
        self.model.entities.get((id as usize).checked_sub(1)?)
    }
    pub fn lights(&self, s: &Studio) -> (Vec<Light>, Sky) {
        const FAR: f64 = 0.45;
        let place = |b: &SoftBox, tint: Vec3| {
            let ((st, ct), (sh, ch)) = (b.turn.sin_cos(), b.height.sin_cos());
            let to = [ch * ct, ch * st, sh];
            // It shines along u x v, back towards the board.
            let u = [-st * b.half, ct * b.half, 0.0];
            let v = [sh * ct * b.half, sh * st * b.half, -ch * b.half];
            let at = [0, 1, 2].map(|k| self.centre[k] + to[k] * FAR);
            Light { at, u, v, radiance: tint.map(|c| c * b.power) }
        };
        let g = s.glow;
        let sky = Sky {
            up: [g, 1.03 * g, 1.08 * g],
            level: [0.13 * g, 0.14 * g, 0.16 * g],
            down: [0.30 * g, 0.30 * g, 0.31 * g],
        };
        (vec![place(&s.key, [1.0, 0.965, 0.91]), place(&s.fill, [0.95, 0.98, 1.0])], sky)
    }
    pub fn scene(&self, s: &Studio, cut: Option<Cut>) -> Scene {
        let (lights, sky) = self.lights(s);
        let mut out = Scene::new(self.model.solids.clone(), self.model.holes.clone(), matters(), lights, sky);
        out.curtain = Some(CURTAIN);
        let a = &self.array;
        out.repeat(a.low, a.die.pitch, a.die.count, &a.parts);
        out.clips = cut.map(|c| Clip { at: c.at, normal: c.normal }).into_iter().collect();
        out
    }
}
/// Replace the plain die by one with its wiring side: oxide around the array, and the array's cells.
fn wire(m: &mut Model, die: Die, chip: [f64; 2], f: &Faces) -> Result<Array, String> {
    let id = m.find("U1 die").ok_or("the package has no die")?;
    let body = m.solids.iter_mut().find(|s| s.id == id).ok_or("the die has no body")?;
    if (0..2).any(|k| (2.0 * body.half[k] - die.size[k]).abs() > 1e-9) {
        return Err("the layout and the package disagree about the size of the die".into());
    }
    let silicon = f.die[0] + die.front;
    body.centre[2] = 0.5 * (silicon + f.die[1]);
    body.half[2] = 0.5 * (f.die[1] - silicon);
    let half = [body.half[0], body.half[1], 0.5 * die.front];
    // x stays and y turns over.
    let w = die.window;
    let low = [chip[0] + w[0][0], chip[1] - w[1][1]];
    let size = [0, 1].map(|k| w[1][k] - w[0][k]);
    let middle = [0, 1].map(|k| low[k] + 0.5 * size[k]);
    let id = m.entity("U1 die insulation".into(), "insulator", "", DRAWN);
    let window = Hole { at: middle, half: size.map(|s| 0.5 * s), round: false };
    let at = [chip[0], chip[1], f.die[0] + 0.5 * die.front];
    m.add(Kind::Box, at, half, 0.0, &[window], Stuff::Oxide, id);

    let (mut deep, mut high) = (0f64, 0f64);
    let mut parts = vec![];
    for s in &die.cell.solids {
        let stuff = match s.id.as_str() {
            "source" | "drain" => Stuff::Doped,
            "channel" => Stuff::Channel,
            "gate oxide" => Stuff::GateOxide,
            "storage rod" => Stuff::Rod,
            "dielectric" => Stuff::Film,
            "plate" => Stuff::Plate,
            _ if s.material == "tungsten" => Stuff::Tungsten,
            other => return Err(format!("no look for '{other}'")),
        };
        let id = m.entity(s.id.clone(), "cell", s.net.as_deref().unwrap_or(""), DRAWN);
        let (kind, x, y, z, half) = match s.shape {
            Shape::Box { min, max } => (
                Kind::Box,
                0.5 * (min[0] + max[0]),
                0.5 * (min[1] + max[1]),
                [min[2], max[2]],
                [0.5 * (max[0] - min[0]), 0.5 * (max[1] - min[1])],
            ),
            Shape::Tube { x, y, outer, z0, z1, .. } => (Kind::Rod, x, y, [z0, z1], [outer; 2]),
        };
        (deep, high) = (deep.min(z[0]), high.max(z[1]));
        let centre = [x - die.corner[0], die.pitch[1] - (y - die.corner[1]), silicon - 0.5 * (z[0] + z[1])];
        let half = [half[0], half[1], 0.5 * (z[1] - z[0])];
        parts.push(Solid { kind, centre, half, turn: 0.0, holes: [0, 0], matter: stuff as u32, id });
    }
    let z = [silicon - high, silicon - deep];
    m.solids.push(Solid {
        kind: Kind::Lattice,
        centre: [middle[0], middle[1], 0.5 * (z[0] + z[1])],
        half: [0.5 * size[0], 0.5 * size[1], 0.5 * (z[1] - z[0])],
        turn: 0.0,
        holes: [0, 0],
        matter: Stuff::Silicon as u32,
        id: 0,
    });
    Ok(Array { low, silicon, die, parts })
}
const DRAWN: &str = "layout file and layer stack";

pub fn camera(o: &Orbit, aspect: f64) -> Camera {
    Camera::look(o.eye(), o.focus, o.up(), o.wide, aspect)
}
