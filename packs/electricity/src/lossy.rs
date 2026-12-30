//! The telegrapher equations in time, with a series resistance that grows as the square root of frequency.
use crate::{Constants, MU0};
use std::f64::consts::PI;

/// Square root of s as a sum of first-order branches: sqrt(s) = (2/pi) times the integral of s / (s + x^2) dx,
/// taken on a logarithmic grid. Each term is a resistor in parallel with an inductor.
pub fn branches(least: f64, most: f64, count: usize) -> Vec<(f64, f64)> {
    let (a, b) = (least.ln(), most.ln());
    let d = (b - a) / count as f64;
    (0..count)
        .map(|k| {
            let x = (a + (k as f64 + 0.5) * d).exp();
            (x * x, 2.0 / PI * x * d)
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Complex(f64, f64);
impl Complex {
    fn times(self, o: Self) -> Self {
        Self(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn root(self) -> Self {
        let r = self.0.hypot(self.1);
        Self(((r + self.0) / 2.0).max(0.0).sqrt(), ((r - self.0) / 2.0).max(0.0).sqrt().copysign(self.1))
    }
}

/// Attenuation in Np/m and phase delay in s/m from the closed form.
/// The skin effect stores as much reactance as it has resistance, so the series term is (1 + j) R.
pub fn exact(k: &Constants, hertz: f64) -> (f64, f64) {
    let w = 2.0 * PI * hertz;
    let r = k.skin * hertz.sqrt();
    let g = Complex(r, r + w * k.henries).times(Complex(k.siemens, w * k.farads)).root();
    (g.0, g.1 / w)
}

/// The same two numbers measured on a wave marched down the line.
pub fn measure(k: &Constants, hertz: f64, metres: f64, cells: usize) -> (f64, f64) {
    let (w, h) = (2.0 * PI * hertz, metres / cells as f64);
    // Leapfrog at the step that is exact without loss, made slightly shorter to stay stable with it.
    let steps = (1.0 / (hertz * 0.98 * h * k.delay())).ceil() as usize;
    let dt = 1.0 / hertz / steps as f64;
    let skin: Vec<(f64, f64)> = branches(10.0, 1e8, 60);
    // R sqrt(f) for a sine is K sqrt(2) |sqrt(s)| at 45 degrees: sqrt(j w) = sqrt(w / 2) (1 + j).
    let scale = k.skin / PI.sqrt();
    // Past the measured stretch the line goes on, long enough that nothing returns while we watch.
    let total = cells * 5 / 2;
    let (mut v, mut i) = (vec![0.0; total + 1], vec![0.0; total]);
    let mut lag = vec![0.0; total * skin.len()];
    let decay: Vec<f64> = skin.iter().map(|(p, _)| (-p * dt).exp()).collect();
    // Average over one step of a branch that relaxes during it.
    let drop: Vec<f64> = skin.iter().map(|(p, r)| r * scale * -(-p * dt).exp_m1() / (p * dt)).collect();
    let surge: f64 = drop.iter().sum();
    let (a, b) = (k.henries / dt, 0.5 * surge);
    let (c, g) = (k.farads / dt, 0.5 * k.siemens);
    let probes = [cells / 10, cells * 11 / 10];
    // The source is within 2e-16 of full size six periods after it starts; the far probe hears that one delay later.
    let settle = ((metres * 1.1 * k.delay() / dt) as usize).div_ceil(steps) * steps + 6 * steps;
    let mut sums = [[0.0; 2]; 2];
    for n in 0..settle + steps {
        let t = (n + 1) as f64 * dt;
        for x in 0..total {
            let mine = &mut lag[x * skin.len()..(x + 1) * skin.len()];
            // The drop over the branches is surge times i, less what their inductors already carry.
            let carried: f64 = mine.iter().zip(&drop).map(|(l, r)| r * l).sum();
            let old = i[x];
            i[x] = ((a - b) * old + carried + (v[x] - v[x + 1]) / h) / (a + b);
            let mean = 0.5 * (old + i[x]);
            for (l, d) in mine.iter_mut().zip(&decay) {
                *l = mean + (*l - mean) * d;
            }
        }
        v[0] = (w * t).sin() * (1.0 - (-(t * hertz).powi(2)).exp());
        for x in 1..total {
            v[x] = ((c - g) * v[x] + (i[x - 1] - i[x]) / h) / (c + g);
        }
        if n >= settle {
            for (s, p) in sums.iter_mut().zip(probes) {
                s[0] += v[p] * (w * t).cos();
                s[1] += v[p] * (w * t).sin();
            }
        }
    }
    let size = sums.map(|s| s[0].hypot(s[1]));
    let phase = sums.map(|s| s[0].atan2(s[1]));
    let length = (probes[1] - probes[0]) as f64 * h;
    // Whole turns between the probes come from the lossless delay.
    let rough = w * k.delay() * length;
    let turn = phase[0] - phase[1];
    let angle = turn + ((rough - turn) / (2.0 * PI)).round() * 2.0 * PI;
    ((size[0] / size[1]).ln() / length, angle / w / length)
}

/// Solve the current's own diffusion into a conductor and read off where it has fallen to 1/e.
pub fn skin_depth_by_diffusion(hertz: f64, siemens: f64, cells: usize) -> f64 {
    let w = 2.0 * PI * hertz;
    // J'' = j w mu s J over a slab much thicker than the answer, with J = 1 at the surface and 0 far inside.
    let deep = 12.0 / (w * MU0 * siemens / 2.0).sqrt();
    let h = deep / cells as f64;
    let q = w * MU0 * siemens * h * h;
    // Forward sweep for J[k-1] - (2 + j q) J[k] + J[k+1] = 0.
    let (mut c, mut d) = (vec![Complex(0.0, 0.0); cells], vec![Complex(0.0, 0.0); cells]);
    (c[0], d[0]) = (Complex(0.0, 0.0), Complex(1.0, 0.0));
    for k in 1..cells {
        let m = Complex(-2.0 - c[k - 1].0, -q - c[k - 1].1);
        let size = m.0 * m.0 + m.1 * m.1;
        let inverse = Complex(m.0 / size, -m.1 / size);
        c[k] = inverse;
        d[k] = Complex(-d[k - 1].0, -d[k - 1].1).times(inverse);
    }
    let mut j = vec![Complex(0.0, 0.0); cells + 1];
    for k in (0..cells).rev() {
        let next = c[k].times(j[k + 1]);
        j[k] = Complex(d[k].0 - next.0, d[k].1 - next.1);
    }
    let size: Vec<f64> = j.iter().map(|z| z.0.hypot(z.1)).collect();
    let k = size.iter().position(|s| *s < (-1.0f64).exp()).unwrap_or(cells);
    // Straight in the logarithm between the two samples.
    let (a, b) = (size[k - 1].ln(), size[k].ln());
    h * ((k - 1) as f64 + (a + 1.0) / (a - b))
}
