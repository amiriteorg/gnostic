//! What is left of something that melts away keeps its boxes and its heat: see `thaw.wgsl`.
use super::{Gpu, Heater};
use crate::world::Body;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Row {
    to: u32,
    first: u32,
    count: u32,
    more: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Part {
    from: u32,
    share: f32,
}
/// Which boxes get what: for each the shares of what other boxes hold, in J/kg, and something more.
#[derive(Default)]
pub struct Hands {
    rows: Vec<Row>,
    parts: Vec<Part>,
}
impl Hands {
    pub fn on(&mut self, to: u32, from: impl IntoIterator<Item = (u32, f64)>, more: f64) {
        let first = self.parts.len() as u32;
        self.parts.extend(from.into_iter().map(|(from, share)| Part { from, share: share as f32 }));
        self.rows.push(Row { to, first, count: self.parts.len() as u32 - first, more: more as f32 });
    }
}
/// The same for every world.
#[derive(Clone)]
pub struct ThawPrograms {
    layout: wgpu::BindGroupLayout,
    gather: wgpu::ComputePipeline,
    hand_on: wgpu::ComputePipeline,
}
impl ThawPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("rrww", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("thaw", include_str!("thaw.wgsl"));
        let [gather, hand_on] = ["gather", "hand_on"].map(|n| gpu.program(&layout, &shader, n));
        Self { layout, gather, hand_on }
    }
}
impl Heater {
    /// A body has lost some of its surface as a liquid: as much as the shares `molten` of its boxes say, though not box by
    /// box, because the form that is left is simpler than that. What one box loses more than had melted in it, others give
    /// back. Says how many kilograms are gone. What the body shares with others has to be found again.
    pub fn thaw(&mut self, gpu: &Gpu, p: &ThawPrograms, body: usize, b: &Body, molten: &[f64]) -> f64 {
        const NOTHING: f64 = -1e20;
        let Some([start, latent]) = b.part.material.fusion() else { return 0.0 };
        let f = self.fields[body].as_ref().expect("a body with heat");
        let (grid, to) = f.grid.again(b);
        // What each new box is made of.
        let mut from: Vec<Vec<usize>> = vec![vec![]; grid.boxes.len()];
        for c in (0..to.len()).filter(|c| f.grid.boxes[*c].fill > 0.0) {
            from[to[c]].push(c);
        }
        let mut hands = Hands::default();
        let mut gone = 0.0;
        for (c, all) in from.iter().enumerate() {
            let (was, is) = (f.grid.boxes[c].fill, grid.boxes[c].fill);
            let whole: f64 = all.iter().map(|o| f.grid.boxes[*o].fill).sum();
            gone += whole - is;
            if is > 0.0 {
                let parts = all.iter().map(|o| (f.first + *o as u32, f.grid.boxes[*o].fill / is));
                let less = whole / is - 1.0;
                // How much of it would still be molten.
                let still = all.iter().map(|o| f.grid.boxes[*o].fill * molten[*o]).sum::<f64>() / is - less;
                hands.on(f.first + c as u32, parts, -less * (start + latent) - still * latent);
            } else if was > 0.0 {
                hands.on(f.first + c as u32, [], NOTHING);
            }
        }
        let kilograms = gone * grid.volume() * f.law.density;
        self.recut(gpu, body, grid);
        self.hand(gpu, p, &hands);
        kilograms
    }
    /// Heat changes its boxes at once.
    pub fn hand(&self, gpu: &Gpu, p: &ThawPrograms, hands: &Hands) {
        if hands.rows.is_empty() {
            return;
        }
        use wgpu::BufferUsages as U;
        let n = hands.rows.len() as u32;
        let rows = gpu.filled("rows", &hands.rows, U::STORAGE);
        let parts = gpu.filled("parts", &hands.parts, U::STORAGE);
        let fresh = gpu.room("fresh", 4 * n as u64, U::STORAGE);
        let bound =
            gpu.bind(&p.layout, &[&rows, &parts, self.content(), &fresh].map(|b| b.as_entire_binding()));
        let mut e = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = e.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &bound, &[]);
            for p in [&p.gather, &p.hand_on] {
                pass.set_pipeline(p);
                pass.dispatch_workgroups(n.div_ceil(64), 1, 1);
            }
        }
        gpu.queue.submit([e.finish()]);
    }
}
