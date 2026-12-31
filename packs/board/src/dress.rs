//! What the eye sees and no solver reads: rounded parts, solder that has wetted its pads, a mask that follows the
//! copper, ink, laser marks, glass cloth. The solids of `scene::model` stay as they are; this makes a second set.
use crate::{
    kicad::Board,
    package::{Marking, Package},
    scene::{Faces, Model, Stuff, body},
    shape::Shape,
};
use gnostic_reference::{Cloth, Grain, Hole, Kind, Pattern, Relief, Sight, Solid, relief::noise};
use std::sync::Arc;

const MM: f64 = 1e-3;
const UM: f64 = 1e-6;

/// The second set, and everything else the renderer needs to know about it.
#[derive(Clone, Debug)]
pub struct Dress {
    pub solids: Vec<Solid>,
    pub holes: Vec<Hole>,
    pub grains: Vec<Grain>,
    pub cloths: Vec<Cloth>,
    pub relief: Arc<Relief>,
}
/// What was added to an entity for the eye only.
pub fn note(kind: &str, name: &str) -> Option<&'static str> {
    Some(match kind {
        "capacitor" | "terminal" => "rounded edges, lumpy ends, and that it sits a little askew",
        "solder" if name.ends_with("joint") => "the shape of the fillet, and how far it climbed",
        "solder" => "the grain of the solder, and the grey seam at its pads",
        "package" if name.ends_with("substrate") => "the glass cloth inside",
        "solder mask" => "the steps and waves of its upper face",
        "track" | "pad" => "sloped sides and rounded edges",
        "barrel" => "rough walls, and the line between foil and plating",
        "laminate" => "the glass cloth inside, and how far the edge at the connector is slanted",
        "legend" => "the thickness and rim of the ink",
        "package" if name.ends_with("mould") => "filler grain and laser marks",
        "insulator" | "cell" => "the oxide is a little thicker here and thinner there",
        _ => return None,
    })
}
/// The same where the picture is made with electrons.
pub fn note_electrons(kind: &str) -> Option<&'static str> {
    match kind {
        "cell" => Some("edges that stray by a nanometre, and the crystals of the metals"),
        "insulator" => Some("it is etched back by 80 nm, so that the parts stand out of it"),
        _ => None,
    }
}

/// A 2116 cloth in each half of a prepreg and five layers of 7628 in the core: a usual build for these thicknesses.
/// Yarns per inch and thickness as in Isola's list of glass fabrics, filaments after the yarns' letters in ASTM D578.
struct Style {
    count: [f64; 2],
    thick: f64,
    filament: f64,
}
const THIN: Style = Style { count: [60.0, 58.0], thick: 94.0 * UM, filament: 7.0 * UM };
const THICK: Style = Style { count: [44.0, 31.0], thick: 173.0 * UM, filament: 9.0 * UM };
/// Three layers of 1080 in the substrate of the package, which the package file leaves open.
const FINE: Style = Style { count: [60.0, 47.0], thick: 64.0 * UM, filament: 5.0 * UM };
fn cloths(b: &Board, p: &Package) -> Vec<Cloth> {
    let glue: Vec<_> = b.layers.iter().filter(|l| l.material == "glass epoxy").collect();
    let mut out = vec![];
    for (n, l) in glue.iter().enumerate() {
        let core = n > 0 && n + 1 < glue.len();
        let (s, plies) = if core { (THICK, 5) } else { (THIN, 2) };
        plies_of(&mut out, [l.bottom(), l.thickness], s, plies);
    }
    let [low, high] = Faces::of(p).substrate;
    plies_of(&mut out, [low, high - low], FINE, 3);
    out
}
fn plies_of(out: &mut Vec<Cloth>, [bottom, thickness]: [f64; 2], s: Style, plies: usize) {
    for k in 0..plies {
        let room = thickness / plies as f64;
        let middle = bottom + room * (k as f64 + 0.5);
        // Each layer lands where it lands: up to the two yarns after which the weave repeats.
        let loose = |c: f64| 2.0 * ((out.len() as f64 * 12.9898 + c).sin() * 43758.5453).rem_euclid(1.0);
        // Yarns that run along y are the warp here.
        let pitch = s.count.map(|c| 25.4 * MM / c);
        out.push(Cloth {
            middle,
            half: 0.5 * s.thick.min(0.94 * room),
            pitch,
            width: pitch.map(|p| 0.90 * p),
            shift: [loose(3.1) * pitch[0], loose(8.7) * pitch[1]],
            filament: s.filament,
        });
    }
}

/// Thickness of the dry mask where nothing lies below it. With this the middle of a track 0.2 mm wide keeps the 20 µm that the
/// board file gives for copper.
const COAT: f64 = 35.0 * UM;
/// Share of the wet coat that stays when it dries. The rest leaves, and the face sinks more where the coat was thicker.
const SOLIDS: f64 = 0.55;
/// How far the wet coat evens itself out, as the width of a bell curve, and how much of that curve's curvature is taken off
/// again: together they follow the levelling equation to 0.3 to 0.8 µm, `bench/E05/look/mask.py`.
const LEVELLED: f64 = 466.0 * UM;
const SHARPER: f64 = 0.597;
const STEP: f64 = 40.0 * UM;
/// Height of the cloth's check in the mask. No measurement was found: just enough to be seen under a grazing lamp.
const WEAVE: f64 = 0.35 * UM;
/// Height of the mask's upper face, and how much copper the light in the laminate meets. The mask was liquid once: it flowed off
/// the tracks into the spaces beside them, then dried and sank. It sinks into closed vias and shows the cloth below it as waves.
fn film(b: &Board) -> Relief {
    let copper = b.layer("F.Cu");
    let [low, high] = b.outline;
    let count = [0, 1].map(|k| ((high[k] - low[k]) / STEP).round() as usize + 1);
    let at = |i: usize, j: usize| [low[0] + i as f64 * STEP, low[1] + j as f64 * STEP];
    let mut cover = vec![0.0f64; count[0] * count[1]];
    // Places beside the rim of a filled area, and how far away it is.
    let mut rim = std::collections::HashMap::new();
    for c in b.on("F.Cu") {
        let (mid, reach) = match &c.shape {
            Shape::Disc { at, r } => (*at, *r),
            Shape::Rect { at, half, .. } => (*at, half[0].hypot(half[1])),
            Shape::Track { a, b, r } => {
                ([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])], 0.5 * crate::shape::apart(*a, *b) + r)
            }
            Shape::Area(p) => {
                rim.clear();
                for (k, a) in p.iter().enumerate() {
                    let b = p[(k + 1) % p.len()];
                    let near = |k: usize, v: f64| ((v - low[k]) / STEP).max(0.0) as usize;
                    let [x, y] = [0, 1].map(|k| {
                        near(k, a[k].min(b[k]) - 2.0 * STEP)
                            ..=near(k, a[k].max(b[k]) + 3.0 * STEP).min(count[k] - 1)
                    });
                    for j in y {
                        for i in x.clone() {
                            let far = Shape::Track { a: *a, b, r: 0.0 }.outside(at(i, j));
                            let least = rim.entry([i, j]).or_insert(far);
                            *least = far.min(*least);
                        }
                    }
                }
                let ends = p.iter().fold([[f64::MAX; 2], [f64::MIN; 2]], |[low, high], q| {
                    [[0, 1].map(|k| low[k].min(q[k])), [0, 1].map(|k| high[k].max(q[k]))]
                });
                let mid = [0, 1].map(|k| 0.5 * (ends[0][k] + ends[1][k]));
                (mid, 0.5 * crate::shape::apart(ends[0], ends[1]))
            }
        };
        let from = [0, 1].map(|k| ((mid[k] - reach - low[k]) / STEP - 2.0).max(0.0) as usize);
        let to = [0, 1].map(|k| (((mid[k] + reach - low[k]) / STEP + 3.0) as usize).min(count[k] - 1));
        for j in from[1]..=to[1] {
            for i in from[0]..=to[0] {
                let to = &mut cover[j * count[0] + i];
                let part = match &c.shape {
                    Shape::Area(_) => {
                        let far = rim.get(&[i, j]).copied().unwrap_or(f64::MAX);
                        share(if c.shape.holds(at(i, j)) { -far } else { far })
                    }
                    s => share(s.outside(at(i, j))),
                };
                *to = f64::max(*to, part);
            }
        }
    }
    let (even, settled) = settle(&cover, count);
    let ground = copper.bottom() + COAT;
    let mut out = vec![0.0; cover.len()];
    let holes: Vec<_> = b.barrels.iter().filter(|v| !v.id.contains('.')).collect();
    rows(&mut out, count[0], |j, row| {
        for (i, to) in row.iter_mut().enumerate() {
            let p = at(i, j);
            let c = even[j * count[0] + i];
            // What is left of the outer cloth after the coat has levelled itself, weaker where copper bridges it.
            // Where one yarn lies over the other its neighbours lie under it, so it shows as a check and not as lines.
            let pitch = THIN.count.map(|c| 25.4 * MM / c);
            let (wander, g) = noise([p[0] / 2.3e-3, p[1] / 1.7e-3, 0.0], 93);
            let [u, v] = [0, 1].map(|k| (std::f64::consts::PI * (p[k] / pitch[k] + 0.35 * g[k])).cos());
            let cloth = (1.0 - 0.6 * c) * WEAVE * (1.0 + 0.6 * wander) * u * v;
            let coat = 0.5 * UM * noise([p[0] / 2.6e-3, p[1] / 2.6e-3, 0.0], 91).0
                + 0.05 * UM * noise([p[0] / 210e-6, p[1] / 210e-6, 0.0], 92).0;
            *to = ground + copper.thickness * settled[j * count[0] + i] + cloth + coat;
        }
    });
    for v in holes {
        let r = 0.5 * v.hole.diameter;
        let from = [0, 1].map(|k| ((v.hole.at[k] - 4.0 * r - low[k]) / STEP).max(0.0) as usize);
        let to = [0, 1].map(|k| (((v.hole.at[k] + 4.0 * r - low[k]) / STEP) as usize).min(count[k] - 1));
        for j in from[1]..=to[1] {
            for i in from[0]..=to[0] {
                let d = crate::shape::apart(at(i, j), v.hole.at) / r;
                out[j * count[0] + i] -= 0.30 * r * (-(d / 0.72).powi(4)).exp();
            }
        }
    }
    let mut film = Relief::of(low, STEP, count.map(|n| n as u32), &out);
    film.around = around(&cover, count, film.sparse().map(|n| n as usize));
    film
}
/// Share of copper around a value of the grid that lies this far outside a straight edge, as a mean over three steps that fades
/// outwards. With a sharper one the light runs along slanted edges as a row of dots.
fn share(outside: f64) -> f64 {
    let x = (outside / STEP).clamp(-1.5, 1.5);
    let far = (1.5 - x.abs()).powi(3) / 6.0;
    if x.abs() < 0.5 {
        0.5 - 0.75 * x + x.powi(3) / 3.0
    } else if x > 0.0 {
        far
    } else {
        1.0 - far
    }
}
/// What a wet coat makes of copper that covers this much of each cell: the copper as the coat rounds it off, and how high the dry
/// face lies above an even coat, in heights of the copper.
fn settle(cover: &[f64], count: [usize; 2]) -> (Vec<f64>, Vec<f64>) {
    // Two passes of a bell curve, along x and along y. Beyond the board the last value goes on.
    let reach = (3.0 * LEVELLED / STEP).ceil() as usize;
    let bell: Vec<f64> = (0..=2 * reach)
        .map(|k| (-0.5 * ((k as f64 - reach as f64) * STEP / LEVELLED).powi(2)).exp())
        .collect();
    let all: f64 = bell.iter().sum();
    let add =
        |row: &mut [f64], w: f64, from: &[f64]| row.iter_mut().zip(from).for_each(|(to, v)| *to += w * v);
    let mut along = vec![0.0; cover.len()];
    rows(&mut along, count[0], |j, row| {
        let from = &cover[j * count[0]..][..count[0]];
        let mut wide = vec![from[0]; reach];
        wide.extend(from);
        wide.resize(count[0] + 2 * reach, from[count[0] - 1]);
        bell.iter().enumerate().for_each(|(n, w)| add(row, w / all, &wide[n..]));
    });
    let mut even = vec![0.0; cover.len()];
    rows(&mut even, count[0], |j, row| {
        for (n, w) in bell.iter().enumerate() {
            let k = (j + n).saturating_sub(reach).min(count[1] - 1);
            add(row, w / all, &along[k * count[0]..][..count[0]]);
        }
    });
    let at = |x: i64, y: i64| {
        let [x, y] = [(x, count[0]), (y, count[1])].map(|(v, n)| v.clamp(0, n as i64 - 1) as usize);
        even[y * count[0] + x]
    };
    let mut out = vec![0.0; cover.len()];
    rows(&mut out, count[0], |j, row| {
        for (i, to) in row.iter_mut().enumerate() {
            let (x, y) = (i as i64, j as i64);
            let bent = at(x - 1, y) + at(x + 1, y) + at(x, y - 1) + at(x, y + 1) - 4.0 * at(x, y);
            let wet = at(x, y) - SHARPER * (LEVELLED / STEP).powi(2) * bent;
            *to = (1.0 - SOLIDS) * cover[j * count[0] + i] + SOLIDS * wet;
        }
    });
    (even, out)
}
/// How far light wanders in the laminate above a plane of copper: along a straight edge its loss falls by e over this length.
/// From `bench/E05/look/laminate.py`.
const WANDERS: f64 = 169.0 * UM;
/// The share of copper that wandering light meets, u - WANDERS² Δu = cover, on every second place. Solved by going over the places
/// in turn and correcting each a little too far, until nothing moves.
fn around(cover: &[f64], fine: [usize; 2], count: [usize; 2]) -> Vec<u16> {
    let [wide, deep] = count;
    let mut here = vec![0.0; wide * deep];
    rows(&mut here, wide, |j, row| {
        for (i, to) in row.iter_mut().enumerate() {
            for (dy, v) in [(-1, 0.25), (0, 0.5), (1, 0.25)] {
                for (dx, w) in [(-1, 0.25), (0, 0.5), (1, 0.25)] {
                    let [x, y] = [(2 * i as i64 + dx, fine[0]), (2 * j as i64 + dy, fine[1])]
                        .map(|(k, n)| k.clamp(0, n as i64 - 1) as usize);
                    *to += v * w * cover[y * fine[0] + x];
                }
            }
        }
    });
    let far = (WANDERS / (2.0 * STEP)).powi(2);
    let slow: f64 = 4.0 * far / (1.0 + 4.0 * far);
    let over = 2.0 / (1.0 + (1.0 - slow * slow).sqrt());
    let mut u = here.clone();
    for _ in 0..16 {
        for j in 0..deep {
            for i in 0..wide {
                let k = j * wide + i;
                let beside = u[k - usize::from(i > 0)]
                    + u[k + usize::from(i + 1 < wide)]
                    + u[if j > 0 { k - wide } else { k }]
                    + u[if j + 1 < deep { k + wide } else { k }];
                u[k] += over * ((here[k] + far * beside) / (1.0 + 4.0 * far) - u[k]);
            }
        }
    }
    u.iter().map(|x| (65535.0 * x.clamp(0.0, 1.0)).round() as u16).collect()
}
/// Fill a grid row by row on all cores.
fn rows(out: &mut [f64], wide: usize, fill: impl Fn(usize, &mut [f64]) + Sync) {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let each = (out.len() / wide).div_ceil(cores).max(1);
    std::thread::scope(|s| {
        for (n, part) in out.chunks_mut(each * wide).enumerate() {
            let fill = &fill;
            s.spawn(move || part.chunks_mut(wide).enumerate().for_each(|(k, row)| fill(n * each + k, row)));
        }
    });
}

/// Bumps, patches and specks of every matter, in the order of [`Stuff`].
pub fn grains() -> Vec<Grain> {
    let mut all = vec![Grain::default(); crate::scene::matters().len()];
    let mut set = |s: Stuff, g: Grain| all[s as usize] = g;
    let none = Grain::default();
    // The film's waves are in its relief. On it lies the dust of an ordinary room.
    set(
        Stuff::Mask,
        Grain {
            bumps: [[60.0 * UM, 0.006], [9.0 * UM, 0.012]],
            specks: [220.0 * UM, 0.0032],
            dust: [0.27, 0.265, 0.245],
            ..none
        },
    );
    let laminate = Grain {
        bumps: [[24.0 * UM, 0.03], [6.0 * UM, 0.05]],
        patches: [420.0 * UM, 0.03],
        pattern: Pattern::Laminate,
        ..none
    };
    set(Stuff::Prepreg, laminate);
    set(Stuff::Core, laminate);
    set(
        Stuff::Substrate,
        Grain {
            bumps: [[24.0 * UM, 0.03], [6.0 * UM, 0.05]],
            patches: [420.0 * UM, 0.03],
            pattern: Pattern::Covered,
            ..none
        },
    );
    // Fused silica filler up to some tens of micrometres, just below and at the skin.
    let compound = Grain {
        bumps: [[55.0 * UM, 0.055], [16.0 * UM, 0.13]],
        patches: [240.0 * UM, 0.10],
        specks: [38.0 * UM, 0.20],
        dust: [0.035, 0.034, 0.032],
        ..none
    };
    set(Stuff::Case, compound);
    set(Stuff::Mould, Grain { pattern: Pattern::Filled, ..compound });
    set(
        Stuff::Ceramic,
        Grain {
            bumps: [[70.0 * UM, 0.035], [11.0 * UM, 0.06]],
            patches: [120.0 * UM, 0.08],
            specks: [46.0 * UM, 0.10],
            dust: [0.62, 0.50, 0.36],
            ..none
        },
    );
    set(
        Stuff::Tin,
        Grain { bumps: [[210.0 * UM, 0.045], [13.0 * UM, 0.025]], patches: [90.0 * UM, 0.12], ..none },
    );
    set(
        Stuff::Solder,
        Grain {
            bumps: [[260.0 * UM, 0.03], [24.0 * UM, 0.010]],
            patches: [70.0 * UM, 0.15],
            pattern: Pattern::Solder,
            ..none
        },
    );
    set(
        Stuff::Copper,
        Grain {
            bumps: [[34.0 * UM, 0.025], [5.0 * UM, 0.03]],
            patches: [28.0 * UM, 0.20],
            pattern: Pattern::Copper,
            ..none
        },
    );
    set(
        Stuff::Gold,
        Grain { bumps: [[190.0 * UM, 0.010], [6.0 * UM, 0.075]], patches: [30.0 * UM, 0.24], ..none },
    );
    set(
        Stuff::Wall,
        Grain { bumps: [[75.0 * UM, 0.16], [15.0 * UM, 0.20]], patches: [60.0 * UM, 0.20], ..none },
    );
    set(
        Stuff::Teeth,
        // The slopes of the waves by which a cut shows this side stray.
        Grain { bumps: [[31.0 * UM, 0.05], [5.2 * UM, 0.63]], patches: [28.0 * UM, 0.20], ..none },
    );
    set(
        Stuff::Lining,
        Grain { bumps: [[150.0 * UM, 0.14], [24.0 * UM, 0.045]], patches: [60.0 * UM, 0.12], ..none },
    );
    set(
        Stuff::Ink,
        Grain { bumps: [[40.0 * UM, 0.06], [8.0 * UM, 0.09]], patches: [110.0 * UM, 0.05], ..none },
    );
    set(
        Stuff::Mark,
        Grain { bumps: [[22.0 * UM, 0.20], [9.0 * UM, 0.25]], patches: [34.0 * UM, 0.30], ..none },
    );
    set(
        Stuff::Table,
        Grain { bumps: [[260.0 * UM, 0.008], [40.0 * UM, 0.03]], patches: [900.0 * UM, 0.02], ..none },
    );
    // Polishing leaves the oxide thicker here and thinner there.
    for s in [Stuff::Face, Stuff::Cells] {
        set(s, Grain { patches: [700.0 * UM, 0.02], ..none });
    }
    all
}

/// Solids for the eye from those of the model, whose entities they keep. `m` gains entities for ink and marks.
pub fn dress(m: &mut Model, b: &Board, p: &Package, marks: &Marking) -> Result<Dress, String> {
    let mut out = Model { entities: m.entities.clone(), ..m.clone() };
    let (top, bottom) = (b.layer("F.Cu"), b.layer("B.Cu"));
    let relief = Arc::new(film(b));
    // Half of an outer layer is the foil it began with, the other half was plated on.
    let half = 0.5 * top.thickness;
    let entity = |id: u32| (id as usize).checked_sub(1).and_then(|k| m.entities.get(k));
    let mut solids = vec![];
    for s in &out.solids {
        let mut s = *s;
        let Some(e) = entity(s.id) else {
            solids.push(s);
            continue;
        };
        let open = e.name.contains('.') && !e.name.starts_with("plane");
        match e.kind {
            "track" | "pad" | "plane" if !e.name.starts_with("U1.") || e.name.ends_with(".Cu") => {
                let face = s.centre[2] + s.half[2];
                if (face - top.top).abs() < 1e-9 && s.kind != Kind::Box
                    || s.kind == Kind::Box && e.kind == "pad"
                {
                    (s.lean, s.edge, s.seam) = (0.30, 6.0 * UM, top.bottom() + half);
                } else if (face - bottom.top).abs() < 1e-9 {
                    s.seam = bottom.top - half;
                }
                // Whatever the mask leaves open went through the nickel and gold baths. Below the mask it is bare.
                if (face - top.top).abs() < 1e-9 || (face - bottom.top).abs() < 1e-9 {
                    s.skin = Some(Stuff::Gold as u32);
                } else {
                    s.skin = Some(Stuff::Teeth as u32);
                }
            }
            "barrel" => {
                s.seam = half;
                s.lip = if open { 24.0 * UM } else { 12.0 * UM };
                s.skin = Some(if open { Stuff::Lining } else { Stuff::Wall } as u32);
            }
            "solder mask" if e.name == "F.Mask" => {
                let low = s.centre[2] - s.half[2];
                let high = relief.top() + 0.1 * UM;
                s.kind = Kind::Drape;
                (s.centre[2], s.half[2]) = (0.5 * (low + high), 0.5 * (high - low));
                s.lip = 9.0 * UM;
            }
            "package" if e.name.ends_with("mould") => {
                s.skin = Some(Stuff::Case as u32);
                if (s.centre[2] + s.half[2] - Faces::of(p).top).abs() < 1e-9 {
                    s.edge = 14.0 * UM;
                }
            }
            // Drawn anew below.
            "capacitor" | "terminal" => continue,
            "solder" if e.name.ends_with("joint") => continue,
            _ => {}
        }
        solids.push(s);
    }
    out.solids = solids;
    capacitors(&mut out, b)?;
    // Ink lies on the mask and is as thick everywhere.
    if !b.legend.is_empty() {
        let id = m.entity("legend F.SilkS".into(), "legend", "", "board file");
        for (a, c, w) in &b.legend {
            let ink = 14.0 * UM;
            let (low, high) = (relief.base, relief.top() + ink);
            stroke(&mut out, [*a, *c], *w, [low, high], Stuff::Ink, id, [12.0 * UM, 5.0 * UM, ink]);
        }
    }
    let chip = b.part("U1").ok_or("the board has no part U1")?.at;
    let id = m.find("U1 mould").ok_or("the package has no mould")?;
    let face = Faces::of(p).top;
    let on = |q: [f64; 2]| [chip[0] + q[0] * MM, chip[1] + q[1] * MM];
    for [ax, ay, bx, by] in &marks.strokes {
        let ends = [on([*ax, *ay]), on([*bx, *by])];
        let span = [face, face + 1.2 * UM];
        stroke(&mut out, ends, marks.width * MM, span, Stuff::Mark, id, [1.0 * UM, 7.0 * UM, 0.0]);
    }
    let dot = on(marks.dot.at);
    let r = 0.5 * marks.dot.diameter * MM;
    stroke(
        &mut out,
        [dot, dot],
        2.0 * r,
        [face, face + 1.2 * UM],
        Stuff::Mark,
        id,
        [1.0 * UM, 5.0 * UM, 0.0],
    );
    stand_ins(&mut out.solids, &relief);
    Ok(Dress { solids: out.solids, holes: out.holes, grains: grains(), cloths: cloths(b, p), relief })
}
/// Plain shapes for light that has bounced, in place of all that have to be walked.
fn stand_ins(all: &mut Vec<Solid>, film: &Relief) {
    // The film stands in at the height of its low parts. Any higher, and a tile of it would shade the edge of the next.
    let mut heights = film.values.clone();
    let few = heights.len() / 100;
    let level = film.base + film.step * f64::from(*heights.select_nth_unstable(few).1);
    for k in 0..all.len() {
        let s = &mut all[k];
        if !s.kind.walked() {
            continue;
        }
        s.sight = Sight::Eye;
        let low = s.centre[2] - s.half[2];
        let (kind, high) = match s.kind {
            Kind::Cushion => (Kind::Box, low + 2.0 * s.half[2]),
            Kind::Drape => (Kind::Box, level),
            // Of a fillet only the film on the pad: the part above it hides everything else.
            Kind::Fillet => (Kind::Box, low + s.edge),
            // Laser marks are thinner than anything that bounced light shows.
            _ if s.seam <= 0.0 => continue,
            _ => (Kind::Track, level + s.seam),
        };
        let plain = Solid {
            kind,
            centre: [s.centre[0], s.centre[1], 0.5 * (low + high)],
            half: [s.half[0], s.half[1], 0.5 * (high - low)],
            holes: if s.kind == Kind::Drape { s.holes } else { [0, 0] },
            sight: Sight::Bounced,
            turn: s.turn,
            matter: s.matter,
            id: s.id,
            ..Default::default()
        };
        all.push(plain);
    }
}
fn stroke(
    m: &mut Model,
    [a, b]: [[f64; 2]; 2],
    wide: f64,
    [low, high]: [f64; 2],
    s: Stuff,
    id: u32,
    [edge, rag, seam]: [f64; 3],
) {
    let long = 0.5 * crate::shape::apart(a, b);
    let turn = if long > 0.0 { (b[1] - a[1]).atan2(b[0] - a[0]) } else { 0.0 };
    m.solids.push(Solid {
        kind: Kind::Stroke,
        centre: [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.5 * (low + high)],
        half: [long, 0.5 * wide, 0.5 * (high - low)],
        turn,
        matter: s as u32,
        id,
        edge,
        rag,
        seam,
        ..Default::default()
    });
}
/// How far a machine sets a part beside its place, and by how much it turns it. Together no point of a part moves by more
/// than 0.04 mm.
const ASIDE: f64 = 15.0 * UM;
const ASKEW: f64 = 18.0 * UM;
/// Bodies of fired ceramic with tumbled edges, ends dipped in metal, and solder that climbed them.
fn capacitors(m: &mut Model, b: &Board) -> Result<(), String> {
    for f in &b.parts {
        let Some([long, wide, high, end]) = body(&f.value).map(|s| s.map(|v| v * MM)) else { continue };
        let find = |name: String| m.find(&name).ok_or(format!("no part '{name}'"));
        let (ceramic, r) = (find(format!("{} body", f.reference))?, f.reference.as_str());
        let ends = [1, 2].map(|k| (find(format!("{r}.{k} terminal")), find(format!("{r}.{k} joint"))));
        // No two parts of a real board sit alike. These numbers only have to be the same in every picture.
        let loose = |k: usize| {
            let seed = r.bytes().fold(k as f64, |a, x| 7.31 * a + f64::from(x));
            2.0 * ((12.9898 * seed).sin() * 43758.5453).rem_euclid(1.0) - 1.0
        };
        let angle = f.angle + loose(1) * ASKEW / (0.5 * long.hypot(wide));
        let (s, c) = angle.sin_cos();
        let place = |x: f64| [f.at[0] + ASIDE * loose(2) + c * x, f.at[1] + ASIDE * loose(3) + s * x];
        let film = 18.0 * UM;
        let middle = film + 0.5 * high;
        let round = 0.085 * high;
        let base = Solid { turn: angle, kind: Kind::Cushion, ..Default::default() };
        let at = place(0.0);
        m.solids.push(Solid {
            centre: [at[0], at[1], middle],
            half: [0.5 * long - 0.06 * high, 0.5 * wide - 0.055 * high, 0.445 * high],
            matter: Stuff::Ceramic as u32,
            id: ceramic,
            edge: round,
            rag: 2.5 * UM,
            ..base
        });
        for (k, (terminal, joint)) in ends.into_iter().enumerate() {
            let (terminal, joint) = (terminal?, joint?);
            let side = [-1.0, 1.0][k];
            let at = place(side * 0.5 * (long - end));
            // The rim is bowed: on average as long as the list says, longer in the middle and shorter at the sides.
            let longer = 0.08 * wide / 3.0;
            let to = place(side * 0.5 * (long - end - longer));
            m.solids.push(Solid {
                centre: [to[0], to[1], middle],
                half: [0.5 * (end + longer), 0.5 * wide, 0.5 * high],
                matter: Stuff::Tin as u32,
                id: terminal,
                edge: 0.15 * high,
                rag: 7.0 * UM,
                seam: 16.0 * UM,
                lean: -side,
                ..base
            });
            let name = format!("{r}.{}", k + 1);
            let pad = b
                .copper
                .iter()
                .find(|c| c.id == name && c.layer == "F.Cu")
                .ok_or(format!("no pad {name}"))?;
            let Shape::Rect { at: to, half, angle } = &pad.shape else {
                return Err(format!("{name}: only square pads are supported under capacitors"));
            };
            let odd = (angle / std::f64::consts::FRAC_PI_2).round() as i64 % 2 != 0;
            let turned = |h: [f64; 2]| if odd { [h[1], h[0]] } else { h };
            let half = turned(*half);
            let block = turned([0.5 * end, 0.5 * wide]);
            let first = m.holes.len() as u32;
            m.holes.push(Hole { at, half: block, round: false });
            let tall = film + (0.76 + 0.09 * loose(4 + k)) * high;
            m.solids.push(Solid {
                kind: Kind::Fillet,
                centre: [to[0], to[1], 0.5 * tall],
                half: [half[0], half[1], 0.5 * tall],
                holes: [first, 1],
                matter: Stuff::Solder as u32,
                id: joint,
                edge: (15.0 + 4.0 * loose(6 + k)) * UM,
                lean: 1.75 + 0.22 * loose(8 + k),
                ..Default::default()
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Copper from `from` to `to` along x, and everywhere along y.
    fn strip(count: [usize; 2], from: f64, to: f64) -> Vec<f64> {
        let part = |i: usize| {
            let x = i as f64 * STEP;
            share((from - x).max(x - to))
        };
        (0..count[0] * count[1]).map(|k| part(k % count[0])).collect()
    }
    /// The mask's thickness against the levelling equation itself, solved without the shortcut taken here: `bench/E05/look/mask.py`.
    #[test]
    fn the_mask_is_as_thick_as_the_levelling_equation_says() {
        let count = [151usize, 91];
        let (copper, middle) = (35.0 * UM, 3.0 * MM);
        for (wide, on, edge, beside) in
            [(0.2 * MM, 20.7, 15.4, 45.0), (0.4 * MM, 25.4, 18.7, 48.8), (6.0 * MM, 35.3, 19.8, 49.7)]
        {
            // The widest one ends in the middle of the board and has only one side.
            let (from, to) =
                if wide > MM { (-MM, middle) } else { (middle - 0.5 * wide, middle + 0.5 * wide) };
            let (_, settled) = settle(&strip(count, from, to), count);
            let face: Vec<f64> = settled.iter().map(|x| COAT + copper * x).collect();
            let face = Relief::of([0.0; 2], STEP, count.map(|n| n as u32), &face);
            let at = |x: f64| face.at([x, 1.8 * MM]).0 / UM;
            let inside = if wide > MM { MM } else { middle };
            assert!((at(inside) - 35.0 - on).abs() < 1.0, "{wide}: {} on it, not {on}", at(inside) - 35.0);
            let rim = at(to - 8.0 * UM) - 35.0;
            assert!((rim - edge).abs() < 1.5, "{wide}: {rim} at its edge, not {edge}");
            let next = at(to + 8.0 * UM);
            assert!((next - beside).abs() < 1.5, "{wide}: {next} beside it, not {beside}");
        }
    }
    /// Beside a straight edge the share of copper that light meets is half an exponential, by hand from u - w² u'' = 0.
    #[test]
    fn light_loses_copper_as_an_exponential() {
        let fine = [151usize, 91];
        let count = fine.map(|n| n.div_ceil(2));
        let edge = 3.0 * MM;
        let mut r = Relief::of([0.0; 2], STEP, fine.map(|n| n as u32), &vec![0.0; fine[0] * fine[1]]);
        r.around = around(&strip(fine, -MM, edge), fine, count);
        for k in 0..60 {
            let far = k as f64 * 0.013 * MM;
            let want = 0.5 * (-far / WANDERS).exp();
            let (out, back) = (r.copper([edge + far, 1.8 * MM]), r.copper([edge - far, 1.8 * MM]));
            assert!(
                (out - want).abs() < 0.012 && (1.0 - back - want).abs() < 0.012,
                "{far}: {out} {back} {want}"
            );
        }
        // The board's own contacts, 0.5 mm of every 0.8. In a gap u is a cosh and under copper 1 less a cosh; where they meet,
        // height and slope are the same. That leaves this for the middle of a gap.
        let (gap, pitch) = (0.3 * MM, 0.8 * MM);
        let row: Vec<f64> = (0..fine[0] * fine[1])
            .map(|k| {
                let x = (k % fine[0]) as f64 * STEP;
                let part = (0..8).map(|n| {
                    let from = n as f64 * pitch + gap;
                    ((from + pitch - gap).min(x + 0.5 * STEP) - from.max(x - 0.5 * STEP)).max(0.0) / STEP
                });
                part.sum::<f64>().min(1.0)
            })
            .collect();
        r.around = around(&row, fine, count);
        let w = WANDERS;
        let want = (0.5 * (pitch - gap) / w).sinh() / (0.5 * pitch / w).sinh();
        let got = r.copper([3.0 * pitch + 0.5 * gap, 1.8 * MM]);
        assert!((got - want).abs() < 0.02, "{got} {want}");
    }
}
