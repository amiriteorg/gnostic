//! What is really joined to what, found from where copper meets copper. The file's net names are only compared after.
use crate::{
    kicad::*,
    shape::{Shape, between},
};
use std::collections::{BTreeMap, BTreeSet};

/// Copper on the hole's wall.
pub const PLATING: f64 = 25e-6;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Continuity {
    /// Groups of pieces that touch, each with the net names found in it.
    pub groups: Vec<(BTreeSet<String>, Vec<String>)>,
}
impl Continuity {
    /// Nets that are joined although they should not be.
    pub fn shorts(&self) -> Vec<Vec<String>> {
        self.groups.iter().filter(|g| g.0.len() > 1).map(|g| g.0.iter().cloned().collect()).collect()
    }
    /// Nets that fall into several pieces, and into how many. Pads without a net belong to none.
    pub fn opens(&self) -> Vec<(String, usize)> {
        let mut count = BTreeMap::<_, usize>::new();
        self.groups
            .iter()
            .flat_map(|g| &g.0)
            .filter(|n| !n.is_empty())
            .for_each(|n| *count.entry(n.clone()).or_default() += 1);
        count.into_iter().filter(|(_, n)| *n > 1).collect()
    }
    pub fn joined(&self, a: &str, b: &str) -> bool {
        self.groups.iter().any(|g| [a, b].iter().all(|x| g.1.iter().any(|i| i == x)))
    }
}

pub fn continuity(b: &Board) -> Continuity {
    let n = b.copper.len();
    let mut parent: Vec<usize> = (0..n + b.barrels.len()).collect();
    fn root(p: &mut [usize], mut k: usize) -> usize {
        while p[k] != k {
            p[k] = p[p[k]];
            k = p[k];
        }
        k
    }
    let mut join = |a: usize, b: usize| {
        let (a, b) = (root(&mut parent, a), root(&mut parent, b));
        parent[a] = b;
    };
    let boxes: Vec<_> = b.copper.iter().map(|c| c.shape.bounds()).collect();
    let near = |i: usize, other| between(boxes[i], other) < 2e-9;
    for (i, x) in b.copper.iter().enumerate() {
        for (j, y) in b.copper.iter().enumerate().skip(i + 1) {
            if x.layer == y.layer && near(i, boxes[j]) && x.shape.touches(&y.shape) {
                join(i, j);
            }
        }
        for (k, v) in b.barrels.iter().enumerate() {
            let wall = Shape::Disc { at: v.hole.at, r: v.hole.diameter / 2.0 + PLATING };
            if near(i, wall.bounds()) && x.shape.touches(&wall) {
                join(i, n + k);
            }
        }
    }
    let mut groups = BTreeMap::<usize, (BTreeSet<String>, Vec<String>)>::new();
    for k in 0..parent.len() {
        let g = groups.entry(root(&mut parent, k)).or_default();
        let (net, id) = if k < n {
            (&b.copper[k].net, &b.copper[k].id)
        } else {
            (&b.barrels[k - n].net, &b.barrels[k - n].id)
        };
        g.0.insert(net.clone());
        g.1.push(id.clone());
    }
    Continuity { groups: groups.into_values().collect() }
}

/// Smallest distance between copper of different nets, and where.
pub fn clearance(b: &Board) -> (f64, String) {
    let mut least = (f64::MAX, String::new());
    let boxes: Vec<_> = b.copper.iter().map(|c| c.shape.bounds()).collect();
    for (k, x) in b.copper.iter().enumerate() {
        for (y, box_y) in b.copper[k + 1..].iter().zip(&boxes[k + 1..]) {
            if x.layer == y.layer && x.net != y.net && between(boxes[k], *box_y) < least.0 {
                let gap = x.shape.gap(&y.shape);
                if gap < least.0 {
                    least = (gap, format!("{} and {} on {}", x.id, y.id, x.layer));
                }
            }
        }
    }
    least
}
/// Smallest ring of copper left around a hole on any layer that has a land for it.
pub fn ring(b: &Board) -> f64 {
    let mut least = f64::MAX;
    for v in &b.barrels {
        for c in b.copper.iter().filter(|c| c.id == v.id) {
            if let Shape::Disc { r, .. } = c.shape {
                least = least.min(r - v.hole.diameter / 2.0);
            }
        }
    }
    least
}

/// Reads an Excellon drill file: metric, absolute, with decimal points.
pub fn drill(text: &str) -> Result<Vec<Hole>, String> {
    let (mut tools, mut tool, mut holes, mut metric) = (BTreeMap::new(), None, vec![], false);
    let number = |s: &str| s.parse::<f64>().map_err(|_| format!("'{s}' is not a number"));
    for line in text.lines().map(str::trim) {
        if line.starts_with("METRIC") {
            metric = true;
        } else if line.starts_with("INCH") || line == "G91" {
            return Err(format!("'{line}' is not supported"));
        } else if let Some(t) = line.strip_prefix('T') {
            match t.split_once('C') {
                Some((k, d)) => _ = tools.insert(k.to_string(), number(d)? * 1e-3),
                None => tool = Some(*tools.get(t).ok_or(format!("tool {t} is not defined"))?),
            }
        } else if let Some((x, y)) = line.strip_prefix('X').and_then(|l| l.split_once('Y')) {
            let diameter = tool.ok_or("a hole comes before any tool")?;
            holes.push(Hole { at: [number(x)? * 1e-3, number(y)? * 1e-3], diameter });
        }
    }
    if metric { Ok(holes) } else { Err("the drill file does not say it is metric".into()) }
}
/// Holes that only one of the two files has, and the largest offset between matched ones.
pub fn match_holes(b: &Board, holes: &[Hole]) -> (usize, f64) {
    let (mut left, mut worst) = (holes.to_vec(), 0.0f64);
    let mut missing = 0;
    for v in &b.barrels {
        let apart = |h: &Hole| crate::shape::apart(h.at, v.hole.at);
        let near = (0..left.len())
            .filter(|&k| (left[k].diameter - v.hole.diameter).abs() < 1e-7)
            .min_by(|&i, &j| apart(&left[i]).total_cmp(&apart(&left[j])));
        match near {
            Some(k) if apart(&left[k]) < 1e-4 => worst = worst.max(apart(&left.swap_remove(k))),
            _ => missing += 1,
        }
    }
    (missing + left.len(), worst)
}
