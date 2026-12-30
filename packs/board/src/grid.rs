//! Networks of conductances, solved by conjugate gradients, and graded grid lines to build them on.
pub struct Network {
    /// (node, node, siemens)
    pub links: Vec<(u32, u32, f64)>,
    pub nodes: usize,
}
impl Network {
    /// Voltages when `held` nodes keep a value and `pushed` nodes take a current. Every other node balances.
    pub fn solve(&self, held: &[(u32, f64)], pushed: &[(u32, f64)]) -> Result<Vec<f64>, String> {
        let n = self.nodes;
        let mut start = vec![0u32; n + 1];
        for (a, b, _) in &self.links {
            start[*a as usize + 1] += 1;
            start[*b as usize + 1] += 1;
        }
        for k in 0..n {
            start[k + 1] += start[k];
        }
        let mut at = start.clone();
        let mut to = vec![(0u32, 0.0f64); 2 * self.links.len()];
        let mut diagonal = vec![0.0; n];
        for &(a, b, g) in &self.links {
            for (x, y) in [(a, b), (b, a)] {
                to[at[x as usize] as usize] = (y, g);
                at[x as usize] += 1;
                diagonal[x as usize] += g;
            }
        }
        // Neighbours with lower numbers first, and where the others begin.
        let split: Vec<u32> = (0..n)
            .map(|k| {
                let part = &mut to[start[k] as usize..start[k + 1] as usize];
                part.sort_unstable_by_key(|p| p.0);
                start[k] + part.partition_point(|p| (p.0 as usize) < k) as u32
            })
            .collect();
        let mut free = vec![true; n];
        let mut v = vec![0.0; n];
        for &(k, x) in held {
            (free[k as usize], v[k as usize]) = (false, x);
        }
        let row = |v: &[f64], k: usize| {
            let part = &to[start[k] as usize..start[k + 1] as usize];
            diagonal[k] * v[k] - part.iter().map(|(j, g)| g * v[*j as usize]).sum::<f64>()
        };
        // An incomplete Cholesky factor of the same pattern as preconditioner. What it drops goes back to the diagonal, so
        // that it is right for smooth fields: on fine grids it needs a fraction of the rounds of plain sweeps.
        const BACK: f64 = 0.98;
        let mut pivot = vec![0.0; n];
        for k in 0..n {
            if !free[k] || diagonal[k] <= 0.0 {
                continue;
            }
            let lower =
                to[start[k] as usize..split[k] as usize].iter().filter(|(j, _)| pivot[*j as usize] > 0.0);
            let less: f64 = lower
                .map(|(j, g)| {
                    let j = *j as usize;
                    let ahead = &to[split[j] as usize..start[j + 1] as usize];
                    let all: f64 = ahead.iter().filter(|(m, _)| free[*m as usize]).map(|(_, g)| g).sum();
                    g / pivot[j] * (g + BACK * (all - g))
                })
                .sum();
            // Never lower than a small share of the whole, so that it stays a pivot whatever the network.
            pivot[k] = (diagonal[k] - less).max(1e-3 * diagonal[k]);
        }
        let sweep = |r: &[f64], z: &mut [f64]| {
            let sum = |z: &[f64], a: u32, b: u32| -> f64 {
                to[a as usize..b as usize].iter().map(|(j, g)| g * z[*j as usize]).sum()
            };
            for k in 0..n {
                z[k] = if pivot[k] > 0.0 { (r[k] + sum(z, start[k], split[k])) / pivot[k] } else { 0.0 };
            }
            for k in (0..n).rev() {
                if pivot[k] > 0.0 {
                    z[k] += sum(z, split[k], start[k + 1]) / pivot[k];
                }
            }
        };
        let mut r: Vec<f64> = (0..n).map(|k| if free[k] { -row(&v, k) } else { 0.0 }).collect();
        for &(k, i) in pushed {
            if free[k as usize] {
                r[k as usize] += i;
            }
        }
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let mut z = vec![0.0; n];
        sweep(&r, &mut z);
        let (mut p, mut rz) = (z.clone(), dot(&r, &z));
        // A residual of 1e-8. Halving the grid moves the answer by a thousand times more.
        let goal = rz * 1e-16;
        for _ in 0..20_000 {
            if rz <= goal {
                return if v.iter().all(|x| x.is_finite()) {
                    Ok(v)
                } else {
                    Err("the field is not finite".into())
                };
            }
            let q: Vec<f64> = (0..n).map(|k| if free[k] { row(&p, k) } else { 0.0 }).collect();
            let a = rz / dot(&p, &q);
            for k in 0..n {
                v[k] += a * p[k];
                r[k] -= a * q[k];
            }
            sweep(&r, &mut z);
            let next = dot(&r, &z);
            let b = next / rz;
            for k in 0..n {
                p[k] = z[k] + b * p[k];
            }
            rz = next;
        }
        Err("the field did not settle in 20000 rounds".into())
    }
    /// Watts turned to heat in some of the links.
    pub fn heat(&self, v: &[f64], which: impl Fn(usize) -> bool) -> f64 {
        let one = |(_, &(a, b, g)): (usize, &(u32, u32, f64))| g * (v[a as usize] - v[b as usize]).powi(2);
        self.links.iter().enumerate().filter(|(k, _)| which(*k)).map(one).sum()
    }
}

/// Grid lines from `from` to `to`: steps of `fine` inside each window, growing by at most `ratio` away from them.
/// Every window edge is a line.
pub fn lines(from: f64, to: f64, windows: &[(f64, f64, f64)], ratio: f64) -> Vec<f64> {
    let widest = (to - from) / 20.0;
    let size = |x: f64| {
        let step = |&(a, b, fine): &(f64, f64, f64)| {
            let away = (a - x).max(x - b).max(0.0);
            fine + away * (ratio - 1.0)
        };
        windows.iter().map(step).fold(widest, f64::min)
    };
    let mut marks: Vec<f64> = windows
        .iter()
        .flat_map(|w| [w.0, w.1])
        .chain([from, to])
        .filter(|x| (from..=to).contains(x))
        .collect();
    marks.sort_by(f64::total_cmp);
    marks.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    let mut out = vec![from];
    for m in marks.windows(2) {
        // Walk with the wanted step, then stretch the walk so that it ends exactly on the mark.
        let mut walk = vec![m[0]];
        while *walk.last().unwrap() < m[1] - 1e-15 {
            let x = *walk.last().unwrap();
            let guess = size(x);
            walk.push(x + size(x + 0.5 * guess).min(guess * ratio));
        }
        let stretch = (m[1] - m[0]) / (walk.last().unwrap() - m[0]);
        out.extend(walk[1..].iter().map(|x| m[0] + (x - m[0]) * stretch));
    }
    out
}
