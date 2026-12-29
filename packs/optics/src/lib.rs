//! Light on simple shapes: the scenes that both of our path tracers and an outside renderer draw, and their comparison.
mod verify;

use gnostic_reference::{Camera, Kind, Light, Matter, Measured, Rgb, Scene, Shadowing, Sky, Solid};
use gnostic_store::Fixtures;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};
pub use verify::{Row, verify};

type V = [f64; 3];
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Looks {
    Diffuse(Rgb),
    Conductor { eta: Rgb, k: Rgb, rough: f64 },
    Glass(f64),
}
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Surface {
    Measured { measured: String, rough: [f64; 2] },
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
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lamp {
    at: V,
    u: V,
    v: V,
    radiance: Rgb,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub name: String,
    pub note: String,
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
impl Studies {
    pub fn open(f: &Fixtures) -> Result<Self, String> {
        serde_json::from_str(&f.text("r02/scenes.json")?).map_err(|e| format!("r02/scenes.json: {e}"))
    }
    pub fn scene(&self, f: &Fixtures, s: &Study) -> Result<(Scene, Camera), String> {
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
                turn: 0.0,
                holes: [0, 0],
                matter: matter as u32,
                id: id as u32 + 1,
            });
        }
        let matters = names
            .iter()
            .map(|n| match self.matters.get(*n).ok_or(format!("no matter {n}"))?.clone() {
                Surface::Measured { measured: m, rough } => {
                    Ok(Matter::Measured { table: measured(f, &m)?, rough })
                }
                Surface::Plain(Looks::Diffuse(colour)) => Ok(Matter::Diffuse { colour }),
                Surface::Plain(Looks::Conductor { eta, k, rough }) => Ok(Matter::Conductor { eta, k, rough }),
                Surface::Plain(Looks::Glass(index)) => Ok(Matter::Glass { index, absorb: [0.0; 3] }),
            })
            .collect::<Result<_, String>>()?;
        let lights =
            s.lamps.iter().map(|l| Light { at: l.at, u: l.u, v: l.v, radiance: l.radiance }).collect();
        let sky = Sky { up: s.sky, level: s.sky, down: s.sky };
        let mut scene = Scene::new(solids, vec![], matters, lights, sky);
        scene.shadowing = Shadowing::Separate;
        let c = &s.camera;
        let aspect = s.size[0] as f64 / s.size[1] as f64;
        Ok((scene, Camera::look(c.eye, c.at, c.sky, c.wide, aspect)))
    }
}
