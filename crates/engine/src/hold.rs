//! How hard bodies that touch push on each other: just so hard that none sinks into the other, never a pull, and along the
//! surface no more than friction can hold (Coulomb).
//!
//! All touches of a group are solved together. First they take turns, each one right for itself, and what the last turns have
//! changed tells where all of it is going (Silcowitz-Hansen, Niebe and Erleben, Vis. Comput. 26, 893, 2010). That is enough
//! nearly always. Where something presses a hundred times harder than what lies between weighs, it would take thousands of
//! turns. Then the speeds of all bodies are found at once, as the lowest place of one sum (Castro, Permenter and Han,
//! arXiv:2110.10107).
use crate::vec::*;

/// Speeds of a body, and what one push does to them. Nothing moves what has no lightness.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flow {
    pub v: V,
    pub w: V,
    pub light: f64,
    /// How fast 1 Nms around each axis of the room turns it.
    pub easy: [V; 3],
}
/// A place where two bodies touch.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    pub a: usize,
    pub b: usize,
    /// Out of the other body, then along its surface.
    pub ways: [V; 3],
    /// Leverage on both bodies, and how fast it turns them.
    lever: [[V; 3]; 2],
    spin: [[V; 3]; 2],
    /// How fast 1 Ns along each way parts them, and 1 Nms around each turns them against each other.
    ease: [f64; 6],
    /// Speeds along the ways that the pushes have to bring about, or more outwards.
    pub want: V,
    whirl: [[V; 3]; 2],
    /// How far ahead of its middle a body that rolls presses, and the radius of the disc where it touches, per cube root of
    /// the push.
    pub ahead: f64,
    pub disc: f64,
    wide: f64,
    /// Ns out and along, Nms around the way out and around the other two.
    pub push: [f64; 6],
}
/// Three directions turned by a symmetric table.
fn leaned(table: &[V; 3], ways: &[V; 3]) -> [V; 3] {
    ways.map(|d| table.map(|r| dot(r, d)))
}
/// Not more than this in any direction.
fn held(v: [f64; 2], most: f64) -> [f64; 2] {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if l <= most { v } else { v.map(|x| x * most / l) }
}
impl Grip {
    /// Between `a` and `b`, which it reaches with these arms from their middles; `n` leads from `b` to `a`.
    pub fn new(flows: &[Flow], [a, b]: [usize; 2], arms: [V; 2], n: V) -> Self {
        let (u, v) = frame(n);
        let ways = [n, u, v];
        let lever = arms.map(|r| ways.map(|d| cross(r, d)));
        let (p, q) = (&flows[a], &flows[b]);
        let spin = [leaned(&p.easy, &lever[0]), leaned(&q.easy, &lever[1])];
        let whirl = [leaned(&p.easy, &ways), leaned(&q.easy, &ways)];
        let light = p.light + q.light;
        let ease = std::array::from_fn(|k| {
            let all = match k {
                0..3 => light + dot(lever[0][k], spin[0][k]) + dot(lever[1][k], spin[1][k]),
                _ => dot(ways[k - 3], add(whirl[0][k - 3], whirl[1][k - 3])),
            };
            all.max(1e-30)
        });
        let (want, push) = ([0.0; 3], [0.0; 6]);
        Self { a, b, ways, lever, spin, ease, want, whirl, ahead: 0.0, disc: 0.0, wide: 0.0, push }
    }
    /// How fast they part along a way, or turn against each other around it.
    fn speed(&self, f: &[Flow], k: usize) -> f64 {
        let (a, b) = (&f[self.a], &f[self.b]);
        match k {
            0..3 => {
                dot(self.ways[k], sub(a.v, b.v)) + dot(self.lever[0][k], a.w) - dot(self.lever[1][k], b.w)
            }
            _ => dot(self.ways[k - 3], sub(a.w, b.w)),
        }
    }
    /// How much faster it has to get along a way or around it.
    fn lack(&self, f: &[Flow], k: usize) -> f64 {
        if k < 3 { self.want[k] - self.speed(f, k) } else { -self.speed(f, k) }
    }
    fn kick(&self, f: &mut [Flow], k: usize, push: f64) {
        for (i, side, s) in [(self.a, 0, push), (self.b, 1, -push)] {
            let q = &mut f[i];
            if k < 3 {
                q.v = mad(q.v, self.ways[k], s * q.light);
                q.w = mad(q.w, self.spin[side][k], s);
            } else {
                q.w = mad(q.w, self.whirl[side][k - 3], s);
            }
        }
    }
    /// Another push. Returns how much faster that makes them.
    fn set(&mut self, f: &mut [Flow], k: usize, push: f64) -> f64 {
        let more = push - self.push[k];
        self.push[k] = push;
        self.kick(f, k, more);
        (more * self.ease[k]).abs()
    }
    /// How hard it can rub, be twisted and resist rolling.
    fn limits(&self, rubs: f64) -> [f64; 3] {
        let out = self.push[0].max(0.0);
        // A round contact presses on a small disc, which rubs against being twisted.
        [rubs * out, 3.0 * std::f64::consts::PI / 16.0 * rubs * self.wide * out, self.ahead * out]
    }
    /// What it would take here if nothing else changed.
    fn right(&mut self, f: &mut [Flow], rubs: f64) -> f64 {
        let next = |g: &Self, f: &[Flow], k: usize| g.push[k] + g.lack(f, k) / g.ease[k];
        let out = next(self, f, 0).max(0.0);
        let mut most = self.set(f, 0, out);
        let [rub, twist, roll] = self.limits(rubs);
        let along = held([next(self, f, 1), next(self, f, 2)], rub);
        most = most.max(self.set(f, 1, along[0])).max(self.set(f, 2, along[1]));
        if self.ahead > 0.0 {
            let round = held([next(self, f, 4), next(self, f, 5)], roll);
            let twist = next(self, f, 3).clamp(-twist, twist);
            self.set(f, 3, twist);
            self.set(f, 4, round[0]);
            self.set(f, 5, round[1]);
        }
        most
    }
}
/// Turns after which all speeds are looked for at once, and all turns at most.
const TURNS: usize = 20;
const ALL: usize = 160;
/// Sums and products that one group may cost that way in one step in time, about half a thousandth of a second. What it has
/// found by then is where the next step goes on from.
const WORK: f64 = 1.5e6;
/// How much stiffer than their bodies are easy to move the touches are taken for there.
const STIFF: f64 = 2e3;
/// Speeds in m/s that are right enough.
const RIGHT: f64 = 3e-6;

/// Finds all pushes of a group, starting from those that it has. `flows` are the speeds without them, and then with them.
pub fn hold(flows: &mut [Flow], grips: &mut [Grip], rubs: f64) {
    for g in grips.iter() {
        (0..6).filter(|k| g.push[*k] != 0.0).for_each(|k| g.kick(flows, k, g.push[k]));
    }
    let few = grips.len() < 3;
    let mut trend = vec![[0.0; 6]; if few { 0 } else { grips.len() }];
    let (mut before, mut change) = (trend.clone(), 0.0);
    let turns = if few { 12 } else { (6000 / grips.len()).clamp(ALL / 4, ALL) };
    let mut left = WORK;
    for turn in 0..turns {
        before.iter_mut().zip(grips.iter()).for_each(|(b, g)| *b = g.push);
        let mut most = 0.0f64;
        for g in grips.iter_mut() {
            if turn % 8 == 0 && g.ahead > 0.0 {
                g.wide = g.disc * g.push[0].max(0.0).cbrt();
            }
            most = most.max(g.right(flows, rubs));
        }
        if most < RIGHT {
            break;
        }
        if few {
            continue;
        }
        if turn % TURNS == TURNS - 1 && left > 0.0 {
            at_once(flows, grips, rubs, &mut left);
            change = 0.0;
            trend.fill([0.0; 6]);
            continue;
        }
        let mut now = 0.0;
        for (b, g) in before.iter_mut().zip(grips.iter()) {
            for ((b, push), ease) in b.iter_mut().zip(g.push).zip(g.ease) {
                *b = push - *b;
                now += *b * *b * ease;
            }
        }
        let keep = if change == 0.0 || now > change { 0.0 } else { now / change };
        change = now;
        for ((p, d), g) in trend.iter_mut().zip(&before).zip(grips.iter_mut()) {
            for k in 0..6 {
                let more = keep * p[k];
                if more != 0.0 {
                    g.push[k] += more;
                    g.kick(flows, k, more);
                }
                p[k] = more + d[k];
            }
        }
    }
}
/// What a touch answers to a wish for a push: the nearest one that it can bear, and how much more or less that gets when the
/// wish changes.
struct Answer {
    push: [f64; 6],
    gain: [[f64; 6]; 6],
}
/// The nearest pair not longer than `most`, and how it follows.
fn kept(wish: [f64; 2], most: f64) -> ([f64; 2], [[f64; 2]; 2]) {
    let l = (wish[0] * wish[0] + wish[1] * wish[1]).sqrt();
    if l <= most {
        return (wish, [[1.0, 0.0], [0.0, 1.0]]);
    }
    let (d, r) = (wish.map(|x| x / l), most / l);
    (
        d.map(|x| x * most),
        [[r * (1.0 - d[0] * d[0]), -r * d[0] * d[1]], [-r * d[0] * d[1], r * (1.0 - d[1] * d[1])]],
    )
}
fn answer(wish: [f64; 6], rubs: f64, [_, twist, roll]: [f64; 3]) -> Answer {
    let (mut push, mut gain) = ([0.0; 6], [[0.0; 6]; 6]);
    let (out, along) = (wish[0], (wish[1] * wish[1] + wish[2] * wish[2]).sqrt());
    if along <= rubs * out {
        for k in 0..3 {
            (push[k], gain[k][k]) = (wish[k], 1.0);
        }
    } else if out + rubs * along > 0.0 {
        // It slides: the nearest place on the cone.
        let all = 1.0 / (1.0 + rubs * rubs);
        let d = [1.0, rubs * wish[1] / along, rubs * wish[2] / along];
        push[0] = all * (out + rubs * along);
        for k in 0..3 {
            push[k] = push[0] * d[k];
            (0..3).for_each(|j| gain[k][j] = all * d[k] * d[j]);
        }
        let (r, d) = (rubs * push[0] / along, [wish[1] / along, wish[2] / along]);
        for k in 0..2 {
            for j in 0..2 {
                gain[k + 1][j + 1] += r * (f64::from(u8::from(k == j)) - d[k] * d[j]);
            }
        }
    }
    (push[3], gain[3][3]) = (wish[3].clamp(-twist, twist), f64::from(u8::from(wish[3].abs() <= twist)));
    let (round, follows) = kept([wish[4], wish[5]], roll);
    for k in 0..2 {
        push[k + 4] = round[k];
        (0..2).for_each(|j| gain[k + 4][j + 4] = follows[k][j]);
    }
    Answer { push, gain }
}
/// A touch as the sum over all bodies sees it.
struct Damper {
    /// The numbers of both bodies, and what they have to do for each way.
    who: [usize; 2],
    arms: [[[f64; 6]; 2]; 6],
    /// How many ways it has: three, or six where something round rolls.
    ways: usize,
    /// How fast each way gives under 1 Ns.
    soft: [f64; 6],
    /// How fast it slides off the surface for the sum, which it does not do really.
    lifts: f64,
    from: [f64; 6],
}
impl Damper {
    fn speed(&self, v: &[f64], k: usize) -> f64 {
        let side = |(i, j): (&usize, &[f64; 6])| match *i {
            usize::MAX => 0.0,
            i => j.iter().zip(&v[6 * i..]).map(|(j, v)| j * v).sum(),
        };
        self.who.iter().zip(&self.arms[k]).map(side).sum()
    }
}
/// The speeds of all bodies at once. With every touch taken for a very stiff damper they are where a sum has its only
/// lowest place, and Newton's steps downhill always get there (Castro, Permenter and Han, arXiv:2110.10107). From the pushes
/// found there it starts again, until the dampers give no more, and without the lift that the sum has for what slides.
fn at_once(flows: &mut [Flow], grips: &mut [Grip], rubs: f64, left: &mut f64) {
    // Numbers for the bodies that can move.
    let mut slot = vec![usize::MAX; flows.len()];
    let mut who = vec![];
    for i in grips.iter().flat_map(|g| [g.a, g.b]) {
        if flows[i].light > 0.0 && slot[i] == usize::MAX {
            slot[i] = who.len();
            who.push(i);
        }
    }
    let n = 6 * who.len();
    // The first body that each of them has to do with, in the order of their numbers.
    let mut first: Vec<usize> = (0..who.len()).collect();
    for (a, b) in grips.iter().map(|g| (slot[g.a], slot[g.b])).filter(|(a, b)| *a.max(b) != usize::MAX) {
        first[a.max(b)] = first[a.max(b)].min(a.min(b));
    }
    let work = 18.0 * (0..who.len()).map(|i| ((i - first[i] + 1) as f64).powi(2)).sum::<f64>() * 6.0
        + 500.0 * grips.len() as f64;
    let heavy: Vec<[[f64; 6]; 6]> = who
        .iter()
        .map(|i| {
            let (mut t, turns) = ([[0.0; 6]; 6], inverse(&flows[*i].easy));
            for k in 0..3 {
                t[k][k] = 1.0 / flows[*i].light;
                t[k + 3][3..].copy_from_slice(&turns[k]);
            }
            t
        })
        .collect();
    let weigh = |v: &[f64]| -> Vec<f64> {
        let one = |(v, t): (_, &[[f64; 6]; 6])| {
            t.map(|r| r.iter().zip::<&[f64]>(v).map(|(t, v)| t * v).sum::<f64>())
        };
        v.chunks(6).zip(&heavy).flat_map(one).collect()
    };
    let mut all: Vec<Damper> = grips
        .iter()
        .map(|g| {
            let arms = std::array::from_fn(|k| {
                std::array::from_fn(|side| {
                    let (way, turn) =
                        if k < 3 { (g.ways[k], g.lever[side][k]) } else { ([0.0; 3], g.ways[k - 3]) };
                    let s = 1.0 - 2.0 * side as f64;
                    [way[0], way[1], way[2], turn[0], turn[1], turn[2]].map(|x| s * x)
                })
            });
            let most = |k: [usize; 3]| k.iter().map(|k| g.ease[*k]).fold(0.0, f64::max) / STIFF;
            let (push, turn) = (most([0, 1, 2]), most([3, 4, 5]));
            let who = [g.a, g.b].map(|i| slot[i]);
            let ways = if g.ahead > 0.0 { 6 } else { 3 };
            Damper { who, arms, ways, soft: [push, push, push, turn, turn, turn], lifts: 0.0, from: [0.0; 6] }
        })
        .collect();
    let mut best = (f64::MAX, vec![]);
    for _ in 0..12 {
        for (d, g) in all.iter_mut().zip(grips.iter()) {
            d.lifts = rubs * g.lack(flows, 1).hypot(g.lack(flows, 2));
            for k in 0..6 {
                d.from[k] = g.push[k] + (g.lack(flows, k) - if k == 0 { d.lifts } else { 0.0 }) / d.soft[k];
            }
        }
        let limits: Vec<[f64; 3]> = grips.iter().map(|g| g.limits(rubs)).collect();
        // How much faster everything gets.
        let mut v = vec![0.0; n];
        let mut done: Vec<Answer> = all.iter().zip(&limits).map(|(d, l)| answer(d.from, rubs, *l)).collect();
        for _ in 0..20 {
            *left -= work;
            let mut right: Vec<f64> = weigh(&v).iter().map(|x| -x).collect();
            let mut t = vec![0.0; n * n];
            for (s, heavy) in heavy.iter().enumerate() {
                (0..6).for_each(|k| t[(6 * s + k) * n + 6 * s..][..6].copy_from_slice(&heavy[k]));
            }
            for ((d, g), now) in all.iter().zip(grips.iter()).zip(&done) {
                for (side, s) in d.who.iter().enumerate().filter(|w| *w.1 != usize::MAX) {
                    // What a speed along each way of this body brings as a push along every way.
                    let mut brings = [[0.0; 6]; 6];
                    for (k, brings) in brings.iter_mut().enumerate().take(d.ways) {
                        let more = now.push[k] - g.push[k];
                        for x in 0..6 {
                            right[6 * s + x] += more * d.arms[k][side][x];
                            brings[x] =
                                (0..d.ways).map(|j| now.gain[k][j] / d.soft[j] * d.arms[j][side][x]).sum();
                        }
                    }
                    for (other, r) in d.who.iter().enumerate().filter(|w| w.1 <= s) {
                        for x in 0..6 {
                            for y in 0..6 {
                                t[(6 * s + x) * n + 6 * r + y] +=
                                    (0..d.ways).map(|k| brings[k][x] * d.arms[k][other][y]).sum::<f64>();
                            }
                        }
                    }
                }
            }
            let down: Vec<f64> = right.clone();
            if !solve(&mut t, &mut right, &first) {
                return;
            }
            let way = right;
            // Along this way to where the sum is lowest. Its slope there only ever rises.
            let (still, more) = (weigh(&v), weigh(&way));
            let fast: Vec<[f64; 6]> = all.iter().map(|d| std::array::from_fn(|k| d.speed(&way, k))).collect();
            let been: Vec<[f64; 6]> = all.iter().map(|d| std::array::from_fn(|k| d.speed(&v, k))).collect();
            let at = |far: f64| -> (f64, Vec<Answer>) {
                let mut slope: f64 =
                    way.iter().zip(still.iter().zip(&more)).map(|(w, (s, m))| w * (s + far * m)).sum();
                let answers: Vec<Answer> = (0..all.len())
                    .map(|i| {
                        let wish = std::array::from_fn(|k| {
                            all[i].from[k] - (been[i][k] + far * fast[i][k]) / all[i].soft[k]
                        });
                        let a = answer(wish, rubs, limits[i]);
                        slope -= (0..6).map(|k| fast[i][k] * (a.push[k] - grips[i].push[k])).sum::<f64>();
                        a
                    })
                    .collect();
                (slope, answers)
            };
            let steep: f64 = -way.iter().zip(&down).map(|(w, d)| w * d).sum::<f64>();
            let (mut low, mut high) = ((0.0, steep), (1.0, 0.0));
            let (mut far, mut slope);
            (slope, done) = at(1.0);
            (far, high.1) = (1.0, slope);
            for _ in 0..12 {
                if slope.abs() <= 0.1 * steep.abs() || far == 1.0 && slope < 0.0 {
                    break;
                }
                // Between the middle and where a straight line would be level.
                let line = low.0 - low.1 * (high.0 - low.0) / (high.1 - low.1);
                far = 0.5 * (line + 0.5 * (low.0 + high.0));
                (slope, done) = at(far);
                if slope < 0.0 { low = (far, slope) } else { high = (far, slope) }
            }
            v.iter_mut().zip(&way).for_each(|(v, w)| *v += far * w);
            let most = fast.iter().flat_map(|f| &f[..3]).fold(0.0f64, |m, f| m.max(f.abs()));
            if most < 0.3 * RIGHT || far == 1.0 && slope.abs() < 1e-9 * steep.abs() {
                break;
            }
        }
        let mut most = 0.0f64;
        for ((d, g), now) in all.iter().zip(grips.iter_mut()).zip(&done) {
            for k in 0..3 {
                most = most.max((now.push[k] - g.push[k]).abs() * d.soft[k]);
            }
            (0..6).for_each(|k| _ = g.set(flows, k, now.push[k]));
            let lifts = rubs * g.lack(flows, 1).hypot(g.lack(flows, 2));
            most = most.max((lifts - d.lifts).abs());
        }
        if most < best.0 {
            best = (most, grips.iter().map(|g| g.push).collect());
        }
        if most < RIGHT || *left < 0.0 {
            break;
        }
    }
    for (g, push) in grips.iter_mut().zip(&best.1) {
        (0..6).for_each(|k| _ = g.set(flows, k, push[k]));
    }
}
fn inverse(t: &[V; 3]) -> [V; 3] {
    let [a, b, c] = *t;
    let rows = [cross(b, c), cross(c, a), cross(a, b)];
    let all = dot(a, rows[0]);
    // A symmetric table stays one.
    rows.map(|r| mul(r, 1.0 / all))
}
/// Products of pairs, all added up, several at a time.
fn pairs(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mut all = [0.0; 8];
    for (a, b) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        (0..8).for_each(|i| all[i] += a[i] * b[i]);
    }
    let rest = n - n % 8;
    all.iter().sum::<f64>() + a[rest..].iter().zip(&b[rest..]).map(|(a, b)| a * b).sum::<f64>()
}
/// Equations with a symmetric, positive table, of which only the lower half counts (Cholesky). The answer replaces `right`.
/// Left of the body that `first` names for each there is nothing, and there never will be.
fn solve(t: &mut [f64], right: &mut [f64], first: &[usize]) -> bool {
    let n = right.len();
    for i in 0..n {
        let from = 6 * first[i / 6];
        for j in from..=i {
            let (head, row) = t.split_at_mut(i * n);
            let begin = from.max(6 * first[j / 6]);
            if i == j {
                let left = row[j] - pairs(&row[begin..j], &row[begin..j]);
                if left <= 0.0 {
                    return false;
                }
                row[i] = left.sqrt();
            } else {
                row[j] =
                    (row[j] - pairs(&row[begin..j], &head[j * n + begin..][..j - begin])) / head[j * n + j];
            }
        }
        let row = &t[i * n..][..=i];
        right[i] = (right[i] - pairs(&row[from..i], &right[from..i])) / row[i];
    }
    for i in (0..n).rev() {
        let from = 6 * first[i / 6];
        right[i] /= t[i * n + i];
        let x = right[i];
        right[from..i].iter_mut().zip(&t[i * n + from..]).for_each(|(r, t)| *r -= t * x);
    }
    true
}
