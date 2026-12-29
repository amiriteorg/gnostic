//! The path tracer: light sources are sampled directly and also found by chance, and both are weighed together.
use crate::{
    Bvh, Clip, Hole, Lattice, Matter, Ray, Rgb, Shadowing, Solid,
    matter::{fresnel_clear, unit},
    solid::Hit,
};
use gnostic_frames::{Vec3, add, cross, dot, norm, scale, sub};

/// A flat lamp. `u` and `v` reach from its centre to its edges, and it shines towards u x v.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub at: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub radiance: Rgb,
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
    /// What the eye sees where nothing stands, if not the sky. It lights nothing and no surface mirrors it.
    pub curtain: Option<Rgb>,
    pub clips: Vec<Clip>,
    pub shadowing: Shadowing,
    pub bvh: Bvh,
}
/// A pinhole. `right` and `up` span the picture at one unit in front of the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub into: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}
impl Camera {
    pub fn look(eye: Vec3, at: Vec3, sky: Vec3, wide: f64, aspect: f64) -> Self {
        let into = unit(sub(at, eye));
        let right = unit(cross(into, sky));
        let up = cross(right, into);
        let half = (wide / 2.0).tan();
        Self { eye, into, right: scale(right, half), up: scale(up, half / aspect) }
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

struct Dice(u64);
impl Dice {
    /// SplitMix64. The seed is mixed first: streams that start one step apart would repeat each other.
    fn new(seed: u64) -> Self {
        Self(Self::mix(Self::mix(seed)))
    }
    fn mix(mut z: u64) -> u64 {
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn roll(&mut self) -> f64 {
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
            clips: vec![],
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
        let clear = |m: u32| matches!(self.matters[m as usize], Matter::Glass { .. });
        self.bvh.nearest(ray, &self.solids, &self.holes, &self.lattices, &self.clips, (least, most), clear)
    }
    /// Distance to a lamp along a ray, if its bright side is met.
    fn lamp(l: &Light, ray: &Ray) -> Option<(f64, f64)> {
        let n = cross(l.u, l.v);
        let c = -dot(ray.along, n) / norm(n);
        if c <= 0.0 {
            return None;
        }
        let t = dot(sub(l.at, ray.from), n) / dot(ray.along, n);
        let q = sub(ray.at(t), l.at);
        let (a, b) = (dot(q, l.u) / dot(l.u, l.u), dot(q, l.v) / dot(l.v, l.v));
        (t > 0.0 && a.abs() <= 1.0 && b.abs() <= 1.0).then_some((t, c))
    }
    /// What a mask shows through its skin: the matter just below. On its own edge it shows only itself.
    fn below(&self, m: &Matter, at: Vec3, normal: Vec3) -> Matter {
        let Matter::Mask { tint, index, rough, deep } = m else { return m.clone() };
        let down = Ray { from: at, along: scale(normal, -1.0) };
        let under = (normal[2].abs() > 0.5).then(|| self.hit(&down, 1e-3 * deep, *deep)).flatten();
        let base = match under.map(|h| &self.matters[self.solids[h.solid as usize].matter as usize]) {
            Some(Matter::Conductor { eta, k, .. }) => {
                [0, 1, 2].map(|c| crate::matter::fresnel_metal(1.0, eta[c], k[c]))
            }
            Some(Matter::Diffuse { colour } | Matter::Coated { colour, .. }) => *colour,
            _ => [0.5; 3],
        };
        Matter::Coated { colour: [0, 1, 2].map(|c| base[c] * tint[c]), index: *index, rough: *rough }
    }
    fn light(&self, mut ray: Ray, dice: &mut Dice) -> Rgb {
        let mut out = [0.0; 3];
        let mut left = [1.0; 3];
        // Density of the last choice of direction; none after a smooth surface.
        let mut last: Option<f64> = None;
        let mut least = 0.0;
        for bounce in 0..BOUNCES {
            let hit = self.hit(&ray, least, f64::INFINITY);
            let far = hit.map_or(f64::INFINITY, |h| h.t);
            let lamp = self
                .lights
                .iter()
                .filter_map(|l| Self::lamp(l, &ray).map(|(t, c)| (t, c, l)))
                .filter(|x| x.0 < far)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((t, c, l)) = lamp {
                let area = 4.0 * norm(cross(l.u, l.v));
                let direct = t * t / (c * area);
                let w =
                    if bounce == 0 { 1.0 } else { last.map_or(1.0, |p| p * p / (p * p + direct * direct)) };
                return [0, 1, 2].map(|k| out[k] + left[k] * l.radiance[k] * w);
            }
            let Some(h) = hit else {
                // The eye sees the curtain, everything else the room.
                let s = self.curtain.filter(|_| bounce == 0).unwrap_or_else(|| self.sky.at(ray.along));
                return [0, 1, 2].map(|k| out[k] + left[k] * s[k]);
            };
            let at = ray.at(h.t);
            let solid = &self.solids[h.solid as usize];
            let matter = self.below(&self.matters[solid.matter as usize], at, h.normal);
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
            let axes = Axes::new(h.normal);
            let o = axes.inward(away);
            if o[2] <= 0.0 {
                break;
            }
            for l in &self.lights {
                let p =
                    add(l.at, add(scale(l.u, 2.0 * dice.roll() - 1.0), scale(l.v, 2.0 * dice.roll() - 1.0)));
                let to = sub(p, at);
                let t = norm(to);
                let d = scale(to, 1.0 / t);
                let n = cross(l.u, l.v);
                let c = -dot(d, n) / norm(n);
                let i = axes.inward(d);
                if c <= 0.0 || i[2] <= 0.0 {
                    continue;
                }
                let direct = t * t / (c * 4.0 * norm(n));
                let by_chance = matter.density(i, o, self.shadowing);
                let w = direct * direct / (direct * direct + by_chance * by_chance);
                let f = matter.value(i, o, self.shadowing);
                if self.hit(&Ray { from: at, along: d }, least, t * (1.0 - 1e-9)).is_none() {
                    (0..3).for_each(|k| out[k] += left[k] * f[k] * l.radiance[k] * w / direct);
                }
            }
            let i = matter.choose(o, [dice.roll(), dice.roll(), dice.roll()], self.shadowing);
            let p = matter.density(i, o, self.shadowing);
            if i[2] <= 0.0 || p <= 0.0 {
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
            (ray, last) = (Ray { from: at, along: unit(axes.outward(i)) }, Some(p));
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
            let l = self.light(c.ray(u, v), &mut dice);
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
        Solid { kind, centre, half, turn: 0.0, holes: [0, 0], matter, id: 0 }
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
    fn a_lamp_lights_a_floor_by_the_square_of_its_distance() {
        let floor = solid(Kind::Box, [0.0, 0.0, -0.5], [5.0, 5.0, 0.5], 0);
        let lit = |height: f64| {
            let lamp = Light {
                at: [0.0, 0.0, height],
                u: [0.0, 0.01, 0.0],
                v: [0.01, 0.0, 0.0],
                radiance: [1e4; 3],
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
                .filter_map(|x| x.meet(&ray, &[], &[], 0.0, false))
                .map(|h| h.t)
                .fold(f64::MAX, f64::min);
            let quick = s.hit(&ray, 0.0, 1e9).map_or(f64::MAX, |h| h.t);
            assert_eq!(slow, quick);
            met += (quick < f64::MAX) as u32;
        }
        assert!(met > 1000, "{met}");
    }
}
