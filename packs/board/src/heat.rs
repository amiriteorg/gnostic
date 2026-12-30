//! Steady heat in the drawn board and package as a field, and the few warm bodies that stand in for it in a run.
//!
//! The bodies are cut out of the field: each has the heat capacity of its cells, and between two neighbours the
//! conductance that carries the field's heat flow at the field's mean temperatures. So they repeat the field at rest,
//! and follow it while it warms as well as bodies of one temperature can.
use crate::{
    copper::PLATING,
    grid::{Network, lines},
    kicad::Board,
    package::Package,
    shape::{P, Shape},
};
use serde::{Deserialize, Serialize};

const MM: f64 = 1e-3;
/// Conductivity in W/(m K) and volumetric heat capacity in J/(m3 K) at 300 K, from common tables. The laminate is
/// taken as equal in all directions.
type Stuff = (f64, f64);
const SILICON: Stuff = (148.0, 1.63e6);
const COPPER: Stuff = (401.0, 3.45e6);
const LAMINATE: Stuff = (0.3, 1.9e6);
const MOULD: Stuff = (0.8, 1.7e6);
const SOLDER: Stuff = (58.0, 1.7e6);
const NOTHING: Stuff = (0.0, 0.0);

/// Grid step in the package when nothing else is asked for: half the width of its traces. Another program at half
/// this step finds a die 1% cooler (bench/E08/heat).
pub const GRID: f64 = 5e-5;
/// Film coefficient at which the bodies are cut out of the field, in W/(m2 K).
pub const FILM: f64 = 10.0;
/// The board is cut into rings around the package at these radii.
const EDGES: [f64; 3] = [5e-3, 12e-3, 30e-3];
pub const NAMES: [&str; 6] =
    ["die", "package", "board to 5 mm", "board to 12 mm", "board to 30 mm", "board beyond"];
/// The ring that holds the pads.
pub const NEAR: usize = 2;

/// Warm bodies in a row, each touching the next, and the surfaces they turn to the air.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bodies {
    pub capacity_j_k: Vec<f64>,
    pub links_w_k: Vec<f64>,
    pub air_m2: Vec<f64>,
}
impl Bodies {
    pub fn numbers(&self) -> impl Iterator<Item = f64> + '_ {
        self.capacity_j_k.iter().chain(&self.links_w_k).chain(&self.air_m2).copied()
    }
    /// Mean rise of each body above the air at rest, with `watts` in the die.
    pub fn rest(&self, film: f64, watts: f64) -> Vec<f64> {
        let n = self.capacity_j_k.len();
        // From the far end inwards: what a body and everything behind it lets through per kelvin.
        let mut through = vec![0.0; n];
        for k in (0..n).rev() {
            let behind = if k + 1 < n { 1.0 / (1.0 / self.links_w_k[k] + 1.0 / through[k + 1]) } else { 0.0 };
            through[k] = film * self.air_m2[k] + behind;
        }
        let mut t = vec![watts / through[0]];
        for k in 1..n {
            let flow = self.links_w_k[k - 1];
            t.push(t[k - 1] * flow / (flow + through[k]));
        }
        t
    }
}

pub struct Field {
    pub cells: usize,
    /// Mean rise above the air of each body, for the asked watts.
    pub means: Vec<f64>,
    /// Watts that reached the air.
    pub out: f64,
    pub bodies: Bodies,
}

/// Share of each cell that a set of outlines covers. Rows are cut into thin strips, and each strip is exact.
struct Cover<'a> {
    x: &'a [f64],
    y: &'a [f64],
    share: Vec<f64>,
}
impl<'a> Cover<'a> {
    const STRIPS: usize = 8;
    fn new(x: &'a [f64], y: &'a [f64]) -> Self {
        Self { x, y, share: vec![0.0; (x.len() - 1) * (y.len() - 1)] }
    }
    fn add(mut self, shape: &Shape, sign: f64) -> Self {
        let p = shape.outline();
        let (nx, ny) = (self.x.len() - 1, self.y.len() - 1);
        let (low, high) = p.iter().fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[1]), m.1.max(q[1])));
        for j in (0..ny).filter(|j| self.y[j + 1] > low && self.y[*j] < high) {
            for s in 0..Self::STRIPS {
                let v = self.y[j] + (self.y[j + 1] - self.y[j]) * (s as f64 + 0.5) / Self::STRIPS as f64;
                let mut cuts: Vec<f64> = (0..p.len())
                    .filter_map(|k| {
                        let (a, b) = (p[k], p[(k + 1) % p.len()]);
                        ((a[1] > v) != (b[1] > v)).then(|| a[0] + (b[0] - a[0]) * (v - a[1]) / (b[1] - a[1]))
                    })
                    .collect();
                cuts.sort_by(f64::total_cmp);
                for c in cuts.as_chunks::<2>().0 {
                    let first = self.x.partition_point(|x| *x <= c[0]).max(1) - 1;
                    for i in (first..nx).take_while(|i| self.x[*i] < c[1]) {
                        let part = (c[1].min(self.x[i + 1]) - c[0].max(self.x[i])).max(0.0);
                        let whole = (self.x[i + 1] - self.x[i]) * Self::STRIPS as f64;
                        self.share[i * ny + j] += sign * part / whole;
                    }
                }
            }
        }
        self
    }
    fn done(self) -> Vec<f64> {
        self.share.into_iter().map(|s| s.clamp(0.0, 1.0)).collect()
    }
}

struct Layer {
    dz: f64,
    k: Vec<f64>,
    c: Vec<f64>,
    /// 0 board, 1 balls and package, 2 the layers of the die.
    kind: u8,
}

/// Rest with `watts` in the lowest third of the die, where its circuits are, and `film` on every surface.
pub fn field(
    b: &Board,
    p: &Package,
    reference: &str,
    film: f64,
    watts: f64,
    fine: f64,
) -> Result<Field, String> {
    let place = b.part(reference).ok_or(format!("the board has no part {reference}"))?;
    if place.angle != 0.0 {
        return Err("the heat field only knows an unturned package".into());
    }
    let seat = place.at;
    let on = |at: [f64; 2]| -> P { [seat[0] + at[0] * MM, seat[1] + at[1] * MM] };
    let axis = |k: usize| {
        let (c, half) = (seat[k], 0.5 * p.substrate.size[k] * MM);
        let (d, die) = (c + p.die.at[k] * MM, 0.5 * p.die.size[k] * MM);
        let windows =
            [(c - half - 4e-4, c + half + 4e-4, fine), (c - half, c + half, fine), (d - die, d + die, fine)];
        lines(b.outline[0][k], b.outline[1][k], &windows, 1.25)
    };
    let (x, y) = (axis(0), axis(1));
    let (nx, ny) = (x.len() - 1, y.len() - 1);
    let n = nx * ny;
    let mid = |g: &[f64], k: usize| 0.5 * (g[k] + g[k + 1]);
    let cover = |shapes: &[(Shape, f64)]| {
        shapes.iter().fold(Cover::new(&x, &y), |c, (s, sign)| c.add(s, *sign)).done()
    };
    let disc = |at: P, d: f64| (Shape::Disc { at, r: d / 2.0 }, 1.0);
    let slab = |at: P, s: [f64; 2]| {
        cover(&[(Shape::Rect { at: on(at), half: [0.5 * s[0] * MM, 0.5 * s[1] * MM], angle: 0.0 }, 1.0)])
    };
    let round = |list: &[crate::package::Contact], d: f64| {
        cover(&list.iter().map(|c| disc(on(c.at), d * MM)).collect::<Vec<_>>())
    };
    // `share` of one stuff among another, inside `within`.
    let mix = |share: &[f64], a: Stuff, z: Stuff, within: Option<&[f64]>| -> (Vec<f64>, Vec<f64>) {
        (0..n)
            .map(|i| {
                let w = within.map_or(1.0, |w| w[i]);
                (w * (share[i] * a.0 + (1.0 - share[i]) * z.0), w * (share[i] * a.1 + (1.0 - share[i]) * z.1))
            })
            .unzip()
    };
    let walls: Vec<_> = b
        .barrels
        .iter()
        .flat_map(|v| {
            let hole = Shape::Disc { at: v.hole.at, r: v.hole.diameter / 2.0 };
            [disc(v.hole.at, v.hole.diameter + 2.0 * PLATING), (hole, -1.0)]
        })
        .collect();
    let barrel = cover(&walls);
    let mut layers: Vec<Layer> = vec![];
    let mut stack = |t: f64, parts: usize, (k, c): (Vec<f64>, Vec<f64>), kind: u8| {
        (0..parts)
            .for_each(|_| layers.push(Layer { dz: t / parts as f64, k: k.clone(), c: c.clone(), kind }));
    };
    for l in b.layers.iter().rev().filter(|l| !l.name.contains("Mask")) {
        if l.copper {
            let mut all: Vec<_> = b.on(&l.name).map(|c| (c.shape.clone(), 1.0)).collect();
            all.extend(walls.iter().cloned());
            stack(l.thickness, 1, mix(&cover(&all), COPPER, LAMINATE, None), 0);
        } else {
            stack(
                l.thickness,
                if l.thickness > 5e-4 { 4 } else { 2 },
                mix(&barrel, COPPER, LAMINATE, None),
                0,
            );
        }
    }
    let (foot, die) = (slab([0.0; 2], p.substrate.size), slab(p.die.at, p.die.size));
    let inside = Some(foot.as_slice());
    stack(p.ball.height * MM, 2, mix(&round(&p.balls, p.ball.pad_diameter), SOLDER, NOTHING, None), 1);
    let vias = round(&p.balls, p.substrate.via_diameter);
    stack(p.substrate.thickness * MM, 3, mix(&vias, COPPER, LAMINATE, inside), 1);
    // The fan-out from each ball's via to its bump. The supply's traces run along x and y, with edges on grid lines.
    let leg = |[a, b]: [P; 2], width: f64| {
        let r = 0.5 * width * MM;
        if (0..2).all(|k| (a[k] - b[k]).abs() > 1e-9) {
            return (Shape::Track { a: on(a), b: on(b), r }, 1.0);
        }
        let at = on([0, 1].map(|k| 0.5 * (a[k] + b[k])));
        (Shape::Rect { at, half: [0, 1].map(|k| 0.5 * (a[k] - b[k]).abs() * MM + r), angle: 0.0 }, 1.0)
    };
    let traces: Vec<_> = p.traces.routes.iter().flat_map(|r| r.legs().map(|l| leg(l, r.width))).collect();
    stack(p.traces.thickness * MM, 1, mix(&cover(&traces), COPPER, MOULD, inside), 1);
    stack(p.bump.height * MM, 1, mix(&round(&p.bumps, p.bump.diameter), COPPER, MOULD, inside), 1);
    stack(p.die.thickness * MM, 3, mix(&die, SILICON, MOULD, inside), 2);
    stack((p.mould.thickness - p.die.thickness) * MM, 3, mix(&vec![0.0; n], NOTHING, MOULD, inside), 1);

    // One node per cell that holds anything, and one for the air.
    let count = NAMES.len();
    let first_die = layers.iter().position(|l| l.kind == 2).ok_or("no die")?;
    let top = layers.iter().rposition(|l| l.kind == 0).ok_or("no board")?;
    let mut index = vec![u32::MAX; n * layers.len()];
    let mut label = vec![];
    let mut capacity = vec![];
    for (z, l) in layers.iter().enumerate() {
        for i in 0..nx {
            for j in 0..ny {
                let c = i * ny + j;
                if l.k[c] <= 0.0 {
                    continue;
                }
                index[z * n + c] = label.len() as u32;
                let r = crate::shape::apart([mid(&x, i), mid(&y, j)], seat);
                label.push(match l.kind {
                    0 => NEAR + EDGES.iter().filter(|e| r >= **e).count(),
                    2 if die[c] > 0.5 => 0,
                    _ => 1,
                });
                capacity.push(l.c[c] * l.dz * (x[i + 1] - x[i]) * (y[j + 1] - y[j]));
            }
        }
    }
    let air = label.len() as u32;
    let mut net = Network { links: vec![], nodes: label.len() + 1 };
    for (z, l) in layers.iter().enumerate() {
        for i in 0..nx {
            for j in 0..ny {
                let c = i * ny + j;
                let here = index[z * n + c];
                if here == u32::MAX {
                    continue;
                }
                let (dx, dy) = (x[i + 1] - x[i], y[j + 1] - y[j]);
                let mut join = |there: u32, face: f64, one: f64, two: f64| {
                    if there != u32::MAX {
                        net.links.push((here, there, face / (one + two)));
                    }
                };
                if i + 1 < nx {
                    let o = c + ny;
                    join(
                        index[z * n + o],
                        dy * l.dz,
                        0.5 * dx / l.k[c],
                        0.5 * (x[i + 2] - x[i + 1]) / l.k[o],
                    );
                }
                if j + 1 < ny {
                    let o = c + 1;
                    join(
                        index[z * n + o],
                        dx * l.dz,
                        0.5 * dy / l.k[c],
                        0.5 * (y[j + 2] - y[j + 1]) / l.k[o],
                    );
                }
                if let Some(up) = layers.get(z + 1) {
                    join(index[(z + 1) * n + c], dx * dy, 0.5 * l.dz / l.k[c], 0.5 * up.dz / up.k[c]);
                }
                // Both faces of the board outside the package's shadow, and the package from its die upwards.
                let mut open = 0.0;
                if z == 0 || (z == top && foot[c] < 0.5) || z + 1 == layers.len() {
                    open += dx * dy;
                }
                if z >= first_die {
                    let bare = |o: Option<usize>| o.is_none_or(|o| foot[o] < 0.5);
                    let ends = [i.checked_sub(1).map(|_| c - ny), (i + 1 < nx).then(|| c + ny)];
                    let sides = [j.checked_sub(1).map(|_| c - 1), (j + 1 < ny).then(|| c + 1)];
                    open += ends.into_iter().filter(|o| bare(*o)).count() as f64 * dy * l.dz;
                    open += sides.into_iter().filter(|o| bare(*o)).count() as f64 * dx * l.dz;
                }
                if open > 0.0 {
                    net.links.push((here, air, film * open));
                }
            }
        }
    }
    let base: Vec<(u32, f64)> = (0..n)
        .filter(|c| die[*c] > 0.5)
        .map(|c| (index[first_die * n + c], (x[c / ny + 1] - x[c / ny]) * (y[c % ny + 1] - y[c % ny])))
        .collect();
    let floor: f64 = base.iter().map(|b| b.1).sum();
    let pushed: Vec<_> = base.iter().map(|(c, a)| (*c, watts * a / floor)).collect();
    let t = net.solve(&[(air, 0.0)], &pushed)?;

    let mut c = vec![0.0; count];
    let mut means = vec![0.0; count];
    for (k, l) in label.iter().enumerate() {
        c[*l] += capacity[k];
        means[*l] += capacity[k] * t[k];
    }
    (0..count).for_each(|k| means[k] /= c[k]);
    let (mut across, mut lost) = (vec![0.0; count - 1], vec![0.0; count]);
    for &(a, z, g) in &net.links {
        let flow = g * (t[a as usize] - t[z as usize]);
        if z == air {
            lost[label[a as usize]] += flow;
            continue;
        }
        let (p, q) = (label[a as usize], label[z as usize]);
        match p.abs_diff(q) {
            0 => {}
            1 => across[p.min(q)] += if p < q { flow } else { -flow },
            _ => return Err(format!("{} touches {}", NAMES[p], NAMES[q])),
        }
    }
    let bodies = Bodies {
        capacity_j_k: c,
        links_w_k: (0..count - 1).map(|k| across[k] / (means[k] - means[k + 1])).collect(),
        air_m2: (0..count).map(|k| lost[k] / (film * means[k])).collect(),
    };
    Ok(Field { cells: label.len(), means, out: lost.iter().sum(), bodies })
}
