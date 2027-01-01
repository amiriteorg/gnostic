//! Stress in clear things, worked out on the card: see [`crate::strain`].
use super::{Atlas, Fetch, Gpu, Heater};
use crate::{
    MOST, World,
    heat::Grid,
    motion::Motion,
    strain::{Balance, Frame, Stiff, Stress, spread},
    vec::*,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Block {
    n: [u32; 4],
    step: [f32; 4],
    stiff: [f32; 4],
    speed: [f32; 4],
    turn: [f32; 4],
    heat_lo: [f32; 4],
    heat_step: [f32; 4],
    heat_n: [u32; 4],
    lo: [f32; 4],
    at: [u32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct All {
    blocks: u32,
    boxes: u32,
    sums: u32,
    p: u32,
    block: [Block; MOST],
}
/// Programs that are the same for every world.
#[derive(Clone)]
pub struct StrainPrograms {
    layouts: [wgpu::BindGroupLayout; 3],
    /// How warm each box is; the stress at the end, and the picture of it.
    warm: wgpu::ComputePipeline,
    tell: wgpu::ComputePipeline,
    show: wgpu::ComputePipeline,
    renew: wgpu::ComputePipeline,
    keep: wgpu::ComputePipeline,
    lead: wgpu::ComputePipeline,
    pull: wgpu::ComputePipeline,
    far: wgpu::ComputePipeline,
    give: wgpu::ComputePipeline,
}
impl StrainPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let stage = wgpu::ShaderStages::COMPUTE;
        let layouts = [gpu.group("urwwwwwww", stage), gpu.group("urwwwww", stage), gpu.group("roow", stage)];
        let shader = gpu.shader("strain", include_str!("strain.wgsl"));
        let one = |name| gpu.program(&layouts[0], &shader, name);
        let other = |name| gpu.program_in(&[&layouts[1], &layouts[2]], &shader, name, &[]);
        Self {
            warm: other("warm"),
            tell: other("tell"),
            show: other("show"),
            renew: one("renew"),
            keep: one("keep"),
            lead: one("lead"),
            pull: one("pulls_back"),
            far: one("far"),
            give: one("give"),
            layouts,
        }
    }
}
/// What lies on the boxes of one body, in its own directions: `pushes` as [`Motion::pushes`] tells them.
fn lies(pushes: &[([usize; 2], V, V)], body: usize, f: &Frame, pose: &Pose, m: &Motion) -> Vec<(usize, V)> {
    // All places where it touches the same other body belong together.
    let mut others: Vec<(usize, Vec<(V, V)>)> = vec![];
    for (pair, at, force) in pushes {
        let Some(side) = pair.iter().position(|i| *i == body) else { continue };
        let one = (pose.inner(*at), mul(pose.inner_way(*force), if side == 0 { 1.0 } else { -1.0 }));
        match others.iter_mut().find(|o| o.0 == pair[1 - side]) {
            Some(o) => o.1.push(one),
            None => others.push((pair[1 - side], vec![one])),
        }
    }
    let mut out: Vec<(usize, V)> = others.iter().flat_map(|o| spread(f, &o.1, 0.0)).collect();
    for p in m.presses().iter().filter(|p| p.body == body) {
        out.extend(spread(f, &[(p.at, pose.inner_way(p.force))], FINGER));
    }
    out
}
/// How far around its middle a press from outside touches, in metres.
pub const FINGER: f64 = 2e-3;
/// Seconds at the screen after which a change of the forces has mostly arrived: a hand does not press in no time either.
const LATE: f64 = 0.06;
/// Steps that are enough from any start, for anything that is not as thin as a hair.
const ENOUGH: u32 = 4000;
/// Share that may be left open at the end.
const OPEN: f32 = 4e-4;

struct Kept {
    body: usize,
    frame: Frame,
    balance: Balance,
    first: usize,
    /// Forces as they are, and as they have arrived so far.
    want: Vec<(usize, V)>,
    now: Vec<[f32; 3]>,
    /// The same as the card gets them: on the faces.
    load: Vec<[f32; 4]>,
    speeds: [V; 2],
    arrived: bool,
    /// MPa that it is pulled by where that is most.
    most: f64,
}
pub struct Strains {
    programs: StrainPrograms,
    kept: Vec<Kept>,
    all: All,
    boxes: usize,
    uniform: wgpu::Buffer,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    moved: wgpu::Buffer,
    load: wgpu::Buffer,
    sums: wgpu::Buffer,
    bound: [wgpu::BindGroup; 2],
    layout: wgpu::BindGroupLayout,
    /// Pulls along the axes and across them, in MPa.
    pub pictures: [Atlas; 2],
    /// Where the eye finds each body in them, and what stress does to light there.
    pub table: wgpu::Buffer,
    fetch: Fetch,
    /// The hardest pulls, and how they come back.
    most: wgpu::Buffer,
    told: Fetch,
    /// What somebody asks for, and the stress there.
    felt: Option<(usize, V)>,
    here: Option<Stress>,
    /// Whether that has to be looked up once more, and whether there is something that has not been told yet.
    stale: bool,
    owes: bool,
    /// Steps since something changed, and what share is still open as far as known.
    steps: u32,
    open: f32,
}
/// Numbers that the eye reads about each body.
const ROWS: usize = 3 + HUES.div_ceil(4);
/// Every ten nanometres from 380 on.
const HUES: usize = 41;

/// The boxes for the stress in one body, or nothing if its walls are too thin for any number of them that makes sense.
pub fn cut(w: &World, body: usize, boxes: usize) -> Option<(Frame, Stiff)> {
    let b = &w.bodies[body];
    let m = b.part.material;
    let s = m.strained().filter(|_| b.part.skin.is_none() && b.blob.is_none())?;
    let [young, poisson] = m.springs(b.kelvin)?;
    let g = Grid::new(b, boxes);
    let [volume, area] = b.part.solid.size();
    let wide = g.step.into_iter().fold(0.0, f64::max);
    (2.0 * volume / area > 1.8 * wide)
        .then(|| (Frame::new(&g), Stiff::new(young, poisson, s.grows, m.density)))
}

impl Strains {
    /// Boxes for all bodies together.
    pub const BOXES: usize = 130_000;
    pub fn new(gpu: &Gpu, programs: &StrainPrograms, w: &World, heater: &Heater, boxes: usize) -> Self {
        use wgpu::BufferUsages as U;
        let can = |b: &crate::world::Body| b.part.material.strained().is_some() && b.part.skin.is_none();
        let many = w.bodies.iter().filter(|b| can(b)).count().max(1);
        let each = (boxes / many).min(70_000);
        let mut all = All { blocks: 0, boxes: 0, sums: 0, p: u32::MAX, block: [Block::default(); MOST] };
        let (mut kept, mut fill, mut size) = (vec![], vec![], [0usize; 3]);
        let mut table = vec![[0f32; 4]; 1 + ROWS * MOST];
        for body in 0..w.bodies.len() {
            let Some((f, stiff)) = cut(w, body, each) else { continue };
            let b = &w.bodies[body];
            let first = fill.len();
            let n = f.n.map(|n| n as u32);
            let s = f.step;
            let f4 = |v: V, w: f64| [v[0] as f32, v[1] as f32, v[2] as f32, w as f32];
            let Some(law) = b.part.material.strained() else { continue };
            let mut block = Block {
                n: [n[0], n[1], n[2], first as u32],
                step: f4(s, f.volume()),
                stiff: f4([1e-6 * stiff.swell, 1e-6 * stiff.shear, stiff.heat], stiff.density),
                speed: [0.0, 0.0, 0.0, law.soft as f32],
                turn: [0.0, 0.0, 0.0, b.kelvin as f32],
                heat_n: [0, 0, 0, u32::MAX],
                lo: f4(f.lo, 0.0),
                at: [size[0] as u32, 0, 0, 0],
                ..Default::default()
            };
            if let Some(h) = &heater.fields[body] {
                let g = &h.grid;
                (block.heat_lo, block.heat_step) = (f4(g.lo, 0.0), f4(g.step, 0.0));
                block.heat_n = [g.n[0] as u32, g.n[1] as u32, g.n[2] as u32, h.first];
            }
            let rows = &mut table[1 + ROWS * body..][..ROWS];
            rows[0] = f4(mul(f.lo, 100.0), size[0] as f64);
            rows[1] = f4(mul(f.step, 100.0), 1.0);
            rows[2] = f4(f.n.map(|n| n as f64), 0.0);
            for i in 0..HUES {
                // Radians between both kinds of light for each MPa along each centimetre.
                let um = 0.38 + 0.01 * i as f64;
                rows[3 + i / 4][i % 4] = (std::f64::consts::TAU * law.turns(um) * 1e10 / um) as f32;
            }
            all.block[kept.len()] = block;
            size = [size[0] + f.n[0], size[1].max(f.n[1]), size[2].max(f.n[2])];
            fill.extend(f.fill.iter().map(|v| *v as f32));
            // Every 64 boxes belong to one body.
            fill.resize(fill.len().next_multiple_of(64), 0.0);
            kept.push(Kept {
                body,
                balance: Balance::new(&f, stiff.density),
                first,
                want: vec![],
                now: vec![[0.0; 3]; f.fill.len()],
                load: vec![[0.0; 4]; f.fill.len()],
                speeds: [[0.0; 3]; 2],
                arrived: true,
                most: 0.0,
                frame: f,
            });
        }
        table[0] = [size[0].max(1) as f32, size[1].max(1) as f32, size[2].max(1) as f32, kept.len() as f32];
        (all.blocks, all.boxes) = (kept.len() as u32, fill.len() as u32);
        all.sums = all.boxes.div_ceil(64);
        let many = fill.len().max(64) as u64;
        let room = |name| gpu.room(name, 16 * many, U::STORAGE | U::COPY_SRC);
        let uniform = gpu.filled("strain", &[all], U::UNIFORM);
        let filled = gpu.filled("fill", &if fill.is_empty() { vec![0f32; 64] } else { fill }, U::STORAGE);
        let (moved, load) = (room("moved"), room("load"));
        let way = room("way");
        let sums = gpu.room("sums", 16 * (2 + many.div_ceil(64)), U::STORAGE | U::COPY_SRC);
        let most = gpu.room("most", 16 * (2 + many.div_ceil(64)), U::STORAGE | U::COPY_SRC);
        let [rest, back, hold] = ["rest", "back", "hold"].map(room);
        let long = [&uniform, &filled, &moved, &way, &load, &rest, &back, &hold, &sums]
            .map(|b| b.as_entire_binding());
        let bound = [gpu.bind(&programs.layouts[0], &long), gpu.bind(&programs.layouts[1], &long[..7])];
        Self {
            layout: programs.layouts[2].clone(),
            programs: programs.clone(),
            boxes: fill_count(&kept),
            kept,
            all,
            pictures: [0, 1].map(|_| Atlas::new(gpu, size)),
            table: gpu.filled("turns", &table, U::STORAGE),
            fetch: Fetch::new(gpu, 32),
            told: Fetch::new(gpu, most.size()),
            most,
            felt: None,
            here: None,
            stale: false,
            owes: false,
            steps: 0,
            open: 1.0,
            uniform,
            moved,
            load,
            sums,
            bound,
        }
    }
    /// Whether there is anything here whose stress can be seen.
    pub fn any(&self) -> bool {
        !self.kept.is_empty()
    }
    /// Whether this body is among them.
    pub fn has(&self, body: usize) -> bool {
        self.kept.iter().any(|k| k.body == body)
    }
    pub fn boxes(&self) -> usize {
        self.boxes
    }
    /// What one step costs, in boxes of heat.
    pub fn toil(&self) -> f64 {
        1.8 * self.all.boxes as f64
    }
    /// Whether it has not come to an end yet.
    pub fn stirs(&self) -> bool {
        self.any() && self.steps < ENOUGH && !(self.open < OPEN && self.steps > 100)
    }
    /// What presses on everything now. `seconds` have gone by at the screen since the last time.
    fn lay(&mut self, gpu: &Gpu, w: &World, m: &Motion, seconds: f64) {
        let pushes = m.pushes();
        let share = 1.0 - (-seconds / LATE).exp();
        for (k, block) in self.kept.iter_mut().zip(&mut self.all.block) {
            let want = lies(&pushes, k.body, &k.frame, &w.bodies[k.body].pose, m);
            let size = |v: &[(usize, V)]| v.iter().map(|f| len(f.1)).sum::<f64>();
            let same = k.want.len() == want.len() && {
                let off: f64 = k.want.iter().zip(&want).map(|(a, b)| len(sub(a.1, b.1))).sum();
                k.want.iter().zip(&want).all(|(a, b)| a.0 == b.0) && off <= 1e-3 * size(&want)
            };
            if same && k.arrived {
                continue;
            }
            if !same {
                k.want = want;
                k.arrived = false;
            }
            let mut goal = vec![[0f32; 3]; k.now.len()];
            for (c, v) in &k.want {
                (0..3).for_each(|a| goal[*c][a] += v[a] as f32);
            }
            let (mut off, mut all) = (0.0, 0.0);
            let mut forces = vec![];
            for (c, (now, goal)) in k.now.iter_mut().zip(&goal).enumerate() {
                if *now == [0.0; 3] && *goal == [0.0; 3] {
                    continue;
                }
                for a in 0..3 {
                    now[a] += share as f32 * (goal[a] - now[a]);
                    off += (goal[a] - now[a]).abs();
                    all += goal[a].abs() + now[a].abs();
                }
                forces.push((c, now.map(f64::from)));
            }
            if off <= 2e-3 * all {
                k.arrived = true;
            }
            k.load.fill([0.0; 4]);
            let s = k.frame.stride();
            for (c, v) in &forces {
                for a in 0..3 {
                    k.load[*c][a] += 0.5 * v[a] as f32;
                    k.load[c + s[a]][a] += 0.5 * v[a] as f32;
                }
            }
            k.speeds = k.balance.speeds(&k.frame, &forces);
            for a in 0..3 {
                (block.speed[a], block.turn[a]) = (k.speeds[0][a] as f32, k.speeds[1][a] as f32);
            }
            gpu.queue.write_buffer(&self.load, 16 * k.first as u64, bytemuck::cast_slice(&k.load));
            self.steps = 0;
        }
    }
    /// MPa that a body is pulled by where that is most, apart from where something touches it.
    pub fn most(&self, body: usize) -> Option<f64> {
        self.kept.iter().find(|k| k.body == body).map(|k| k.most)
    }
    /// Ask for the stress at a place of a body.
    pub fn feel(&mut self, at: Option<(usize, V)>) {
        if at == self.felt {
            return;
        }
        (self.felt, self.here, self.stale) = (at, None, at.is_some());
        self.all.p = at.and_then(|(body, p)| self.near(body, p)).unwrap_or(u32::MAX);
    }
    /// The box that holds a place, or the nearest one beside it that is at least half full.
    fn near(&self, body: usize, p: V) -> Option<u32> {
        let k = self.kept.iter().find(|k| k.body == body)?;
        let f = &k.frame;
        let at = [0, 1, 2].map(|a| {
            (((p[a] - f.lo[a]) / f.step[a]).floor().max(1.0) as usize).min(f.n[a].saturating_sub(2))
        });
        let beside = (0..27).map(|i| [i % 3, i / 3 % 3, i / 9]);
        let boxes = beside.map(|o| f.at([0, 1, 2].map(|a| at[a] + o[a] - 1))).filter(|c| f.fill[*c] >= 0.5);
        let far = |c: usize| len(sub(f.middle(c), p));
        boxes.min_by(|a, b| far(*a).total_cmp(&far(*b))).map(|c| (k.first + c) as u32)
    }
    /// The stress where somebody asked for it, in MPa.
    pub fn here(&self) -> Option<Stress> {
        self.here
    }
    fn hear(&mut self) {
        let Some(t) = self.told.take::<[f32; 4]>() else { return };
        for k in &mut self.kept {
            let groups = &t[k.first / 64..(k.first + k.frame.fill.len()).div_ceil(64)];
            k.most = groups.iter().map(|g| g[0] as f64).fold(0.0, f64::max);
        }
        let [u, v] = [t[self.all.sums as usize], t[self.all.sums as usize + 1]];
        self.here = (self.all.p != u32::MAX && u[3] > 0.0)
            .then(|| [u[0], u[1], u[2], v[0], v[1], v[2]].map(f64::from));
    }
    /// Goes on towards balance by so many steps, and draws what stress there is then. `warm` says whether temperatures
    /// change. Returns what that was worth, in boxes of heat, if there was anything to do.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        gpu: &Gpu,
        e: &mut wgpu::CommandEncoder,
        w: &World,
        m: &Motion,
        heater: &Heater,
        seconds: f64,
        warm: bool,
        steps: u32,
    ) -> Option<f64> {
        if let Some(s) = self.fetch.take::<[f32; 4]>() {
            self.open = (s[0][3] / s[1][0].max(1e-30)).max(0.0).sqrt();
        }
        if !self.any() {
            return None;
        }
        self.hear();
        self.lay(gpu, w, m, seconds);
        if warm {
            self.steps = 0;
        }
        let steps = if self.stirs() { steps } else { 0 };
        if steps == 0 && !self.stale {
            self.owes &= !(self.owes && self.told.send(e, &self.most));
            return None;
        }
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.all));
        let show = gpu.bind(
            &self.layout,
            &[
                heater.state.as_entire_binding(),
                wgpu::BindingResource::TextureView(&self.pictures[0].view),
                wgpu::BindingResource::TextureView(&self.pictures[1].view),
                self.most.as_entire_binding(),
            ],
        );
        let p = &self.programs;
        let groups = self.all.sums;
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_bind_group(0, &self.bound[1], &[]);
        pass.set_bind_group(1, &show, &[]);
        pass.set_pipeline(&p.warm);
        pass.dispatch_workgroups(groups, 1, 1);
        pass.set_bind_group(0, &self.bound[0], &[]);
        let mut go = |p: &wgpu::ComputePipeline, n: u32| {
            pass.set_pipeline(p);
            pass.dispatch_workgroups(n, 1, 1);
        };
        if steps > 0 {
            go(&p.renew, groups);
            go(&p.keep, 1);
        }
        for _ in 0..steps {
            go(&p.lead, groups);
            go(&p.pull, groups);
            go(&p.far, 1);
            go(&p.give, groups);
            go(&p.keep, 1);
        }
        pass.set_bind_group(0, &self.bound[1], &[]);
        pass.set_bind_group(1, &show, &[]);
        for p in [&p.tell, &p.show] {
            pass.set_pipeline(p);
            pass.dispatch_workgroups(groups, 1, 1);
        }
        drop(pass);
        self.steps += steps;
        self.fetch.send(e, &self.sums);
        self.stale = false;
        self.owes = !self.told.send(e, &self.most);
        Some(if steps > 0 { (steps as f64 + 3.0) * self.toil() } else { 0.0 })
    }
    /// After the commands were handed over.
    pub fn ask(&self) {
        self.fetch.ask();
        self.told.ask();
    }
    /// Share of all forces that nothing held when it was last heard of.
    pub fn open(&self) -> f32 {
        self.open
    }
    /// Boxes of a body, and how far matter has moved in each, in micrometres. Waits, so only for programs without a screen.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn moved(&self, gpu: &Gpu, body: usize) -> Result<(&Frame, Vec<[f32; 4]>), String> {
        let k = self.kept.iter().find(|k| k.body == body).ok_or("no stress is worked out there")?;
        let all: Vec<[f32; 4]> = super::wait_for(gpu, &self.moved)?;
        Ok((&k.frame, all[k.first..k.first + k.frame.fill.len()].to_vec()))
    }
    /// What lies on each box of a body in N.
    pub fn forces(&self, body: usize) -> Vec<(usize, V)> {
        self.kept.iter().find(|k| k.body == body).map_or(vec![], |k| k.want.clone())
    }
}
fn fill_count(kept: &[Kept]) -> usize {
    kept.iter().map(|k| k.frame.fill.iter().filter(|f| **f > 0.0).count()).sum()
}
