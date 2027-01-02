//! Slow currents in a liquid whose surface lies still: see `drift.wgsl`.
use super::{Flow, FlowPrograms, Gpu, Pool};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::Liquid;

/// Places in the table of how light a liquid is at which heat.
pub const PLACES: usize = 256;
/// How often the pressure is balanced in one step: two rounds each time.
const ROUNDS: usize = 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    n: [u32; 3],
    count: u32,
    long: f32,
    thick: f32,
    weight: f32,
    scale: f32,
    from: f32,
    per: f32,
    base: u32,
    p0: u32,
}
/// The same for every world.
#[derive(Clone)]
pub struct DriftPrograms {
    layout: wgpu::BindGroupLayout,
    all: [wgpu::ComputePipeline; 6],
}
impl DriftPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("urrwwwwrw", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("drift", include_str!("drift.wgsl"));
        let all = ["sort", "carry", "aim", "turn", "count", "lift"].map(|n| gpu.program(&layout, &shader, n));
        Self { layout, all }
    }
}
/// How light a liquid is and how thick it flows, for heats between two ends.
#[derive(Clone, Debug)]
pub struct Floats {
    /// Heats of fusion above where melting begins, at both ends.
    pub ends: [f64; 2],
    /// kg/m³ and Pa s, evenly spread between them.
    pub rows: Vec<[f64; 2]>,
}
impl Floats {
    pub fn of(ends: [f64; 2], f: impl Fn(f64) -> [f64; 2]) -> Self {
        let at = |i: usize| ends[0] + (ends[1] - ends[0]) * i as f64 / (PLACES - 1) as f64;
        Self { ends, rows: (0..PLACES).map(|i| f(at(i))).collect() }
    }
    fn at(&self, heat: f64) -> [f64; 2] {
        let x = ((heat - self.ends[0]) / (self.ends[1] - self.ends[0])).clamp(0.0, 1.0) * (PLACES - 1) as f64;
        let i = (x as usize).min(PLACES - 2);
        [0, 1].map(|k| self.rows[i][k] + (self.rows[i + 1][k] - self.rows[i][k]) * (x - i as f64))
    }
    /// The largest share by which something in it can be lighter than something else, between two heats.
    fn spread(&self, heats: [f64; 2]) -> f64 {
        const N: usize = 24;
        let all = (0..=N).map(|i| self.at(heats[0] + (heats[1] - heats[0]) * i as f64 / N as f64)[0]);
        let [low, high] = all.fold([f64::MAX, f64::MIN], |e, v| [e[0].min(v), e[1].max(v)]);
        high / low - 1.0
    }
}
pub(super) struct Lid {
    floats: Floats,
    /// What the table is a share of.
    usual: Liquid,
    uniform: [wgpu::Buffer; 2],
    /// For its own steps, and for a push between those of `flow.wgsl`.
    bound: [[wgpu::BindGroup; 2]; 2],
    balance: [wgpu::BindGroup; 2],
    /// Seconds in the last step.
    last: f64,
}
impl Lid {
    /// For steps of `one` second, in cubes per `beat`.
    fn uniform(&self, pool: &Pool, one: f64, beat: f64) -> Uniform {
        let (h, l) = (pool.step, &self.usual);
        Uniform {
            n: pool.n.map(|n| n as u32),
            count: pool.n.iter().product::<usize>() as u32,
            long: (one / beat) as f32,
            thick: (l.viscosity / l.density * one / (h * h)) as f32,
            weight: (pool.gravity * one * beat / h) as f32,
            scale: 1.0,
            from: self.floats.ends[0] as f32,
            per: ((PLACES - 1) as f64 / (self.floats.ends[1] - self.floats.ends[0])) as f32,
            base: u32::from(pool.floor),
            p0: 0,
        }
    }
}
impl Flow {
    /// From now on warmth can set it in motion: see [`Self::drift`].
    pub fn floats(&mut self, gpu: &Gpu, p: &FlowPrograms, floats: Floats) {
        use wgpu::BufferUsages as U;
        let cubes: usize = self.pool.n.iter().product();
        let mean = self.pool.liquid;
        let rows: Vec<[f32; 2]> = floats
            .rows
            .iter()
            .map(|[rho, mu]| [(1.0 - rho / mean.density) as f32, (mu / mean.viscosity) as f32])
            .collect();
        let uniform = [0, 1].map(|_| gpu.room("drift", size_of::<Uniform>() as u64, U::UNIFORM));
        let table = gpu.filled("floats", &rows, U::STORAGE);
        let kinds = gpu.room("kinds", 4 * cubes as u64, U::STORAGE);
        let press = [0, 1].map(|_| gpu.filled("push", &vec![0f32; cubes], U::STORAGE));
        let bound = [0, 1].map(|u| {
            [0, 1].map(|i| {
                let ([phi, went], [_, goes]) = (self.both(i), self.both(1 - i));
                let all = [&uniform[u], phi, went, goes, &self.work, &press[0], &self.note, &table, &kinds];
                gpu.bind(&p.drift.layout, &all.map(|b| b.as_entire_binding()))
            })
        });
        let balance = [0, 1].map(|i| {
            let all = [&self.uniform, &self.work, &press[i], &press[1 - i]];
            gpu.bind(&p.press_layout, &all.map(|b| b.as_entire_binding()))
        });
        self.slow = Some(Lid { floats, usual: mean, uniform, bound, balance, last: 1.0 });
    }
    /// How hard the lightest of it is lifted in the heaviest, in m/s², between these two heats.
    pub fn lifts(&self, heats: [f64; 2]) -> f64 {
        self.slow.as_ref().map_or(0.0, |d| self.pool.gravity * d.floats.spread(heats))
    }
    /// The longest step in which currents can be followed, in seconds, if the liquid is between these two heats and goes at
    /// most this fast now, in m/s.
    pub fn stride(&self, heats: [f64; 2], fast: f64) -> f64 {
        let Some(d) = &self.slow else { return 0.0 };
        let (h, l) = (self.pool.step, &d.usual);
        // By then it may have become this much faster.
        let pulls = self.lifts(heats).max(1e-12);
        let thick = heats.map(|v| d.floats.at(v)[1]).into_iter().fold(0.0, f64::max).max(1e-9);
        let goes = 0.4 * h / fast.max(1e-9);
        goes.min((0.4 * h / pulls).sqrt()).min(0.12 * h * h * l.density / thick)
    }
    /// In the next so many steps of [`Self::run`] what is warmer is to rise.
    pub fn lift(&mut self, gpu: &Gpu, steps: usize) {
        /// So many steps get at once what makes it rise in all of them. Much more would set the surface swinging.
        const ONCE: usize = 8;
        let Some(d) = self.slow.as_ref().filter(|_| steps > 0) else { return };
        self.lifts = steps.div_ceil(ONCE);
        let seconds = steps as f64 / self.lifts as f64 * self.beat;
        let all = d.uniform(&self.pool, seconds, self.beat);
        gpu.queue.write_buffer(&d.uniform[1], 0, bytemuck::bytes_of(&all));
        if let Some(p) = &self.pull {
            p.tell(gpu, 0, &self.pool, seconds, self.beat);
        }
    }
    pub(super) fn rise(&self, p: &FlowPrograms, pass: &mut wgpu::ComputePass, turn: usize) {
        let Some(d) = &self.slow else { return };
        let [x, y, z] = self.pool.n.map(|n| (n as u32).div_ceil(4));
        // The second writes where the first has read.
        for (k, i) in [(0, turn), (5, 1 - turn)] {
            pass.set_pipeline(&p.drift.all[k]);
            pass.set_bind_group(0, &d.bound[1][i], &[]);
            pass.dispatch_workgroups(x, y, z);
        }
        if let Some(p) = &self.pull {
            p.run(pass, 0, turn);
        }
    }
    /// Go on for so many seconds in `steps` steps, an even number, while the surface lies still.
    pub fn drift(
        &mut self,
        gpu: &Gpu,
        p: &FlowPrograms,
        encoder: &mut wgpu::CommandEncoder,
        seconds: f64,
        steps: usize,
    ) {
        assert!(steps.is_multiple_of(2), "the surface is kept in two places by turns");
        // The card has not heard yet of steps that became longer or shorter since the last.
        let (pool, beat, turn) = (self.pool, self.beat / self.longer, self.turn);
        let Some(d) = self.slow.as_mut().filter(|_| steps > 0) else { return };
        let one = seconds / steps as f64;
        // See [`super::Pace`].
        let scale = (one / d.last).min(2.0) as f32;
        let all = Uniform { scale, ..d.uniform(&pool, one, beat) };
        d.last = one;
        if let Some(p) = &self.pull {
            p.tell(gpu, 1, &pool, one, beat);
        }
        gpu.queue.write_buffer(&d.uniform[0], 0, bytemuck::bytes_of(&all));
        let n = pool.n.map(|n| n as u32);
        let cubes = n.map(|n| n.div_ceil(4));
        let blocks = [n[0].div_ceil(8), n[1].div_ceil(8), n[2].div_ceil(4)];
        let between = [(n[0] + 4).div_ceil(8), (n[1] + 4).div_ceil(8), (n[2] + 2).div_ceil(4)];
        let [sort, carry, aim, off, count, _] = &p.drift.all;
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let run = |pass: &mut wgpu::ComputePass,
                   p: &wgpu::ComputePipeline,
                   g: &wgpu::BindGroup,
                   [x, y, z]: [u32; 3]| {
            pass.set_pipeline(p);
            pass.set_bind_group(0, g, &[]);
            pass.dispatch_workgroups(x, y, z);
        };
        run(&mut pass, sort, &d.bound[0][turn], cubes);
        for i in 0..steps {
            let now = (turn + i) % 2;
            let all = &d.bound[0][now];
            run(&mut pass, carry, all, cubes);
            if let Some(p) = &self.pull {
                p.run(&mut pass, 1, 1 - now);
            }
            run(&mut pass, aim, all, cubes);
            for _ in 0..ROUNDS {
                run(&mut pass, &p.press[0], &d.balance[0], blocks);
                run(&mut pass, &p.press[1], &d.balance[1], between);
            }
            run(&mut pass, off, all, cubes);
            run(&mut pass, count, all, [1; 3]);
        }
    }
}
