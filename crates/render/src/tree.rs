//! The search trees that rays walk on the graphics card. The reference has a plainer one of its own, so a mistake here
//! shows when the two are compared.
use bytemuck::{Pod, Zeroable};
use gnostic_reference::{Sight, Solid};

type V = [f64; 3];
type Bounds = [V; 2];
const NOTHING: Bounds = [[f64::MAX; 3], [f64::MIN; 3]];
fn join(a: Bounds, b: Bounds) -> Bounds {
    [[0, 1, 2].map(|k| a[0][k].min(b[0][k])), [0, 1, 2].map(|k| a[1][k].max(b[1][k]))]
}

/// Two boxes, and what is in each: another node or one solid. A solid costs far more to meet than a box, so none is met
/// whose own box the ray misses.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub boxes: [Bounds; 2],
    pub to: [u32; 2],
}
/// Marks a solid.
pub const LEAF: u32 = 1 << 31;
/// No tree at all.
pub const NONE: u32 = u32::MAX;
/// Nodes that a ray can put aside; see `trace` in the shader, which has the same number.
const DEEPEST: usize = 16;
/// Solids that find room for certain: that many halve to single ones one level above the deepest.
const MOST: usize = 1 << (DEEPEST - 1);

#[derive(Clone, Debug, Default)]
pub struct Trees {
    pub nodes: Vec<Node>,
    /// Places in the scene's list. What several kinds of light meet is there for each of them.
    pub solids: Vec<u32>,
    /// By `Sight`: for places below a film, for the eye, for light that has bounced.
    pub roots: [u32; 3],
}
impl Trees {
    /// # Panics
    /// If there are more solids than the shader could ever search. Up to there no scene is too deep for it, however its
    /// solids lie: a cut is only made where halves would still do after it; see `split`.
    pub fn of(all: &[Solid]) -> Self {
        let mut me = Self { roots: [NONE; 3], ..Self::default() };
        let boxes: Vec<Bounds> = all.iter().map(|s| s.bounds().into()).collect();
        for light in [Sight::All, Sight::Eye, Sight::Bounced] {
            let meets = |s: &Solid| s.sight == Sight::All || s.sight == light;
            let mut own: Vec<u32> = (0..all.len() as u32).filter(|k| meets(&all[*k as usize])).collect();
            if own.is_empty() {
                continue;
            }
            assert!(
                own.len() <= MOST,
                "{} solids are more than the {MOST} that the card can search",
                own.len()
            );
            // As if all of it were as tall as it is wide. The cost below counts on rays from far away, which meet a
            // wide thin box from above whatever is in it, so layers would not be parted before the boxes are as narrow
            // as the layers are thin. Most rays here set out from between the layers.
            let [low, high] = own.iter().fold(NOTHING, |m, k| join(m, boxes[*k as usize]));
            let scale = [0, 1, 2].map(|k| if high[k] > low[k] { 1.0 / (high[k] - low[k]) } else { 0.0 });
            me.roots[light as usize] = me.split(&boxes, &mut own, scale, 0);
        }
        me
    }
    fn split(&mut self, boxes: &[Bounds], own: &mut [u32], scale: V, deep: usize) -> u32 {
        let n = own.len();
        if let [one] = own {
            self.solids.push(*one);
            return LEAF | (self.solids.len() as u32 - 1);
        }
        let half = |b: &Bounds| {
            let e = [0, 1, 2].map(|k| (b[1][k] - b[0][k]) * scale[k]);
            e[0] * e[1] + e[1] * e[2] + e[2] * e[0]
        };
        let middle = |k: u32, axis: usize| boxes[k as usize][0][axis] + boxes[k as usize][1][axis];
        let sort = |own: &mut [u32], axis: usize| {
            own.sort_by(|a, b| middle(*a, axis).total_cmp(&middle(*b, axis)));
        };
        // The cheapest cut by surface area, along each axis. So deep that the stack might not do, halves.
        let mut best = (f64::MAX, 0, n / 2);
        if deep + (n.ilog2() as usize) + 2 < DEEPEST {
            for axis in 0..3 {
                sort(own, axis);
                let mut right = vec![0.0; n];
                let mut m = NOTHING;
                for k in (1..n).rev() {
                    m = join(m, boxes[own[k] as usize]);
                    right[k] = half(&m);
                }
                m = NOTHING;
                for k in 1..n {
                    m = join(m, boxes[own[k - 1] as usize]);
                    let cost = half(&m) * k as f64 + right[k] * (n - k) as f64;
                    if cost < best.0 {
                        best = (cost, axis, k);
                    }
                }
            }
        }
        let (_, axis, cut) = best;
        sort(own, axis);
        let here = self.nodes.len();
        self.nodes.push(Node { boxes: [NOTHING; 2], to: [NONE; 2] });
        let (left, right) = own.split_at_mut(cut);
        for (k, part) in [left, right].into_iter().enumerate() {
            self.nodes[here].boxes[k] = part.iter().fold(NOTHING, |m, k| join(m, boxes[*k as usize]));
            self.nodes[here].to[k] = self.split(boxes, part, scale, deep + 1);
        }
        here as u32
    }
}

/// The same with positions counted from an origin, as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Raw {
    low: [f32; 3],
    a: u32,
    high: [f32; 3],
    b: u32,
    low_b: [f32; 3],
    p0: u32,
    high_b: [f32; 3],
    p1: u32,
}
impl Raw {
    /// Grown by a hair, since rounding must never lose a solid.
    pub fn of(n: &Node, origin: V) -> Self {
        let hair = |x: f32| x.abs() * 4e-7 + 1e-12;
        let from = |b: &Bounds| {
            let [low, high] = b.map(|p| [0, 1, 2].map(|k| (p[k] - origin[k]) as f32));
            [low.map(|x| x - hair(x)), high.map(|x| x + hair(x))]
        };
        let [[low, high], [low_b, high_b]] = [from(&n.boxes[0]), from(&n.boxes[1])];
        Self { low, a: n.to[0], high, b: n.to[1], low_b, p0: 0, high_b, p1: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers from 0 to 1, always the same ones.
    fn dice() -> impl FnMut() -> f64 {
        let mut x = 7u64;
        move || {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (x >> 33) as f64 / (1u64 << 31) as f64
        }
    }
    /// Wide thin plates and small blocks, as on a board, some of them for one kind of light only.
    fn board(n: usize) -> Vec<Solid> {
        let mut roll = dice();
        let sights = [Sight::All, Sight::All, Sight::Eye, Sight::Bounced];
        let one = |k: usize| {
            let wide = if k.is_multiple_of(9) { 1.0 } else { 0.02 };
            Solid {
                centre: [roll(), roll(), 0.02 * roll()],
                half: [wide * roll(), wide * roll(), 0.001 * (1.0 + roll())],
                sight: sights[k % 4],
                ..Solid::default()
            }
        };
        (0..n).map(one).collect()
    }
    fn crosses(b: &Bounds, from: V, along: V) -> bool {
        let mut ends = [0.0, f64::MAX];
        for k in 0..3 {
            let [p, q] = [0, 1].map(|s: usize| (b[s][k] - from[k]) / along[k]);
            ends = [ends[0].max(p.min(q)), ends[1].min(p.max(q))];
        }
        ends[0] <= ends[1]
    }
    /// Places in the scene's list of all solids whose boxes a ray meets on its way through one tree, and the depth.
    fn walk(t: &Trees, k: u32, meets: &dyn Fn(&Bounds) -> bool, deep: usize, out: &mut Vec<u32>) -> usize {
        if k & LEAF != 0 {
            out.push(t.solids[(k & !LEAF) as usize]);
            return deep;
        }
        let n = &t.nodes[k as usize];
        let next = |i: usize| if meets(&n.boxes[i]) { walk(t, n.to[i], meets, deep + 1, out) } else { deep };
        [0, 1].map(next).into_iter().max().unwrap_or(deep)
    }
    #[test]
    fn a_ray_finds_every_solid_whose_box_it_meets_and_no_other() {
        let all = board(400);
        let t = Trees::of(&all);
        let mut roll = dice();
        for light in [Sight::All, Sight::Eye, Sight::Bounced] {
            let root = t.roots[light as usize];
            let mut found = 0;
            for _ in 0..300 {
                let from = [roll(), roll(), 0.5 * roll() - 0.2];
                let along = [roll() - 0.5, roll() - 0.5, roll() - 0.5];
                let meets = |b: &Bounds| crosses(b, from, along);
                let mut got = vec![];
                walk(&t, root, &meets, 0, &mut got);
                got.sort_unstable();
                let there = |s: &Solid| s.sight == Sight::All || s.sight == light;
                let want: Vec<u32> = (0..all.len() as u32)
                    .filter(|k| there(&all[*k as usize]) && meets(&all[*k as usize].bounds().into()))
                    .collect();
                assert_eq!(got, want, "{light:?}");
                found += want.len();
            }
            assert!(found > 1000, "{found}");
        }
    }
    #[test]
    fn no_tree_is_deeper_than_the_shaders_stack() {
        // Many in one place: the worst for a cut by area.
        let mut all = board(3000);
        all.extend(vec![all[1]; 3000]);
        // Each half as big as the one before.
        let one = all[0];
        let half = |k| [0.5f64.powi(k); 3];
        all.extend((0..60).map(|k| Solid { half: half(k), centre: half(k), ..one }));
        // One long row, each twice as far as the one before, and as many as there may be, all in one place.
        let far = |k| Solid { centre: [2f64.powi(k), 0.0, 0.0], sight: Sight::All, ..one };
        let row = (0..900).map(far).collect();
        let heap = vec![Solid { sight: Sight::All, ..one }; MOST];
        for all in [all, row, heap] {
            let t = Trees::of(&all);
            for root in t.roots {
                let mut found = vec![];
                let deep = walk(&t, root, &|_| true, 0, &mut found);
                assert!(deep < DEEPEST && found.len() <= all.len(), "{deep}");
            }
        }
    }
    #[test]
    fn the_shader_has_room_for_the_deepest_tree() {
        assert!(include_str!("tracer.wgsl").contains(&format!("const DEEPEST = {DEEPEST}u;")));
    }
    #[test]
    #[should_panic(expected = "more than the 32768 that the card can search")]
    fn more_than_the_shader_can_search_are_refused() {
        Trees::of(&vec![board(1)[0]; MOST + 1]);
    }
    #[test]
    fn one_solid_and_none() {
        let t = Trees::of(&[]);
        assert_eq!(t.roots, [NONE; 3]);
        let t = Trees::of(&board(3)[2..]);
        assert_eq!((t.roots[Sight::Eye as usize], t.roots[Sight::Bounced as usize]), (LEAF, NONE));
    }
}
