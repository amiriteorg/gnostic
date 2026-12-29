//! An orthographic camera in f64. The field width is the horizontal extent on the plane through the target.
use gnostic_world::{FramePoint, Vec3, frame::add, frame::dot, frame::scale, frame::sub};
use serde::{Deserialize, Serialize};

/// Size of the drawing surface in physical pixels, and how many of them make one layout point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f64,
    pub height: f64,
    pub ratio: f64,
}

/// Lengths are in units of the target's frame. Angles are in radians.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    /// The point at the centre of the screen. The reference plane passes through it, facing the camera.
    pub target: FramePoint,
    pub field: f64,
    /// 0 looks straight down the frame's z axis; pi/2 looks along the specimen, with z up on screen.
    pub tilt: f64,
    /// Direction of screen right within the frame's x-y plane.
    pub azimuth: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

/// Field widths the experiment has something to say about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub closest: f64,
    pub widest: f64,
}

/// Unit vectors: screen right, screen up, and into the screen.
#[derive(Clone, Copy, Debug)]
pub struct Basis {
    pub right: Vec3,
    pub up: Vec3,
    pub into: Vec3,
    /// Horizontal direction away from the viewer. The section plane is perpendicular to it.
    pub away: Vec3,
}

impl View {
    pub fn basis(&self) -> Basis {
        let ((sa, ca), (st, ct)) = (self.azimuth.sin_cos(), self.tilt.sin_cos());
        // A quarter turn has to be exact, or a true section would lean by 6e-17 and the plate would reappear.
        let ct = if self.tilt == std::f64::consts::FRAC_PI_2 { 0.0 } else { ct };
        Basis {
            right: [ca, sa, 0.0],
            up: [-sa * ct, ca * ct, st],
            into: [-sa * st, ca * st, -ct],
            away: [-sa, ca, 0.0],
        }
    }
    /// Frame units per physical pixel on the reference plane.
    pub fn per_pixel(&self, vp: Viewport) -> f64 {
        self.field / vp.width
    }
    /// Offset from the screen centre, in frame units along right and up.
    fn offset(&self, vp: Viewport, px: [f64; 2]) -> [f64; 2] {
        let s = self.per_pixel(vp);
        [(px[0] - 0.5 * vp.width) * s, (0.5 * vp.height - px[1]) * s]
    }
    /// Point on the reference plane under a pixel position, and the direction of view.
    pub fn ray(&self, vp: Viewport, px: [f64; 2]) -> Ray {
        let (b, [x, y]) = (self.basis(), self.offset(vp, px));
        Ray { origin: add(self.target.at, add(scale(b.right, x), scale(b.up, y))), direction: b.into }
    }
    /// Pixel position of a point given in the target's frame. Subtracting the target first keeps small
    /// separations exact however far the frame's own origin is.
    pub fn project(&self, vp: Viewport, p: Vec3) -> [f64; 2] {
        let (b, d, s) = (self.basis(), sub(p, self.target.at), self.per_pixel(vp));
        [0.5 * vp.width + dot(d, b.right) / s, 0.5 * vp.height - dot(d, b.up) / s]
    }
    /// Change the field width by `factor`, keeping what is under `px` where it is. Returns the factor used,
    /// which differs from the one asked for at the limits.
    pub fn zoom(&mut self, vp: Viewport, px: [f64; 2], factor: f64, limits: Limits) -> f64 {
        let field = (self.field * factor).clamp(limits.closest, limits.widest);
        let used = field / self.field;
        let ([x, y], b) = (self.offset(vp, px), self.basis());
        let keep = 1.0 - used;
        self.target.at = add(self.target.at, add(scale(b.right, x * keep), scale(b.up, y * keep)));
        self.field = field;
        used
    }
    /// Move the specimen with the pointer.
    pub fn pan(&mut self, vp: Viewport, delta: [f64; 2]) {
        let (b, s) = (self.basis(), self.per_pixel(vp));
        let shift = add(scale(b.right, -delta[0] * s), scale(b.up, delta[1] * s));
        self.target.at = add(self.target.at, shift);
    }
    /// Turn about a point of the specimen, which stays where it is on screen.
    pub fn orbit(&mut self, pivot: Vec3, tilt: f64, azimuth: f64) {
        let (old, d) = (self.basis(), sub(pivot, self.target.at));
        let (x, y) = (dot(d, old.right), dot(d, old.up));
        (self.tilt, self.azimuth) = (tilt.clamp(0.0, std::f64::consts::FRAC_PI_2), azimuth);
        let new = self.basis();
        self.target.at = sub(pivot, add(scale(new.right, x), scale(new.up, y)));
    }
}

/// The longest 1, 2 or 5 times a power of ten that fits in `longest`.
pub fn scale_bar(longest: f64) -> f64 {
    let ten = 10f64.powi(longest.log10().floor() as i32);
    [5.0, 2.0, 1.0].into_iter().map(|k| k * ten).find(|l| *l <= longest).unwrap_or(ten)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gnostic_world::FrameId;
    use std::f64::consts::FRAC_PI_2;

    const WIDE: Limits = Limits { closest: 1e-12, widest: 1.0 };
    fn view(tilt: f64, azimuth: f64) -> View {
        View {
            target: FramePoint { frame: FrameId(0), at: [3e-4, -2e-4, 5e-7] },
            field: 0.012,
            tilt,
            azimuth,
        }
    }
    fn away(a: [f64; 2], b: [f64; 2]) -> f64 {
        (a[0] - b[0]).hypot(a[1] - b[1])
    }

    #[test]
    fn field_width_is_the_horizontal_extent_at_any_pixel_ratio() {
        for ratio in [1.0, 2.0] {
            let vp = Viewport { width: 1200.0 * ratio, height: 800.0 * ratio, ratio };
            for v in [view(0.0, 0.0), view(0.7, 1.1), view(FRAC_PI_2, -2.0)] {
                let (l, r) = (v.ray(vp, [0.0, 90.0]).origin, v.ray(vp, [vp.width, 90.0]).origin);
                assert!((gnostic_world::frame::norm(sub(l, r)) / v.field - 1.0).abs() < 1e-12);
                assert!(away(v.project(vp, v.ray(vp, [17.0, 33.0]).origin), [17.0, 33.0]) < 1e-9);
            }
        }
    }
    #[test]
    fn a_pick_survives_a_hundred_reciprocal_zoom_steps() {
        for ratio in [1.0, 2.0] {
            let vp = Viewport { width: 1200.0 * ratio, height: 800.0 * ratio, ratio };
            let mut v = view(0.0, 0.0);
            let cursor = [913.0 * ratio, 141.0 * ratio];
            let picked = v.ray(vp, cursor).origin;
            for _ in 0..100 {
                assert!((v.zoom(vp, cursor, 1.0 / 1.2, WIDE) * 1.2 - 1.0).abs() < 1e-14);
                assert!(away(v.project(vp, picked), cursor) < 0.5);
            }
            assert!(v.field < 2e-10, "a hundred steps reach {:e} m", v.field);
            for _ in 0..100 {
                v.zoom(vp, cursor, 1.2, WIDE);
            }
            let err = away(v.project(vp, picked), cursor);
            assert!(err < 0.5 && (v.field / 0.012 - 1.0).abs() < 1e-12, "{err} px at ratio {ratio}");
        }
    }
    #[test]
    fn zoom_stops_at_the_limits_and_says_so() {
        let (vp, mut v) = (Viewport { width: 1000.0, height: 1000.0, ratio: 1.0 }, view(0.0, 0.0));
        let limits = Limits { closest: 0.01, widest: 0.02 };
        assert!((v.zoom(vp, [0.0, 0.0], 0.1, limits) - 0.01 / 0.012).abs() < 1e-15);
        assert_eq!(v.zoom(vp, [0.0, 0.0], 0.1, limits), 1.0);
    }
    #[test]
    fn orbit_holds_its_pivot() {
        let vp = Viewport { width: 1000.0, height: 700.0, ratio: 1.0 };
        let mut v = view(0.2, 0.3);
        let pivot = [1e-3, 5e-4, 0.0];
        let before = v.project(vp, pivot);
        v.orbit(pivot, 9.0, 1.4);
        assert_eq!(v.tilt, FRAC_PI_2);
        assert!(away(v.project(vp, pivot), before) < 1e-9);
        assert_eq!(v.basis().into[2], 0.0, "a true section looks exactly along the plate");
    }
    #[test]
    fn scale_bars_are_round_numbers() {
        for (longest, bar) in [(3.1e-3, 2e-3), (1.0e-6, 1e-6), (9.9e-9, 5e-9)] {
            assert!((scale_bar(longest) / bar - 1.0).abs() < 1e-9, "{longest} gave {}", scale_bar(longest));
        }
    }
}
