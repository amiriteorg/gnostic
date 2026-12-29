//! A move between two views of one state. The field width changes at a steady rate in the logarithm, and the
//! point being approached drifts to its place on screen, so it never leaves the frame.
use crate::View;
use gnostic_world::{Vec3, frame::add, frame::dot, frame::scale, frame::sub};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub from: View,
    pub to: View,
}

fn smooth(t: f64, start: f64, end: f64) -> f64 {
    let t = ((t - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Flight {
    /// The view at progress `t` from 0 to 1. The ends are returned exactly.
    pub fn at(&self, t: f64) -> View {
        match t {
            t if t <= 0.0 => self.from,
            t if t >= 1.0 => self.to,
            t if self.to.field <= self.from.field => dive(&self.from, &self.to, t),
            // Coming back retraces the way in.
            t => dive(&self.to, &self.from, 1.0 - t),
        }
    }
}

fn dive(wide: &View, close: &View, t: f64) -> View {
    let field = (wide.field.ln() + (close.field.ln() - wide.field.ln()) * smooth(t, 0.0, 1.0)).exp();
    let turn = (close.azimuth - wide.azimuth + PI).rem_euclid(TAU) - PI;
    let mut v = View {
        field,
        tilt: wide.tilt + (close.tilt - wide.tilt) * smooth(t, 0.12, 0.8),
        azimuth: wide.azimuth + turn * smooth(t, 0.0, 0.6),
        target: close.target,
    };
    // Where the close target sits in the wide view, as a fraction of the field, easing to the centre.
    let (b, d) = (wide.basis(), sub(close.target.at, wide.target.at));
    let left = (1.0 - smooth(t, 0.0, 0.7)) * field / wide.field;
    let n = v.basis();
    let place: Vec3 = add(scale(n.right, dot(d, b.right) * left), scale(n.up, dot(d, b.up) * left));
    v.target.at = sub(close.target.at, place);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Viewport;
    use gnostic_world::{FrameId, FramePoint};

    #[test]
    fn the_destination_stays_in_frame_both_ways() {
        let vp = Viewport { width: 1200.0, height: 800.0, ratio: 1.0 };
        let point = |at| FramePoint { frame: FrameId(1), at };
        let over = View { target: point([0.0; 3]), field: 0.012, tilt: 0.0, azimuth: 0.0 };
        let deep = View { target: point([1e-3, -2e-3, 5e-7]), field: 5e-6, tilt: PI / 2.0, azimuth: -1.1 };
        for f in [Flight { from: over, to: deep }, Flight { from: deep, to: over }] {
            assert_eq!((f.at(0.0), f.at(1.0)), (f.from, f.to));
            let mut last = f.at(0.0);
            for i in 1..=500 {
                let v = f.at(i as f64 / 500.0);
                let [x, y] = v.project(vp, deep.target.at);
                assert!((0.0..1200.0).contains(&x) && (0.0..800.0).contains(&y), "step {i}: {x} {y}");
                assert!((v.field / last.field).ln().abs() < 0.05, "a jump in scale at step {i}");
                assert!((v.tilt - last.tilt).abs() < 0.01, "a jump in tilt at step {i}");
                last = v;
            }
        }
    }
}
