//! What a camera sees that averages over many swings while a laser lights the room: holography in which everything that swings
//! covers itself with dark rings, and only what stands still keeps its full light (R. L. Powell and K. A. Stetson,
//! J. Opt. Soc. Am. 55, 1593, 1965, doi 10.1364/JOSA.55.001593).
use super::Gpu;
use crate::{MOST, choir::Swing, vec::*};
use std::collections::HashMap;

/// Nanometres of the laser: green, from neodymium in a crystal, with its frequency doubled.
pub const LASER: f64 = 532.0;
/// Seconds that one picture gathers light.
pub const SHUTTER: f64 = 1.0 / 30.0;
/// Tones that are followed at once.
pub const TONES: usize = 6;
/// Rows before the first tone, and before the first shape.
const HEAD: usize = 4 + 3 * MOST;
const SHAPES: usize = HEAD + 2 * TONES;

/// Where the laser stands for an eye that looks at `aim`: beside the camera and above it, on the same stand. `right` and `up`
/// run across the picture.
pub fn stand(eye: V, aim: V, right: V, up: V) -> V {
    let far = len(sub(aim, eye));
    mad(mad(eye, unit(right), 0.3 * far), unit(up), 0.22 * far)
}
/// What swings, and how.
#[derive(Default)]
pub struct Swings {
    /// See [`crate::chime::Chime::pattern`], by body and tone.
    pub shapes: HashMap<(usize, usize), Vec<[f32; 4]>>,
    pub now: Vec<Swing>,
}
impl Swings {
    /// How far a place of a body goes to each side, in metres; `p` in the body's own directions.
    pub fn far(&self, body: usize, p: V) -> f64 {
        let one = |n: &Swing| {
            let Some(shape) = self.shapes.get(&(body, n.tone)) else { return 0.0 };
            let both = moves(shape, mul(p, 100.0));
            let part = |k: usize| {
                let v = mad(mul(both[0], n.ways[0][k]), both[1], n.ways[1][k]);
                dot(v, v)
            };
            part(0) + part(1)
        };
        self.now.iter().filter(|n| n.body == body).map(one).sum::<f64>().sqrt()
    }
}
/// The same as `moves` in eye.wgsl: how one tone moves a place in centimetres, both halves of it.
fn moves(shape: &[[f32; 4]], p: V) -> [V; 2] {
    let row = |i: usize| shape[i].map(f64::from);
    let (head, place) = (row(0), row(1));
    if head[0] > 0.5 {
        let axis = place[0] as usize;
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        let wide = head[3] as usize;
        let on = |x: f64| x.clamp(0.0, head[3] - 1.001);
        let (x, y) = (on(p[a].hypot(p[b]) * place[2]), on((p[axis] - place[1]) * place[3]));
        let k = 3 + x as usize * wide + y as usize;
        let u: Vec<f64> = (0..3)
            .map(|i| {
                let at = |k: usize| row(k)[i];
                let side = |k: usize| at(k) + (at(k + 1) - at(k)) * y.fract();
                side(k) + (side(k + wide) - side(k)) * x.fract()
            })
            .collect();
        let (sin, cos) = p[b].atan2(p[a]).sin_cos();
        let (s, c) = (head[2] * p[b].atan2(p[a])).sin_cos();
        let way = |out: f64, around: f64, along: f64| {
            let mut v = [0.0; 3];
            (v[a], v[b], v[axis]) = (cos * out - sin * around, sin * out + cos * around, along);
            v
        };
        if head[2] < 0.5 {
            return [way(u[0], u[1], u[2]), [0.0; 3]];
        }
        return [way(u[0] * c, u[1] * s, u[2] * c), way(u[0] * s, -u[1] * c, u[2] * s)];
    }
    let half = row(2);
    let top = head[2] as usize;
    let lines = [0, 1, 2].map(|i| {
        let x = ((p[i] - place[i]) * half[i]).clamp(-1.0, 1.0);
        let mut l = vec![1.0, x];
        for n in 1..top {
            let k = n as f64;
            l.push(((2.0 * k + 1.0) * x * l[n] - k * l[n - 1]) / (k + 1.0));
        }
        l
    });
    let sum = shape[3..].iter().fold([0.0; 3], |sum, t| {
        let o = t[3] as usize;
        let w = lines[0][o & 63] * lines[1][o >> 6 & 63] * lines[2][o >> 12 & 63];
        mad(sum, [f64::from(t[0]), f64::from(t[1]), f64::from(t[2])], w)
    });
    [sum, [0.0; 3]]
}
/// How a body moves as a whole: its middle, how fast that goes, and its angular velocity.
pub type Drift = [V; 3];

pub(super) struct Laser {
    pub room: wgpu::Buffer,
    /// Which shapes lie on the card, and where each begins.
    there: Vec<((usize, usize), usize)>,
}
impl Laser {
    pub fn new(gpu: &Gpu) -> Self {
        Self { room: Self::space(gpu, SHAPES), there: vec![] }
    }
    fn space(gpu: &Gpu, rows: usize) -> wgpu::Buffer {
        gpu.room("laser", 16 * rows as u64, wgpu::BufferUsages::STORAGE)
    }
    /// The bodies are others now.
    pub fn forget(&mut self) {
        self.there.clear();
    }
    /// From the eye at `eye` that looks at `aim`, with `right` and `up` across its view, `wide` as far as the light has to
    /// reach around there. Metres.
    pub fn set(&mut self, gpu: &Gpu, [eye, aim, right, up]: [V; 4], wide: f64, drifts: &[Drift], s: &Swings) {
        let used: Vec<_> =
            s.now.iter().filter(|n| s.shapes.contains_key(&(n.body, n.tone))).take(TONES).collect();
        if !used.iter().all(|n| self.there.iter().any(|t| t.0 == (n.body, n.tone))) {
            let mut rows: Vec<[f32; 4]> = vec![];
            self.there.clear();
            for n in &used {
                self.there.push(((n.body, n.tone), SHAPES + rows.len()));
                rows.extend(&s.shapes[&(n.body, n.tone)]);
            }
            let need = 16 * (SHAPES + rows.len()) as u64;
            if self.room.size() < need {
                self.room = Self::space(gpu, (SHAPES + rows.len()) * 5 / 4);
            }
            gpu.queue.write_buffer(&self.room, 16 * SHAPES as u64, bytemuck::cast_slice(&rows));
        }
        let cm = |v: V, w: f64| [v[0] * 100.0, v[1] * 100.0, v[2] * 100.0, w].map(|x| x as f32);
        let source = stand(eye, aim, right, up);
        let reach = sub(aim, source);
        // Phase for each centimetre by which a way of light grows.
        let phase = 2.0 * std::f64::consts::PI / (LASER * 1e-7);
        let mut head = vec![[0.0f32; 4]; SHAPES];
        head[0] = cm(source, phase);
        let axis = unit(reach);
        head[1] = [axis[0] as f32, axis[1] as f32, axis[2] as f32, (wide / len(reach)) as f32];
        head[2] = [used.len() as f32, HEAD as f32, SHUTTER as f32, (dot(reach, reach) * 1e4) as f32];
        for (rows, [at, speed, spin]) in head[4..HEAD].as_chunks_mut::<3>().0.iter_mut().zip(drifts) {
            rows[0] = cm(*at, 0.0);
            rows[1] = cm(*speed, 0.0);
            rows[2] = [spin[0] as f32, spin[1] as f32, spin[2] as f32, 0.0];
        }
        for (rows, n) in head[HEAD..].as_chunks_mut::<2>().0.iter_mut().zip(&used) {
            let first = self.there.iter().find(|t| t.0 == (n.body, n.tone)).map_or(0, |t| t.1);
            rows[0] = [n.body as f32, first as f32, 0.0, 0.0];
            // Metres for each unit, and centimetres on the card.
            rows[1] = [n.ways[0][0], n.ways[0][1], n.ways[1][0], n.ways[1][1]].map(|x| (100.0 * x) as f32);
        }
        gpu.queue.write_buffer(&self.room, 0, bytemuck::cast_slice(&head));
    }
}
