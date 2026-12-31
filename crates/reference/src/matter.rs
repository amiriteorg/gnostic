//! What surfaces do with light. Directions are in the surface's own axes, z along its normal, both pointing away.
use crate::Rgb;
use gnostic_frames::{Vec3, add, dot, norm, scale, sub};
use serde::{Deserialize, Serialize};
use std::{f64::consts::PI, sync::Arc};

/// How much of a rough surface hides behind itself. Mitsuba multiplies the two directions, pbrt treats them together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shadowing {
    Separate,
    Joint,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Matter {
    Diffuse {
        colour: Rgb,
    },
    /// A metal, or silicon, with its optical constants and a GGX roughness.
    Conductor {
        eta: Rgb,
        k: Rgb,
        rough: f64,
    },
    /// Clear and smooth. `absorb` is what a metre inside takes away, as an exponent.
    Glass {
        index: f64,
        absorb: Rgb,
    },
    /// A diffuse body under a clear rough skin. `veil` is what the skin's thickness takes away straight through, as an
    /// exponent; light on a slant and light thrown back inside goes a longer way.
    Coated {
        colour: Rgb,
        index: f64,
        rough: f64,
        veil: Rgb,
    },
    /// A smooth face under films so thin that light in them interferes. The table is worked out from the whole
    /// spectrum; `thick` is the films' thickness here over the one the table is centred on.
    Layered {
        table: Arc<Layered>,
        thick: f64,
        rough: f64,
    },
    /// Tabulated reflectance. `rough`, a core and a haze, only guides where to look for light.
    Measured {
        table: Arc<Measured>,
        rough: [f64; 2],
    },
    /// A clear tinted film such as solder mask, over whatever lies up to `deep` below it. A metre inside takes away
    /// `absorb`, as an exponent.
    Film {
        absorb: Rgb,
        index: f64,
        rough: f64,
        deep: f64,
        /// What its own pigment scatters back: the colour below the skin of a film without end.
        own: Rgb,
    },
}

/// Reflectance over the angles between the half vector and the normal (spaced by square root, as highlights are
/// narrow), between the light and the half vector, and around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub size: [usize; 3],
    pub values: Vec<[f32; 3]>,
}
impl Measured {
    pub fn at(&self, i: Vec3, o: Vec3) -> Rgb {
        let h = unit(add(i, o));
        let theta = h[2].clamp(-1.0, 1.0).acos();
        let d = dot(i, h).clamp(-1.0, 1.0).acos();
        // The light's direction around the half vector, counted from the plane of normal and half vector.
        let tilt = sub([0.0, 0.0, 1.0], scale(h, h[2]));
        let across = sub(i, scale(h, dot(i, h)));
        let (a, b) = (norm(tilt), norm(across));
        let phi =
            if a > 1e-9 && b > 1e-9 { (dot(tilt, across) / (a * b)).clamp(-1.0, 1.0).acos() } else { 0.0 };
        let x = [(theta / (PI / 2.0)).max(0.0).sqrt(), d / (PI / 2.0), phi / PI];
        let mut out = [0.0; 3];
        let place = |k: usize| {
            let p = x[k].clamp(0.0, 1.0) * (self.size[k] - 1) as f64;
            let low = (p as usize).min(self.size[k] - 2);
            (low, p - low as f64)
        };
        let (p, q, r) = (place(0), place(1), place(2));
        for c in 0..8 {
            let side = |bit: usize, (low, f): (usize, f64)| {
                if c >> bit & 1 == 1 { (low + 1, f) } else { (low, 1.0 - f) }
            };
            let ((i, u), (j, v), (k, w)) = (side(0, p), side(1, q), side(2, r));
            let value = self.values[(i * self.size[1] + j) * self.size[2] + k];
            (0..3).for_each(|c| out[c] += u * v * w * value[c] as f64);
        }
        out
    }
}

/// Colour that a layered face reflects: over the cosine of the angle, from 0 to 1, and over the thickness.
#[derive(Clone, Debug, PartialEq)]
pub struct Layered {
    /// Cosines and thicknesses.
    pub size: [usize; 2],
    /// The thicknesses run from 1 - `span` to 1 + `span`.
    pub span: f64,
    pub values: Vec<[f32; 3]>,
}
impl Layered {
    pub fn at(&self, cosine: f64, thick: f64) -> Rgb {
        let x = [cosine, 0.5 + 0.5 * (thick - 1.0) / self.span];
        let [(i, u), (j, v)] = [0, 1].map(|k| {
            let p = x[k].clamp(0.0, 1.0) * (self.size[k] - 1) as f64;
            let low = (p as usize).min(self.size[k] - 2);
            (low, p - low as f64)
        });
        let get = |i: usize, j: usize, c: usize| self.values[j * self.size[0] + i][c] as f64;
        [0, 1, 2].map(|c| {
            (1.0 - v) * ((1.0 - u) * get(i, j, c) + u * get(i + 1, j, c))
                + v * ((1.0 - u) * get(i, j + 1, c) + u * get(i + 1, j + 1, c))
        })
    }
}

pub fn unit(v: Vec3) -> Vec3 {
    scale(v, 1.0 / norm(v))
}
/// Unpolarised reflectance of a bare metal, exact.
pub fn fresnel_metal(c: f64, eta: f64, k: f64) -> f64 {
    let (c2, s2) = (c * c, 1.0 - c * c);
    let (e2, k2) = (eta * eta, k * k);
    let t0 = e2 - k2 - s2;
    let ab = (t0 * t0 + 4.0 * e2 * k2).sqrt();
    let (t1, a) = (ab + c2, (0.5 * (ab + t0)).max(0.0).sqrt());
    let t2 = 2.0 * a * c;
    let rs = (t1 - t2) / (t1 + t2);
    let (t3, t4) = (c2 * ab + s2 * s2, t2 * s2);
    0.5 * (rs + rs * (t3 - t4) / (t3 + t4))
}
/// Reflectance of a clear surface met from outside for an index above 1, and the cosine beyond it.
pub fn fresnel_clear(c: f64, index: f64) -> (f64, f64) {
    let s2 = (1.0 - c * c) / (index * index);
    if s2 >= 1.0 {
        return (1.0, 0.0);
    }
    let t = (1.0 - s2).sqrt();
    let (rs, rp) = ((c - index * t) / (c + index * t), (index * c - t) / (index * c + t));
    (0.5 * (rs * rs + rp * rp), t)
}
/// Share of diffuse light that a skin of this index throws back inside, by integration over the hemisphere.
pub fn kept_inside(index: f64) -> f64 {
    // Asked for at every step of every path, nearly always for the same index.
    thread_local!(static LAST: std::cell::Cell<(f64, f64)> = const { std::cell::Cell::new((0.0, 0.0)) });
    let (known, kept) = LAST.get();
    if known == index {
        return kept;
    }
    let n = 2000;
    let kept = (0..n)
        .map(|k| {
            let c = (k as f64 + 0.5) / n as f64;
            fresnel_clear(c, 1.0 / index).0 * 2.0 * c / n as f64
        })
        .sum();
    LAST.set((index, kept));
    kept
}

/// Fitted to the integral of F(c) exp(-2 veil / c) 2c dc over the hemisphere, for indices from 1.45 to 1.6: k(0) times
/// exp(-(a v + b v^2) / (1 + c v)). At most 0.0014 off. Rows: index, a, b, c.
pub const VEILED: [[f64; 4]; 4] = [
    [1.45, 4.98872, 9.31208, 2.97593],
    [1.50, 4.85741, 8.94094, 2.92707],
    [1.55, 4.74783, 8.63330, 2.88536],
    [1.60, 4.65510, 8.37437, 2.84934],
];
pub fn veiled(index: f64) -> [f64; 3] {
    let x = ((index - 1.45) / 0.05).clamp(0.0, 3.0);
    let k = (x as usize).min(2);
    [1, 2, 3].map(|c| VEILED[k][c] + (VEILED[k + 1][c] - VEILED[k][c]) * (x - k as f64))
}
/// Share of diffuse light that comes back to the body under a skin that also absorbs.
pub fn kept_under(index: f64, veil: f64) -> f64 {
    let [a, b, c] = veiled(index);
    kept_inside(index) * (-(a + b * veil) * veil / (1.0 + c * veil)).exp()
}

pub(crate) struct Ggx(pub f64, pub Shadowing);
impl Ggx {
    fn d(&self, h: Vec3) -> f64 {
        let a2 = self.0 * self.0;
        let c2 = h[2] * h[2];
        let q = c2 * (a2 - 1.0) + 1.0;
        a2 / (PI * q * q)
    }
    fn lambda(&self, v: Vec3) -> f64 {
        let c2 = v[2] * v[2];
        0.5 * ((1.0 + self.0 * self.0 * (1.0 - c2) / c2).sqrt() - 1.0)
    }
    /// D G / (4 cos i cos o), times cos i.
    pub fn value(&self, i: Vec3, o: Vec3, h: Vec3) -> f64 {
        let (a, b) = (self.lambda(i), self.lambda(o));
        let g = match self.1 {
            Shadowing::Separate => 1.0 / ((1.0 + a) * (1.0 + b)),
            Shadowing::Joint => 1.0 / (1.0 + a + b),
        };
        self.d(h) * g / (4.0 * o[2])
    }
    /// A facet normal as seen from `o` (Heitz 2018).
    pub fn facet(&self, o: Vec3, u: [f64; 2]) -> Vec3 {
        let v = unit([self.0 * o[0], self.0 * o[1], o[2]]);
        let flat = v[0].hypot(v[1]);
        let t = if flat > 1e-12 { [-v[1] / flat, v[0] / flat, 0.0] } else { [1.0, 0.0, 0.0] };
        let b = gnostic_frames::cross(v, t);
        let (r, phi) = (u[0].sqrt(), 2.0 * PI * u[1]);
        let (x, s) = (r * phi.cos(), 0.5 * (1.0 + v[2]));
        let y = (1.0 - s) * (1.0 - x * x).max(0.0).sqrt() + s * r * phi.sin();
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        let n = add(add(scale(t, x), scale(b, y)), scale(v, z));
        unit([self.0 * n[0], self.0 * n[1], n[2].max(1e-9)])
    }
    /// Density of a reflected direction chosen that way.
    pub fn density(&self, o: Vec3, h: Vec3) -> f64 {
        self.d(h) / ((1.0 + self.lambda(o)) * 4.0 * o[2])
    }
}
pub fn mirror(o: Vec3, h: Vec3) -> Vec3 {
    sub(scale(h, 2.0 * dot(o, h)), o)
}
pub fn cosine(u: [f64; 2]) -> Vec3 {
    let (r, phi) = (u[0].sqrt(), 2.0 * PI * u[1]);
    [r * phi.cos(), r * phi.sin(), (1.0 - u[0]).max(0.0).sqrt()]
}

impl Matter {
    /// What a surface here does to light coming from `i` and seen from `o`, times the cosine at `i`.
    pub fn value(&self, i: Vec3, o: Vec3, s: Shadowing) -> Rgb {
        if i[2] <= 0.0 || o[2] <= 0.0 {
            return [0.0; 3];
        }
        let h = unit(add(i, o));
        match self {
            Self::Diffuse { colour } => colour.map(|c| c * i[2] / PI),
            Self::Conductor { eta, k, rough } => {
                let v = Ggx(*rough, s).value(i, o, h);
                [0, 1, 2].map(|c| v * fresnel_metal(dot(i, h), eta[c], k[c]))
            }
            Self::Layered { table, thick, rough } => {
                let v = Ggx(*rough, s).value(i, o, h);
                table.at(dot(i, h), *thick).map(|c| v * c)
            }
            Self::Coated { colour, index, rough, veil } => {
                let skin = Ggx(*rough, s).value(i, o, h) * fresnel_clear(dot(i, h), *index).0;
                let ((a, p), (b, q)) = (fresnel_clear(i[2], *index), fresnel_clear(o[2], *index));
                [0, 1, 2].map(|k| {
                    let c = colour[k] * (-veil[k] * (1.0 / p + 1.0 / q)).exp();
                    let kept = colour[k] * kept_under(*index, veil[k]);
                    skin + (1.0 - a) * (1.0 - b) * c * i[2] / (PI * index * index * (1.0 - kept))
                })
            }
            Self::Measured { table, .. } => table.at(i, o).map(|v| v * i[2]),
            Self::Glass { .. } | Self::Film { .. } => [0.0; 3],
        }
    }
    /// How the choice of a new direction is split between two skins, each a share and a roughness, and the body.
    fn skins(&self, o: Vec3) -> [(f64, f64); 2] {
        const NONE: (f64, f64) = (0.0, 1.0);
        match self {
            Self::Diffuse { .. } | Self::Glass { .. } | Self::Film { .. } => [NONE; 2],
            Self::Conductor { rough, .. } | Self::Layered { rough, .. } => [(1.0, *rough), NONE],
            Self::Coated { index, rough, .. } => {
                let f = fresnel_clear(o[2], *index).0;
                [(0.58 + 0.4 * f, *rough), NONE]
            }
            Self::Measured { rough, .. } => [(0.4, rough[0]), (0.4, rough[1])],
        }
    }
    pub fn density(&self, i: Vec3, o: Vec3, s: Shadowing) -> f64 {
        if i[2] <= 0.0 || o[2] <= 0.0 {
            return 0.0;
        }
        let skins = self.skins(o);
        let h = unit(add(i, o));
        let body = (1.0 - skins[0].0 - skins[1].0) * i[2] / PI;
        skins
            .iter()
            .filter(|k| k.0 > 0.0)
            .fold(body, |all, (p, rough)| all + p * Ggx(*rough, s).density(o, h))
    }
    /// A direction for the light to have come from.
    pub fn choose(&self, o: Vec3, u: [f64; 3], s: Shadowing) -> Vec3 {
        let [a, b] = self.skins(o);
        let rough = if u[2] < a.0 {
            a.1
        } else if u[2] < a.0 + b.0 {
            b.1
        } else {
            return cosine([u[0], u[1]]);
        };
        mirror(o, Ggx(rough, s).facet(o, [u[0], u[1]]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// All light that leaves towards `o` in a uniformly bright room, on a fine grid of directions.
    fn whole(m: &Matter, o: Vec3, s: Shadowing) -> f64 {
        let (n, k) = (1200, 480);
        let mut sum = 0.0;
        for a in 0..n {
            // Dense near the mirror direction and near the horizon alike.
            let c = (a as f64 + 0.5) / n as f64;
            for b in 0..k {
                let phi = 2.0 * PI * (b as f64 + 0.5) / k as f64;
                let r = (1.0 - c * c).sqrt();
                sum += m.value([r * phi.cos(), r * phi.sin(), c], o, s)[0];
            }
        }
        sum * 2.0 * PI / (n * k) as f64
    }
    #[test]
    fn nothing_gives_back_more_than_it_gets() {
        let white = [1.0; 3];
        for c in [1.0f64, 0.7, 0.3] {
            let o = [(1.0 - c * c).sqrt(), 0.0, c];
            for s in [Shadowing::Separate, Shadowing::Joint] {
                let d = whole(&Matter::Diffuse { colour: white }, o, s);
                assert!((d - 1.0).abs() < 1e-4, "{d}");
                let coated =
                    whole(&Matter::Coated { colour: white, index: 1.5, rough: 0.3, veil: [0.0; 3] }, o, s);
                assert!(coated < 1.005 && coated > 0.85, "{coated}");
                // Seen from above, next to nothing may get lost on the way into the coat and out of it. Renderers that
                // follow single bounces off a rough face lose a third here: `bench/E05/r02/coat.csv`.
                if c == 1.0 {
                    for rough in [0.05, 0.15, 0.38] {
                        let m = Matter::Coated { colour: white, index: 1.5, rough, veil: [0.0; 3] };
                        let all = whole(&m, o, s);
                        assert!((all - 1.0).abs() < 0.01, "{all} at a roughness of {rough}");
                    }
                }
                // A rough mirror loses what its facets hide, and what they send below the horizon: at normal
                // incidence and 0.3 that alone is 0.3^2 / (1 + 0.3^2) = 8%.
                let metal = whole(&Matter::Conductor { eta: [0.0; 3], k: white, rough: 0.3 }, o, s);
                assert!(metal < 1.0 && metal > 0.8, "{metal} at {c} {s:?}");
            }
        }
    }
    #[test]
    fn reflectance_matches_values_worked_out_by_hand() {
        assert!((fresnel_clear(1.0, 1.5).0 - 0.04).abs() < 1e-15);
        let (n, k) = (0.2, 3.9);
        let want = ((n - 1.0f64).powi(2) + k * k) / ((n + 1.0f64).powi(2) + k * k);
        assert!((fresnel_metal(1.0, n, k) - want).abs() < 1e-12);
        // At Brewster's angle one polarisation is not reflected at all.
        let c = 1.0 / (1.0 + 1.5f64 * 1.5).sqrt();
        let rs = ((c - 1.5 * 1.5 * c) / (c + 1.5 * 1.5 * c)).powi(2);
        assert!((fresnel_clear(c, 1.5).0 - 0.5 * rs).abs() < 1e-12);
        assert_eq!(fresnel_clear(0.5, 1.0 / 1.5).0, 1.0, "light under a shallow angle stays inside");
        // Total internal reflection of diffuse light at 1.5, from the literature: 0.596.
        assert!((kept_inside(1.5) - 0.5963).abs() < 1e-3, "{}", kept_inside(1.5));
    }
    #[test]
    fn an_absorbing_skin_keeps_what_the_integral_says() {
        for index in [1.45, 1.5, 1.52, 1.6] {
            for veil in [0.0, 0.1, 0.5, 1.5] {
                let n = 4000;
                let want: f64 = (0..n)
                    .map(|k| {
                        let c = (k as f64 + 0.5) / n as f64;
                        fresnel_clear(c, 1.0 / index).0 * (-2.0 * veil / c).exp() * 2.0 * c / n as f64
                    })
                    .sum();
                let got = kept_under(index, veil);
                assert!((got - want).abs() < 2e-3, "{index} {veil}: {got} {want}");
            }
        }
    }
    #[test]
    fn densities_describe_the_choices() {
        // The mean of value / density must be the hemisphere's integral.
        let o = [0.6, 0.0, 0.8];
        let s = Shadowing::Joint;
        for m in [
            Matter::Conductor { eta: [0.0; 3], k: [1.0; 3], rough: 0.4 },
            Matter::Coated { colour: [0.5; 3], index: 1.5, rough: 0.4, veil: [0.2; 3] },
        ] {
            let n = 400;
            let mut sum = 0.0;
            for a in 0..n {
                for b in 0..n {
                    let u = [(a as f64 + 0.5) / n as f64, (b as f64 + 0.5) / n as f64];
                    let w = ((a * 7919 + b * 104729) % 10007) as f64 / 10007.0;
                    let i = m.choose(o, [u[0], u[1], w], s);
                    let p = m.density(i, o, s);
                    if p > 0.0 {
                        sum += m.value(i, o, s)[0] / p;
                    }
                }
            }
            let (got, want) = (sum / (n * n) as f64, whole(&m, o, s));
            assert!((got / want - 1.0).abs() < 5e-3, "{got} {want}");
        }
    }
}
