//! Nested frames in f64. Positions are only ever compared through their nearest common ancestor, so two atoms
//! in one molecule never pass through a planetary or astronomical origin on the way to the GPU.
use serde::{Deserialize, Serialize};

pub type Vec3 = [f64; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: Vec3, s: f64) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn norm(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrameId(pub u32);

/// A position together with the frame its numbers belong to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FramePoint {
    pub frame: FrameId,
    pub at: Vec3,
}

/// child -> parent: p = origin + rotation(q) * (scale * c). `scale` is parent units per local unit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub origin: Vec3,
    /// Unit quaternion, w last.
    pub rotation: [f64; 4],
    pub scale: f64,
}

impl Transform {
    pub const IDENTITY: Self = Self { origin: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0], scale: 1.0 };
    pub fn at(origin: Vec3, scale: f64) -> Self {
        Self { origin, scale, ..Self::IDENTITY }
    }
    fn rotate(q: [f64; 4], v: Vec3) -> Vec3 {
        let u = [q[0], q[1], q[2]];
        let t = scale(cross(u, v), 2.0);
        add(add(v, scale(t, q[3])), cross(u, t))
    }
    pub fn apply(&self, p: Vec3) -> Vec3 {
        add(self.origin, Self::rotate(self.rotation, scale(p, self.scale)))
    }
    pub fn apply_inverse(&self, p: Vec3) -> Vec3 {
        let [x, y, z, w] = self.rotation;
        scale(Self::rotate([-x, -y, -z, w], sub(p, self.origin)), 1.0 / self.scale)
    }
}

/// The root's unit is the metre.
#[derive(Clone, Debug)]
pub struct FrameTree {
    nodes: Vec<(String, Option<FrameId>, Transform)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    UnknownFrame(FrameId),
    BadTransform,
}
impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownFrame(id) => write!(f, "frame {} does not exist here", id.0),
            Self::BadTransform => {
                write!(f, "a frame needs a finite origin, a unit rotation and a positive scale")
            }
        }
    }
}
impl std::error::Error for FrameError {}

impl FrameTree {
    pub fn root(name: &str) -> (Self, FrameId) {
        (Self { nodes: vec![(name.into(), None, Transform::IDENTITY)] }, FrameId(0))
    }
    pub fn add(&mut self, name: &str, parent: FrameId, t: Transform) -> Result<FrameId, FrameError> {
        self.node(parent)?;
        let q: f64 = t.rotation.iter().map(|c| c * c).sum();
        let finite = t.origin.iter().chain(&t.rotation).all(|v| v.is_finite());
        if !(finite && t.scale.is_finite() && t.scale > 0.0 && (q - 1.0).abs() < 1e-9) {
            return Err(FrameError::BadTransform);
        }
        self.nodes.push((name.into(), Some(parent), t));
        Ok(FrameId(self.nodes.len() as u32 - 1))
    }
    fn node(&self, id: FrameId) -> Result<&(String, Option<FrameId>, Transform), FrameError> {
        self.nodes.get(id.0 as usize).ok_or(FrameError::UnknownFrame(id))
    }
    pub fn name(&self, id: FrameId) -> Result<&str, FrameError> {
        Ok(&self.node(id)?.0)
    }
    pub fn metres_per_unit(&self, id: FrameId) -> Result<f64, FrameError> {
        self.chain(id)?.iter().try_fold(1.0, |m, f| Ok(m * self.node(*f)?.2.scale))
    }
    fn chain(&self, mut id: FrameId) -> Result<Vec<FrameId>, FrameError> {
        let mut out = vec![id];
        while let Some(p) = self.node(id)?.1 {
            out.push(p);
            id = p;
        }
        Ok(out)
    }
    /// The paths from each frame up to, and leaving out, their nearest common ancestor. All frames share a root.
    fn paths(&self, a: FrameId, b: FrameId) -> Result<(Vec<FrameId>, Vec<FrameId>, FrameId), FrameError> {
        let (mut up, mut down) = (self.chain(a)?, self.chain(b)?);
        let mut common = FrameId(0);
        while let (Some(x), Some(y)) = (up.last(), down.last()) {
            if x != y {
                break;
            }
            common = *x;
            up.pop();
            down.pop();
        }
        Ok((up, down, common))
    }
    /// Express a point in the coordinates of `to`, climbing no further than necessary.
    pub fn convert(&self, p: FramePoint, to: FrameId) -> Result<Vec3, FrameError> {
        let (up, down, _) = self.paths(p.frame, to)?;
        let mut q = p.at;
        for f in up {
            q = self.node(f)?.2.apply(q);
        }
        for f in down.into_iter().rev() {
            q = self.node(f)?.2.apply_inverse(q);
        }
        Ok(q)
    }
    /// Distance in metres, measured in the nearest common ancestor.
    pub fn distance(&self, a: FramePoint, b: FramePoint) -> Result<f64, FrameError> {
        let common = self.paths(a.frame, b.frame)?.2;
        Ok(norm(sub(self.convert(a, common)?, self.convert(b, common)?)) * self.metres_per_unit(common)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_goes_there_and_back() {
        let (mut t, root) = FrameTree::root("lab");
        let turn = Transform { origin: [1.0, 2.0, 3.0], rotation: [0.0, 0.0, 0.6, 0.8], scale: 0.5 };
        let a = t.add("bench", root, turn).unwrap();
        let b = t.add("stage", a, Transform::at([-4.0, 0.0, 1.0], 1e-3)).unwrap();
        let c = t.add("other bench", root, Transform::at([9.0, 9.0, 9.0], 2.0)).unwrap();
        let p = FramePoint { frame: b, at: [10.0, -20.0, 30.0] };
        let q = FramePoint { frame: c, at: t.convert(p, c).unwrap() };
        assert!(norm(sub(t.convert(q, b).unwrap(), p.at)) < 1e-10);
        assert!(t.distance(p, q).unwrap() < 1e-13);
        assert_eq!(t.metres_per_unit(b).unwrap(), 5e-4);
        // A quarter-turn-like rotation by hand: (0.6, 0.8) is a half angle, so x maps to (0.28, 0.96).
        let x = t.convert(FramePoint { frame: a, at: [2.0, 0.0, 0.0] }, root).unwrap();
        assert!(norm(sub(x, [1.28, 2.96, 3.0])) < 1e-15);
    }
    #[test]
    fn bad_frames_are_refused() {
        let (mut t, root) = FrameTree::root("lab");
        assert_eq!(t.add("x", FrameId(7), Transform::IDENTITY), Err(FrameError::UnknownFrame(FrameId(7))));
        for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(t.add("x", root, Transform::at([0.0; 3], scale)), Err(FrameError::BadTransform));
        }
        let skewed = Transform { rotation: [0.0, 0.0, 0.0, 1.1], ..Transform::IDENTITY };
        assert_eq!(t.add("x", root, skewed), Err(FrameError::BadTransform));
    }
}
