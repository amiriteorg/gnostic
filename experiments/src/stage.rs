//! What the assembly looks like: its solids, the studio they stand in, and the views worth returning to.
use crate::states::{OPEN, Pattern};
use gnostic_board::{
    Reference,
    dress::{Dress, dress},
    power::NEAR,
    scan::{ETCHED, targets},
    scene::{Entity, Faces, Model, Stuff, matters, model},
    shape::Shape as Flat,
};
use gnostic_dram::{cell::Shape, design::Design, die::Die};
use gnostic_frames::Vec3;
use gnostic_navigation::Orbit;
use gnostic_reference::{Backdrop, Beam, Camera, Clip, Floor, Hole, Kind, Lens, Light, Scene, Sky, Solid};
use gnostic_store::Fixtures;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI};

const MM: f64 = 1e-3;
/// The signal on which the bit that is read leaves the memory.
pub const READ: &str = "DQ0";
/// Behind everything when the eye looks up from below: nearly black, so that the assembly stands out.
const CURTAIN: Vec3 = [0.0035, 0.0034, 0.0032];
/// Behind the table, level with it and higher up.
const WALL: [Vec3; 2] = [[0.30, 0.30, 0.305], [0.115, 0.118, 0.125]];

/// A soft box, square, facing the subject.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoftBox {
    /// Direction it stands in: turn about z and height above the horizon, radians. Below the board is allowed.
    pub turn: f64,
    pub height: f64,
    /// Half its width in metres, and its radiance in units of display white.
    pub half: f64,
    pub power: f64,
}
/// Two soft boxes and a glow from all around.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Studio {
    pub key: SoftBox,
    pub fill: SoftBox,
    pub glow: f64,
    /// What the boxes face, and how far from it they stand. Close by, their light falls off across the picture.
    pub aim: Vec3,
    pub far: f64,
}
impl Studio {
    /// The usual set for an eye at this turn and tilt that looks at a level face, or at an upright cut.
    pub fn around(o: &Orbit, cut: Option<Cut>) -> Self {
        let aim = o.focus;
        // How much of the world the picture is wide: small things are lit from close by, like in a photographer's tent.
        let wide = 2.0 * (0.5 * o.wide).tan() * o.distance;
        // Where the eye stands, as turn and height.
        let (at, high) = (o.turn - FRAC_PI_2, FRAC_PI_2 - o.tilt);
        match cut {
            Some(c) if c.normal[2] == 0.0 => {
                let face = c.normal[1].atan2(c.normal[0]);
                let far = (4.2 * wide).clamp(0.012, 0.45);
                Self {
                    key: SoftBox { turn: at + 0.95, height: 0.90, half: 0.46 * far, power: 12.0 },
                    // The polished cut mirrors the eye to a place beside this box, so that its edge falls across metal.
                    fill: SoftBox {
                        turn: 2.0 * face - at - 0.36,
                        height: 0.05 - high,
                        half: 0.33 * far,
                        power: 1.5,
                    },
                    glow: 0.02,
                    aim,
                    far,
                }
            }
            // A level cut is a polished face too. It mirrors the eye to the far side at the same height, where a wide,
            // weak box stands. Its edge falls across a plane of copper, which would look like paper without; a die is
            // dark, and is lit all over so that it shows its colours.
            Some(_) => {
                let near = ((4.0e-3 - wide) / 2.0e-3).clamp(0.0, 1.0);
                let blend = |a: f64, b: f64| a + (b - a) * near;
                Self {
                    key: SoftBox { turn: at + 1.25, height: 0.62 * high.signum(), half: 0.13, power: 3.4 },
                    fill: SoftBox {
                        turn: at + PI + blend(0.40, 0.12),
                        height: high,
                        half: blend(0.15, 0.175),
                        power: blend(0.95, 1.55),
                    },
                    glow: blend(0.12, 0.30),
                    aim,
                    far: 0.45,
                }
            }
            None => {
                let side = high.signum();
                let far = (3.4 * wide).clamp(0.030, 0.45);
                // A dark room and two bright boxes with clear edges. The second stands low behind the subject: metal
                // mirrors it, and on the mask its image ends within the picture. Close to a pad less of it will do.
                let near = ((0.016 - wide) / 0.011).clamp(0.0, 1.0);
                Self {
                    key: SoftBox { turn: at + 1.75, height: 0.72 * side, half: 0.246 * far, power: 29.0 },
                    fill: SoftBox {
                        turn: at + 3.42,
                        height: 0.45 * side,
                        half: (0.255 - 0.035 * near) * far,
                        power: 12.0 - 5.0 * near,
                    },
                    glow: 0.01,
                    aim,
                    far,
                }
            }
        }
    }
    /// A bright room for the plain solids, which are drawn to be compared and not to look real: wide lamps and a
    /// strong glow reach into holes, where the small lamps of the dark room leave little but noise.
    pub fn even(o: &Orbit, cut: Option<Cut>) -> Self {
        let (at, high) = (o.turn - FRAC_PI_2, FRAC_PI_2 - o.tilt);
        let (aim, far) = (o.focus, 0.45);
        match cut {
            Some(c) if c.normal[2] == 0.0 => {
                let face = c.normal[1].atan2(c.normal[0]);
                Self {
                    key: SoftBox { turn: at + 0.75, height: 0.95, half: 0.13, power: 4.0 },
                    // Beside the direction in which the polished cut mirrors the eye, so that metal shines.
                    fill: SoftBox {
                        turn: 2.0 * face - at + 0.20,
                        height: 0.22 - high,
                        half: 0.12,
                        power: 1.15,
                    },
                    glow: 0.55,
                    aim,
                    far,
                }
            }
            Some(_) => Self::around(o, cut),
            None => {
                let side = high.signum();
                Self {
                    key: SoftBox { turn: at + 2.3, height: 0.80 * side, half: 0.15, power: 4.6 },
                    fill: SoftBox { turn: at + 3.6, height: high + 0.12 * side, half: 0.16, power: 0.8 },
                    glow: 0.42,
                    aim,
                    far,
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
    /// The entity that the stop is about, and the row and column if it belongs to a memory cell.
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
/// Places in the list of anchors.
pub mod stops {
    pub const BOARD: usize = 0;
    pub const CHIP: usize = 1;
    pub const EDGE: usize = 2;
    pub const SUPPLY: usize = 3;
    pub const VIA: usize = 4;
    pub const PLANE: usize = 5;
    pub const CONTACT: usize = 6;
    pub const ARRAY: usize = 7;
    pub const CELL: usize = 8;
}
pub struct Stage {
    /// The solids that every solver and every gate knows.
    pub model: Model,
    /// The same parts as the eye sees them.
    pub dress: Dress,
    pub array: Array,
    pub anchors: Vec<Anchor>,
    pub centre: Vec3,
    /// Entity of the oxide around the cells.
    pub insulation: Option<u32>,
    pub faces: Faces,
    /// Height of the board's lower face, where the table is.
    pub bottom: f64,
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
        let seat = r.board.part("U1").ok_or("no U1")?.at;
        let on = |at: [f64; 2]| [seat[0] + at[0] * MM, seat[1] + at[1] * MM];
        let chip = on(r.package.die.at);
        let array = wire(&mut model, die, chip, &faces)?;
        let mut dress = dress(&mut model, &r.board, &r.package, &r.marking)?;
        // To light the array is one flat face: its parts are far smaller than a wavelength.
        let oxide = model.find("U1 die insulation").ok_or("the die has no oxide")?;
        let rod = model.find("storage rod").ok_or("the cells have no storage rod")?;
        // The metal lands in its face that the posts stand on, as in the layout: a cut along the face shows them.
        let post = |s: &&Solid| {
            model.entities.get((s.id as usize).wrapping_sub(1)).is_some_and(|e| e.kind == "bump")
        };
        let land = |s: &Solid| Solid {
            centre: [s.centre[0], s.centre[1], faces.die[0] + 0.5e-6],
            half: [s.half[0], s.half[1], 0.5e-6],
            ..*s
        };
        let lands: Vec<Solid> = dress.solids.iter().filter(post).map(land).collect();
        dress.solids.extend(lands);
        for s in &mut dress.solids {
            if s.id == oxide {
                s.skin = Some(Stuff::Face as u32);
            } else if s.kind == Kind::Lattice {
                let (low, high) = (faces.die[0], array.silicon);
                (s.centre[2], s.half[2]) = (0.5 * (low + high), 0.5 * (high - low));
                (s.matter, s.skin, s.id) = (Stuff::Oxide as u32, Some(Stuff::Cells as u32), rod);
            }
        }
        let bottom = r.board.layers.last().ok_or("no layers")?.bottom();
        // Where the supply comes in: the plated hole of a part on that net.
        let plug = r.board.barrels.iter().find(|v| v.net == "VDD" && v.id.contains('.'));
        let plug = plug.ok_or("the supply has no connector")?;
        let pad = plug.hole.at;
        let visited = r.package.visited().ok_or("no supply ball")?;
        let ball = on(visited.at);
        let post = on(r.package.bumps.iter().find(|c| c.id == visited.id).ok_or("no bump for it")?.at);
        let slant = (post[1] - ball[1]).atan2(post[0] - ball[0]);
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
        // Halfway between the memory and the middle of the capacitors beside it, so that both are in the picture.
        let near: Vec<[f64; 2]> = r.board.parts.iter().filter(|p| p.value == NEAR).map(|p| p.at).collect();
        let beside = [0, 1].map(|k| {
            let mean = near.iter().map(|p| p[k]).sum::<f64>() / near.len().max(1) as f64;
            0.5 * (seat[k] + mean)
        });
        let out = r.board.copper.iter().find(|c| c.net == READ && c.id.starts_with("J2."));
        let out = out.ok_or("the bit has no way out")?;
        let Flat::Rect { at: finger, .. } = out.shape else {
            return Err("a finger is not a rectangle".into());
        };
        let anchors = vec![
            Anchor {
                name: "Board",
                orbit: view([centre[0], centre[1], 0.0], 0.225, -0.25, 0.80),
                cut: None,
                entity: "F.Mask".into(),
                cell: None,
            },
            Anchor {
                name: "Chip and capacitors",
                orbit: Orbit { wide: 0.112, ..view([beside[0], beside[1], 0.55 * MM], 0.150, -0.32, 0.72) },
                cut: None,
                entity: "U1 mould".into(),
                cell: None,
            },
            Anchor {
                name: "Edge connector",
                // Along the row of gold fingers. The one on which the bit leaves lies in the sharp middle.
                orbit: view([finger[0] - 1.2 * MM, finger[1], 0.0], 50.0 * MM, 0.85, 0.85),
                cut: None,
                entity: format!("{} F.Cu", out.id),
                cell: None,
            },
            Anchor {
                name: "Supply pad",
                orbit: Orbit { wide: 0.112, ..view([pad[0], pad[1], 0.0], 0.0480, 0.3, 0.75) },
                cut: None,
                entity: format!("{} barrel", plug.id),
                cell: None,
            },
            Anchor {
                name: "Via",
                orbit: Orbit { wide: 0.112, ..view([at[0], at[1], -0.77 * MM], 25.0 * MM, 0.12, 1.38) },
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
                // The cut runs from the middle of the ball to the middle of the post that it is wired to.
                orbit: Orbit {
                    wide: 0.112,
                    ..view(
                        [0.5 * (ball[0] + post[0]), 0.5 * (ball[1] + post[1]), 0.36 * MM],
                        14.0 * MM,
                        slant + 0.12,
                        1.42,
                    )
                },
                cut: Some(Cut { at: [ball[0], ball[1], 0.0], normal: [slant.sin(), -slant.cos(), 0.0] }),
                entity: format!("U1.{} ball", visited.id),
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
                // From so far away that lines stay parallel, as in an electron microscope. The transistors, on top,
                // stay clear of the panels in the window's upper corners.
                orbit: Orbit {
                    wide: 0.112,
                    ..view([cell[0] + 0.02e-6, cell[1], cell[2] - 0.75e-6], 31.5e-6, 0.26, 1.66)
                },
                cut: front(cell[1]),
                entity: "storage rod".into(),
                cell: Some(address),
            },
        ];
        let insulation = model.find("U1 die insulation");
        Ok(Self { model, dress, array, anchors, centre, insulation, faces, bottom })
    }
    pub fn entity(&self, id: u32) -> Option<&Entity> {
        self.model.entities.get((id as usize).checked_sub(1)?)
    }
    pub fn lights(&self, s: &Studio) -> (Vec<Light>, Sky) {
        let place = |b: &SoftBox, tint: Vec3| {
            let ((st, ct), (sh, ch)) = (b.turn.sin_cos(), b.height.sin_cos());
            let to = [ch * ct, ch * st, sh];
            // It shines along u x v, back towards the board.
            let u = [-st * b.half, ct * b.half, 0.0];
            let v = [sh * ct * b.half, sh * st * b.half, -ch * b.half];
            let at = [0, 1, 2].map(|k| s.aim[k] + to[k] * s.far);
            Light { at, u, v, radiance: tint.map(|c| c * b.power), fall: 0.15 }
        };
        let g = s.glow;
        let sky = Sky {
            up: [g, 1.03 * g, 1.08 * g],
            level: [0.13 * g, 0.14 * g, 0.16 * g],
            down: [0.30 * g, 0.30 * g, 0.31 * g],
        };
        (vec![place(&s.key, [1.0, 0.965, 0.91]), place(&s.fill, [0.95, 0.98, 1.0])], sky)
    }
    /// The solids as they are, for gates: flat faces, sharp edges, nothing below and behind them.
    pub fn scene(&self, s: &Studio, cut: Option<Cut>) -> Scene {
        self.with(self.model.solids.clone(), self.model.holes.clone(), &self.array.parts, s, cut)
    }
    /// The matters an entity shows, its skin first: to the eye, or to electrons, which alone see the parts of a cell.
    pub fn matters_of(&self, entity: u32, electrons: bool) -> Vec<u32> {
        let mut out = vec![];
        let (all, cells) = if electrons {
            (&self.model.solids, &self.array.parts[..])
        } else {
            (&self.dress.solids, &[][..])
        };
        for s in all.iter().chain(cells).filter(|s| s.id == entity) {
            for m in s.skin.into_iter().chain([s.matter]) {
                if !out.contains(&m) {
                    out.push(m);
                }
            }
        }
        out
    }
    /// The same parts as the eye sees them, on a table.
    pub fn dressed(&self, o: &Orbit, s: &Studio, cut: Option<Cut>) -> Scene {
        let d = &self.dress;
        let mut out = self.with(d.solids.clone(), d.holes.clone(), &[], s, cut);
        (out.grains, out.cloths, out.relief) = (d.grains.clone(), d.cloths.clone(), Some(d.relief.clone()));
        self.furnish(&mut out, o);
        out
    }
    /// Table and wall for an eye at this place. Both fade away as it goes down to the table and below, and as a cut
    /// from below rises above the table: it takes away all that lies under it.
    pub fn furnish(&self, to: &mut Scene, o: &Orbit) {
        let high = (o.eye()[2] - self.bottom) / o.distance;
        let level =
            to.clips.iter().filter(|c| c.normal[2] < -0.5).map(|c| (c.at[2] - self.bottom) / o.distance);
        let x = (level.fold(high, |a, c| a.min(0.07 - c)) / 0.07).clamp(0.0, 1.0);
        let share = x * x * (3.0 - 2.0 * x);
        to.floor =
            (share > 0.0).then_some(Floor { z: self.bottom - 4e-6, matter: Stuff::Table as u32, share });
        let [level, high] = WALL.map(|w| [0, 1, 2].map(|k| CURTAIN[k] + (w[k] - CURTAIN[k]) * share));
        to.curtain = Some(Backdrop { level, high });
    }
    /// The view as the window shows it: in light, or from close by with electrons.
    pub fn looks(&self, o: &Orbit, s: &Studio, cut: Option<Cut>) -> Scene {
        if by_electrons(o) { self.electrons(o, s, cut) } else { self.dressed(o, s, cut) }
    }
    /// What an electron microscope shows: the solids as they are, cut open by a beam of ions, the oxide between the
    /// parts then etched back a little so that they stand out of it.
    pub fn electrons(&self, o: &Orbit, s: &Studio, cut: Option<Cut>) -> Scene {
        let mut solids = self.model.solids.clone();
        for s in solids.iter_mut().filter(|s| Some(s.id) == self.insulation) {
            // The space between the parts of a cell is full of oxide. The solvers have it as the rest of the cell.
            (s.holes, s.sunk) = ([0; 2], ETCHED);
        }
        let mut out = self.with(solids, self.model.holes.clone(), &self.array.parts, s, cut);
        (out.beam, out.targets) = (Some(beam(o, cut)), targets());
        out
    }
    fn with(
        &self,
        solids: Vec<Solid>,
        holes: Vec<Hole>,
        cells: &[Solid],
        s: &Studio,
        cut: Option<Cut>,
    ) -> Scene {
        let (lights, sky) = self.lights(s);
        let mut out = Scene::new(solids, holes, matters(), lights, sky);
        out.curtain = Some(Backdrop::even(CURTAIN));
        let a = &self.array;
        out.repeat(a.low, a.die.pitch, a.die.count, cells);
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
        parts.push(Solid { kind, centre, half, matter: stuff as u32, id, ..Default::default() });
    }
    let z = [silicon - high, silicon - deep];
    m.solids.push(Solid {
        kind: Kind::Lattice,
        centre: [middle[0], middle[1], 0.5 * (z[0] + z[1])],
        half: [0.5 * size[0], 0.5 * size[1], 0.5 * (z[1] - z[0])],
        matter: Stuff::Silicon as u32,
        ..Default::default()
    });
    Ok(Array { low, silicon, die, parts })
}
const DRAWN: &str = "layout file and layer stack";

/// The lens in front of the camera, as a photographer would name it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Optics {
    pub focal: f64,
    /// The f-number on the ring.
    pub stop: f64,
    /// Width of the sensor.
    pub sensor: f64,
    /// Size on the sensor over size in the scene.
    pub magnified: f64,
    /// Sine of half the angle under which the lens gathers light.
    pub aperture: f64,
}
/// Light in the middle of the spectrum.
const GREEN: f64 = 550e-9;
impl Optics {
    /// Below this width of the picture no lens is drawn: what is left there is smaller than light can show.
    const LEAST: [f64; 2] = [1.2e-3, 2.2e-3];
    pub fn of(o: &Orbit, cut: Option<Cut>) -> Self {
        let width = 2.0 * (0.5 * o.wide).tan() * o.distance;
        let polished = cut.is_some_and(|c| c.normal[2] == 0.0);
        if polished {
            // A stereo microscope. Its tilted head lays the sharp plane along the cut.
            let (sensor, magnified) = (22.3 * MM, 22.3 * MM / width);
            return Self { focal: 0.0, stop: 0.0, sensor, magnified, aperture: 0.05 };
        }
        // A macro lens of 100 mm on a sensor of 36 mm. At a scale of m it gathers light under m / (2 N (1 + m)).
        let (sensor, stop) = (36.0 * MM, 16.0);
        let magnified = sensor / width;
        Self {
            focal: 100.0 * MM,
            stop,
            sensor,
            magnified,
            aperture: magnified / (2.0 * stop * (1.0 + magnified)),
        }
    }
    /// The same as the tracer wants it, sharp at the place `at`.
    pub fn lens(&self, o: &Orbit, cut: Option<Cut>, at: Vec3) -> Option<Lens> {
        let width = 2.0 * (0.5 * o.wide).tan() * o.distance;
        let x = ((width - Self::LEAST[0]) / (Self::LEAST[1] - Self::LEAST[0])).clamp(0.0, 1.0);
        let radius = self.aperture * o.distance * x * x * (3.0 - 2.0 * x);
        let level = cut.filter(|c| c.normal[2] == 0.0);
        let (at, normal) = level.map_or((at, o.back()), |c| (c.at, c.normal));
        // The Airy disc as a bell curve: its standard deviation is 0.21 wavelengths over the aperture.
        let soft = 0.21 * GREEN / self.aperture / (0.5 * width);
        (radius > 0.0).then_some(Lens { radius, at, normal, soft: soft.min(1.6e-3) })
    }
}
/// Narrower than this the picture is made with electrons. The finest detail that light resolves is half a wavelength
/// over the best aperture in air, 0.95: 0.29 micrometres. Here a thousand such details fill the picture. Any closer, and
/// a picture made with light could only get larger, not sharper.
pub const SWITCH: f64 = 1000.0 * GREEN / (2.0 * 0.95);
/// Width of the picture in metres.
pub fn across(o: &Orbit) -> f64 {
    2.0 * (0.5 * o.wide).tan() * o.distance
}
pub fn by_electrons(o: &Orbit) -> bool {
    across(o) < SWITCH
}
/// Diameter of the beam: 0.8 nm at 1 kV and less above, as the makers of such microscopes promise.
const PROBE: f64 = 0.8e-9;
/// The electron microscope for an eye at this place. Its detector stands above the picture, a little to the left, and
/// turns with the eye: in a real one the sample turns.
pub fn beam(o: &Orbit, cut: Option<Cut>) -> Beam {
    let add = gnostic_frames::add;
    let scale = gnostic_frames::scale;
    let to = add(add(scale(o.right(), -0.40), scale(o.up(), 0.70)), scale(o.back(), 0.59));
    let detector = gnostic_reference::matter::unit(to);
    let above = gnostic_frames::dot(detector, o.back());
    let plane = cut.map_or([o.focus, o.back()], |c| [c.at, c.normal]);
    Beam { detector, above, lean: 0.6, far: 3.0 * across(o), gain: 0.28, stray: 1.6e-9, size: 24e-9, plane }
}
/// Electrons for each pixel of a picture at rest: 50 picoamperes for 5 microseconds.
pub const DOSE: f64 = 1500.0;
/// The camera with its lens, sharp at `at`, or at the point it turns around.
pub fn photograph(o: &Orbit, cut: Option<Cut>, at: Option<Vec3>, aspect: f64) -> Camera {
    let lens = if by_electrons(o) {
        // A beam this thin and slender is sharp everywhere. Its width is that of a bell curve at half its height.
        Some(Lens { radius: 0.0, at: o.focus, normal: o.back(), soft: PROBE / 2.355 / (0.5 * across(o)) })
    } else {
        Optics::of(o, cut).lens(o, cut, at.unwrap_or(o.focus))
    };
    Camera { lens, ..camera(o, aspect) }
}
pub fn camera(o: &Orbit, aspect: f64) -> Camera {
    Camera::look(o.eye(), o.focus, o.up(), o.wide, aspect)
}
