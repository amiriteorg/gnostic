//! What the renderer needs for one frame, and what lies under a pixel. Both read the same snapshot and view.
use crate::{Film, RingsState, film::HARMONICS, model::PLATE};
use bytemuck::{Pod, Zeroable};
use gnostic_navigation::{Limits, View, Viewport};
use gnostic_observe::{FieldMap, spectral_rgb};
use gnostic_world::{FramePoint, Vec3, frame::add, frame::dot, frame::scale, frame::sub};

pub const SHADER: &str = include_str!("../shaders/rings.wgsl");
/// Below the closest field a pixel is far smaller than an atom; beyond the widest, a pixel spans many fringes.
pub const LIMITS: Limits = Limits { closest: 20e-9, widest: 40e-3 };

pub const FIELD_MAP: FieldMap = FieldMap {
    quantity: "Electric field squared, relative to incoming light",
    unit: "1",
    range: [0.0, 2.25],
};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct FilmUniforms {
    lens: [f32; 4],
    wave: [f32; 4],
    colour: [f32; 4],
}
/// Mirrors `Uniforms` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Uniforms {
    size: [f32; 4],
    cam: [f32; 4],
    slope: [f32; 4],
    square: [f32; 4],
    edge: [f32; 4],
    flags: [f32; 4],
    stops: [[f32; 4]; 9],
    films: [FilmUniforms; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request<'a> {
    pub view: &'a View,
    pub viewport: Viewport,
    pub state: &'a RingsState,
    /// An earlier state to show left of a divider at this many pixels.
    pub before: Option<(&'a RingsState, f64)>,
    pub paint_field: bool,
    /// Average over each pixel. Off only to show what goes wrong without it.
    pub average: bool,
}

/// Reflected fraction drawn at full brightness. The same for every lift and wavelength, so states compare fairly.
pub fn white_level(film: &Film) -> f64 {
    film.brightest().max(0.2)
}

/// Distance from the target to the cut, in field widths. The cut waits below the screen while the view is from
/// above and reaches the target as the view swings level, so nothing is hidden overhead.
pub fn cut(view: &View, vp: Viewport) -> f64 {
    let t = (view.tilt / 1.2).clamp(0.0, 1.0);
    0.55 * (vp.height / vp.width) * (1.0 - t * t * (3.0 - 2.0 * t))
}

fn film_uniforms(s: &RingsState, view: &View, white: f64) -> FilmUniforms {
    let (f, [x, y, z], w) = (s.film(), view.target.at, view.field);
    let gap = f.gap(x.hypot(y));
    let (air, glass) = (2.0 * f.n_gap / f.wavelength, 2.0 * f.n_glass / f.wavelength);
    let part = |turns: f64| (turns - turns.round()) as f32;
    let rho = f.interface().powi(2);
    let [r, g, b] = spectral_rgb(f.wavelength).map(|c| (c / white) as f32);
    FilmUniforms {
        lens: [((gap - z) / w) as f32, part(air * gap), (air * w) as f32, (glass * w) as f32],
        wave: [
            f.interface() as f32,
            ((1.0 - rho) / (1.0 + rho)) as f32,
            part(air * z),
            part(glass * (z - gap)),
        ],
        colour: [r, g, b, 0.0],
    }
}

impl Uniforms {
    pub fn new(q: Request) -> Self {
        let (view, vp, b) = (q.view, q.viewport, q.view.basis());
        let (f, w, p) = (q.state.film(), view.field, view.target.at);
        let flat = [p[0], p[1], 0.0];
        let (px, py) = (dot(flat, b.right), dot(flat, b.away));
        let r2 = px * px + py * py;
        let s0 = (f.sphere * f.sphere - r2).sqrt();
        let (cos, sin) = (-b.into[2], b.up[2]);
        let v4 = |v: [f64; 4]| v.map(|c| c as f32);
        let white = white_level(&f);
        let before = q.before.map_or(q.state, |(s, _)| s);
        Self {
            size: v4([vp.width, vp.height, 1.0 / vp.width, q.before.map_or(-1.0, |(_, x)| x)]),
            cam: v4([cos, sin, cut(view, vp), -p[2] / w]),
            slope: v4([2.0 * px / s0, 2.0 * py / s0, w / s0, (1.0 / cos.max(1e-4)).min(1e4)]),
            square: v4([2.0 * w * px / (s0 * s0), 2.0 * w * py / (s0 * s0), w * w / (s0 * s0), 0.0]),
            edge: v4([
                (f.clear * f.clear - r2) / (2.0 * f.clear * w),
                px / f.clear,
                py / f.clear,
                0.5 * w / f.clear,
            ]),
            flags: v4([
                q.paint_field as u8 as f64,
                q.average as u8 as f64,
                HARMONICS as f64,
                1.0 / FIELD_MAP.range[1],
            ]),
            stops: FieldMap::stops().map(|[r, g, b]| v4([r, g, b, 1.0])),
            films: [film_uniforms(before, view, white), film_uniforms(q.state, view, white)],
        }
    }
    pub fn bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
}

/// What a pixel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// The plate's upper surface, seen from above.
    PlateSurface,
    InPlate,
    InGap,
    InLens,
}
impl Body {
    pub fn label(self) -> &'static str {
        match self {
            Self::PlateSurface => "Plate surface",
            Self::InPlate => "Inside the plate",
            Self::InGap => "In the air gap",
            Self::InLens => "Inside the lens",
        }
    }
}

/// Where a pixel's line of sight lands, from the source geometry in f64.
pub fn pick(film: &Film, view: &View, vp: Viewport, px: [f64; 2]) -> Option<(Body, FramePoint)> {
    let (b, ray) = (view.basis(), view.ray(vp, px));
    let hit = |t: f64| add(ray.origin, scale(ray.direction, t));
    let within = |p: Vec3| p[0].hypot(p[1]) <= film.clear;
    let found = |body, at| Some((body, FramePoint { frame: PLATE, at }));
    let slope = dot(ray.direction, b.away);
    if slope > 1e-4 {
        let to_cut = -cut(view, vp) * view.field - dot(sub(ray.origin, view.target.at), b.away);
        let p = hit(to_cut / slope);
        if within(p) {
            if p[2] < 0.0 {
                return found(Body::InPlate, p);
            }
            // Until the view is nearly level the lens is drawn clear, so the pick goes through to the plate.
            let level = view.tilt > 1.4;
            if p[2] > film.gap(p[0].hypot(p[1])) && level {
                return found(Body::InLens, p);
            }
            if level {
                return found(Body::InGap, p);
            }
        }
    }
    if ray.direction[2] < -1e-4 {
        let mut p = hit(-ray.origin[2] / ray.direction[2]);
        p[2] = 0.0;
        if within(p) {
            return found(Body::PlateSurface, p);
        }
    }
    None
}
