//! Things that move about in a melt: see `wade.wgsl`.
use super::{Flow, Gpu};
use crate::{
    blob::thicker,
    shape::{Side, Solid},
    vec::*,
};
use bytemuck::{Pod, Zeroable};

/// Steps of the flow in one go, at most.
pub const STEPS: usize = 512;
const STRIDE: usize = 256;

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct SideData {
    a: [f32; 3],
    c: f32,
    m: [f32; 3],
    kind: u32,
    b: [f32; 3],
    p0: f32,
    tip: [f32; 3],
    p1: f32,
    way: [f32; 3],
    p2: f32,
}
/// The same for every world.
#[derive(Clone)]
pub struct WadePrograms {
    layout: wgpu::BindGroupLayout,
    wade: wgpu::ComputePipeline,
    steps: wgpu::Buffer,
}
impl WadePrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("udrrrwwww", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("wade", include_str!("wade.wgsl"));
        let mut steps = vec![0u32; STEPS * STRIDE / 4];
        steps.iter_mut().step_by(STRIDE / 4).enumerate().for_each(|(i, s)| *s = i as u32);
        Self {
            wade: gpu.program(&layout, &shader, "wade"),
            layout,
            steps: gpu.filled("steps", &steps, wgpu::BufferUsages::UNIFORM),
        }
    }
}
/// Where a body is after one step of the flow, and where it was before.
pub type Stride = [Pose; 2];

/// As many sides as one body may have: see `Eye`.
const SIDES: usize = 32;

/// First side, those that hold it in, and all of them; how far it reaches from its origin, and how much thicker it is.
type Shape = ([usize; 3], f64, f64);
pub struct Wade {
    forms: Vec<Shape>,
    lo: V,
    step: f64,
    hulls: wgpu::Buffer,
    path: wgpu::Buffer,
    bound: [wgpu::BindGroup; 2],
    /// Whether anything went anywhere when it was last heard of.
    moved: bool,
}
impl Wade {
    /// For these bodies in a flow whose grid begins at `lo`; `still` says how deep each cube lies in what never moves.
    pub fn new(gpu: &Gpu, p: &WadePrograms, flow: &Flow, solids: &[&Solid], lo: V, still: &[f32]) -> Self {
        let h = flow.pool.step;
        let (forms, sides) = shapes(&solids.iter().map(|s| Some(*s)).collect::<Vec<_>>(), h);
        use wgpu::BufferUsages as U;
        let still = gpu.filled("still", still, U::STORAGE);
        // Ice may get more sides while it melts away.
        let hulls = gpu.room(
            "hulls",
            ((SIDES * solids.len()).max(sides.len()) * size_of::<SideData>()) as u64,
            U::STORAGE,
        );
        gpu.queue.write_buffer(&hulls, 0, bytemuck::cast_slice(&sides));
        let path = gpu.room("path", ((1 + 6 * solids.len()) * STEPS * 16) as u64, U::STORAGE);
        let bound = [0, 1].map(|i| {
            let [_, speed] = flow.both(i);
            let step = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &p.steps,
                offset: 0,
                size: wgpu::BufferSize::new(16),
            });
            let all = [&flow.uniform, &still, &hulls, &path, speed, &flow.work, &flow.press, &flow.note]
                .map(|b| b.as_entire_binding());
            let mut all = all.to_vec();
            all.insert(1, step);
            gpu.bind(&p.layout, &all)
        });
        Self { forms, lo, step: h, hulls, path, bound, moved: true }
    }
    /// The same bodies have other forms now; nothing is left of some.
    pub fn reform(&mut self, gpu: &Gpu, solids: &[Option<&Solid>]) {
        let (forms, sides) = shapes(solids, self.step);
        debug_assert!(size_of_val(&sides[..]) as u64 <= self.hulls.size());
        gpu.queue.write_buffer(&self.hulls, 0, bytemuck::cast_slice(&sides));
        (self.forms, self.moved) = (forms, true);
    }
    /// How far each body reaches from its origin, in metres.
    pub fn reach(&self) -> Vec<f64> {
        self.forms.iter().map(|f| f.1 * self.step).collect()
    }
    /// How everything goes on in the coming steps: for each of them, where every body is then and was before. `longer` is by
    /// how much a step is longer now than it was. Says whether the flow has to hear of it.
    pub fn tell(&mut self, gpu: &Gpu, strides: &[Vec<Stride>], longer: f64) -> bool {
        assert!(strides.len() <= STEPS);
        let mut path: Vec<[f32; 4]> = vec![];
        let mut moves = false;
        for (i, all) in strides.iter().enumerate() {
            path.push([if i == 0 { longer as f32 } else { 1.0 }, all.len() as f32, 0.0, 0.0]);
            for ([was, now], ([first, keep, sides], reach, thick)) in all.iter().zip(&self.forms) {
                let at = mul(sub(now.at, self.lo), 1.0 / self.step);
                let goes = mul(sub(now.at, was.at), 1.0 / self.step);
                // What turned one into the other.
                let turns = (0..3).fold([0.0; 3], |w, k| mad(w, cross(was.axes[k], now.axes[k]), 0.5));
                moves |= len(goes) + len(turns) * reach > 1e-7;
                let four = |v: V, w: f64| [v[0] as f32, v[1] as f32, v[2] as f32, w as f32];
                (0..3).for_each(|k| path.push(four(now.axes[k], at[k])));
                path.push(four(goes, *first as f64));
                path.push(four(turns, *reach));
                path.push([*keep as f32, *sides as f32, *thick as f32, 0.0]);
            }
        }
        let tells = moves || self.moved || longer != 1.0;
        self.moved = moves;
        if tells {
            gpu.queue.write_buffer(&self.path, 0, bytemuck::cast_slice(&path));
        }
        tells
    }
    pub(super) fn run(
        &self,
        p: &WadePrograms,
        pass: &mut wgpu::ComputePass,
        turn: usize,
        step: usize,
        [x, y, z]: [u32; 3],
    ) {
        pass.set_pipeline(&p.wade);
        pass.set_bind_group(0, &self.bound[turn], &[(step * STRIDE) as u32]);
        pass.dispatch_workgroups(x, y, z);
    }
}
fn shapes(solids: &[Option<&Solid>], h: f64) -> (Vec<Shape>, Vec<SideData>) {
    let mut sides = vec![];
    let forms = solids
        .iter()
        .map(|s| {
            let first = sides.len();
            // No place is closer to nothing than this.
            let Some(s) = s else { return ([first, 0, 0], -5.0, 0.0) };
            sides.extend(s.keep.iter().map(|q| side(q, 0, h)));
            for c in &s.cut {
                sides.extend(c.iter().enumerate().map(|(i, q)| side(q, 2 * u32::from(i + 1 == c.len()), h)));
            }
            let reach = [0, 1, 2].map(|k| s.lo[k].abs().max(s.hi[k].abs()));
            ([first, s.keep.len(), sides.len() - first], len(reach) / h, thicker(s, h) / h)
        })
        .collect();
    (forms, sides)
}
/// The polynomial in cubes instead of metres.
fn side(s: &Side, kind: u32, h: f64) -> SideData {
    let (tip, way) = s.tip.unwrap_or_default();
    let f = |v: V| v.map(|v| v as f32);
    SideData {
        a: [s.a[0], s.a[1], s.a[2]].map(|v| (v * h) as f32),
        m: [s.a[3], s.a[4], s.a[5]].map(|v| (v * h) as f32),
        b: f(s.b),
        c: (s.c / h) as f32,
        kind: kind | if s.tip.is_some() { 4 } else { 0 },
        tip: f(mul(tip, 1.0 / h)),
        way: f(way),
        ..Default::default()
    }
}
