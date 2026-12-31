//! What a surface does with light, from its measured refractive index alone.
use crate::{LIGHT, Material, ROOM, planck};
use std::f64::consts::PI;

/// n and k: how much slower light runs inside, and how fast it dies there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Index {
    pub n: f64,
    pub k: f64,
}

/// Unpolarised light reflected at the border from a clear medium of index `from` into `to`, at this cosine to the normal.
pub fn fresnel(from: f64, to: Index, cos: f64) -> f64 {
    // Everything counts in units of the medium in front.
    let (n, k) = (to.n / from, to.k / from);
    let c = cos.clamp(0.0, 1.0);
    let s2 = 1.0 - c * c;
    let (n2, k2) = (n * n, k * k);
    let t0 = n2 - k2 - s2;
    let a2b2 = (t0 * t0 + 4.0 * n2 * k2).sqrt();
    let a = ((a2b2 + t0) * 0.5).max(0.0).sqrt();
    let (t1, t2) = (a2b2 + c * c, 2.0 * a * c);
    let rs = (t1 - t2) / (t1 + t2);
    let (t3, t4) = (c * c * a2b2 + s2 * s2, t2 * s2);
    let rp = if t3 + t4 > 0.0 { rs * (t3 - t4) / (t3 + t4) } else { rs };
    0.5 * (rs + rp)
}

impl Material {
    /// The measured index at room temperature.
    fn measured(&self, um: f64) -> Index {
        let t = &self.nk;
        let last = t[t.len() - 1];
        let i = t.partition_point(|r| r[0] <= um).clamp(1, t.len() - 1);
        let (a, b) = (t[i - 1], t[i]);
        let f = ((um / a[0]).ln() / (b[0] / a[0]).ln()).clamp(0.0, 1.0);
        let here = Index { n: a[1] + (b[1] - a[1]) * f, k: a[2] + (b[2] - a[2]) * f };
        // Beyond the last measurement a metal's free electrons answer alone, and their answer is known.
        if um > last[0]
            && let Some(d) = self.drude
        {
            let end = square(Index { n: last[1], k: last[2] });
            let (was, now) = (free(d, last[0]), free(d, um));
            return root([end[0] - was[0] + now[0], end[1] - was[1] + now[1]]);
        }
        here
    }
    /// Index at a temperature. In a metal the free electrons are stopped more often when it is hot, by as much as its
    /// electrical resistance grows; everything else keeps its room temperature value.
    pub fn index(&self, um: f64, kelvin: f64) -> Index {
        let cold = self.measured(um);
        let (Some([wp, g]), Some(at), Some(room)) =
            (self.drude, self.resistivity(kelvin), self.resistivity(ROOM))
        else {
            return cold;
        };
        let (was, now) = (free([wp, g], um), free([wp, g * at / room], um));
        let e = square(cold);
        root([e[0] - was[0] + now[0], (e[1] - was[1] + now[1]).max(0.0)])
    }
    /// Share of light thrown back by a smooth surface in air.
    pub fn reflectance(&self, um: f64, kelvin: f64, cos: f64) -> f64 {
        fresnel(1.0, self.index(um, kelvin), cos)
    }
    /// Per metre: how fast light dies inside.
    pub fn absorption(&self, um: f64, kelvin: f64) -> f64 {
        4.0 * PI * self.index(um, kelvin).k / (um * 1e-6)
    }
    /// Share of a black body's radiation that a layer sends out into the half space above it. `thick` is the mean length
    /// of a way through the body, in metres. What a body absorbs it also radiates, so this is one minus what it throws back
    /// or lets through.
    pub fn emittance(&self, um: f64, kelvin: f64, thick: f64) -> f64 {
        let index = self.index(um, kelvin);
        let pass = (-self.absorption(um, kelvin) * thick).exp();
        const STEPS: usize = 12;
        (0..STEPS)
            .map(|i| {
                // Equal shares of the cosine weighted half space.
                let cos = ((i as f64 + 0.5) / STEPS as f64).sqrt();
                let r = fresnel(1.0, index, cos);
                (1.0 - r) * (1.0 - pass) / (1.0 - r * pass)
            })
            .sum::<f64>()
            / STEPS as f64
    }
    /// The same over all wavelengths of a black body at `source` kelvin: with the body's own temperature this is how well
    /// it radiates, with the room's how much of the room's heat it takes.
    pub fn total_emittance(&self, kelvin: f64, source: f64, thick: f64) -> f64 {
        // Equal steps of the logarithm of the wavelength, from where a black body has hardly begun to where it has ended.
        const STEPS: usize = 160;
        let (lo, hi) = (300.0 / source, 60_000.0 / source);
        let (mut sum, mut all) = (0.0, 0.0);
        for i in 0..STEPS {
            let um = lo * (hi / lo).powf((i as f64 + 0.5) / STEPS as f64);
            let w = planck(um * 1e-6, source) * um;
            sum += w * self.emittance(um, kelvin, thick);
            all += w;
        }
        sum / all
    }
}

/// Response of free electrons, as real and imaginary part of the square of the index.
fn free([wp, g]: [f64; 2], um: f64) -> [f64; 2] {
    let w = 2.0 * PI * LIGHT / (um * 1e-6);
    let d = w * w + g * g;
    [-wp * wp / d, wp * wp * g / (w * d)]
}
fn square(i: Index) -> [f64; 2] {
    [i.n * i.n - i.k * i.k, 2.0 * i.n * i.k]
}
fn root([re, im]: [f64; 2]) -> Index {
    let size = re.hypot(im);
    Index { n: ((size + re) * 0.5).max(0.0).sqrt(), k: ((size - re) * 0.5).max(0.0).sqrt() }
}
