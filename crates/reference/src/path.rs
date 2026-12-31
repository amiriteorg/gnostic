//! The path tracer: light sources are sampled directly and also found by chance, and both are weighed together.
use crate::{
    Beam, Bvh, Clip, Cloth, Grain, Hole, Lattice, Matter, Ray, Relief, Rgb, Shadowing, Sight, Solid, Within,
    electron::Target,
    matter::{fresnel_clear, unit},
    solid::Hit,
    surface::facing,
};
use gnostic_frames::{Vec3, add, cross, dot, norm, scale, sub};
use std::sync::Arc;

/// A flat lamp. `u` and `v` reach from its centre to its edges, and it shines towards u x v.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub at: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    /// In its middle.
    pub radiance: Rgb,
    /// How much darker it is at its edges, as a soft box is: (1 - fall x^2)(1 - fall y^2).
    pub fall: f64,
}
impl Light {
    /// Share of its radiance at a place counted from -1 to 1 along `u` and `v`.
    fn share(&self, x: f64, y: f64) -> f64 {
        (1.0 - self.fall * x * x) * (1.0 - self.fall * y * y)
    }
}
/// What the eye sees where nothing stands, if not the sky. It lights nothing and no surface mirrors it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub level: Rgb,
    /// From about 25 degrees above the horizon, and below it.
    pub high: Rgb,
}
impl Backdrop {
    pub fn even(c: Rgb) -> Self {
        Self { level: c, high: c }
    }
    pub fn at(&self, d: Vec3) -> Rgb {
        let w = (2.4 * d[2].abs()).min(1.0);
        [0, 1, 2].map(|k| self.level[k] + (self.high[k] - self.level[k]) * w)
    }
}
/// A level table without end that no cut goes through. Seen from above only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    pub z: f64,
    pub matter: u32,
    /// How much of it the eye sees; the rest is backdrop. Lets it fade out before the eye dives below it.
    pub share: f64,
}
/// Light from very far away, blended between straight up, level and straight down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub up: Rgb,
    pub level: Rgb,
    pub down: Rgb,
}
impl Sky {
    pub fn even(c: f64) -> Self {
        Self { up: [c; 3], level: [c; 3], down: [c; 3] }
    }
    pub fn at(&self, d: Vec3) -> Rgb {
        let far = if d[2] >= 0.0 { &self.up } else { &self.down };
        let w = d[2].abs().min(1.0);
        [0, 1, 2].map(|k| self.level[k] + (far[k] - self.level[k]) * w)
    }
}
#[derive(Clone, Debug)]
pub struct Scene {
    pub solids: Vec<Solid>,
    pub holes: Vec<Hole>,
    /// Their parts stand behind the scene's own solids, outside the hierarchy.
    pub lattices: Vec<Lattice>,
    pub matters: Vec<Matter>,
    pub lights: Vec<Light>,
    pub sky: Sky,
    pub curtain: Option<Backdrop>,
    pub floor: Option<Floor>,
    /// For the eye only: how the matters are grained (one for each, or none at all), the glass cloth inside the
    /// laminates, and the height of the film.
    pub grains: Vec<Grain>,
    pub cloths: Vec<Cloth>,
    pub relief: Option<Arc<Relief>>,
    pub clips: Vec<Clip>,
    /// With a beam the picture is made of electrons instead of light, and every matter is a target.
    pub beam: Option<Beam>,
    pub targets: Vec<Target>,
    pub shadowing: Shadowing,
    pub bvh: Bvh,
}
/// `right` and `up` span the picture at one unit in front of the eye. Without a lens it is a pinhole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub into: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub lens: Option<Lens>,
}
/// A thin lens. What lies in the plane is sharp; a tilted lens can lay that plane along a cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// Of the entrance pupil, in metres.
    pub radius: f64,
    pub at: Vec3,
    pub normal: Vec3,
    /// Diffraction at the pupil: standard deviation of the blur, as a share of half the picture's width.
    pub soft: f64,
}
impl Camera {
    pub fn look(eye: Vec3, at: Vec3, sky: Vec3, wide: f64, aspect: f64) -> Self {
        let into = unit(sub(at, eye));
        let right = unit(cross(into, sky));
        let up = cross(right, into);
        let half = (wide / 2.0).tan();
        Self { eye, into, right: scale(right, half), up: scale(up, half / aspect), lens: None }
    }
    /// A ray through a place of the pupil. `u`: four numbers from 0 to 1.
    pub fn through(&self, x: f64, y: f64, u: [f64; 4]) -> Ray {
        let Some(l) = self.lens else { return self.ray(x, y) };
        // Box and Muller's pair of normal numbers for diffraction.
        let far = l.soft * (-2.0 * (1.0 - u[2]).ln()).sqrt();
        let (s, c) = (2.0 * std::f64::consts::PI * u[3]).sin_cos();
        let (wide, high) = (norm(self.right), norm(self.up));
        let ray = self.ray(x + far * c, y + far * s * wide / high);
        let sharp = dot(sub(l.at, self.eye), l.normal) / dot(ray.along, l.normal);
        // Not a number where the ray runs along the plane.
        if sharp <= 0.0 || sharp.is_nan() {
            return ray;
        }
        let r = l.radius * u[0].sqrt();
        let (s, c) = (2.0 * std::f64::consts::PI * u[1]).sin_cos();
        let from = add(self.eye, add(scale(self.right, r * c / wide), scale(self.up, r * s / high)));
        Ray { from, along: unit(sub(ray.at(sharp), from)) }
    }
    /// From -1 to 1 across the picture, right and up.
    pub fn ray(&self, x: f64, y: f64) -> Ray {
        let d = add(self.into, add(scale(self.right, x), scale(self.up, y)));
        Ray { from: self.eye, along: unit(d) }
    }
}
#[derive(Clone, Debug)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Mean of every pixel, and the variance of that mean.
    pub mean: Vec<Rgb>,
    pub variance: Vec<Rgb>,
}

pub(crate) struct Dice(u64);
impl Dice {
    /// SplitMix64. The seed is mixed first: streams that start one step apart would repeat each other.
    pub(crate) fn new(seed: u64) -> Self {
        Self(Self::mix(Self::mix(seed)))
    }
    fn mix(mut z: u64) -> u64 {
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub(crate) fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        (Self::mix(self.0) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The surface's own axes.
struct Axes([Vec3; 3]);
impl Axes {
    fn new(n: Vec3) -> Self {
        let side = if n[0].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let t = unit(cross(side, n));
        Self([t, cross(n, t), n])
    }
    fn inward(&self, v: Vec3) -> Vec3 {
        self.0.map(|a| dot(a, v))
    }
    fn outward(&self, v: Vec3) -> Vec3 {
        add(add(scale(self.0[0], v[0]), scale(self.0[1], v[1])), scale(self.0[2], v[2]))
    }
}

pub const BOUNCES: u32 = 16;

impl Scene {
    pub fn new(
        mut solids: Vec<Solid>,
        holes: Vec<Hole>,
        matters: Vec<Matter>,
        lights: Vec<Light>,
        sky: Sky,
    ) -> Self {
        let bvh = Bvh::build(&mut solids);
        Self {
            solids,
            holes,
            lattices: vec![],
            matters,
            lights,
            sky,
            curtain: None,
            floor: None,
            grains: vec![],
            cloths: vec![],
            relief: None,
            clips: vec![],
            beam: None,
            targets: vec![],
            shadowing: Shadowing::Joint,
            bvh,
        }
    }
    /// Fill the box of `Kind::Lattice` whose `holes[0]` is the next free number with copies of `parts`.
    pub fn repeat(&mut self, low: [f64; 2], pitch: [f64; 2], count: [u32; 2], parts: &[Solid]) {
        let first = self.solids.len() as u32;
        self.solids.extend_from_slice(parts);
        self.lattices.push(Lattice { low, pitch, count, parts: [first, parts.len() as u32] });
    }
    pub fn hit(&self, ray: &Ray, least: f64, most: f64) -> Option<Hit> {
        self.search(ray, (least, most), (None, Sight::Eye))
    }
    /// Below a film: the plain things that are not made of `without`.
    pub fn hit_without(&self, ray: &Ray, least: f64, most: f64, without: Option<u32>) -> Option<Hit> {
        self.search(ray, (least, most), (without, Sight::All))
    }
    /// What light meets that has bounced, or is on its way from a lamp.
    fn hit_bounced(&self, ray: &Ray, least: f64, most: f64) -> Option<Hit> {
        self.search(ray, (least, most), (None, Sight::Bounced))
    }
    fn search(&self, ray: &Ray, ends: (f64, f64), what: (Option<u32>, Sight)) -> Option<Hit> {
        let within = |m: u32| match self.matters[m as usize] {
            Matter::Glass { .. } => Within::Clear,
            _ => Within::Free,
        };
        let (all, relief) = (&self.solids, self.relief.as_deref());
        self.bvh.nearest(ray, all, &self.holes, &self.lattices, &self.clips, ends, within, relief, what)
    }
    /// Metres of solid between a place inside it and the open, along `out`: everything behind the first face that is
    /// met from `far` away counts as filled. None if there is no way out.
    pub(crate) fn way_out(&self, at: Vec3, out: Vec3, far: f64) -> Option<f64> {
        let ray = Ray { from: at, along: scale(out, -1.0) };
        let (all, relief) = (&self.solids, self.relief.as_deref());
        let what = (None, Sight::Bounced);
        self.bvh
            .nearest(
                &ray,
                all,
                &self.holes,
                &self.lattices,
                &self.clips,
                (-far, 0.0),
                |_| Within::Shut,
                relief,
                what,
            )
            .filter(|h| !h.inside)
            .map(|h| -h.t)
    }
    /// Distance to a lamp along a ray, if its bright side is met, the cosine there and the share of its radiance.
    fn lamp(l: &Light, ray: &Ray) -> Option<(f64, f64, f64)> {
        let n = cross(l.u, l.v);
        let c = -dot(ray.along, n) / norm(n);
        if c <= 0.0 {
            return None;
        }
        let t = dot(sub(l.at, ray.from), n) / dot(ray.along, n);
        let q = sub(ray.at(t), l.at);
        let (a, b) = (dot(q, l.u) / dot(l.u, l.u), dot(q, l.v) / dot(l.v, l.v));
        (t > 0.0 && a.abs() <= 1.0 && b.abs() <= 1.0).then(|| (t, c, l.share(a, b)))
    }
    /// `pixel` is the width of a pixel at a distance of one.
    fn light(&self, mut ray: Ray, dice: &mut Dice, pixel: f64) -> Rgb {
        let mut out = [0.0; 3];
        let mut left = [1.0; 3];
        // Density of the last choice of direction; none after a smooth surface.
        let mut last: Option<f64> = None;
        let mut least = 0.0;
        for bounce in 0..BOUNCES {
            let mut hit = if bounce == 0 {
                self.hit(&ray, least, f64::INFINITY)
            } else {
                self.hit_bounced(&ray, least, f64::INFINITY)
            };
            let mut table = None;
            if let Some(f) = self.floor
                && ray.along[2] < 0.0
                && ray.from[2] > f.z
            {
                let t = (f.z - ray.from[2]) / ray.along[2];
                if hit.is_none_or(|h| t < h.t) && (bounce > 0 || f.share >= 1.0 || dice.roll() < f.share) {
                    (table, hit) = (Some((t, f.matter)), None);
                }
            }
            let far = table.map(|t| t.0).or(hit.map(|h| h.t)).unwrap_or(f64::INFINITY);
            let lamp = self
                .lights
                .iter()
                .filter_map(|l| Self::lamp(l, &ray).map(|x| (x, l)))
                .filter(|x| x.0.0 < far)
                .min_by(|a, b| a.0.0.total_cmp(&b.0.0));
            if let Some(((t, c, share), l)) = lamp {
                let area = 4.0 * norm(cross(l.u, l.v));
                let direct = t * t / (c * area);
                let w =
                    if bounce == 0 { 1.0 } else { last.map_or(1.0, |p| p * p / (p * p + direct * direct)) };
                return [0, 1, 2].map(|k| out[k] + left[k] * l.radiance[k] * share * w);
            }
            // The eye sees details down to its pixels, light that has bounced sees none.
            let spread = if bounce == 0 { far * pixel } else { 1.0 };
            let at = ray.at(far);
            let (matter, normal, own, h) = if let Some((t, k)) = table {
                let up = [0.0, 0.0, 1.0];
                let (matter, normal) = self.finish(k, &Solid::default(), at, up, false, spread);
                let normal = facing(normal, up, ray.along);
                let h =
                    Hit { t, normal: up, shade: up, solid: u32::MAX, cut: false, inside: false, cell: None };
                (matter, normal, up, h)
            } else if let Some(h) = hit {
                let f = self.face(&h, at, ray.along, spread);
                (f.matter, f.normal, h.normal, h)
            } else {
                let s = match self.curtain.filter(|_| bounce == 0) {
                    Some(c) => c.at(ray.along),
                    None => self.sky.at(ray.along),
                };
                return [0, 1, 2].map(|k| out[k] + left[k] * s[k]);
            };
            let away = scale(ray.along, -1.0);
            least = 1e-9 * (1.0 + h.t);
            if let Matter::Glass { index, absorb } = matter {
                if h.inside {
                    (0..3).for_each(|k| left[k] *= (-absorb[k] * h.t).exp());
                }
                let n = if h.inside { scale(h.normal, -1.0) } else { h.normal };
                let index = if h.inside { 1.0 / index } else { index };
                let c = dot(away, n);
                let (f, t) = fresnel_clear(c, index);
                let d = if dice.roll() < f {
                    sub(scale(n, 2.0 * c), away)
                } else {
                    // Radiance grows by the square of the index inside and shrinks again on leaving.
                    left = left.map(|l| l * index * index);
                    add(scale(ray.along, 1.0 / index), scale(n, c / index - t))
                };
                (ray, last) = (Ray { from: at, along: unit(d) }, None);
                continue;
            }
            let axes = Axes::new(normal);
            let o = axes.inward(away);
            if o[2] <= 0.0 {
                break;
            }
            for l in &self.lights {
                let (x, y) = (2.0 * dice.roll() - 1.0, 2.0 * dice.roll() - 1.0);
                let p = add(l.at, add(scale(l.u, x), scale(l.v, y)));
                let to = sub(p, at);
                let t = norm(to);
                let d = scale(to, 1.0 / t);
                let n = cross(l.u, l.v);
                let c = -dot(d, n) / norm(n);
                let i = axes.inward(d);
                if c <= 0.0 || i[2] <= 0.0 || dot(d, own) <= 0.0 {
                    continue;
                }
                let direct = t * t / (c * 4.0 * norm(n));
                let by_chance = matter.density(i, o, self.shadowing);
                let w = direct * direct / (direct * direct + by_chance * by_chance);
                let f = matter.value(i, o, self.shadowing);
                if self.hit_bounced(&Ray { from: at, along: d }, least, t * (1.0 - 1e-9)).is_none() {
                    (0..3)
                        .for_each(|k| out[k] += left[k] * f[k] * l.radiance[k] * l.share(x, y) * w / direct);
                }
            }
            let i = matter.choose(o, [dice.roll(), dice.roll(), dice.roll()], self.shadowing);
            let p = matter.density(i, o, self.shadowing);
            let along = unit(axes.outward(i));
            // A bump may send light into the solid. It is lost, as in other renderers.
            if i[2] <= 0.0 || p <= 0.0 || dot(along, own) <= 0.0 {
                break;
            }
            let f = matter.value(i, o, self.shadowing);
            left = [0, 1, 2].map(|k| left[k] * f[k] / p);
            if bounce > 3 {
                let stay = left.into_iter().fold(0.0, f64::max).min(0.95);
                if dice.roll() >= stay {
                    break;
                }
                left = left.map(|l| l / stay);
            }
            (ray, last) = (Ray { from: at, along }, Some(p));
        }
        out
    }
    /// One picture, its rows shared among all cores.
    pub fn picture(&self, c: &Camera, width: usize, height: usize, samples: u32, seed: u64) -> Image {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let rows = std::sync::Mutex::new(vec![vec![]; height]);
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        std::thread::scope(|s| {
            for _ in 0..cores {
                s.spawn(|| {
                    loop {
                        let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if y >= height {
                            break;
                        }
                        let row: Vec<(Rgb, Rgb)> = (0..width)
                            .map(|x| self.pixel(c, [x, y], [width, height], samples, seed))
                            .collect();
                        rows.lock().unwrap_or_else(|e| e.into_inner())[y] = row;
                    }
                });
            }
        });
        let all: Vec<_> =
            rows.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().flatten().collect();
        let (mean, variance) = all.into_iter().unzip();
        Image { width, height, mean, variance }
    }
    fn pixel(
        &self,
        c: &Camera,
        [x, y]: [usize; 2],
        [w, h]: [usize; 2],
        samples: u32,
        seed: u64,
    ) -> (Rgb, Rgb) {
        let mut dice = Dice::new(seed.wrapping_mul(1_000_003) ^ (y * w + x) as u64);
        let (mut sum, mut square) = ([0.0; 3], [0.0; 3]);
        for _ in 0..samples {
            let u = 2.0 * (x as f64 + dice.roll()) / w as f64 - 1.0;
            let v = 1.0 - 2.0 * (y as f64 + dice.roll()) / h as f64;
            let ray = match c.lens {
                Some(_) => c.through(u, v, [0; 4].map(|_| dice.roll())),
                None => c.ray(u, v),
            };
            let l = match &self.beam {
                Some(b) => [self.signal(ray, &mut dice, b, 2.0 * norm(c.right) / w as f64); 3],
                None => self.light(ray, &mut dice, 2.0 * norm(c.right) / w as f64),
            };
            (0..3).for_each(|k| {
                sum[k] += l[k];
                square[k] += l[k] * l[k];
            });
        }
        let n = samples as f64;
        let mean = sum.map(|s| s / n);
        (mean, [0, 1, 2].map(|k| (square[k] / n - mean[k] * mean[k]).max(0.0) / (n - 1.0).max(1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;
    fn solid(kind: Kind, centre: Vec3, half: Vec3, matter: u32) -> Solid {
        Solid { kind, centre, half, matter, ..Default::default() }
    }
    fn mean(i: &Image) -> f64 {
        i.mean.iter().map(|p| p[1]).sum::<f64>() / i.mean.len() as f64
    }
    #[test]
    fn neighbouring_pixels_do_not_share_random_numbers() {
        let rolls = |seed| {
            let mut d = Dice::new(seed);
            (0..200).map(|_| d.roll()).collect::<Vec<_>>()
        };
        let all: Vec<_> = (0..64).map(|p| rolls(1_000_003 ^ p)).collect();
        for (k, a) in all.iter().enumerate() {
            assert!(all[k + 1..].iter().all(|b| a.iter().all(|x| !b.contains(x))));
        }
    }
    #[test]
    fn a_white_ball_vanishes_in_a_white_room() {
        let matters =
            vec![Matter::Diffuse { colour: [1.0; 3] }, Matter::Glass { index: 1.5, absorb: [0.0; 3] }];
        for m in 0..2 {
            let ball = solid(Kind::Ball, [0.0; 3], [1.0, 1.0, 1.0], m);
            let s = Scene::new(vec![ball], vec![], matters.clone(), vec![], Sky::even(1.0));
            let c = Camera::look([0.0, -4.0, 0.5], [0.0; 3], [0.0, 0.0, 1.0], 0.4, 1.0);
            let got = mean(&s.picture(&c, 24, 24, 64, 1));
            assert!((got - 1.0).abs() < 2e-3, "matter {m}: {got}");
        }
    }
    #[test]
    fn a_film_without_grain_can_be_cut_and_seen() {
        let film = Matter::Film { absorb: [1e4; 3], index: 1.5, rough: 0.1, deep: 0.2, own: [0.1; 3] };
        let boxes = vec![
            solid(Kind::Box, [0.0, 0.0, 0.05], [1.0, 1.0, 0.05], 0),
            solid(Kind::Box, [0.0, 0.0, -0.5], [1.0, 1.0, 0.5], 1),
        ];
        let matters = vec![film, Matter::Diffuse { colour: [0.5; 3] }];
        let mut s = Scene::new(boxes, vec![], matters, vec![], Sky::even(1.0));
        s.clips = vec![Clip { at: [0.0; 3], normal: [0.0, -1.0, 0.0] }];
        let c = Camera::look([0.0, -4.0, 1.0], [0.0; 3], [0.0, 0.0, 1.0], 0.2, 1.0);
        let got = mean(&s.picture(&c, 24, 24, 16, 1));
        assert!(got > 0.05 && got < 1.0, "{got}");
    }
    #[test]
    fn a_lens_is_sharp_in_its_plane_and_nowhere_else() {
        let plain = Camera::look([0.0, -0.2, 0.1], [0.0; 3], [0.0, 0.0, 1.0], 0.2, 1.6);
        let (at, u) = ([0.001, 0.002, 0.0], [[0.0, 0.0], [0.3, 0.1], [0.9, 0.45], [1.0, 0.8]]);
        // Square to the view, and tilted so that it lies along a cut.
        for normal in [unit(plain.into), [0.0, 1.0, 0.0], unit([0.3, 1.0, 0.2])] {
            let c = Camera { lens: Some(Lens { radius: 0.003, at, normal, soft: 0.0 }), ..plain };
            for (x, y) in [(0.0, 0.0), (0.7, -0.4), (-1.0, 1.0)] {
                let middle = plain.ray(x, y);
                let t = dot(sub(at, middle.from), normal) / dot(middle.along, normal);
                let sharp = middle.at(t);
                for [a, b] in u {
                    let r = c.through(x, y, [a, b, 0.5, 0.5]);
                    let far = dot(sub(sharp, r.from), r.along);
                    assert!(norm(sub(r.at(far), sharp)) < 1e-12);
                    let off = norm(sub(r.from, plain.eye));
                    assert!((off - 0.003 * a.sqrt()).abs() < 1e-12);
                    // Behind the plane by a tenth of its distance the picture is blurred by a tenth of the pupil.
                    let blur = norm(sub(r.at(far * 1.1), middle.at(t * 1.1)));
                    assert!(blur <= 0.1 * off + 1e-5 && blur >= 0.04 * off, "{blur} {off}");
                }
            }
        }
    }
    #[test]
    fn a_lamp_lights_a_floor_by_the_square_of_its_distance() {
        let floor = solid(Kind::Box, [0.0, 0.0, -0.5], [5.0, 5.0, 0.5], 0);
        let lit = |height: f64| {
            let lamp = Light {
                at: [0.0, 0.0, height],
                u: [0.0, 0.01, 0.0],
                v: [0.01, 0.0, 0.0],
                radiance: [1e4; 3],
                fall: 0.0,
            };
            let s = Scene::new(
                vec![floor],
                vec![],
                vec![Matter::Diffuse { colour: [0.5; 3] }],
                vec![lamp],
                Sky::even(0.0),
            );
            let c = Camera::look([0.5, 0.0, 1.0], [0.0; 3], [0.0, 0.0, 1.0], 0.002, 1.0);
            mean(&s.picture(&c, 4, 4, 256, 3))
        };
        // Radiance = colour / pi x lamp radiance x lamp area / distance squared.
        let want = |h: f64| 0.5 / std::f64::consts::PI * 1e4 * 4e-4 / (h * h);
        for h in [2.0, 4.0] {
            assert!((lit(h) / want(h) - 1.0).abs() < 1e-3, "{} {}", lit(h), want(h));
        }
    }
    #[test]
    fn a_slab_lets_through_what_two_faces_do_not_reflect() {
        // Straight through: T = (1 - R)^2 / (1 - R^2) for all the internal echoes together.
        // An absorbing slab loses a further e^-ad on every crossing.
        let slab = solid(Kind::Box, [0.0, 0.0, 0.0], [50.0, 50.0, 0.1], 0);
        let sky = Sky { up: [0.0; 3], level: [0.0; 3], down: [1.0; 3] };
        for absorb in [0.0, 4.0] {
            let glass = Matter::Glass { index: 1.5, absorb: [absorb; 3] };
            let s = Scene::new(vec![slab], vec![], vec![glass], vec![], sky);
            let c = Camera::look([0.0, 0.0, 5.0], [0.0; 3], [0.0, 1.0, 0.0], 0.01, 1.0);
            let (r, e) = (0.04f64, (-absorb * 0.2f64).exp());
            let got = mean(&s.picture(&c, 16, 16, 2000, 5));
            let want = (1.0 - r).powi(2) * e / (1.0 - (r * e).powi(2));
            assert!((got - want).abs() < 1.5e-3, "{got} {want}");
        }
    }
    #[test]
    fn holes_and_cuts_show_their_walls() {
        let mut plate = solid(Kind::Box, [0.0; 3], [2.0, 2.0, 0.5], 0);
        plate.holes = [0, 1];
        let holes = vec![Hole { at: [0.5, 0.0], half: [0.25; 2], round: true }];
        let mut s = Scene::new(
            vec![plate],
            holes,
            vec![Matter::Diffuse { colour: [0.5; 3] }],
            vec![],
            Sky::even(1.0),
        );
        let down = |x: f64| Ray { from: [x, 0.0, 3.0], along: [0.0, 0.0, -1.0] };
        assert_eq!(s.hit(&down(0.5), 0.0, 1e9), None, "straight through the hole");
        let top = s.hit(&down(0.0), 0.0, 1e9).unwrap();
        assert_eq!((top.t, top.normal), (2.5, [0.0, 0.0, 1.0]));
        // Slanting into the hole: the far wall, facing back.
        let slant = Ray { from: [0.3, 0.0, 0.5 + 0.3], along: unit([0.3, 0.0, -0.4]) };
        let wall = s.hit(&slant, 0.0, 1e9).unwrap();
        assert!((slant.at(wall.t)[0] - 0.75).abs() < 1e-12 && wall.normal == [-1.0, 0.0, 0.0], "{wall:?}");
        // Cut through the middle of the hole and look at the section from the front.
        s.clips = vec![Clip { at: [0.0; 3], normal: [0.0, -1.0, 0.0] }];
        let front = |x: f64| Ray { from: [x, -9.0, 0.1], along: [0.0, 1.0, 0.0] };
        let face = s.hit(&front(0.0), 0.0, 1e9).unwrap();
        assert!(face.cut && face.t == 9.0 && face.normal == [0.0, -1.0, 0.0]);
        let back = s.hit(&front(0.5), 0.0, 1e9).unwrap();
        assert!(!back.cut && (back.t - 9.25).abs() < 1e-12 && back.normal == [0.0, -1.0, 0.0], "{back:?}");
    }
    #[test]
    fn a_ray_that_starts_in_a_hole_meets_its_wall() {
        let glass = Matter::Glass { index: 1.5, absorb: [0.0; 3] };
        for (matter, round) in
            [(Matter::Diffuse { colour: [0.5; 3] }, true), (glass.clone(), true), (glass, false)]
        {
            let mut plate = solid(Kind::Box, [0.0; 3], [2.0, 2.0, 0.5], 0);
            plate.holes = [0, 2];
            let hole = |x: f64| Hole { at: [x, 0.0], half: [0.25; 2], round };
            let s = Scene::new(
                vec![plate],
                vec![hole(0.5), hole(-0.5)],
                vec![matter.clone()],
                vec![],
                Sky::even(1.0),
            );
            let from = |x: f64, along: Vec3| s.hit(&Ray { from: [x, 0.0, 0.0], along }, 1e-9, 1e9);
            let right = [1.0, 0.0, 0.0];
            let wall = from(0.4, right).unwrap();
            assert!(
                (wall.t - 0.35).abs() < 1e-12 && wall.normal == [-1.0, 0.0, 0.0] && !wall.inside,
                "{wall:?}"
            );
            // From one wall of the hole to the other, and out of the hole through its open end.
            let across = from(0.25, right).unwrap();
            assert!((across.t - 0.5).abs() < 1e-12 && across.normal == [-1.0, 0.0, 0.0]);
            assert_eq!(from(0.5, [0.0, 0.0, 1.0]), None);
            // From within the material: nothing if light cannot be there, else the next wall, which faces the hole.
            match (from(0.0, right), matter) {
                (None, Matter::Diffuse { .. }) => {}
                (Some(h), Matter::Glass { .. }) => {
                    assert!((h.t - 0.25).abs() < 1e-12 && h.inside && h.normal == right, "{h:?}")
                }
                other => panic!("{other:?}"),
            }
        }
    }
    #[test]
    fn no_light_gets_into_a_closed_hole() {
        let mut plate = solid(Kind::Box, [0.0; 3], [2.0, 2.0, 0.5], 0);
        plate.holes = [0, 1];
        let lids = [-0.6, 0.6].map(|z| solid(Kind::Box, [0.0, 0.0, z], [2.0, 2.0, 0.1], 0));
        let holes = vec![Hole { at: [0.5, 0.0], half: [0.25; 2], round: true }];
        let white = vec![Matter::Diffuse { colour: [1.0; 3] }];
        let s = Scene::new(vec![plate, lids[0], lids[1]], holes, white, vec![], Sky::even(1.0));
        let c = Camera::look([0.4, 0.05, 0.1], [0.6, 0.0, -0.1], [0.0, 0.0, 1.0], 1.2, 1.0);
        let p = s.picture(&c, 16, 16, 64, 3);
        assert!(p.mean.iter().all(|c| *c == [0.0; 3]), "light came through the wall");
    }
    #[test]
    fn a_cut_along_a_face_leaves_nothing_behind() {
        let below = solid(Kind::Box, [0.0, 0.0, -0.05], [1.0, 1.0, 0.05], 0);
        let grey = vec![Matter::Diffuse { colour: [0.5; 3] }];
        let mut s = Scene::new(vec![below], vec![], grey, vec![], Sky::even(1.0));
        s.clips = vec![Clip { at: [0.0; 3], normal: [0.0, 0.0, -1.0] }];
        let mut dice = Dice::new(2);
        for _ in 0..2000 {
            let along = unit([dice.roll() - 0.5, dice.roll() - 0.5, -dice.roll() - 0.01]);
            let from = [dice.roll() - 0.5, dice.roll() - 0.5, 0.1 * dice.roll() + 1e-6];
            assert_eq!(s.hit(&Ray { from, along }, 1e-9, 1e9), None);
        }
    }
    #[test]
    fn a_lattice_is_the_same_as_its_copies() {
        let grey = vec![Matter::Diffuse { colour: [0.5; 3] }, Matter::Diffuse { colour: [0.2; 3] }];
        let parts = [
            solid(Kind::Rod, [0.5, 0.4, 0.0], [0.3, 0.3, 0.5], 0),
            solid(Kind::Box, [0.5, 0.05, 0.2], [0.5, 0.04, 0.1], 1),
        ];
        let (low, pitch, count) = ([-3.0, -2.0], [1.0, 0.8], [6, 5]);
        let frame = solid(Kind::Lattice, [0.0, 0.0, 0.0], [3.0, 2.0, 0.5], 0);
        let mut one = Scene::new(vec![frame], vec![], grey.clone(), vec![], Sky::even(1.0));
        one.repeat(low, pitch, count, &parts);
        let mut copies = vec![];
        for i in 0..6 {
            for j in 0..5 {
                copies.extend(parts.map(|p| {
                    let at = [low[0] + i as f64 * pitch[0], low[1] + j as f64 * pitch[1], 0.0];
                    Solid { centre: add(p.centre, at), ..p }
                }));
            }
        }
        let mut all = Scene::new(copies, vec![], grey, vec![], Sky::even(1.0));
        let mut dice = Dice::new(4);
        let mut r = |a: f64, b: f64| a + (b - a) * dice.roll();
        let mut met = 0;
        for k in 0..6000 {
            if k == 3000 {
                let cut = vec![Clip { at: [0.0, 0.37, 0.0], normal: unit([0.1, -1.0, 0.2]) }];
                (one.clips, all.clips) = (cut.clone(), cut);
            }
            let from = [r(-6.0, 6.0), r(-6.0, 6.0), r(-3.0, 3.0)];
            let to = [r(-3.0, 3.0), r(-2.0, 2.0), r(-0.5, 0.5)];
            let ray = Ray { from, along: unit(sub(to, from)) };
            let (a, b) = (one.hit(&ray, 0.0, 1e9), all.hit(&ray, 0.0, 1e9));
            assert_eq!(a.is_some(), b.is_some(), "{ray:?}");
            if let (Some(a), Some(b)) = (a, b) {
                assert!((a.t - b.t).abs() < 1e-9, "{a:?} {b:?}");
                assert_eq!(one.solids[a.solid as usize].matter, all.solids[b.solid as usize].matter);
                met += 1;
            }
        }
        assert!(met > 3000, "{met}");
    }
    #[test]
    fn the_hierarchy_finds_what_a_full_search_finds() {
        let mut dice = Dice::new(9);
        let mut r = |a: f64, b: f64| a + (b - a) * dice.roll();
        let kinds = [Kind::Box, Kind::Rod, Kind::Track, Kind::Ball];
        let solids: Vec<Solid> = (0..300)
            .map(|k| Solid {
                turn: r(0.0, 3.0),
                ..solid(
                    kinds[k % 4],
                    [r(-5.0, 5.0), r(-5.0, 5.0), r(-5.0, 5.0)],
                    [r(0.3, 0.5), r(0.1, 0.3), r(0.1, 0.3)],
                    0,
                )
            })
            .collect();
        let s =
            Scene::new(solids, vec![], vec![Matter::Diffuse { colour: [0.5; 3] }], vec![], Sky::even(1.0));
        let mut met = 0;
        for _ in 0..4000 {
            let from = [r(-9.0, 9.0), r(-9.0, 9.0), 9.0];
            let ray = Ray { from, along: unit(sub([r(-4.0, 4.0), r(-4.0, 4.0), r(-4.0, 4.0)], from)) };
            let slow = s
                .solids
                .iter()
                .filter_map(|x| x.meet(&ray, &[], &[], 0.0, Within::Free, None))
                .map(|h| h.t)
                .fold(f64::MAX, f64::min);
            let quick = s.hit(&ray, 0.0, 1e9).map_or(f64::MAX, |h| h.t);
            assert_eq!(slow, quick);
            met += (quick < f64::MAX) as u32;
        }
        assert!(met > 1000, "{met}");
    }
}
