//! Light on simple shapes: the scenes that both of our path tracers and an outside renderer draw, and their comparison.
mod verify;

use gnostic_reference::{
    Camera, Grain, Kind, Layered, Lens, Light, Matter, Measured, Rgb, Scene, Shadowing, Sky, Solid,
};
use gnostic_store::Fixtures;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};
pub use verify::{Row, verify};

type V = [f64; 3];
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Looks {
    Diffuse(Rgb),
    Conductor {
        eta: Rgb,
        k: Rgb,
        rough: f64,
    },
    Glass(f64),
    Film {
        absorb: Rgb,
        index: f64,
        rough: f64,
        deep: f64,
    },
    Coat {
        colour: Rgb,
        index: f64,
        rough: f64,
    },
    /// Oxide on silicon, `share` times as thick as on the die.
    Sheet {
        rough: f64,
        share: f64,
    },
}
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Surface {
    Measured {
        measured: String,
        rough: [f64; 2],
    },
    /// Another matter with bumps of this size and this root mean square slope.
    Bumped {
        bumped: String,
        size: f64,
        steep: f64,
    },
    Plain(Looks),
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    kind: String,
    centre: V,
    half: V,
    matter: String,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Eye {
    eye: V,
    at: V,
    sky: V,
    wide: f64,
    lens: Option<Glasses>,
}
/// A program that shares no code with ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outside {
    Mitsuba,
    Pbrt,
}
impl Outside {
    pub fn name(self) -> &'static str {
        match self {
            Self::Mitsuba => "Mitsuba",
            Self::Pbrt => "pbrt-v4",
        }
    }
    /// Where its pictures are, under bench/E05/r02.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Mitsuba => "mitsuba",
            Self::Pbrt => "pbrt",
        }
    }
    /// How it lets the tiny facets of a rough face hide each other. Ours follows, so that both draw the same matter.
    pub fn shadowing(self) -> Shadowing {
        match self {
            Self::Mitsuba => Shadowing::Separate,
            Self::Pbrt => Shadowing::Joint,
        }
    }
}
/// A thin lens across the line of sight.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Glasses {
    radius: f64,
    focus: f64,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lamp {
    at: V,
    u: V,
    v: V,
    radiance: Rgb,
    /// How much darker it is towards its edges.
    #[serde(default)]
    fall: f64,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub name: String,
    pub note: String,
    /// Whose pictures of it are stored.
    pub seen_by: Vec<Outside>,
    camera: Eye,
    solids: Vec<Part>,
    pub size: [usize; 2],
    lamps: Vec<Lamp>,
    sky: Rgb,
    /// Radiance shown as full white. Anything above it is a saturated highlight.
    pub white: f64,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Studies {
    pub spectrum: String,
    matters: BTreeMap<String, Surface>,
    pub studies: Vec<Study>,
}
/// Steps of the measured tables along the half angle, the difference angle and the turn around the half vector.
pub const TABLE: [usize; 3] = [96, 40, 25];

pub fn measured(f: &Fixtures, name: &str) -> Result<Arc<Measured>, String> {
    let bytes = f.read(&format!("materials/{name}.f32"))?;
    let all: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    if all.len() != 3 * TABLE.iter().product::<usize>() || all.iter().any(|x| !x.is_finite()) {
        return Err(format!("material {name} has the wrong shape"));
    }
    Ok(Arc::new(Measured { size: TABLE, values: all.as_chunks::<3>().0.to_vec() }))
}
/// What light of every angle finds on 1.8 micrometres of oxide over silicon, as `bench/E05/look/die.py` worked it out.
pub fn oxide(f: &Fixtures) -> Result<Arc<Layered>, String> {
    #[derive(Deserialize)]
    struct File {
        cosines: usize,
        shares: Vec<f64>,
        plain: Vec<[f32; 3]>,
    }
    let t: File =
        serde_json::from_str(&f.text("r02/oxide.json")?).map_err(|e| format!("r02/oxide.json: {e}"))?;
    let size = [t.cosines, t.shares.len()];
    if size[0] < 2 || size[1] < 2 || t.plain.len() != size[0] * size[1] {
        return Err("r02/oxide.json has the wrong shape".into());
    }
    Ok(Arc::new(Layered { size, span: t.shares[size[1] - 1] - 1.0, values: t.plain }))
}
impl Studies {
    pub fn open(f: &Fixtures) -> Result<Self, String> {
        serde_json::from_str(&f.text("r02/scenes.json")?).map_err(|e| format!("r02/scenes.json: {e}"))
    }
    /// The study that a view such as `lens` or `lens/pbrt-v4` asks for, and whose picture ours is drawn for.
    pub fn find(&self, view: &str) -> Option<(&Study, Outside)> {
        let (name, by) = view.split_once('/').map_or((view, None), |(n, b)| (n, Some(b)));
        let s = self.studies.iter().find(|s| s.name == name)?;
        let who = s.seen_by.iter().find(|o| by.is_none_or(|b| o.name().eq_ignore_ascii_case(b)))?;
        Some((s, *who))
    }
    pub fn scene(&self, f: &Fixtures, s: &Study, by: Outside) -> Result<(Scene, Camera), String> {
        let mut names: Vec<&str> = vec![];
        let mut solids = vec![];
        for (id, p) in s.solids.iter().enumerate() {
            let matter = names.iter().position(|n| *n == p.matter).unwrap_or_else(|| {
                names.push(&p.matter);
                names.len() - 1
            });
            let kind = match p.kind.as_str() {
                "box" => Kind::Box,
                "ball" => Kind::Ball,
                other => return Err(format!("no solid of kind {other}")),
            };
            solids.push(Solid {
                kind,
                centre: p.centre,
                half: p.half,
                matter: matter as u32,
                id: id as u32 + 1,
                ..Default::default()
            });
        }
        let mut grains = vec![Grain::default(); names.len()];
        let mut matters = vec![];
        for (k, name) in names.iter().enumerate() {
            let find = |n: &str| self.matters.get(n).cloned().ok_or(format!("no matter {n}"));
            let mut surface = find(name)?;
            if let Surface::Bumped { bumped, size, steep } = &surface {
                grains[k].bumps[0] = [*size, *steep];
                surface = find(bumped)?;
            }
            matters.push(match surface {
                Surface::Measured { measured: m, rough } => {
                    Matter::Measured { table: measured(f, &m)?, rough }
                }
                Surface::Plain(Looks::Diffuse(colour)) => Matter::Diffuse { colour },
                Surface::Plain(Looks::Conductor { eta, k, rough }) => Matter::Conductor { eta, k, rough },
                Surface::Plain(Looks::Glass(index)) => Matter::Glass { index, absorb: [0.0; 3] },
                Surface::Plain(Looks::Film { absorb, index, rough, deep }) => {
                    Matter::Film { absorb, index, rough, deep, own: [0.0; 3] }
                }
                Surface::Plain(Looks::Sheet { rough, share }) => {
                    Matter::Layered { table: oxide(f)?, thick: share, rough }
                }
                Surface::Plain(Looks::Coat { colour, index, rough }) => {
                    Matter::Coated { colour, index, rough, veil: [0.0; 3] }
                }
                Surface::Bumped { .. } => return Err(format!("{name} has bumps on bumps")),
            });
        }
        let lights = s
            .lamps
            .iter()
            .map(|l| Light { at: l.at, u: l.u, v: l.v, radiance: l.radiance, fall: l.fall })
            .collect();
        let sky = Sky { up: s.sky, level: s.sky, down: s.sky };
        let mut scene = Scene::new(solids, vec![], matters, lights, sky);
        scene.shadowing = by.shadowing();
        if grains.iter().any(|g| *g != Grain::default()) {
            scene.grains = grains;
        }
        let c = &s.camera;
        let aspect = s.size[0] as f64 / s.size[1] as f64;
        let mut camera = Camera::look(c.eye, c.at, c.sky, c.wide, aspect);
        camera.lens = c.lens.map(|l| Lens {
            radius: l.radius,
            at: [0, 1, 2].map(|k| c.eye[k] + l.focus * camera.into[k]),
            normal: camera.into,
            soft: 0.0,
        });
        Ok((scene, camera))
    }
}
