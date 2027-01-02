//! The room around the bench: three soft boxes, walls that are brighter above than below, and the bench itself. Both the
//! card and the slow tracer that checks it take the room from here.
use crate::{World, vec::*};
use gnostic_matter::{LUMENS, daylight, observer};

/// A flat, evenly bright panel that shines to one side.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub mid: V,
    /// Half its width and half its height.
    pub u: V,
    pub v: V,
    pub out: V,
    /// Times [`daylight`], in W/m²/sr/µm.
    pub bright: f64,
}
impl Lamp {
    pub fn area(&self) -> f64 {
        4.0 * len(self.u) * len(self.v)
    }
    /// How far away it is in this direction, if it is there and shines this way.
    pub fn meet(&self, o: V, d: V) -> Option<f64> {
        let c = -dot(d, self.out);
        if c <= 1e-9 {
            return None;
        }
        let t = dot(sub(o, self.mid), self.out) / c;
        let p = sub(mad(o, d, t), self.mid);
        (t > 0.0
            && dot(p, self.u).abs() <= dot(self.u, self.u)
            && dot(p, self.v).abs() <= dot(self.v, self.v))
        .then_some(t)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub lamps: [Lamp; 3],
    pub walls: f64,
    /// Share of the light that the bench throws back in all directions, below its thin gloss.
    pub bench: f64,
}
/// Brightness of the walls in one direction, as a share of the brightest.
pub fn walls(d: V) -> f64 {
    let s = ((d[2] + 0.15) / 1.0).clamp(0.0, 1.0);
    let up = s * s * (3.0 - 2.0 * s);
    // One side has the windows.
    (0.16 + 0.84 * up) * (1.0 - 0.38 * (0.8 * d[0] + 0.6 * d[1]))
}
impl Room {
    /// As bright as the world's light says, on the bench under the middle of all bodies.
    pub fn of(w: &World) -> Self {
        let (mid, r) = w.extent();
        // Who watches sunlight on its way stands farther off, and wants no lamp in the picture.
        let all = w.sunlit().into_iter();
        let r = all.map(|(p, far)| 0.9 * (len(sub(p, mid)) + far)).fold(r, f64::max);
        let lamp = |at: V, across: V, width: f64, height: f64, bright: f64| {
            let q = mad(mid, at, r);
            let out = unit(sub(mid, q));
            let u = unit(cross(across, out));
            Lamp { mid: q, u: mul(u, 0.5 * width * r), v: mul(cross(out, u), 0.5 * height * r), out, bright }
        };
        let mut room = Self {
            lamps: [
                lamp([-2.6, -1.2, 4.0], [0.0, 1.0, 0.0], 3.4, 2.4, 1.0),
                lamp([4.4, 1.6, 2.6], [0.0, 0.0, 1.0], 1.0, 4.4, 1.3),
                lamp([-1.2, 5.0, 2.2], [0.0, 0.0, 1.0], 5.0, 0.7, 0.8),
            ],
            walls: 0.24,
            bench: 0.09,
        };
        let day: f64 = (0..81)
            .map(|i| 380.0 + 5.0 * i as f64)
            .map(|nm| daylight(nm) * observer(nm)[1] * 5e-3 * LUMENS)
            .sum();
        let k = w.lux / (room.falls([mid[0], mid[1], 0.0]) * day);
        room.walls *= k;
        for l in &mut room.lamps {
            l.bright *= k;
        }
        room
    }
    /// Light on a level place, per unit of [`daylight`].
    pub fn falls(&self, spot: V) -> f64 {
        let (n, m) = (200, 400);
        let mut sum = 0.0;
        // Even in the cosine squared, so that every direction counts the same.
        for i in 0..n {
            let c = ((i as f64 + 0.5) / n as f64).sqrt();
            for j in 0..m {
                let a = std::f64::consts::TAU * (j as f64 + 0.5) / m as f64;
                let s = (1.0 - c * c).sqrt();
                let d = [s * a.cos(), s * a.sin(), c];
                let lamp = self
                    .lamps
                    .iter()
                    .filter_map(|l| l.meet(spot, d).map(|t| (t, l.bright)))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                sum += lamp.map_or(self.walls * walls(d), |l| l.1);
            }
        }
        sum * std::f64::consts::PI / (n * m) as f64
    }
}

/// The bench is honed stone: how bright it is here, times its mean. Whole-number arithmetic, so that the card gets the same.
pub fn grain(x: f64, y: f64) -> f64 {
    let knot = |i: i32, j: i32, k: u32| {
        let mut h = (i as u32).wrapping_mul(0x9e37_79b1)
            ^ (j as u32).wrapping_mul(0x85eb_ca77)
            ^ k.wrapping_mul(0xc2b2_ae3d);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297a_2d39);
        h ^= h >> 15;
        (h >> 8) as f64 / 16_777_216.0
    };
    let noise = |size: f64, k: u32| {
        let (a, b) = (x / size, y / size);
        let (i, j) = (a.floor(), b.floor());
        let [u, v] = [a - i, b - j].map(|f| f * f * (3.0 - 2.0 * f));
        let (i, j) = (i as i32, j as i32);
        let row = |j: i32| knot(i, j, k) * (1.0 - u) + knot(i.wrapping_add(1), j, k) * u;
        row(j) * (1.0 - v) + row(j.wrapping_add(1)) * v
    };
    0.78 + 0.16 * noise(0.031, 1)
        + 0.12 * noise(0.007, 2)
        + 0.14 * noise(0.0011, 3)
        + 0.9 * noise(0.00043, 4).powi(9)
}
