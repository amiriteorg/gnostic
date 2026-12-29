//! An eye on a sphere around the point it looks at. The distance spans many decades, so the eye is always worked out
//! from the focus and never the other way round.
use gnostic_frames::{Vec3, add, scale};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Orbit {
    /// In the board's frame, in metres.
    pub focus: Vec3,
    pub distance: f64,
    /// Turn about z in radians. At 0 the eye looks along +y with x to the right.
    pub turn: f64,
    /// From straight above (0) past the horizon to straight below (pi).
    pub tilt: f64,
    /// Horizontal angle of view in radians.
    pub wide: f64,
}
impl Orbit {
    pub const NEAREST: f64 = 40e-9;
    pub const FARTHEST: f64 = 2.0;
    /// From the focus to the eye, one unit long.
    pub fn back(&self) -> Vec3 {
        let ((s, c), (st, ct)) = (self.turn.sin_cos(), self.tilt.sin_cos());
        [st * s, -st * c, ct]
    }
    /// Up in the picture. It turns steadily through both poles.
    pub fn up(&self) -> Vec3 {
        let ((s, c), (st, ct)) = (self.turn.sin_cos(), self.tilt.sin_cos());
        [-ct * s, ct * c, st]
    }
    pub fn right(&self) -> Vec3 {
        let (s, c) = self.turn.sin_cos();
        [c, s, 0.0]
    }
    pub fn eye(&self) -> Vec3 {
        add(self.focus, scale(self.back(), self.distance))
    }
    /// Metres across one pixel at the focus.
    pub fn pixel(&self, width: f64) -> f64 {
        2.0 * (self.wide / 2.0).tan() * self.distance / width
    }
    pub fn turned(mut self, turn: f64, tilt: f64) -> Self {
        self.turn = (self.turn + turn).rem_euclid(2.0 * PI);
        self.tilt = (self.tilt + tilt).clamp(0.0, PI);
        self
    }
    /// Direction through a point of the picture, from -1 to 1 right and up. Not one unit long: 1 along the view.
    pub fn along(&self, x: f64, y: f64, aspect: f64) -> Vec3 {
        let half = (self.wide / 2.0).tan();
        let side = add(scale(self.right(), x * half), scale(self.up(), y * half / aspect));
        add(scale(self.back(), -1.0), side)
    }
    /// Change the distance by a factor while the point `at`, seen at (x, y), stays under the pointer.
    pub fn zoomed(mut self, factor: f64, at: Vec3) -> Self {
        let to = (self.distance * factor).clamp(Self::NEAREST, Self::FARTHEST);
        let k = to / self.distance;
        // Shrinks the whole view about `at`: the angles stay, so the point does too.
        self.focus = add(at, scale([0, 1, 2].map(|c| self.focus[c] - at[c]), k));
        self.distance = to;
        self
    }
    /// Slide the focus so that the scene follows the pointer by (dx, dy) pixels.
    pub fn slid(mut self, dx: f64, dy: f64, width: f64) -> Self {
        let p = self.pixel(width);
        self.focus = add(self.focus, add(scale(self.right(), -dx * p), scale(self.up(), dy * p)));
        self
    }
    /// Between two views: the distance changes by equal factors in equal times, and the focus keeps pace with it.
    pub fn between(&self, to: &Self, s: f64) -> Self {
        let mix = |a: f64, b: f64, w: f64| a + (b - a) * w;
        let ratio = to.distance / self.distance;
        let distance = self.distance * ratio.powf(s);
        // Share of the way such that the focus moves at a steady speed as seen on the screen.
        let w = if (ratio - 1.0).abs() < 1e-6 { s } else { (ratio.powf(s) - 1.0) / (ratio - 1.0) };
        let mut turn = (to.turn - self.turn).rem_euclid(2.0 * PI);
        if turn > PI {
            turn -= 2.0 * PI;
        }
        if s >= 1.0 {
            return *to;
        }
        Self {
            focus: [0, 1, 2].map(|k| mix(self.focus[k], to.focus[k], w)),
            distance,
            turn: (self.turn + turn * s).rem_euclid(2.0 * PI),
            tilt: mix(self.tilt, to.tilt, s),
            wide: mix(self.wide, to.wide, s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gnostic_frames::{cross, dot, sub};
    const START: Orbit = Orbit { focus: [0.06, -0.016, 0.0], distance: 0.2, turn: 0.4, tilt: 0.8, wide: 0.6 };
    #[test]
    fn the_axes_stay_square_all_the_way_round() {
        for k in 0..=20 {
            let o = Orbit { tilt: PI * k as f64 / 20.0, ..START };
            let into = scale(o.back(), -1.0);
            for (a, b) in cross(into, o.up()).iter().zip(o.right()) {
                assert!((a - b).abs() < 1e-15);
            }
        }
    }
    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let (x, y, aspect) = (0.63, -0.41, 1.6);
        let mut o = START;
        // A point well in front of the focus plane.
        let at = add(o.eye(), scale(o.along(x, y, aspect), 0.8 * o.distance));
        for step in 0..400 {
            o = o.zoomed(if step < 200 { 0.93 } else { 1.0 / 0.93 }, at);
            let v = sub(at, o.eye());
            let depth = -dot(v, o.back());
            let half = (o.wide / 2.0).tan();
            let (gx, gy) = (dot(v, o.right()) / depth / half, dot(v, o.up()) / depth / half * aspect);
            assert!((gx - x).abs() < 1e-6 && (gy - y).abs() < 1e-6, "{step}: {gx} {gy}");
        }
        assert!((o.distance / START.distance - 1.0).abs() < 1e-12);
        // The focus is rounded at every step, and zooming out by two million magnifies that. Half a pixel is 1e-4.
        assert!(sub(o.focus, START.focus).iter().all(|d| d.abs() < 1e-9 * START.distance));
    }
    #[test]
    fn a_flight_ends_where_it_was_sent() {
        let to = Orbit { focus: [0.0591, -0.0154, 6.15e-4], distance: 1e-6, turn: 6.1, tilt: 3.0, wide: 0.6 };
        assert_eq!(START.between(&to, 0.0).focus, START.focus);
        assert_eq!(START.between(&to, 1.0), to);
        // The target never leaves the view on the way in.
        for k in 0..100 {
            let o = START.between(&to, k as f64 / 100.0);
            let off = sub(to.focus, o.focus);
            assert!(dot(off, off).sqrt() < 0.5 * o.distance);
        }
    }
}
