//! Reads a KiCad 8 board file into metres, with y up and z up from the top face of the top copper.
use crate::{
    sexpr::Node,
    shape::{P, Shape, apart},
};
use std::collections::BTreeMap;

pub const VERSION: &str = "20240108";
const MM: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub material: String,
    pub copper: bool,
    pub top: f64,
    pub thickness: f64,
    pub permittivity: f64,
    pub loss_tangent: f64,
}
impl Layer {
    pub fn bottom(&self) -> f64 {
        self.top - self.thickness
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub at: P,
    /// Finished diameter, inside the plating.
    pub diameter: f64,
}
/// One flat piece of copper on one layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Copper {
    pub id: String,
    pub layer: String,
    pub net: String,
    pub shape: Shape,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Barrel {
    pub id: String,
    pub net: String,
    pub hole: Hole,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub reference: String,
    pub value: String,
    pub at: P,
    pub angle: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub layers: Vec<Layer>,
    pub copper: Vec<Copper>,
    pub barrels: Vec<Barrel>,
    pub parts: Vec<Placement>,
    /// Lines of white ink on the upper side, each with its width. For the eye only.
    pub legend: Vec<(P, P, f64)>,
    /// Openings of the upper solder mask beyond those of the pads.
    pub bare: Vec<Shape>,
    /// The file asks for an edge that is ground at a slant, so that the board slides into its socket.
    pub bevelled: bool,
    /// Corners of the board.
    pub outline: [P; 2],
    /// Pad openings in the solder mask are this much larger all round.
    pub mask_clearance: f64,
}

fn point(n: &Node) -> Result<P, String> {
    Ok([n.number(0)? * MM, -n.number(1)? * MM])
}
fn positive(n: &Node, k: usize) -> Result<f64, String> {
    let v = n.number(k)?;
    if v > 0.0 { Ok(v * MM) } else { Err(format!("({} ...): {v} is not a size", n.name())) }
}

impl Board {
    pub fn read(text: &str) -> Result<Self, String> {
        let root = Node::parse(text)?;
        if root.name() != "kicad_pcb" {
            return Err("this is not a KiCad board".into());
        }
        let version = root.get("version")?.text(0)?;
        if version != VERSION {
            return Err(format!("board file version {version}; this program reads {VERSION} (KiCad 8)"));
        }
        let mut nets = BTreeMap::new();
        for n in root.all("net") {
            if nets.insert(n.text(0)?.to_string(), n.text(1)?.to_string()).is_some() {
                return Err(format!("net {} is listed twice", n.text(0)?));
            }
        }
        let net = |n: &Node| -> Result<String, String> {
            let k = n.get("net")?.text(0)?;
            nets.get(k).cloned().ok_or(format!("net {k} is not listed"))
        };
        let setup = root.get("setup")?;
        let mut layers = vec![];
        for l in setup.get("stackup")?.all("layer") {
            let kind = l.get("type")?.text(0)?;
            let optional = |k: &str| l.all(k).next().map(|n| n.number(0)).transpose();
            layers.push(Layer {
                name: l.text(0)?.into(),
                copper: kind == "copper",
                material: l.all("material").next().map_or(Ok("copper"), |m| m.text(0))?.into(),
                top: 0.0,
                thickness: positive(l.get("thickness")?, 0)?,
                permittivity: optional("epsilon_r")?.unwrap_or(1.0),
                loss_tangent: optional("loss_tangent")?.unwrap_or(0.0),
            });
        }
        let first = layers.iter().position(|l| l.copper).ok_or("the stack has no copper")?;
        let mut z: f64 = layers[..first].iter().map(|l| l.thickness).sum();
        for l in &mut layers {
            l.top = z;
            z -= l.thickness;
        }
        let names: Vec<String> = layers.iter().filter(|l| l.copper).map(|l| l.name.clone()).collect();
        let (mut copper, mut barrels, mut parts) = (vec![], vec![], vec![]);
        // Lands on every layer the pad or via names, and a barrel through all of them.
        let mut lands = |id: &str, on: &Node, net: &str, shape: Shape| -> Result<(), String> {
            let mut wanted: Vec<&str> =
                on.items()[1..].iter().filter_map(Node::word).filter(|l| l.ends_with(".Cu")).collect();
            if wanted == ["*.Cu"] || on.name() == "layers" && wanted == ["F.Cu", "B.Cu"] {
                wanted = names.iter().map(String::as_str).collect();
            }
            for l in wanted {
                if !names.iter().any(|n| n == l) {
                    return Err(format!("{id} is on layer {l}, which the stack does not have"));
                }
                copper.push(Copper { id: id.into(), layer: l.into(), net: net.into(), shape: shape.clone() });
            }
            Ok(())
        };
        for f in root.all("footprint") {
            let (at, turn) = (f.get("at")?, f.get("at")?.number(2).unwrap_or(0.0).to_radians());
            if f.get("layer")?.text(0)? != "F.Cu" {
                return Err("parts on the underside are not supported".into());
            }
            let origin = point(at)?;
            let property = |k: &str| {
                let found = f.all("property").find(|p| p.text(0) == Ok(k));
                found.and_then(|p| p.text(1).ok()).unwrap_or("").to_string()
            };
            let reference = property("Reference");
            let (s, c) = turn.sin_cos();
            for p in f.all("pad") {
                // KiCad turns counterclockwise as seen, and so does this frame once y points up.
                let [x, y] = point(p.get("at")?)?;
                let place = [origin[0] + c * x - s * y, origin[1] + s * x + c * y];
                let size = p.get("size")?;
                let half = [positive(size, 0)? / 2.0, positive(size, 1)? / 2.0];
                let shape = match p.text(2)? {
                    "circle" => Shape::Disc { at: place, r: half[0] },
                    "rect" => Shape::Rect {
                        at: place,
                        half,
                        angle: p.get("at")?.number(2).unwrap_or(0.0).to_radians(),
                    },
                    other => return Err(format!("{reference}: pad shape '{other}' is not supported")),
                };
                let (id, net) = (format!("{reference}.{}", p.text(0)?), net(p)?);
                lands(&id, p.get("layers")?, &net, shape)?;
                if let Some(d) = p.all("drill").next() {
                    barrels.push(Barrel { id, net, hole: Hole { at: place, diameter: positive(d, 0)? } });
                }
            }
            parts.push(Placement { reference, value: property("Value"), at: origin, angle: turn });
        }
        for (k, v) in root.all("via").enumerate() {
            let (id, net, at) = (format!("via{}", k + 1), net(v)?, point(v.get("at")?)?);
            lands(&id, v.get("layers")?, &net, Shape::Disc { at, r: positive(v.get("size")?, 0)? / 2.0 })?;
            barrels.push(Barrel { id, net, hole: Hole { at, diameter: positive(v.get("drill")?, 0)? } });
        }
        for (k, t) in root.all("segment").enumerate() {
            let shape = Shape::Track {
                a: point(t.get("start")?)?,
                b: point(t.get("end")?)?,
                r: positive(t.get("width")?, 0)? / 2.0,
            };
            lands(&format!("track{}", k + 1), t.get("layer")?, &net(t)?, shape)?;
        }
        for z in root.all("zone") {
            for f in z.all("filled_polygon") {
                let points = f.get("pts")?.all("xy").map(point).collect::<Result<Vec<_>, _>>()?;
                if points.len() < 3 {
                    return Err("a filled area has fewer than three corners".into());
                }
                let layer = f.get("layer")?;
                lands(&format!("plane {}", layer.text(0)?), layer, &net(z)?, Shape::Area(points))?;
            }
        }
        for unknown in ["arc", "gr_poly", "gr_arc"] {
            if root.all(unknown).next().is_some() {
                return Err(format!("the board uses ({unknown} ...), which this program does not read"));
            }
        }
        let mut legend = vec![];
        for l in root.all("gr_line") {
            if l.get("layer")?.text(0)? != "F.SilkS" {
                return Err("lines are only supported on F.SilkS".into());
            }
            let width = positive(l.get("stroke")?.get("width")?, 0)?;
            legend.push((point(l.get("start")?)?, point(l.get("end")?)?, width));
        }
        let (mut bare, mut edge) = (vec![], None);
        for r in root.all("gr_rect") {
            let (a, b) = (point(r.get("start")?)?, point(r.get("end")?)?);
            match r.get("layer")?.text(0)? {
                "F.Mask" => {
                    let at = [0, 1].map(|k| 0.5 * (a[k] + b[k]));
                    let half = [0, 1].map(|k| 0.5 * (a[k] - b[k]).abs());
                    bare.push(Shape::Rect { at, half, angle: 0.0 });
                }
                "Edge.Cuts" if edge.is_none() => edge = Some((a, b)),
                "Edge.Cuts" => return Err("the board has more than one outline".into()),
                other => return Err(format!("rectangles are not supported on {other}")),
            }
        }
        for c in root.all("gr_circle") {
            if c.get("layer")?.text(0)? != "F.Mask" {
                return Err("circles are only supported on F.Mask".into());
            }
            let at = point(c.get("center")?)?;
            bare.push(Shape::Disc { at, r: apart(at, point(c.get("end")?)?) });
        }
        let bevelled =
            setup.get("stackup")?.all("edge_connector").next().is_some_and(|e| e.text(0) == Ok("bevelled"));
        let (a, b) = edge.ok_or("the board has no rectangular outline")?;
        Ok(Self {
            layers,
            copper,
            barrels,
            parts,
            legend,
            bare,
            bevelled,
            outline: [[a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]],
            mask_clearance: setup.get("pad_to_mask_clearance")?.number(0)? * MM,
        })
    }
    pub fn layer(&self, name: &str) -> &Layer {
        self.layers.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("no layer '{name}'"))
    }
    pub fn thickness(&self) -> f64 {
        self.layers.iter().map(|l| l.thickness).sum()
    }
    pub fn on<'a>(&'a self, layer: &'a str) -> impl Iterator<Item = &'a Copper> {
        self.copper.iter().filter(move |c| c.layer == layer)
    }
    pub fn part(&self, reference: &str) -> Option<&Placement> {
        self.parts.iter().find(|p| p.reference == reference)
    }
}
