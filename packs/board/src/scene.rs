//! The board, its package and its parts as exact solids, ready to be drawn, cut open and picked from.
use crate::{
    copper::PLATING,
    kicad::Board,
    package::Package,
    shape::{P, Shape, apart},
};
use gnostic_frames::Vec3;
use gnostic_reference::{Hole, Kind, Layered, Matter, Solid};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

const MM: f64 = 1e-3;

/// n and k of metals, one of each per channel.
const GOLD: [[f64; 3]; 2] = [[0.048, 0.475, 1.747], [3.403, 2.231, 1.831]];
const COPPER: [[f64; 3]; 2] = [[0.418, 1.776, 1.708], [3.373, 2.596, 1.775]];
const TIN: [[f64; 3]; 2] = [[2.0; 3], [4.789, 4.348, 3.257]];

/// What a picked solid is. `id` in the drawing is its place in the list plus one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entity {
    pub name: String,
    pub kind: &'static str,
    pub net: String,
    /// Where its shape comes from.
    pub origin: &'static str,
}
/// Matters in order of precedence: where two solids share a place, the later one is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Stuff {
    Mask,
    Prepreg,
    Core,
    Substrate,
    Mould,
    Silicon,
    Oxide,
    Ceramic,
    Tin,
    Solder,
    Copper,
    Channel,
    Doped,
    GateOxide,
    Plate,
    Film,
    Rod,
    Tungsten,
    /// From here on for the eye only.
    Gold,
    /// Copper as it grew on a drilled wall, and gold over such copper.
    Wall,
    Lining,
    Ink,
    Mark,
    Table,
    /// The die's face as light sees it: oxide on silicon, and the memory array below oxide.
    Face,
    Cells,
    /// The outside of the moulding compound.
    Case,
    /// Copper foil as its bonded side looks: grown with teeth that hold the resin.
    Teeth,
}
/// How they look. `look::CARDS` says where each number comes from.
pub fn matters() -> Vec<Matter> {
    let coated = |colour, rough| Matter::Coated { colour, index: 1.5, rough, veil: [0.0; 3] };
    vec![
        // Fitted to spectra of real boards; `bench/E05/look/pigment.py`. Its own pigment throws back what stands last.
        Matter::Film {
            absorb: [34.5e3, 6.7e3, 16.9e3],
            index: 1.52,
            rough: 0.03,
            deep: 90e-6,
            own: [0.013, 0.120, 0.114],
        },
        coated([0.40, 0.31, 0.14], 0.22),
        coated([0.40, 0.31, 0.14], 0.22),
        coated([0.20, 0.23, 0.12], 0.42),
        // The black resin of a package, seen between glass balls where it is cut. Outside it is `Case`.
        coated([0.0075, 0.0072, 0.007], 0.42),
        // Silicon at about 630, 532 and 460 nm.
        Matter::Conductor { eta: [3.88, 4.15, 4.58], k: [0.019, 0.044, 0.13], rough: 0.08 },
        coated([0.035, 0.05, 0.075], 0.10),
        coated([0.36, 0.235, 0.135], 0.30),
        Matter::Conductor { eta: TIN[0], k: TIN[1], rough: 0.13 },
        Matter::Conductor { eta: TIN[0], k: TIN[1], rough: 0.05 },
        // Copper under 10 nm of its oxide; `bench/E05/look/metals.py` has the sources of all four metals.
        Matter::Conductor { eta: COPPER[0], k: COPPER[1], rough: 0.11 },
        // From here on everything is smaller than a wavelength. These colours tell the parts apart and nothing more.
        coated([0.16, 0.20, 0.42], 0.3),
        coated([0.20, 0.42, 0.62], 0.3),
        coated([0.85, 0.88, 0.90], 0.3),
        Matter::Conductor { eta: [1.05, 1.15, 1.55], k: [2.6, 1.75, 1.35], rough: 0.35 },
        coated([0.78, 0.80, 0.86], 0.25),
        Matter::Conductor { eta: [1.05, 1.15, 1.55], k: [2.6, 1.75, 1.35], rough: 0.2 },
        Matter::Conductor { eta: [3.6, 3.5, 3.3], k: [2.9, 2.73, 2.5], rough: 0.25 },
        Matter::Conductor { eta: GOLD[0], k: GOLD[1], rough: 0.20 },
        Matter::Conductor { eta: COPPER[0], k: COPPER[1], rough: 0.34 },
        Matter::Conductor { eta: GOLD[0], k: GOLD[1], rough: 0.17 },
        coated([0.80, 0.80, 0.77], 0.38),
        coated([0.315, 0.296, 0.264], 0.60),
        coated([0.33, 0.33, 0.325], 0.42),
        Matter::Layered { table: die().plain.clone(), thick: 1.0, rough: 0.004 },
        Matter::Layered { table: die().array.clone(), thick: 1.0, rough: 0.004 },
        coated([0.092, 0.092, 0.092], 0.42),
        Matter::Conductor { eta: COPPER[0], k: COPPER[1], rough: 0.34 },
    ]
}
/// What `bench/E05/look/die.py` worked out for the die's face, wavelength by wavelength.
pub struct Colours {
    pub plain: Arc<Layered>,
    pub array: Arc<Layered>,
    /// What the table of the plain face was made from: wavelengths, the index of the oxide, and n and k of silicon.
    pub nanometres: Vec<f64>,
    pub silica: Vec<f64>,
    pub silicon: Vec<[f64; 2]>,
}
pub fn die() -> &'static Colours {
    #[derive(Deserialize)]
    struct File {
        cosines: usize,
        shares: Vec<f64>,
        plain: Vec<[f32; 3]>,
        array: Vec<[f32; 3]>,
        nanometres: Vec<f64>,
        silica: Vec<f64>,
        silicon: Vec<[f64; 2]>,
    }
    static ALL: OnceLock<Colours> = OnceLock::new();
    ALL.get_or_init(|| {
        let f: File =
            serde_json::from_str(include_str!("die.json")).expect("the file is part of the program");
        let size = [f.cosines, f.shares.len()];
        let span = f.shares[size[1] - 1] - 1.0;
        let table = |values: Vec<[f32; 3]>| {
            assert_eq!(values.len(), size[0] * size[1], "die.json has a table of another size");
            Arc::new(Layered { size, span, values })
        };
        Colours {
            plain: table(f.plain),
            array: table(f.array),
            nanometres: f.nanometres,
            silica: f.silica,
            silicon: f.silicon,
        }
    })
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub solids: Vec<Solid>,
    pub holes: Vec<Hole>,
    pub entities: Vec<Entity>,
}
impl Model {
    pub fn entity(&mut self, name: String, kind: &'static str, net: &str, origin: &'static str) -> u32 {
        self.entities.push(Entity { name, kind, net: net.into(), origin });
        self.entities.len() as u32
    }
    pub fn find(&self, name: &str) -> Option<u32> {
        self.entities.iter().position(|e| e.name == name).map(|k| k as u32 + 1)
    }
    fn holes(&mut self, list: &[Hole]) -> [u32; 2] {
        let first = self.holes.len() as u32;
        self.holes.extend_from_slice(list);
        [first, list.len() as u32]
    }
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        kind: Kind,
        centre: Vec3,
        half: Vec3,
        turn: f64,
        holes: &[Hole],
        s: Stuff,
        id: u32,
    ) {
        let holes = self.holes(holes);
        self.solids.push(Solid {
            kind,
            centre,
            half,
            turn,
            holes,
            matter: s as u32,
            id,
            ..Default::default()
        });
    }
    /// A plate with openings, cut into tiles so that no ray has to look at many of them.
    fn plate(&mut self, [a, b]: [P; 2], [low, high]: [f64; 2], holes: Vec<Hole>, s: Stuff, id: u32) {
        const FEW: usize = 3;
        if holes.len() > FEW {
            // The cut nearest the middle of the list that no opening crosses.
            let mut best: Option<(usize, usize, f64)> = None;
            for k in 0..2 {
                let mut spans: Vec<[f64; 2]> =
                    holes.iter().map(|h| [h.at[k] - h.half[k], h.at[k] + h.half[k]]).collect();
                spans.sort_by(|p, q| p[0].total_cmp(&q[0]));
                let mut end = f64::MIN;
                for (n, s) in spans.iter().enumerate() {
                    if n > 0 && s[0] > end {
                        let uneven = holes.len().abs_diff(2 * n);
                        if best.is_none_or(|b| uneven < b.0) {
                            best = Some((uneven, k, 0.5 * (s[0] + end)));
                        }
                    }
                    end = end.max(s[1]);
                }
            }
            if let Some((_, k, at)) = best {
                let (below, above): (Vec<Hole>, Vec<Hole>) = holes.into_iter().partition(|h| h.at[k] < at);
                let (mut m, mut n) = (b, a);
                (m[k], n[k]) = (at, at);
                self.plate([a, m], [low, high], below, s, id);
                self.plate([n, b], [low, high], above, s, id);
                return;
            }
        }
        let mid = |p: f64, q: f64| 0.5 * (p + q);
        let centre = [mid(a[0], b[0]), mid(a[1], b[1]), mid(low, high)];
        let half = [0.5 * (b[0] - a[0]), 0.5 * (b[1] - a[1]), 0.5 * (high - low)];
        self.add(Kind::Box, centre, half, 0.0, &holes, s, id);
    }
    fn flat(&mut self, shape: &Shape, [low, high]: [f64; 2], holes: &[Hole], s: Stuff, id: u32) {
        let (z, h) = (0.5 * (low + high), 0.5 * (high - low));
        match shape {
            Shape::Disc { at, r } => {
                self.add(Kind::Rod, [at[0], at[1], z], [*r, *r, h], 0.0, holes, s, id);
            }
            Shape::Rect { at, half, angle } => {
                self.add(Kind::Box, [at[0], at[1], z], [half[0], half[1], h], *angle, holes, s, id);
            }
            Shape::Track { a, b, r } => {
                let (at, long) = ([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])], 0.5 * apart(*a, *b));
                let turn = (b[1] - a[1]).atan2(b[0] - a[0]);
                self.add(Kind::Track, [at[0], at[1], z], [long, *r, h], turn, holes, s, id);
            }
            Shape::Area(_) => {}
        }
    }
}
fn round(at: P, r: f64) -> Hole {
    Hole { at, half: [r; 2], round: true }
}

/// A filled area as a rectangle and its round openings. The file has them as 32 corners on whole
/// micrometres; the circle runs through the middle of these, at most 1.5 um from any of them.
pub fn openings(b: &Board, net: &str, corners: &[P]) -> Result<([P; 2], Vec<Hole>), String> {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in corners {
        for k in 0..2 {
            (low[k], high[k]) = (low[k].min(p[k]), high[k].max(p[k]));
        }
    }
    let edge = |p: &P| (0..2).any(|k| (p[k] - low[k]).abs() < 1e-9 || (p[k] - high[k]).abs() < 1e-9);
    let mut found: Vec<(P, Vec<f64>)> = vec![];
    for v in b.barrels.iter().filter(|v| v.net != net) {
        if (0..2).all(|k| v.hole.at[k] > low[k] && v.hole.at[k] < high[k]) {
            found.push((v.hole.at, vec![]));
        }
    }
    for p in corners.iter().filter(|p| !edge(p)) {
        let near = found.iter_mut().min_by(|a, b| apart(a.0, *p).total_cmp(&apart(b.0, *p)));
        let near = near.ok_or("a corner belongs to no opening")?;
        near.1.push(apart(near.0, *p));
    }
    let mut holes = vec![];
    for (at, mut far) in found {
        let most = far.iter().copied().fold(0.0, f64::max);
        // A slit may meet the outline between two corners. It then adds a point on the straight line between them.
        let line = most * (std::f64::consts::PI / 32.0).cos();
        far.retain(|r| *r > most - 3e-6 || (r - line).abs() > 1.5e-6);
        let least = far.iter().copied().fold(f64::MAX, f64::min);
        if far.len() < 32 || most - least > 3e-6 {
            return Err(format!(
                "the opening at {at:?} is not round: {least} to {most} m, {} corners",
                far.len()
            ));
        }
        holes.push(round(at, 0.5 * (least + most)));
    }
    Ok(([low, high], holes))
}

/// Body length, width, height and terminal length in millimetres of the chip capacitors, by the size in their value.
pub(crate) fn body(value: &str) -> Option<[f64; 4]> {
    match value.rsplit('-').next()? {
        "0603" => Some([1.6, 0.8, 0.8, 0.35]),
        "1206" => Some([3.2, 1.6, 1.6, 0.5]),
        _ => None,
    }
}

const FILE: &str = "board file";
const PACKAGE: &str = "package file";
const USUAL: &str = "usual size of this case, not in the board file";

pub fn model(b: &Board, p: &Package) -> Result<Model, String> {
    let mut m = Model::default();
    let wall = |v: &crate::kicad::Barrel| round(v.hole.at, v.hole.diameter / 2.0 + PLATING);
    let walls: Vec<Hole> = b.barrels.iter().map(wall).collect();
    // Copper, layer by layer.
    for c in &b.copper {
        let l = b.layer(&c.layer);
        let span = [l.bottom(), l.top];
        let kind = if c.id.starts_with("plane") {
            "plane"
        } else if c.id.starts_with("track") {
            "track"
        } else {
            "pad"
        };
        // A plane is already named after its layer.
        let name = if c.id.ends_with(&c.layer) { c.id.clone() } else { format!("{} {}", c.id, c.layer) };
        let id = m.entity(name, kind, &c.net, FILE);
        if let Some(blocks) = c.shape.blocks() {
            // Around the parts on the top. Barrels of the same net pass through and touch.
            for s in blocks {
                let through = |h: &&Hole| s.outside(h.at) < h.half[0];
                let own: Vec<Hole> = walls.iter().filter(through).copied().collect();
                match s {
                    Shape::Rect { at, half, angle: 0.0 } => {
                        let ends = [[at[0] - half[0], at[1] - half[1]], [at[0] + half[0], at[1] + half[1]]];
                        m.plate(ends, span, own, Stuff::Copper, id);
                    }
                    _ => m.flat(&s, span, &own, Stuff::Copper, id),
                }
            }
        } else if let Shape::Area(corners) = &c.shape {
            let (outer, mut holes) = openings(b, &c.net, corners)?;
            // Barrels of the same net pass through and touch.
            let inside = |h: &Hole| (0..2).all(|k| h.at[k] > outer[0][k] && h.at[k] < outer[1][k]);
            let mine = b.barrels.iter().filter(|v| v.net == c.net).map(wall).filter(inside);
            holes.extend(mine);
            m.plate(outer, span, holes, Stuff::Copper, id);
        } else {
            let own: Vec<Hole> = walls.iter().filter(|h| c.shape.holds(h.at)).copied().collect();
            m.flat(&c.shape, span, &own, Stuff::Copper, id);
        }
    }
    let copper: Vec<&crate::kicad::Layer> = b.layers.iter().filter(|l| l.copper).collect();
    let (top, bottom) = (copper.first().ok_or("no copper")?.top, copper.last().ok_or("no copper")?.bottom());
    for v in &b.barrels {
        let id = m.entity(format!("{} barrel", v.id), "barrel", &v.net, FILE);
        let (z, h) = (0.5 * (top + bottom), 0.5 * (top - bottom));
        let r = v.hole.diameter / 2.0;
        let bore = [round(v.hole.at, r)];
        let at = [v.hole.at[0], v.hole.at[1], z];
        m.add(Kind::Rod, at, [r + PLATING, r + PLATING, h], 0.0, &bore, Stuff::Copper, id);
    }
    // Laminates. Resin flows into the gaps of the inner copper, so each reaches to the core's face beside it.
    let glue: Vec<usize> = (0..b.layers.len()).filter(|k| b.layers[*k].material == "glass epoxy").collect();
    for (n, k) in glue.iter().enumerate() {
        let l = &b.layers[*k];
        let core = n > 0 && n + 1 < glue.len();
        let low = if n == 0 { b.layers[k + 1].bottom() } else { l.bottom() };
        let high = if n + 1 == glue.len() { b.layers[k - 1].top } else { l.top };
        let id = m.entity(l.name.clone(), "laminate", "", FILE);
        let s = if core { Stuff::Core } else { Stuff::Prepreg };
        m.plate(b.outline, [low, high], walls.clone(), s, id);
    }
    // Mask, open over every pad of a part and closed over vias.
    for (mask, side) in [("F.Mask", "F.Cu"), ("B.Mask", "B.Cu")] {
        let (l, c) = (b.layer(mask), b.layer(side));
        let mut holes = vec![];
        let bare = if mask == "F.Mask" { &b.bare[..] } else { &[] };
        for shape in bare {
            holes.push(match shape {
                Shape::Disc { at, r } => round(*at, *r),
                Shape::Rect { at, half, .. } => Hole { at: *at, half: *half, round: false },
                _ => continue,
            });
        }
        for pad in b.on(side).filter(|c| c.id.contains('.')) {
            // A larger opening takes in all of its own.
            if bare.iter().any(|o| pad.shape.outline().iter().all(|p| o.holds(*p))) {
                continue;
            }
            let grow = b.mask_clearance;
            holes.push(match &pad.shape {
                Shape::Disc { at, r } => round(*at, r + grow),
                Shape::Rect { at, half, angle } => {
                    let quarter = angle / std::f64::consts::FRAC_PI_2;
                    if (quarter - quarter.round()).abs() > 1e-9 {
                        return Err(format!("{}: only pads turned by quarters are supported", pad.id));
                    }
                    let odd = quarter.round() as i64 % 2 != 0;
                    let half = if odd { [half[1], half[0]] } else { *half };
                    Hole { at: *at, half: half.map(|h| h + grow), round: false }
                }
                _ => continue,
            });
        }
        let id = m.entity(mask.into(), "solder mask", "", FILE);
        let span = [l.bottom().min(c.bottom()), l.top.max(c.top)];
        m.plate(b.outline, span, holes, Stuff::Mask, id);
    }
    bevel(&mut m, b)?;
    chips(&mut m, b);
    package(&mut m, b, p, "U1")?;
    Ok(m)
}
/// The edge at the connector, ground at 30 degrees from both faces so that the board slides into its socket. The board
/// file says that it is slanted; how far is usual for this thickness.
const BEVEL: [f64; 2] = [0.5 * MM, 0.29 * MM];
fn bevel(m: &mut Model, b: &Board) -> Result<(), String> {
    let [low, high] = b.outline;
    let end = |s: &Shape| matches!(s, Shape::Rect { at, half, .. } if at[0] + half[0] > high[0] - 1e-9);
    if !b.bevelled {
        return Ok(());
    }
    if !b.bare.iter().any(end) {
        return Err("a slanted edge is only modelled at a connector on the right".into());
    }
    let [deep, fall] = BEVEL;
    let edge = high[0] - deep;
    for s in &mut m.solids {
        let kind = m.entities.get((s.id as usize).wrapping_sub(1)).map_or("", |e| e.kind);
        if matches!(kind, "laminate" | "solder mask") && s.centre[0] + s.half[0] > edge {
            let from = s.centre[0] - s.half[0];
            (s.centre[0], s.half[0]) = (0.5 * (from + edge), 0.5 * (edge - from));
        }
    }
    let ids = ["dielectric 1", "dielectric 2", "dielectric 3"].map(|n| m.find(n));
    let [Some(over), Some(core), Some(under)] = ids else {
        return Err("the laminate has no three parts".into());
    };
    let (top, bottom) = (b.layer("dielectric 1").top, b.layer("dielectric 3").bottom());
    let y = 0.5 * (low[1] + high[1]);
    // Boxes that reach a little into the laminate, where nobody sees their other sides.
    let mut strip = |[a, z]: [f64; 2], [from, to]: [f64; 2], lean: f64, s: Stuff, id: u32| {
        m.solids.push(Solid {
            centre: [0.5 * (from + to), y, 0.5 * (a + z)],
            half: [0.5 * (to - from), 0.5 * (high[1] - low[1]) - 0.5 * lean.abs() * (z - a), 0.5 * (z - a)],
            matter: s as u32,
            id,
            lean,
            ..Default::default()
        });
    };
    let slant = [edge - deep, high[0] - 0.5 * deep];
    strip([top - fall, top], slant, deep / fall, Stuff::Prepreg, over);
    strip([bottom + fall, top - fall], [edge - deep, high[0]], 0.0, Stuff::Core, core);
    strip([bottom, bottom + fall], slant, -deep / fall, Stuff::Prepreg, under);
    Ok(())
}

fn chips(m: &mut Model, b: &Board) {
    let part = |f: &crate::kicad::Placement, x: f64, y: f64| {
        let (s, c) = f.angle.sin_cos();
        [f.at[0] + c * x - s * y, f.at[1] + s * x + c * y]
    };
    for f in &b.parts {
        let Some([long, wide, high, end]) = body(&f.value).map(|s| s.map(|v| v * MM)) else { continue };
        let id = m.entity(format!("{} body", f.reference), "capacitor", "", USUAL);
        let film = 0.03 * MM;
        let at = part(f, 0.0, 0.0);
        let half = [long / 2.0 - end, wide / 2.0 * 0.97, high / 2.0 * 0.97];
        m.add(Kind::Box, [at[0], at[1], film + high / 2.0], half, f.angle, &[], Stuff::Ceramic, id);
        for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
            let at = part(f, side * (long - end) / 2.0, 0.0);
            let name = format!("{}.{}", f.reference, k + 1);
            let net =
                b.copper.iter().find(|c| c.id == name && c.layer == "F.Cu").map_or("", |c| c.net.as_str());
            let id = m.entity(format!("{name} terminal"), "terminal", net, USUAL);
            m.add(
                Kind::Box,
                [at[0], at[1], film + high / 2.0],
                [end / 2.0, wide / 2.0, high / 2.0],
                f.angle,
                &[],
                Stuff::Tin,
                id,
            );
            let id = m.entity(format!("{name} joint"), "solder", net, USUAL);
            m.add(
                Kind::Box,
                [at[0], at[1], film / 2.0],
                [end / 2.0, wide / 2.0, film / 2.0],
                f.angle,
                &[],
                Stuff::Solder,
                id,
            );
        }
    }
}

/// Heights of the package's faces above the board's copper, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Faces {
    pub substrate: [f64; 2],
    pub traces: f64,
    pub die: [f64; 2],
    pub top: f64,
}
impl Faces {
    pub fn of(p: &Package) -> Self {
        let low = p.ball.height * MM;
        let high = low + p.substrate.thickness * MM;
        let traces = high + p.traces.thickness * MM;
        let die = traces + p.bump.height * MM;
        Self {
            substrate: [low, high],
            traces,
            die: [die, die + p.die.thickness * MM],
            top: die + p.mould.thickness * MM,
        }
    }
}
fn package(m: &mut Model, b: &Board, p: &Package, reference: &str) -> Result<(), String> {
    let seat = b.part(reference).ok_or(format!("the board has no part {reference}"))?;
    if seat.angle != 0.0 {
        return Err("only an unturned package is supported".into());
    }
    let on = |at: P| [seat.at[0] + at[0] * MM, seat.at[1] + at[1] * MM];
    let f = Faces::of(p);
    let slab = |m: &mut Model, name: &str, at: P, size: P, [low, high]: [f64; 2], s: Stuff| {
        let id = m.entity(format!("{reference} {name}"), "package", "", PACKAGE);
        let half = [size[0] * MM / 2.0, size[1] * MM / 2.0, 0.5 * (high - low)];
        let at = on(at);
        m.add(Kind::Box, [at[0], at[1], 0.5 * (low + high)], half, 0.0, &[], s, id);
    };
    slab(m, "substrate", [0.0; 2], p.substrate.size, f.substrate, Stuff::Substrate);
    // The moulding compound leaves room for the die: below it, above it and on its four sides.
    let id = m.entity(format!("{reference} mould"), "package", "", PACKAGE);
    let (outer, inner) = (p.mould.size.map(|s| s * MM / 2.0), p.die.size.map(|s| s * MM / 2.0));
    let mut fill = |x: [f64; 2], y: [f64; 2], z: [f64; 2]| {
        let mid = |r: [f64; 2]| 0.5 * (r[0] + r[1]);
        let half = |r: [f64; 2]| 0.5 * (r[1] - r[0]);
        let at = [seat.at[0] + mid(x), seat.at[1] + mid(y), mid(z)];
        m.add(Kind::Box, at, [half(x), half(y), half(z)], 0.0, &[], Stuff::Mould, id);
    };
    let [ox, oy] = outer;
    let [x, y] = [0, 1].map(|k| [-1.0, 1.0].map(|s| p.die.at[k] * MM + s * inner[k]));
    fill([-ox, ox], [-oy, oy], [f.substrate[1], f.die[0]]);
    fill([-ox, ox], [-oy, oy], [f.die[1], f.top]);
    fill([-ox, x[0]], [-oy, oy], f.die);
    fill([x[1], ox], [-oy, oy], f.die);
    fill(x, [-oy, y[0]], f.die);
    fill(x, [y[1], oy], f.die);
    slab(m, "die", p.die.at, p.die.size, f.die, Stuff::Silicon);
    for c in &p.balls {
        let name = |what: &str| format!("{reference}.{} {what}", c.id);
        let at = on(c.at);
        let id = m.entity(name("ball"), "solder", &c.net, PACKAGE);
        let (r, h) = (p.ball.diameter * MM / 2.0, p.ball.height * MM / 2.0);
        m.add(Kind::Ball, [at[0], at[1], h], [r, r, h], 0.0, &[], Stuff::Solder, id);
        let id = m.entity(name("package pad"), "pad", &c.net, PACKAGE);
        let pad = Shape::Disc { at, r: p.ball.pad_diameter * MM / 2.0 };
        m.flat(
            &pad,
            [f.substrate[0], f.substrate[0] + p.substrate.pad_thickness * MM],
            &[],
            Stuff::Copper,
            id,
        );
        let id = m.entity(name("package via"), "via", &c.net, PACKAGE);
        m.flat(
            &Shape::Disc { at, r: p.substrate.via_diameter * MM / 2.0 },
            f.substrate,
            &[],
            Stuff::Copper,
            id,
        );
        let id = m.entity(name("trace"), "trace", &c.net, PACKAGE);
        let route = p.route(&c.id)?;
        for [a, b] in route.legs() {
            let leg = Shape::Track { a: on(a), b: on(b), r: route.width * MM / 2.0 };
            m.flat(&leg, [f.substrate[1], f.traces], &[], Stuff::Copper, id);
        }
    }
    for c in &p.bumps {
        let id = m.entity(format!("{reference}.{} bump", c.id), "bump", &c.net, PACKAGE);
        let post = Shape::Disc { at: on(c.at), r: p.bump.diameter * MM / 2.0 };
        m.flat(&post, [f.traces, f.die[0]], &[], Stuff::Copper, id);
    }
    Ok(())
}
