//! Three numbers at a time.
pub type V = [f64; 3];

pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
/// `a + b s`
pub fn mad(a: V, b: V, s: f64) -> V {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
pub fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V) -> V {
    mul(a, 1.0 / len(a))
}
/// Two directions that stand upright on `n` and on each other.
pub fn frame(n: V) -> (V, V) {
    let s = if n[2] >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (s + n[2]);
    let b = n[0] * n[1] * a;
    ([1.0 + s * n[0] * n[0] * a, s * b, -s * n[0]], [b, s + n[1] * n[1] * a, -n[1]])
}

/// Where a body is and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: V,
    /// The body's own axes, seen from the room.
    pub axes: [V; 3],
}
impl Default for Pose {
    fn default() -> Self {
        Self { at: [0.0; 3], axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] }
    }
}
impl Pose {
    /// Turned about an axis of the room, by radians.
    pub fn turned(self, axis: V, by: f64) -> Self {
        let (u, (s, c)) = (unit(axis), by.sin_cos());
        let spin = |v: V| add(add(mul(v, c), mul(cross(u, v), s)), mul(u, dot(u, v) * (1.0 - c)));
        Self { at: self.at, axes: self.axes.map(spin) }
    }
    pub fn outer(&self, p: V) -> V {
        add(self.at, self.outer_way(p))
    }
    pub fn outer_way(&self, d: V) -> V {
        add(add(mul(self.axes[0], d[0]), mul(self.axes[1], d[1])), mul(self.axes[2], d[2]))
    }
    pub fn inner(&self, p: V) -> V {
        self.inner_way(sub(p, self.at))
    }
    pub fn inner_way(&self, d: V) -> V {
        self.axes.map(|a| dot(a, d))
    }
}
