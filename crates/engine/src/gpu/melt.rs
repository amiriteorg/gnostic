//! Bodies that melt, on the card: their flow, and how it hangs together with their heat. See `melt.wgsl`.
use super::{
    Fetch, Floats, Flow, FlowPrograms, Giver, Gpu, Heater, Ink, InkPrograms, Pool, STEPS, Stride, Told, Wade,
};
use crate::{
    blob::{Basin, Blob, MEETS},
    shape::Solid,
    vec::*,
    world::{Body, Drive, World},
};
use bytemuck::{Pod, Zeroable};
use gnostic_matter::Material;
use std::sync::{Arc, OnceLock};

/// Seconds after something in it got another form for which a melt may still look as if it stirred.
const GRACE: f64 = 0.3;
/// Steps in one picture for a melt that hardly stirs.
pub const REST: usize = 8;
/// The same if slow currents go on in it, which those steps would only hold up.
pub const TEND: usize = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    n: [u32; 3],
    first: u32,
    start: f32,
    latent: f32,
    kilograms: f32,
    step: f32,
    base: u32,
    high: u32,
    lies: u32,
    p: u32,
    rows: [[f32; 4]; 3],
    old_n: [u32; 3],
    old_first: u32,
}
/// The same for every world.
#[derive(Clone)]
pub struct MeltPrograms {
    pub flow: FlowPrograms,
    layout: wgpu::BindGroupLayout,
    weigh_old: wgpu::ComputePipeline,
    pour: wgpu::ComputePipeline,
    weigh: wgpu::ComputePipeline,
    tally: wgpu::ComputePipeline,
    even_out: wgpu::ComputePipeline,
    write: wgpu::ComputePipeline,
    /// Made when somebody puts ink in something.
    ink: Arc<OnceLock<InkPrograms>>,
}
impl MeltPrograms {
    pub fn ink(&self, gpu: &Gpu) -> &InkPrograms {
        self.ink.get_or_init(|| InkPrograms::new(gpu))
    }
    pub fn new(gpu: &Gpu) -> Self {
        let layout = gpu.group("urwwwwwrro", wgpu::ShaderStages::COMPUTE);
        let shader = gpu.shader("melt", include_str!("melt.wgsl"));
        let [weigh_old, pour, weigh, tally, even_out, write] =
            ["weigh_old", "pour", "weigh", "tally", "even_out", "put_back"]
                .map(|n| gpu.program(&layout, &shader, n));
        let ink = Arc::default();
        Self { flow: FlowPrograms::new(gpu), layout, weigh_old, pour, weigh, tally, even_out, write, ink }
    }
}
/// All melts in one picture that the instruments look into: how far every place is from the surface in cubes, how molten
/// it is, and how molten it ever was. One lies above the other.
pub struct Atlas {
    pub view: wgpu::TextureView,
    pub soft: wgpu::Sampler,
    size: [usize; 3],
}
impl Atlas {
    pub fn new(gpu: &Gpu, size: [usize; 3]) -> Self {
        let size = size.map(|n| n.max(1));
        let picture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("melts"),
            size: wgpu::Extent3d {
                width: size[0] as u32,
                height: size[1] as u32,
                depth_or_array_layers: size[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let soft = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { view: picture.create_view(&Default::default()), soft, size }
    }
    /// Room for these, one above the other. Says where each begins.
    pub fn fit(gpu: &Gpu, all: &[[usize; 3]]) -> (Self, Vec<usize>) {
        let most = |k: usize| all.iter().map(|n| n[k]).max().unwrap_or(1);
        let mut high = 0;
        let mut from = vec![];
        for n in all {
            from.push(high);
            high += n[2];
        }
        (Self::new(gpu, [most(0), most(1), high]), from)
    }
    pub fn size(&self) -> [usize; 3] {
        self.size
    }
}
/// One body that melts.
pub struct Melt {
    pub body: usize,
    pub flow: Flow,
    data: Uniform,
    uniform: wgpu::Buffer,
    once: wgpu::Buffer,
    note: wgpu::Buffer,
    filled: wgpu::Buffer,
    bound: Option<[wgpu::BindGroup; 2]>,
    /// The surface and what the card says about the flow, on their way back.
    pub surface: Fetch,
    pub news: Fetch,
    pub told: Told,
    /// Metres per second at which what is solid sinks because it melts from below, or 0.
    pub sinks: f64,
    /// Share of its speed that the film under it takes from it in one second when it slides.
    pub drags: f64,
    /// Whether it went on since its form was asked for.
    pub fresh: bool,
    /// Seconds since it went anywhere, of those that somebody could have watched.
    pub still: f64,
    /// For so many of them it still has to get used to something that changed in it.
    pub due: f64,
    /// The form that it has kept since then.
    rest: Vec<f32>,
    /// Seconds that the flow is behind.
    pub late: f64,
    /// How its slow currents go on.
    pace: Pace,
    /// Bodies that move about in it.
    pub swims: Vec<usize>,
    /// What shows how it flows.
    pub ink: Option<Ink>,
    /// Seconds in a step if nothing is in a hurry; how long one was that the news is about; and how fast it was then, in m/s.
    usual: f64,
    asked: f64,
    quick: f64,
}
/// What comes next for a melt in which things move.
#[derive(Clone, Copy, Debug)]
pub struct Ahead {
    pub seconds: f64,
    /// Whether it has to keep up with them.
    pub lively: bool,
    /// The longest step for its currents, if there are any.
    pub stride: Option<f64>,
}
/// Currents that warmth sets up while the surface lies still.
#[derive(Clone, Copy, Debug)]
pub struct Slow {
    pub seconds: f64,
    /// An even number.
    pub steps: usize,
}
/// How long their steps are. Each begins with the pressure of the last, as much larger as it is longer, and so with what was
/// wrong about that. Four times as much is more than it can put right, and in the end nothing but errors drives the liquid.
/// So however unevenly pictures follow each other, every step is about as long as the last.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    /// Seconds that they have not gone on for yet, and in the last step.
    idle: f64,
    one: f64,
}
impl Pace {
    /// There are so many seconds more to go on for, in steps no longer than `stride`, while `gone` seconds go by from picture
    /// to picture. Not for every picture: two steps do for several.
    pub fn on(&mut self, seconds: f64, stride: f64, gone: f64) -> Option<Slow> {
        const MORE: f64 = 1.5;
        self.idle += seconds;
        let want = (1.25 * gone).min(stride);
        let one =
            if self.one > 0.0 { want.clamp(self.one / MORE, self.one * MORE).min(stride) } else { want };
        if one <= 0.0 || self.idle < 2.0 * one {
            return None;
        }
        let steps = 2 * (0.5 * self.idle / one).min(500.0) as usize;
        let seconds = steps as f64 * one;
        (self.one, self.idle) = (one, (self.idle - seconds).min(2.0 * one));
        Some(Slow { seconds, steps })
    }
}
/// Where a body is on its way from one place to another.
fn between(a: &Pose, b: &Pose, f: f64) -> Pose {
    let mix = |a: V, b: V| add(mul(a, 1.0 - f), mul(b, f));
    let x = unit(mix(a.axes[0], b.axes[0]));
    let y = mix(a.axes[1], b.axes[1]);
    let y = unit(mad(y, x, -dot(x, y)));
    Pose { at: mix(a.at, b.at), axes: [x, y, cross(x, y)] }
}
/// Whether a body can melt and flow: nothing holds it at one end, no current runs through it, and what heats it does so from
/// below.
pub fn flows(w: &World, b: &Body) -> bool {
    let m = b.part.material;
    let below = |d: &Drive| match d {
        Drive::Feed { end, .. } => {
            !w.bare && !b.fixed && b.pose.axes[end.axis][2] * if end.far { 1.0 } else { -1.0 } < -0.9
        }
        Drive::Hold { .. } => false,
    };
    m.conducts()
        && m.liquid(0.0).is_some()
        && m.fusion().is_some()
        && b.current == 0.0
        && b.drives.iter().all(below)
}
impl Melt {
    /// Give a body cubes instead of a formula. `was` is the body as it was until now, `blob` its form on the grid. The heater
    /// gets new boxes for it, which stay empty until [`Self::pour`].
    pub fn new(
        gpu: &Gpu,
        p: &MeltPrograms,
        w: &World,
        heater: &mut Heater,
        body: usize,
        blob: &Blob,
    ) -> Self {
        let b = &w.bodies[body];
        let m = b.part.material;
        let [start, latent] = m.fusion().expect("something that melts");
        let kilograms = m.density * b.part.solid.size()[0];
        let g = blob.basin;
        let old = heater.fields[body].as_ref().expect("a body with heat");
        let (old_n, old_first) = (old.grid.n.map(|n| n as u32), old.first);
        let filled: Vec<f32> = old.grid.boxes.iter().map(|c| c.fill as f32).collect();
        // From cubes to metres in the room, then into the body's own directions, then to boxes.
        let at = b.pose.inner(g.lo);
        let rows = [0, 1, 2].map(|k| {
            let a = b.pose.axes[k];
            let s = old.grid.step[k];
            let r = [a[0], a[1], a[2]].map(|v| (v * g.step / s) as f32);
            [r[0], r[1], r[2], ((at[k] - old.grid.lo[k]) / s) as f32]
        });
        let watts: f64 =
            b.drives.iter().map(|d| if let Drive::Feed { watts, .. } = d { *watts } else { 0.0 }).sum();
        let first = heater.melt(gpu, body, blob.grid(kilograms, m.density), watts);
        let data = Uniform {
            n: g.n.map(|n| n as u32),
            first,
            start: start as f32,
            latent: latent as f32,
            kilograms: kilograms as f32,
            step: g.step as f32,
            base: u32::from(g.floor),
            high: 0,
            lies: 0,
            p: 0,
            rows,
            old_n,
            old_first,
        };
        let pool = Pool {
            n: g.n,
            step: g.step,
            liquid: m.liquid(m.melts().unwrap_or(0.0)).expect("a known melt"),
            solid: m.frozen(),
            cast: m.density,
            gravity: w.gravity,
            speed: {
                // As far as it falls, and what is liquid from the start falls into itself unless it is held together.
                let liquid = g.cup.is_none() && m.melts().is_some_and(|t| b.kelvin > t);
                let from = if liquid { blob.high[2] } else { blob.low[2] };
                let falls = if g.floor { w.gravity * (from - blob.ground()).max(0.0) } else { 0.0 };
                (dot(b.speed, b.speed) + 2.0 * falls).sqrt()
            },
            angles: m.wets().unwrap_or(MEETS),
            floor: g.floor,
            held: b.fixed,
        };
        // It goes on as it moved until now.
        let beat = pool.beat();
        let v = b.speed;
        let speed = v.map(|v| (v * beat / g.step).clamp(-0.6, 0.6) as f32);
        let speed = vec![[speed[0], speed[1], speed[2], 1.0]; g.cubes()];
        let mut flow = Flow::new(gpu, &p.flow, pool, &blob.phi, &speed, &blob.walls);
        let warmest = m.boils().unwrap_or(f64::MAX).min(m.hottest().unwrap_or(f64::MAX));
        let most = m.enthalpy(warmest).map_or(2.0, |j| ((j - start) / latent).max(1.1));
        let floats = |heat: f64| {
            let kelvin = m.temperature(start + heat * latent).map_or(0.0, |t| t.0);
            m.liquid(kelvin)
                .map_or([pool.liquid.density, pool.liquid.viscosity], |l| [l.density, l.viscosity])
        };
        flow.floats(gpu, &p.flow, Floats::of([1.0, most], floats));
        if g.cup.is_some() {
            // What stands in it takes up its room, and the melt stands higher for it.
            flow.fill(gpu, kilograms / pool.solid / g.step.powi(3));
        }
        use wgpu::BufferUsages as U;
        Self {
            body,
            data,
            uniform: gpu.room("melt", size_of::<Uniform>() as u64, U::UNIFORM),
            once: gpu.room("once", 4 * g.cubes() as u64, U::STORAGE),
            note: gpu.room("sums", 64, U::STORAGE | U::COPY_SRC),
            filled: gpu.filled("filled", &filled, U::STORAGE),
            bound: None,
            surface: Fetch::new(gpu, flow.surface().size()),
            news: Fetch::new(gpu, 4 * super::flow::TOLD as u64),
            told: Told::default(),
            sinks: 0.0,
            drags: 0.0,
            fresh: true,
            still: 0.0,
            due: -GRACE,
            rest: vec![],
            late: 0.0,
            pace: Pace::default(),
            swims: vec![],
            ink: None,
            usual: beat,
            asked: beat,
            quick: 0.0,
            flow,
        }
    }
    /// After the heater or the picture got new buffers.
    pub fn bind(&mut self, gpu: &Gpu, p: &MeltPrograms, heater: &Heater, high: usize) {
        self.data.high = high as u32;
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.data));
        self.bound = Some([0, 1].map(|i| {
            let [phi, speed] = self.flow.both(i);
            let [content, cells] = heater.contents();
            let all = [
                &self.uniform,
                phi,
                speed,
                content,
                cells,
                &self.once,
                &self.note,
                &self.flow.work,
                &self.filled,
            ]
            .map(|b| b.as_entire_binding());
            let picture = wgpu::BindingResource::TextureView(&heater.atlas.view);
            gpu.bind(&p.layout, &[&all[..], &[picture]].concat())
        }));
    }
    /// Whether what is still solid lies on something and presses out what melts under it.
    pub fn lies(&mut self, gpu: &Gpu, yes: bool) {
        if self.data.lies != u32::from(yes) {
            self.data.lies = u32::from(yes);
            gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.data));
        }
    }
    fn pass(&self, encoder: &mut wgpu::CommandEncoder, list: &[(&wgpu::ComputePipeline, [u32; 3])]) {
        let Some(bound) = &self.bound else { return };
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_bind_group(0, &bound[self.flow.turn], &[]);
        for (p, [x, y, z]) in list {
            pass.set_pipeline(p);
            pass.dispatch_workgroups(*x, *y, *z);
        }
    }
    fn cubes(&self) -> [u32; 3] {
        self.data.n.map(|n| n.div_ceil(4))
    }
    /// The heat of the body as it was, into its cubes.
    pub fn pour(&mut self, p: &MeltPrograms, encoder: &mut wgpu::CommandEncoder) {
        let old: u32 = self.data.old_n.iter().product();
        let all = self.cubes();
        self.pass(
            encoder,
            &[
                (&p.weigh_old, [old.div_ceil(64), 1, 1]),
                (&p.pour, all),
                (&p.tally, all),
                (&p.even_out, [1; 3]),
                (&p.write, all),
            ],
        );
    }
    /// Some steps of the flow, with the heat that the heater has worked out in between, and then these currents. `lifts` if
    /// what is warmer is to rise during those steps too.
    pub fn run(
        &mut self,
        gpu: &Gpu,
        p: &MeltPrograms,
        encoder: &mut wgpu::CommandEncoder,
        steps: usize,
        lifts: bool,
        slow: Option<Slow>,
    ) {
        self.fresh |= steps > 0;
        let all = self.cubes();
        self.pass(encoder, &[(&p.weigh, all)]);
        if lifts {
            self.flow.lift(gpu, steps);
        }
        self.flow.run(&p.flow, encoder, steps, 1);
        if let Some(s) = slow {
            self.flow.drift(gpu, &p.flow, encoder, s.seconds, s.steps);
        }
        self.pass(encoder, &[(&p.tally, all), (&p.even_out, [1; 3]), (&p.write, all)]);
    }
    /// The longest step for its currents, in seconds, while it is between these temperatures. Nothing if they are too weak to
    /// carry any heat worth mentioning.
    pub fn stride(&self, m: &Material, kelvin: [f64; 2], size: V) -> Option<f64> {
        /// Between a warm and a cold wall heat goes by one part in a hundred faster from here on (De Vahl Davis 1983).
        const WEAK: f64 = 300.0;
        let [start, latent] = m.fusion()?;
        let kelvin = kelvin.map(|k| k.max(m.melts().unwrap_or(0.0)));
        let heats = kelvin.map(|k| m.enthalpy(k).map_or(1.0, |j| ((j - start) / latent).max(1.0)));
        let (l, mean) = (m.liquid(kelvin[1])?, 0.5 * (kelvin[0] + kelvin[1]));
        let spreads = m.conductivity(mean)? / (l.density * m.heat_capacity(mean)?);
        let wide = size.into_iter().fold(f64::MAX, f64::min);
        let lifts = self.flow.lifts(heats);
        (self.ink.as_ref().is_some_and(Ink::stirs)
            || lifts * wide.powi(3) * l.density > WEAK * l.viscosity * spreads)
            .then(|| self.flow.stride(heats, self.quick))
    }
    /// What is inked in it goes along for so many seconds, which have gone by in the flow already; `gives` is what gives
    /// off some. Says how far the fastest went, in metres, and what that cost, in boxes of the heater.
    pub fn tint(
        &mut self,
        gpu: &Gpu,
        p: &MeltPrograms,
        encoder: &mut wgpu::CommandEncoder,
        seconds: f64,
        gives: Option<Giver>,
    ) -> [f64; 2] {
        /// What is heard is some pictures old.
        const SPARE: f64 = 1.5;
        let Some(ink) = &mut self.ink else { return [0.0; 2] };
        let pool = self.flow.pool;
        let fast = SPARE * self.quick * self.flow.beat / self.flow.longer / pool.step;
        let times = ink.run(gpu, p.ink(gpu), &mut self.flow, encoder, seconds, fast, gives);
        ink.calm(seconds, self.quick);
        let cubes: usize = ink.size().iter().product();
        [self.quick * seconds, cubes as f64 * (times + 1) as f64]
    }
    /// These bodies move about in it from now on. `still` says how deep each cube lies in what never moves.
    pub fn wades(
        &mut self,
        gpu: &Gpu,
        p: &MeltPrograms,
        w: &World,
        swims: Vec<usize>,
        g: &Basin,
        still: &[f32],
    ) {
        let solids: Vec<&Solid> = swims.iter().map(|j| &w.bodies[*j].part.solid).collect();
        let wade = Wade::new(gpu, &p.flow.wade, &self.flow, &solids, g.lo, still);
        self.flow.wades(gpu, wade);
        self.swims = swims;
    }
    /// Bodies in it have other forms now; those that are ghosts are gone.
    pub fn reform(&mut self, gpu: &Gpu, w: &World) {
        let solids: Vec<Option<&Solid>> = self
            .swims
            .iter()
            .map(|j| Some(&w.bodies[*j]).filter(|b| !b.ghost).map(|b| &b.part.solid))
            .collect();
        if let Some(w) = &mut self.flow.wade {
            w.reform(gpu, &solids);
        }
        (self.due, self.fresh) = (0.3, true);
    }
    /// There are so many kilograms more of it, as warm as all of it is on average.
    pub fn gain(&mut self, gpu: &Gpu, kilograms: f64) {
        self.data.kilograms += kilograms as f32;
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.data));
        let pool = &self.flow.pool;
        let cubes = self.data.kilograms as f64 / pool.solid / pool.step.powi(3);
        self.flow.fill(gpu, cubes);
    }
    /// Seconds in the next step while something in it goes this fast, in m/s: no more than a quarter of a cube on, neither
    /// for that nor for the liquid itself. And not all at once longer again.
    pub fn next(&self, quick: f64) -> f64 {
        (0.25 * self.flow.pool.step / self.quick.max(quick).max(1e-9))
            .min(self.usual)
            .min(1.5 * self.flow.beat)
    }
    /// Go on while things move in it: `trail` says where they all were after how many seconds, the first time at 0. Says how
    /// many steps that took, and how many of its currents.
    pub fn swim(
        &mut self,
        gpu: &Gpu,
        p: &MeltPrograms,
        encoder: &mut wgpu::CommandEncoder,
        trail: &[(f64, Vec<Pose>)],
        Ahead { seconds, lively, stride }: Ahead,
    ) -> [usize; 2] {
        let reach: Vec<f64> = self.flow.wade.iter().flat_map(|w| w.reach()).collect();
        let quick = trail.windows(2).flat_map(|t| {
            let time = (t[1].0 - t[0].0).max(1e-9);
            t[0].1.iter().zip(&t[1].1).zip(&reach).map(move |((a, b), reach)| {
                let turns = (0..3).fold([0.0; 3], |w, k| mad(w, cross(a.axes[k], b.axes[k]), 0.5));
                (len(sub(b.at, a.at)) + len(turns) * reach) / time
            })
        });
        let mut beat = self.next(quick.fold(0.0, f64::max));
        let mut steps = ((seconds / beat).ceil() as usize).clamp(1, STEPS);
        if lively {
            beat = seconds / steps as f64;
        } else {
            steps = steps.min(self.few(stride.is_some()));
        }
        self.flow.pace(gpu, beat);
        let mut from = 0;
        let mut at = |time: f64| -> Vec<Pose> {
            while from + 2 < trail.len() && trail[from + 1].0 < time {
                from += 1;
            }
            let Some([a, b]) = trail.get(from..from + 2) else { return trail[from].1.clone() };
            let f = ((time - a.0) / (b.0 - a.0).max(1e-12)).clamp(0.0, 1.0);
            a.1.iter().zip(&b.1).map(|(a, b)| between(a, b, f)).collect()
        };
        let mut was = at(0.0);
        let strides: Vec<Vec<Stride>> = (1..=steps)
            .map(|i| {
                let now = at(seconds * i as f64 / steps as f64);
                let all = was.iter().zip(&now).map(|(a, b)| [*a, *b]).collect();
                was = now;
                all
            })
            .collect();
        self.fresh = true;
        let all = self.cubes();
        self.pass(encoder, &[(&p.weigh, all)]);
        if stride.is_some() {
            self.flow.lift(gpu, steps);
        }
        self.flow.swim(gpu, &p.flow, encoder, &strides, 1);
        let slow = self.slow(seconds - steps as f64 * beat, stride.filter(|_| !lively), seconds);
        if let Some(s) = slow {
            self.flow.drift(gpu, &p.flow, encoder, s.seconds, s.steps);
        }
        self.pass(encoder, &[(&p.tally, all), (&p.even_out, [1; 3]), (&p.write, all)]);
        [steps, slow.map_or(0, |s| s.steps)]
    }
    /// Whether it goes so far in so many seconds that it has to be followed in all of them.
    pub fn lively(&self, seconds: f64) -> bool {
        /// Cubes. What goes less far gets only a few steps.
        const STIR: f64 = 0.12;
        // What only trembles seems to go far in many steps.
        self.still < 1.0 && self.stir() * seconds / self.flow.beat > STIR
    }
    /// Steps in a picture where it is not. Ripples that are left need more of them to die away; once it lies still, those steps
    /// only hold up its currents, if it has any.
    pub fn few(&self, currents: bool) -> usize {
        if currents && self.still >= 1.0 { TEND } else { REST }
    }
    /// So many seconds have gone by, while somebody watched for so many.
    pub fn age(&mut self, gone: f64, watched: f64) {
        let seconds = gone.min(watched);
        (self.still, self.due) = (self.still + seconds, (self.due - seconds).max(-GRACE));
    }
    /// Asks how it is.
    pub fn ask(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if self.news.send(encoder, self.flow.note()) {
            self.asked = self.flow.beat;
        }
    }
    pub fn hear(&mut self) {
        if let Some(note) = self.news.take::<u32>() {
            self.told = Told::of(&note);
            // What is heard is some pictures old, and may have been the calm between two splashes.
            self.quick = (self.told.fast * self.flow.pool.step / self.asked).max(0.7 * self.quick);
        }
    }
    /// How far the surface of the melt or its solid piece goes on average in one step, in cubes, as last heard.
    pub fn stir(&self) -> f64 {
        self.told.waves.max(len(self.told.piece))
    }
    /// The same without what only trembles.
    pub fn creep(&self) -> f64 {
        if self.still < 0.3 { self.stir() } else { 0.0 }
    }
    /// Hears a new form. What only trembles around the same place, by less than anyone could see, is at rest.
    pub fn settle(&mut self, phi: &[f32], walls: &[f32]) {
        const FAR: f32 = 0.2;
        let (mut sum, mut all, mut far) = (0.0f64, 0u32, self.rest.len() != phi.len());
        if !far {
            for c in (0..phi.len()).filter(|c| walls[*c] <= 0.0 && phi[*c].abs() < 0.8) {
                let d = (phi[c] - self.rest[c]).abs();
                // Where the surface meets a wall it never quite comes to rest: what it does there counts only in the sum.
                far |= d > FAR && walls[c] < -1.5;
                sum += d as f64;
                all += 1;
            }
        }
        if far || sum > 0.02 * all as f64 {
            self.rest = phi.to_vec();
            // What changed because something in it has a new form is no wave.
            if self.due <= -GRACE {
                self.still = 0.0;
            }
        }
    }
    /// As [`Pace::on`], for its currents, if they have any.
    pub fn slow(&mut self, seconds: f64, stride: Option<f64>, gone: f64) -> Option<Slow> {
        let Some(stride) = stride else {
            self.pace = Pace::default();
            return None;
        };
        self.pace.on(seconds, stride, gone)
    }
    /// What one step costs, in boxes of the heater.
    pub fn work(&self) -> f64 {
        2.0 * self.flow.pool.n.iter().product::<usize>() as f64
    }
    /// The same for a step of its currents.
    pub fn toil(&self) -> f64 {
        2.8 * self.flow.pool.n.iter().product::<usize>() as f64
    }
}
