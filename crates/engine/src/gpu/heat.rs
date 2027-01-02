//! The heat of all bodies, on the card.
use super::{Atlas, Gpu};
use crate::{
    World,
    heat::{CONTENTS, Grid, Law, SOURCES, STEPS, SURFACES, Torch, parts, simple_step, stages},
    share::{Shared, conductance},
    vec::*,
    world::{Body, Drive},
};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::Material;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Stage {
    mu: f32,
    nu: f32,
    f: f32,
    f0: f32,
    first: u32,
    count: u32,
    turn: u32,
    start: u32,
    stride: [u32; 3],
    law: u32,
    least: f32,
    most: f32,
    density: f32,
    pad: f32,
    drive: [f32; 4],
    spot: [f32; 4],
    step: [f32; 3],
    shine: f32,
    fades: f32,
    heads: u32,
    shares: u32,
    /// Seconds that its oxide grows, only in the last part of a step.
    grow: f32,
    /// Kelvin where the oxide comes off, and nanometres that air makes of a bare surface at once; none for what gets no oxide.
    melts: f32,
    first_film: f32,
    /// J/kg where melting begins, and one over the heat of fusion, for what melts and gets no oxide.
    begins: f32,
    fuses: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Cell {
    side: [f32; 4],
    up: [f32; 2],
    bare: f32,
    driven: f32,
}
/// Where one body's boxes are.
pub struct Field {
    pub grid: Grid,
    pub first: u32,
    /// Longest step of a simple scheme, in seconds.
    pub simple: f64,
    /// What it loses and gains at every temperature.
    pub law: Law,
    pub material: &'static Material,
    /// Where the card keeps the law.
    pub(super) tables: u32,
    base: Stage,
}
/// Bodies that share heat have to go through every part of a step together.
struct Group {
    members: Vec<usize>,
    /// Longest step of a simple scheme for all of them.
    simple: f64,
}
pub struct Heater {
    /// In the order of the bodies; none for those whose heat was never measured. Last the bench, unless there is none.
    pub fields: Vec<Option<Field>>,
    pub bench: bool,
    groups: Vec<Group>,
    /// Boxes that shared heat until now.
    shares: Vec<u32>,
    content: wgpu::Buffer,
    /// Of every box kelvin and conduction, then nanometres of oxide on it and those that are about to come; zero where there
    /// is nothing.
    pub state: wgpu::Buffer,
    /// What each box gets from other bodies: J/kg/s by touch and by radiation, then W/m² that arrive and that stay.
    pub extra: wgpu::Buffer,
    ties: wgpu::Buffer,
    pub(super) laws: wgpu::Buffer,
    /// Everything that the programs need besides the ties.
    rest: [wgpu::Buffer; 5],
    stages: wgpu::Buffer,
    bound: wgpu::BindGroup,
    programs: HeatPrograms,
    /// Places for boxes so far, also of bodies that have others by now.
    places: u32,
    /// The form of all that has begun to melt.
    pub atlas: Atlas,
    /// One over the kilograms of every box. For a melt, whose cubes the card fills by itself, one over the metres from cube to
    /// cube, and less than none. And how often that has changed.
    pub(super) light: Vec<f32>,
    pub(super) cut: u32,
}
/// The same for every world.
#[derive(Clone)]
pub struct HeatPrograms {
    layout: wgpu::BindGroupLayout,
    tell: wgpu::ComputePipeline,
    share: wgpu::ComputePipeline,
    flow: wgpu::ComputePipeline,
    settle: wgpu::ComputePipeline,
}
impl HeatPrograms {
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("dwwwwrrwr", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("heat", concat!(include_str!("law.wgsl"), include_str!("heat.wgsl")));
        let [tell, share, flow, settle] =
            ["tell", "share", "flow", "settle"].map(|n| gpu.program(&layout, &shader, n));
        Self { layout, tell, share, flow, settle }
    }
}
/// Bytes between two uniforms.
const APART: u64 = 256;
/// Stages of all bodies together in one step.
const ROOM: u64 = 4096;
const NOTHING: f32 = -1e20;

impl Heater {
    pub fn new(gpu: &Gpu, w: &World, boxes: usize) -> Self {
        Self::with(gpu, &HeatPrograms::new(gpu), w, &vec![boxes; w.bodies.len()])
    }
    /// With about this many boxes for each body.
    pub fn with(gpu: &Gpu, programs: &HeatPrograms, w: &World, boxes: &[usize]) -> Self {
        let (mut cells, mut content, mut laws, mut state) = (vec![], vec![], vec![], vec![]);
        let mut light = vec![];
        let bench = !w.bare;
        let list = w.bodies.iter().map(Some).chain(bench.then_some(None));
        let mut grids = Grid::all(&w.bodies, boxes).into_iter();
        let fields: Vec<Option<Field>> = list
            .map(|b| {
                let m = b.map_or(Material::stone(), |b| b.part.material);
                let grid = grids.next();
                if !m.conducts() {
                    return None;
                }
                let (grid, law) = match b {
                    Some(b) => (grid.expect("one for each"), Law::new(b, w)),
                    None => (slab(w), Law::stone(w)),
                };
                let kelvin = b.map_or(w.room, |b| b.kelvin);
                let drives: &[Drive] = b.map_or(&[], |b| &b.drives);
                let first = cells.len() as u32;
                let stride = [1, grid.n[0], grid.n[0] * grid.n[1]];
                let start = m.enthalpy(kelvin).unwrap_or(0.0) as f32;
                let film = b.map_or(0.0, |b| b.part.film()) as f32;
                let mut total = [0.0; 2];
                for x in &grid.boxes {
                    state.push([0.0, 0.0, if x.fill > 0.0 { film } else { 0.0 }, 0.0]);
                    content.push(if x.fill > 0.0 { start } else { NOTHING });
                    if x.fill > 0.0 && x.drive > 0 {
                        total[x.drive as usize - 1] += x.driven;
                    }
                }
                cells.extend(open(&grid, m.density));
                light.extend(one_over(&grid, m.density));
                let mut drive = [0.0f32; 4];
                for (i, d) in drives.iter().take(2).enumerate() {
                    let (a, c) = match *d {
                        Drive::Hold { end, kelvin } => {
                            let k = 2.0 / grid.step[end.axis];
                            (k * m.conduction(kelvin).unwrap_or(0.0), k)
                        }
                        Drive::Feed { watts, .. } => (watts / total[i], 0.0),
                    };
                    (drive[2 * i], drive[2 * i + 1]) = (a as f32, c as f32);
                }
                let base = Stage {
                    first,
                    count: grid.boxes.len() as u32,
                    stride: stride.map(|s| s as u32),
                    law: laws.len() as u32,
                    least: law.least as f32,
                    most: law.most as f32,
                    density: law.density as f32,
                    drive,
                    step: grid.step.map(|v| (100.0 * v) as f32),
                    melts: m.melts().unwrap_or(f64::MAX) as f32,
                    first_film: b
                        .and_then(|b| b.part.grows())
                        .filter(|_| w.air)
                        .map_or(0.0, |o| o.first as f32),
                    begins: m.fusion().map_or(0.0, |f| f[0] as f32),
                    fuses: m.fusion().map_or(0.0, |f| (1.0 / f[1]) as f32),
                    ..Zeroable::zeroed()
                };
                debug_assert!(law.kelvin.len() == CONTENTS && law.flow.len() == STEPS);
                debug_assert!(law.take.len() == SURFACES * SOURCES);
                let tables = laws.len() as u32;
                for t in [&law.kelvin, &law.flow, &law.loss, &law.gain, &law.air, &law.glow, &law.take] {
                    laws.extend(t.iter().map(|v| *v as f32));
                }
                if let Some(f) = &law.film {
                    for t in [&f.wait, &f.power].into_iter().chain(&f.more).chain(&f.take) {
                        laws.extend(t.iter().map(|v| *v as f32));
                    }
                }
                Some(Field { simple: simple_step(&grid, m), grid, first, law, material: m, tables, base })
            })
            .collect();
        use wgpu::BufferUsages as U;
        let n = cells.len() as u64;
        let content = gpu.filled("content", &content, U::STORAGE | U::COPY_SRC);
        let state = gpu.filled("state", &state, U::STORAGE | U::COPY_SRC);
        let change = gpu.room("change", 8 * n, U::STORAGE | U::COPY_SRC);
        let began = gpu.room("began", 16 * n, U::STORAGE | U::COPY_SRC);
        let cells = gpu.filled("cells", &cells, U::STORAGE | U::COPY_SRC);
        let laws = gpu.filled("laws", &laws, U::STORAGE);
        let stages = gpu.room("stages", APART * ROOM, U::UNIFORM);
        let extra = gpu.room("extra", 16 * n, U::STORAGE | U::COPY_SRC);
        let ties = gpu.room("ties", 64, U::STORAGE);
        let rest = [change, began, cells, stages.clone(), content.clone()];
        let bound = bind(gpu, programs, &rest, &state, &laws, &extra, &ties);
        let groups = (0..fields.len())
            .filter_map(|i| fields[i].as_ref().map(|f| Group { members: vec![i], simple: f.simple }))
            .collect();
        let me = Self {
            fields,
            bench,
            groups,
            shares: vec![],
            content,
            state,
            extra,
            ties,
            laws,
            rest,
            stages,
            bound,
            programs: programs.clone(),
            places: n as u32,
            atlas: Atlas::new(gpu, [1; 3]),
            light,
            cut: 0,
        };
        // Temperatures before the first step.
        let mut e = gpu.device.create_command_encoder(&Default::default());
        me.run(gpu, &mut e, 0.0);
        gpu.queue.submit([e.finish()]);
        me
    }
    /// Which body has this box.
    pub fn whose(&self, c: u32) -> Option<usize> {
        self.fields
            .iter()
            .position(|f| f.as_ref().is_some_and(|f| (f.first..f.first + f.base.count).contains(&c)))
    }
    /// What every box holds, and what it is open to.
    pub(super) fn contents(&self) -> [&wgpu::Buffer; 2] {
        [&self.content, &self.rest[2]]
    }
    /// What the air brings to every box in the second of its numbers, and the sun in the third: J/kg/s.
    pub(super) fn aired(&self) -> &wgpu::Buffer {
        &self.rest[1]
    }
    /// No air brings anything any more.
    pub(crate) fn calm(&self, gpu: &Gpu) {
        let mut e = gpu.device.create_command_encoder(&Default::default());
        e.clear_buffer(self.aired(), 0, None);
        gpu.queue.submit([e.finish()]);
    }
    /// A body gets new boxes, which the card fills by itself, and this much heat from below. Says which is the first. What it
    /// shared with others has to be found again.
    pub(super) fn melt(&mut self, gpu: &Gpu, body: usize, grid: Grid, watts: f64) -> u32 {
        let (first, more) = (self.places, grid.boxes.len() as u32);
        self.places += more;
        let n = self.places as u64;
        use wgpu::BufferUsages as U;
        let mut e = gpu.device.create_command_encoder(&Default::default());
        let mut longer = |old: &wgpu::Buffer, label: &str, each: u64| {
            let new = gpu.room(label, each * n, U::STORAGE | U::COPY_SRC);
            e.copy_buffer_to_buffer(old, 0, &new, 0, Some(each * first as u64));
            new
        };
        let [change, began, cells, stages, content] = &self.rest;
        let rest = [
            longer(change, "change", 8),
            longer(began, "began", 16),
            longer(cells, "cells", size_of::<Cell>() as u64),
            stages.clone(),
            longer(content, "content", 4),
        ];
        (self.state, self.extra) = (longer(&self.state, "state", 16), longer(&self.extra, "extra", 16));
        gpu.queue.submit([e.finish()]);
        (self.content, self.rest) = (rest[4].clone(), rest);
        self.bound = bind(gpu, &self.programs, &self.rest, &self.state, &self.laws, &self.extra, &self.ties);
        let f = self.fields[body].as_mut().expect("a body with boxes");
        let stride = [1, grid.n[0], grid.n[0] * grid.n[1]];
        f.base = Stage {
            first,
            count: more,
            stride: stride.map(|s| s as u32),
            // Shared out over the foot by the card.
            drive: [watts as f32, 0.0, 0.0, 0.0],
            step: grid.step.map(|v| (100.0 * v) as f32),
            heads: 0,
            shares: 0,
            shine: 0.0,
            ..f.base
        };
        f.first = first;
        self.light.extend(std::iter::repeat_n((-1.0 / grid.step[0]) as f32, more as usize));
        self.cut += 1;
        // The melt is a little lighter, and how many cubes there are changes by some.
        f.simple = 0.8 * simple_step(&grid, f.material);
        f.grid = grid;
        self.regroup();
        first
    }
    /// How long a step may be for bodies that hang together. What they share is only known after [`Self::tie`].
    fn regroup(&mut self) {
        for g in &mut self.groups {
            g.simple = f64::MAX;
            for i in &g.members {
                g.simple = g.simple.min(self.fields[*i].as_ref().map_or(f64::MAX, |f| f.simple));
            }
        }
    }
    /// The same boxes of a body, cut another way.
    pub(super) fn recut(&mut self, gpu: &Gpu, body: usize, grid: Grid) {
        let f = self.fields[body].as_mut().expect("a body with boxes");
        let cells = open(&grid, f.law.density);
        gpu.queue.write_buffer(
            &self.rest[2],
            f.first as u64 * size_of::<Cell>() as u64,
            bytemuck::cast_slice(&cells),
        );
        let (from, light) = (f.first as usize, one_over(&grid, f.law.density));
        self.light[from..from + light.len()].copy_from_slice(&light);
        self.cut += 1;
        f.simple = simple_step(&grid, f.material);
        f.grid = grid;
        self.regroup();
    }
    /// There is nothing left of a body.
    pub fn forget(&mut self, body: usize) {
        self.fields[body] = None;
    }
    /// Which boxes share heat from now on, and how well.
    pub fn tie(&mut self, gpu: &Gpu, shared: &Shared, room: f64) {
        #[derive(Clone, Copy, Default)]
        struct Head {
            cell: u32,
            /// Number of the body, and of its first tie.
            body: usize,
            first: usize,
            ties: usize,
            air: f64,
            all: f64,
            quick: f64,
        }
        // As warm air and most metals conduct; only the length of a safe step depends on this.
        let warm = room.max(900.0);
        let holds = self.fields.iter().flatten().map(|f| f.first + f.base.count).max().unwrap_or(0);
        let about = |f: &Field| {
            let most = f.law.conducts(room).max(f.law.conducts(warm));
            (most, f.material.heat_capacity(room).unwrap_or(1e3))
        };
        let about: Vec<(f64, f64)> =
            self.fields.iter().map(|f| f.as_ref().map_or((0.0, 1.0), about)).collect();
        // Every box that shares something, in order. Those that no longer do have to be told so once.
        const NONE: u32 = u32::MAX;
        let mut at = vec![NONE; holds as usize];
        for c in self.shares.iter().filter(|c| self.whose(**c).is_some()) {
            at[*c as usize] = 0;
        }
        shared.ties.iter().flat_map(|t| t.boxes).for_each(|c| at[c as usize] = 0);
        shared.covers.iter().for_each(|c| at[c.cell as usize] = 0);
        let mut heads: Vec<Head> = vec![];
        for (i, f) in self.fields.iter().enumerate().filter_map(|(i, f)| Some((i, f.as_ref()?))) {
            for c in (f.first..f.first + f.base.count).filter(|c| at[*c as usize] != NONE) {
                heads.push(Head { cell: c, body: i, ..Default::default() });
            }
        }
        heads.sort_by_key(|h| h.cell);
        heads.iter().enumerate().for_each(|(n, h)| at[h.cell as usize] = n as u32);
        let at = |c: u32| at[c as usize] as usize;
        shared.ties.iter().flat_map(|t| t.boxes).for_each(|c| heads[at(c)].ties += 1);
        let mut first = 2 * heads.len();
        for h in &mut heads {
            h.first = first;
            first += 2 * std::mem::take(&mut h.ties);
        }
        let field = |h: &Head| self.fields[h.body].as_ref().expect("a body with boxes");
        let kg = |h: &Head| {
            let f = field(h);
            f.law.density * f.grid.volume() * f.grid.boxes[(h.cell - f.first) as usize].fill
        };
        let mut rows: Vec<[u32; 4]> = vec![[0; 4]; first];
        let mut links: Vec<[usize; 2]> = vec![];
        let bits = |v: f64| (v as f32).to_bits();
        for t in &shared.ties {
            let at = t.boxes.map(at);
            let bodies = at.map(|n| heads[n].body);
            let most = bodies.map(|i| about[i].0);
            let mut g = conductance(t, [warm; 2], most);
            for i in (0..2).filter(|i| t.films[*i] > 0.0) {
                let mut k = [t.melts[i] + 1.0; 2];
                k[i] = t.melts[i];
                g = g.max(conductance(t, k, most));
            }
            if !links.contains(&bodies) {
                links.push(bodies);
            }
            for (i, j) in [(0, 1), (1, 0)] {
                // Which of the two wets, this one, the other or both, in thousands; and from how many kelvin on.
                let [own, other] = [t.melts[i], t.melts[j]].map(|v| f64::from(u8::from(v > 0.0)));
                let wet = bits(1000.0 * (own + 2.0 * other) + t.melts[i].max(t.melts[j]));
                // The film under this one or the other takes the place of what is pressed together, with a sign.
                let film = t.films[i].max(t.films[j]);
                let whose = u32::from(t.films[i] > 0.0) << 30 | u32::from(t.films[j] > 0.0) << 31;
                let pressed = if film > 0.0 { -film } else { t.pressed };
                let tables = field(&heads[at[j]]).tables;
                // What flows may have left the box since this tie was found; the card leaves those out.
                let holds = kg(&heads[at[i]]) * about[bodies[i]].1;
                let head = &mut heads[at[i]];
                if holds > 0.0 {
                    head.quick += g / holds;
                }
                let n = head.first + 2 * head.ties;
                head.ties += 1;
                rows[n] = [t.boxes[j], tables | whose, bits(t.area), bits(t.thin)];
                rows[n + 1] = [bits(pressed), bits(t.way[i]), bits(t.way[j]), wet];
            }
        }
        for c in &shared.covers {
            let n = at(c.cell);
            let f = field(&heads[n]);
            let bare = f.grid.boxes[(c.cell - f.first) as usize].bare;
            let head = &mut heads[n];
            // Several bodies may cover the same box, but no more than all of it.
            head.all = (head.all + c.all).min(bare);
            head.air = (head.air + c.air).min(bare - head.all);
        }
        let mut quick = vec![0.0f64; self.fields.len()];
        let mut spans = vec![[0u32; 2]; self.fields.len()];
        for (n, h) in heads.iter().enumerate() {
            if spans[h.body][1] == 0 {
                spans[h.body][0] = 2 * n as u32;
            }
            spans[h.body][1] += 1;
            quick[h.body] = quick[h.body].max(h.quick);
            rows[2 * n] = [h.cell, h.first as u32, h.ties as u32, 0];
            rows[2 * n + 1] = [bits(kg(h)), bits(h.air), bits(h.all), 0];
        }
        self.shares =
            shared.ties.iter().flat_map(|t| t.boxes).chain(shared.covers.iter().map(|c| c.cell)).collect();
        self.shares.sort_unstable();
        self.shares.dedup();
        for (f, s) in self.fields.iter_mut().zip(&spans) {
            if let Some(f) = f {
                [f.base.heads, f.base.shares] = *s;
            }
        }
        // Who hangs together, directly or through others.
        let mut group: Vec<usize> = (0..self.fields.len()).collect();
        for [a, b] in links {
            let (a, b) = (group[a], group[b]);
            group.iter_mut().filter(|g| **g == b).for_each(|g| *g = a);
        }
        self.groups.clear();
        for g in 0..self.fields.len() {
            let members: Vec<usize> =
                (0..self.fields.len()).filter(|i| group[*i] == g && self.fields[*i].is_some()).collect();
            if members.is_empty() {
                continue;
            }
            let rate = |i: &usize| 1.0 / self.fields[*i].as_ref().expect("checked above").simple + quick[*i];
            let simple = 1.0 / members.iter().map(rate).fold(0.0, f64::max);
            self.groups.push(Group { members, simple });
        }
        let bytes = size_of_val(&rows[..]) as u64;
        if bytes > self.ties.size() {
            self.ties = gpu.room("ties", bytes * 3 / 2, wgpu::BufferUsages::STORAGE);
            self.bound =
                bind(gpu, &self.programs, &self.rest, &self.state, &self.laws, &self.extra, &self.ties);
        }
        if bytes > 0 {
            gpu.queue.write_buffer(&self.ties, 0, bytemuck::cast_slice(&rows));
        }
    }
    /// Kelvin of the bench at a place in the room.
    pub fn stone(&self, state: &[[f32; 4]], p: V) -> Option<f64> {
        let f = self.fields.last().filter(|_| self.bench)?.as_ref()?;
        let g = &f.grid;
        let x = [0, 1].map(|k| (p[k] - g.lo[k]) / g.step[k]);
        if (0..2).any(|k| x[k] < 0.0 || x[k] >= g.n[k] as f64) {
            return None;
        }
        state.get(f.first as usize + g.at([x[0] as usize, x[1] as usize, 0])).map(|t| t[0] as f64)
    }
    /// Heat on one spot from now on, or no more.
    pub fn point(&mut self, t: Option<Torch>) {
        for (i, f) in self.fields.iter_mut().enumerate() {
            let Some(f) = f else { continue };
            f.base.shine = 0.0;
            if let Some(t) = t.filter(|t| t.body == i) {
                let at = mul(sub(t.at, f.grid.lo), 100.0);
                f.base.spot = [at[0] as f32, at[1] as f32, at[2] as f32, (1e-4 / (t.wide * t.wide)) as f32];
                f.base.fades = t.fades() as f32;
                f.base.shine = f.grid.brightest(&t) as f32;
            }
        }
    }
    /// Boxes of all bodies together.
    pub fn boxes(&self) -> usize {
        self.fields.iter().flatten().map(|f| f.grid.boxes.len()).sum()
    }
    /// Kelvin at a place in a body's own directions and nanometres of oxide there, from numbers read back from
    /// [`Self::state`].
    pub fn read(&self, state: &[[f32; 4]], body: usize, p: V) -> Option<[f64; 2]> {
        let f = self.fields[body].as_ref()?;
        let g = &f.grid;
        let last = g.n.map(|n| n as f64 - 1.0);
        let x = [0, 1, 2].map(|k| ((p[k] - g.lo[k]) / g.step[k] - 0.5).clamp(0.0, last[k]));
        let (mut sum, mut all) = ([0.0; 2], 0.0);
        for i in 0..27 {
            let o = [i % 3, i / 3 % 3, i / 9].map(|v| v as f64 - 1.0);
            let q = [0, 1, 2].map(|k| x[k].round() + o[k]);
            // Beyond the ends there is nothing that could count.
            if (0..3).any(|k| !(0.0..=last[k]).contains(&q[k])) {
                continue;
            }
            let t = *state.get(f.first as usize + g.at(q.map(|v| v as usize)))?;
            if t[0] > 0.0 {
                let w: f64 = (0..3).map(|k| (1.0 - (q[k] - x[k]).abs()).max(0.0)).product::<f64>() + 1e-6;
                sum = [sum[0] + w * t[0] as f64, sum[1] + w * t[2] as f64];
                all += w;
            }
        }
        (all > 0.0).then_some(sum.map(|v| v / all))
    }
    /// Seconds that fit into one step with this many stages for the most demanding body.
    pub fn reach(&self, stages: usize) -> f64 {
        let s = stages as f64;
        let simple = self.groups.iter().map(|g| g.simple).fold(f64::MAX, f64::min);
        simple * 0.95 * (s * s + s - 2.0) / 4.0
    }
    fn members<'a>(&'a self, g: &'a Group) -> impl Iterator<Item = &'a Field> {
        g.members.iter().filter_map(|i| self.fields[*i].as_ref())
    }
    /// Boxes worked on per second of simulated time, for a step of this length: what the card has to do.
    pub fn work(&self, seconds: f64) -> f64 {
        self.groups
            .iter()
            .map(|g| {
                let boxes: u32 = self.members(g).map(|f| f.base.count).sum();
                parts(seconds / (0.95 * g.simple)) as f64 * boxes as f64
            })
            .sum()
    }
    /// One step of this many seconds. Hand over the commands before the next one.
    pub fn run(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, seconds: f64) {
        // Which numbers and which program, in this order. The numbers of one part of a step serve several programs.
        let mut list: Vec<Stage> = vec![];
        let mut work: Vec<(usize, &wgpu::ComputePipeline, u32)> = vec![];
        for g in &self.groups {
            let all: Vec<&Stage> = self.members(g).map(|f| &f.base).collect();
            let mut add = |s: &dyn Fn(&Stage) -> Stage| {
                list.extend(all.iter().map(|f| s(f)));
                list.len() - all.len()
            };
            let mut go = |at: usize, p: &'static str| {
                for (k, f) in all.iter().enumerate() {
                    let (program, n) = match p {
                        "tell" => (&self.programs.tell, f.count),
                        "share" => (&self.programs.share, f.shares),
                        "flow" => (&self.programs.flow, f.count),
                        _ => (&self.programs.settle, f.count),
                    };
                    if n > 0 {
                        work.push((at + k, program, n));
                    }
                }
            };
            if seconds > 0.0 {
                let table = stages(parts(seconds / (0.95 * g.simple)));
                for (i, [mu, nu, a, a0]) in table.iter().enumerate() {
                    let at = add(&|f| Stage {
                        mu: *mu as f32,
                        nu: *nu as f32,
                        f: (a * seconds) as f32,
                        f0: (a0 * seconds) as f32,
                        turn: (i as u32 + 1) % 2,
                        start: u32::from(i == 0),
                        ..*f
                    });
                    go(at, "tell");
                    go(at, "share");
                    go(at, "flow");
                }
                let at = add(&|f| Stage { turn: (table.len() as u32 + 1) % 2, ..*f });
                go(at, "settle");
            }
            let at = add(&|f| Stage { start: 1, grow: seconds as f32, ..*f });
            go(at, "tell");
        }
        let mut bytes = vec![0u8; list.len() * APART as usize];
        for (i, s) in list.iter().enumerate() {
            let at = i * APART as usize;
            bytes[at..at + size_of::<Stage>()].copy_from_slice(bytemuck::bytes_of(s));
        }
        assert!(list.len() as u64 <= ROOM, "a step of {} stages is too long", list.len());
        gpu.queue.write_buffer(&self.stages, 0, &bytes);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        for (i, program, n) in work {
            pass.set_pipeline(program);
            pass.set_bind_group(0, &self.bound, &[(i as u64 * APART) as u32]);
            pass.dispatch_workgroups(n.div_ceil(64), 1, 1);
        }
    }
    /// J/kg in every box, for tests.
    pub fn content(&self) -> &wgpu::Buffer {
        &self.content
    }
}
fn bind(
    gpu: &Gpu,
    programs: &HeatPrograms,
    [change, began, cells, stages, content]: &[wgpu::Buffer; 5],
    state: &wgpu::Buffer,
    laws: &wgpu::Buffer,
    extra: &wgpu::Buffer,
    ties: &wgpu::Buffer,
) -> wgpu::BindGroup {
    let one = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer: stages,
        offset: 0,
        size: wgpu::BufferSize::new(size_of::<Stage>() as u64),
    });
    let all = [content, change, began, state, cells, laws, extra, ties].map(|b| b.as_entire_binding());
    gpu.bind(&programs.layout, &[&[one][..], &all[..]].concat())
}
/// One over the kilograms of every box.
fn one_over(grid: &Grid, density: f64) -> Vec<f32> {
    let whole = density * grid.volume();
    grid.boxes.iter().map(|b| if b.fill > 0.0 { (1.0 / (whole * b.fill)) as f32 } else { 0.0 }).collect()
}
/// What every box is open to, for each kilogram in it.
fn open(grid: &Grid, density: f64) -> Vec<Cell> {
    let stride = [1, grid.n[0], grid.n[0] * grid.n[1]];
    let face = [grid.step[1] * grid.step[2], grid.step[2] * grid.step[0], grid.step[0] * grid.step[1]];
    let one = |(c, x): (usize, &crate::heat::Cell)| {
        if x.fill == 0.0 {
            return Cell::zeroed();
        }
        let (kg, p) = (density * grid.volume() * x.fill, grid.place(c));
        let g = |k: usize, open: f64| (open * face[k] / grid.step[k] / kg) as f32;
        let below = |k: usize| if p[k] > 0 { g(k, grid.boxes[c - stride[k]].open[k]) } else { 0.0 };
        Cell {
            side: [below(0), g(0, x.open[0]), below(1), g(1, x.open[1])],
            up: [below(2), g(2, x.open[2])],
            bare: (x.bare / kg) as f32,
            driven: (x.driven / kg) as f32 * if x.drive == 2 { -1.0 } else { 1.0 },
        }
    };
    grid.boxes.iter().enumerate().map(one).collect()
}
/// The piece of the bench that can become warm: below everything and some way around it.
fn slab(w: &World) -> Grid {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    let corners = |b: &Body| {
        let s = &b.part.solid;
        let pose = b.pose;
        let (a, b) = (s.lo, s.hi);
        (0..8).map(move |i| pose.outer([0, 1, 2].map(|k| if i >> k & 1 == 1 { b[k] } else { a[k] })))
    };
    for p in w.bodies.iter().flat_map(corners) {
        for k in 0..2 {
            (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
        }
    }
    if w.bodies.is_empty() {
        (lo, hi) = ([-0.02; 2], [0.02; 2]);
    }
    // And where the sun falls on it, straight from its opening, as long as that is close by.
    if let Some(s) = w.sun.filter(|s| s.along[2] < -0.05) {
        let [u, v] = s.across();
        let wide = [0.5 * (s.size[0] + s.every * (s.slits - 1) as f64), 0.5 * s.size[1]];
        let (from, to) = (lo.map(|v| v - 0.1), hi.map(|v| v + 0.1));
        for i in 0..4 {
            let [x, y] = [0, 1].map(|k| if i >> k & 1 == 1 { wide[k] } else { -wide[k] });
            let o = mad(mad(s.from, u, x), v, y);
            let p = mad(o, s.along, -o[2] / s.along[2]);
            for k in 0..2 {
                let at = p[k].clamp(from[k], to[k]);
                // The warmth creeps on a little way beyond the light.
                (lo[k], hi[k]) = (lo[k].min(at - 0.02), hi[k].max(at + 0.02));
            }
        }
    }
    const MORE: f64 = 0.02;
    Grid::stone(lo.map(|v| v - MORE), hi.map(|v| v + MORE), 60_000)
}
