//! The nested-frame precision scene: two atoms 0.182 nm apart, inside a molecule, in a cell, on a bench, on a
//! body displaced by 1e11 m.
use crate::{View, Viewport};
use gnostic_world::{FrameId, FramePoint, FrameTree, Transform, Vec3, frame::norm, frame::sub};

pub const SEPARATION: f64 = 0.182e-9;
pub const DISPLACEMENT: f64 = 1e11;

pub struct Scene {
    pub frames: FrameTree,
    pub root: FrameId,
    /// Unit: one angstrom.
    pub molecule: FrameId,
    pub atoms: [FramePoint; 2],
}

pub struct Outcome {
    /// Relative error of the distance measured through the frame tree.
    pub local_error: f64,
    /// Relative error on screen after the coordinates have been rounded to f32, as the GPU receives them.
    pub screen_error: f64,
    /// Relative error if both atoms are first expressed from the root. Shows that the scene is a real test.
    pub absolute_error: f64,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        let (mut frames, root) = FrameTree::root("barycentre");
        let mut nest = |name: &str, parent, t| frames.add(name, parent, t).expect("a valid frame");
        // (2, 3, 6)/7 is a unit vector, so every axis carries a large offset.
        let far = [2.0, 3.0, 6.0].map(|c| c / 7.0 * DISPLACEMENT);
        let body = nest("body", root, Transform::at(far, 1.0));
        let bench = nest("bench", body, Transform::at([1.1e6, -6.2e6, 3.3e5], 1.0));
        let cell = nest("cell", bench, Transform::at([0.41, 0.02, 0.9], 1e-6));
        let tumbled = Transform { origin: [3.7, -1.2, 0.8], rotation: [0.48, 0.0, 0.64, 0.6], scale: 1e-4 };
        let molecule = nest("molecule", cell, tumbled);
        let first: Vec3 = [40.164, 29.186, 15.187];
        let gap = SEPARATION * 1e10;
        let atoms = [first, [first[0] + gap * 0.36, first[1] + gap * 0.48, first[2] + gap * 0.8]]
            .map(|at| FramePoint { frame: molecule, at });
        Self { frames, root, molecule, atoms }
    }
    pub fn measure(&self) -> Outcome {
        let relative = |d: f64| (d / SEPARATION - 1.0).abs();
        let [a, b] = self.atoms;
        let local = self.frames.distance(a, b).expect("same tree");
        let [ra, rb] = [a, b].map(|p| self.frames.convert(p, self.root).expect("same tree"));

        let unit = self.frames.metres_per_unit(self.molecule).expect("same tree");
        let vp = Viewport { width: 1920.0, height: 1080.0, ratio: 1.0 };
        let view = View { target: a, field: 0.5e-9 / unit, tilt: 0.0, azimuth: 0.0 };
        let gpu = sub(b.at, view.target.at).map(|v| (v / view.field) as f32);
        let on_screen = gpu.map(|v| v as f64 * vp.width * view.per_pixel(vp) * unit);
        Outcome {
            local_error: relative(local),
            screen_error: relative(norm(on_screen)),
            absolute_error: relative(norm(sub(ra, rb))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atoms_keep_their_distance_under_an_astronomical_offset() {
        let o = Scene::new().measure();
        assert!(o.local_error < 1e-6, "local {:e}", o.local_error);
        assert!(o.screen_error < 1e-6, "screen {:e}", o.screen_error);
        assert!(o.absolute_error > 0.5, "absolute coordinates should lose it: {:e}", o.absolute_error);
    }
}
