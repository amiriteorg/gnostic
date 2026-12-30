//! The desk on the graphics card: decides what each frame may cost, keeps the brick pages filled, draws.
use super::{Desk, Look, RINGS};
use egui::Color32;
use gnostic_experiments::stage::DOSE;
use gnostic_frames::{Vec3, dot, sub};
use gnostic_reference::{Camera, Clip, Light, Sky};
use gnostic_render::{Cells, Gpu, Lap, Overlay, Shot, State, States, View, Work, Workshop, levels};
use gnostic_workers::{Key, Slots};
use std::time::{Duration, Instant};

/// Share of the time between two refreshes of the screen that new samples may take, at most and at least. The rest is
/// for the filter, the overlays, the panels and other programs.
const SHARE: [f32; 2] = [0.55, 0.12];
/// How much more of it at rest.
const AT_REST: f32 = 1.4;
/// Pages of 64 x 64 cells on the graphics card.
const PAGES: usize = 768;

/// Where a window shows no picture yet.
const NOTHING: wgpu::Color = wgpu::Color { r: 0.047, g: 0.043, b: 0.035, a: 1.0 };

/// What is not there yet, for the window to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Waits {
    pub state: State,
    /// The picture is there, and what it lacks is this.
    pub without: Option<&'static str>,
    /// Since the first part was begun.
    pub since: Duration,
}

type Dress = (Camera, Vec<Light>, Sky, Vec<Clip>);

pub struct Painter {
    pub gpu: Gpu,
    pub view: View,
    /// Makes the programs for the card.
    shop: Workshop,
    began: Instant,
    states: States,
    egui: egui_wgpu::Renderer,
    /// Positions on the card are counted from here.
    origin: Option<Vec3>,
    slots: Slots,
    table: Vec<u32>,
    count: [u32; 2],
    marks: Vec<u32>,
    last: Option<Dress>,
    /// Of the picture in motion.
    extent: Extent,
    /// Milliseconds between two refreshes of the screen.
    pub refresh: f32,
    /// The same as the screen itself has it, or more if it is faster than anyone sees. None without a window: then the
    /// time for new samples is always the same.
    pub screen: Option<f32>,
    /// Milliseconds since the frame before, if this one follows right after it.
    pub gap: Option<f32>,
    pace: Pace,
    /// When the last new samples went to the card.
    sent: Option<Instant>,
    /// Always the full picture, for exports and tests.
    pub steady: bool,
    /// Eighths of the window's size that a picture in motion always has, for tests.
    pub held: Option<u32>,
    /// The last frame showed what the one before it did.
    rests: bool,
    pub uploads: u64,
    /// Pixels of the picture that the last frame showed, before they were stretched over the window.
    pub drawn: [u32; 2],
    /// The scene on the card is the one for electrons.
    scanned: bool,
}

/// The next share, after a frame that was late or not. It gives way fast and comes back within some seconds, so that
/// about one frame in fifty may be late.
fn next(share: f32, late: bool) -> f32 {
    if late { (share * 0.85).max(SHARE[1]) } else { (share + 0.0015).min(SHARE[0]) }
}

/// What is known about the card and the screen from the frames so far.
///
/// Before the card begins with a frame it may have to wait until the screen gives a picture back, on some systems for
/// two refreshes or more. That is no sign of a busy card. But the screen gives back one picture at every refresh. So a
/// frame that begins one refresh after the last one was held up by the screen alone, however long it waited, and only
/// what goes beyond that was the card's doing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pace {
    /// Share of the time between two refreshes for new samples: less while the card also works for other programs.
    share: f32,
    /// The same at rest. Nobody sees a late frame there, but everybody sees noise that stays.
    rest: f32,
    /// Refreshes that the screen lately had to do without a new picture; below 0 if pictures came early.
    behind: f32,
    /// What the card's clock shows more than ours, in milliseconds: the least time from handing a frame over to its
    /// beginning.
    ahead: f64,
    /// When the last frame should have begun, in milliseconds of the card's clock.
    due: f64,
    /// How much later the last one began, in milliseconds. At rest the mean over the last ones.
    held: f64,
    /// When the card had finished it.
    done: f64,
    /// The last frame was late.
    late: bool,
    /// When the share was last cut, on our clock. Frames handed over before that say nothing about whether it was enough.
    cut: f64,
}
/// What came in since the last frame.
#[derive(Clone, Copy, Debug)]
struct News<'a> {
    /// Milliseconds on our clock.
    now: f64,
    /// Milliseconds for one frame, and between two refreshes of the screen.
    refresh: f32,
    screen: f32,
    /// Milliseconds since the frame before.
    gap: Option<f32>,
    /// Milliseconds since the last new samples were handed over.
    gone: Option<f32>,
    /// Frames that are with the card and not finished.
    waiting: u32,
    laps: &'a [Lap],
    /// The last frame showed what the one before it did.
    rests: bool,
}
/// Two clocks drift apart by less than this share.
const DRIFT: f64 = 1e-4;
/// A delay that stays and costs no refresh is the screen's after all. This much of it is forgiven at every frame, but
/// nothing of a single one.
const FORGIVE: f64 = 0.25;
/// At rest the mean of the delays counts, and a new one is this much of it.
const MEAN: f64 = 0.25;
impl Pace {
    const START: Self = Self {
        share: SHARE[0],
        rest: SHARE[0],
        behind: 0.0,
        ahead: f64::INFINITY,
        due: f64::NEG_INFINITY,
        held: 0.0,
        done: f64::NEG_INFINITY,
        late: false,
        cut: f64::NEG_INFINITY,
    };
    /// The pace after what came in.
    fn after(mut self, n: News) -> Self {
        // A picture that moves has to be there at every refresh. One at rest may take two.
        let time = |moves: bool| if moves { 1.0 } else { 2.0 };
        // Pictures a little late every time add up. One that is late beside one that is early does not.
        self.behind = match n.gap {
            Some(gap) if n.waiting > 0 => {
                let more = gap / n.screen - 1.0;
                let more = if n.rests && more > 0.0 { (more - 1.0).max(0.0) } else { more };
                let sum = (self.behind + more).max(-1.0);
                // No screen keeps exactly to the rate it gives.
                sum - sum.clamp(-0.02, 0.02)
            }
            _ => 0.0,
        };
        self.late = self.behind > 0.9;
        if self.late {
            self.behind = 0.0;
        }
        if n.gap.is_none() {
            // After a pause nothing follows on from the last frame, and one of the clocks may have stood still.
            self = Self { share: self.share, rest: self.rest, late: self.late, cut: self.cut, ..Self::START };
        }
        for l in n.laps {
            let screen = f64::from(n.screen);
            self.ahead = (self.ahead + DRIFT * screen).min(l.began - l.sent);
            self.due = (l.sent + self.ahead).max(self.due + screen);
            if !l.whole {
                // At rest a frame may take longer than a refresh. The next one then waits for our own work, nobody else's.
                self.due = self.due.max(self.done);
            }
            self.due = self.due.min(l.began);
            self.done = l.began + f64::from(l.work);
            let held = l.began - self.due;
            self.due += FORGIVE * held.min(self.held);
            let counts = match n.waiting {
                _ if !l.whole => self.held + (held - self.held) * MEAN,
                0 | 1 => held,
                // If other pictures are in line for the screen, a single late one is not seen. What stays is.
                _ if held < self.held => 0.0,
                _ => self.held,
            };
            self.held = if l.whole { held } else { counts };
            let full = (time(l.whole) - 0.05) * n.refresh - l.work;
            // The share is for motion, so at rest: would a frame in motion have come late as well?
            let full = if l.whole { full } else { full.min((0.95 - self.share) * n.refresh) };
            self.late |= counts as f32 > full && l.sent > self.cut;
        }
        if self.late {
            self.cut = n.now;
        }
        self.share = next(self.share, self.late);
        self.rest = if n.rests {
            next(self.rest, n.waiting > 0 && n.gone.is_some_and(|ms| ms > 1.9 * n.refresh))
        } else {
            self.rest.max(self.share)
        };
        self
    }
}

/// How large the picture in motion is, in eighths of the window's sides.
///
/// A card with little to do slows its clock, and each pixel then looks dearer than it is: a picture four times as large
/// may take no longer. What the next size costs shows only once it was drawn for some frames. So it is tried for as long
/// as that takes, and after a trial that was too much the next one has to wait.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Extent {
    eighths: u32,
    /// Frames in a row that would have had time for more pixels.
    room: u32,
    /// So many of them it takes until the next size is tried.
    wait: u32,
    /// Frames since the last trial began.
    tried: u32,
}
impl Extent {
    const START: Self = Self { eighths: 6, room: 0, wait: Self::WAIT[0], tried: u32::MAX };
    /// Least and most frames before a trial.
    const WAIT: [u32; 2] = [20, 320];
    /// The card has found its clock again after so many frames, and what a pixel costs is known.
    const TRIAL: u32 = 12;
    /// A size that is given up within so many frames was too much from the start.
    const PROVEN: u32 = 90;
    /// After a frame that showed that there `can` be so many eighths, and whether one was late.
    fn after(mut self, can: f32, late: bool) -> Self {
        let now = self.eighths as f32;
        self.tried = self.tried.saturating_add(1);
        if self.tried < Self::TRIAL && !late {
            return self;
        }
        self.room = if can > now + 0.35 { self.room + 1 } else { 0 };
        let gone = can < now;
        if gone && self.tried < Self::PROVEN {
            self.wait = (2 * self.wait).min(Self::WAIT[1]);
        } else if can < now - 1.0 || can > now + 1.3 || self.tried == Self::PROVEN {
            // Another view, or a size that lasts.
            self.wait = Self::WAIT[0];
        }
        if gone || can > now + 1.3 {
            (self.eighths, self.room, self.tried) = ((can as u32).clamp(2, 8), 0, u32::MAX);
        } else if self.room > self.wait && self.eighths < 8 {
            (self.eighths, self.room, self.tried) = (self.eighths + 1, 0, 0);
        }
        self
    }
}

/// The colour of a temperature, as the shader has it.
pub fn heat(t: f64) -> Color32 {
    let stops = [[0.16, 0.09, 0.07], [0.78, 0.33, 0.13], [1.0, 0.88, 0.66]];
    let t = t.clamp(0.0, 1.0) * 2.0;
    let k = (t as usize).min(1);
    let c = [0, 1, 2].map(|i| stops[k][i] + (stops[k + 1][i] - stops[k][i]) * (t - k as f64));
    let [r, g, b] = c.map(|v: f64| (v * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}
/// The colour of a voltage, as a share of the supply.
pub fn charge(x: f64) -> Color32 {
    let (a, b) = ([0.030, 0.045, 0.090], [0.52, 0.93, 0.70]);
    let c = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * x.clamp(0.0, 1.0));
    let [r, g, b] = c.map(|v: f64| ((1.055 * v.powf(1.0 / 2.4) - 0.055) * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}
/// Added colours that tell the parts of a memory cell apart where the picture itself is grey.
pub const PARTS: [(&str, Color32); 4] = [
    ("Storage capacitor", Color32::from_rgb(0x00, 0xa8, 0x88)),
    ("Transistor", Color32::from_rgb(0xeb, 0x62, 0x63)),
    ("Word line", Color32::from_rgb(0x33, 0x8c, 0xed)),
    ("Bit line", Color32::from_rgb(0xd2, 0x8e, 0x05)),
];
fn part(name: &str) -> Option<usize> {
    Some(match name {
        "storage rod" | "dielectric" | "plate" | "storage contact" => 0,
        "source" | "channel" | "drain" | "gate oxide" => 1,
        "word line" => 2,
        "bit line" | "bit line contact" => 3,
        _ => return None,
    })
}
fn mark(c: Color32, strength: f64) -> u32 {
    u32::from_le_bytes([c.r(), c.g(), c.b(), (strength * 255.0) as u8])
}

/// What draws panels.
pub fn panels(gpu: &Gpu, format: wgpu::TextureFormat) -> egui_wgpu::Renderer {
    egui_wgpu::Renderer::new(&gpu.device, format, Default::default())
}
/// Panels on an empty ground.
pub fn alone(
    gpu: &Gpu,
    egui: &mut egui_wgpu::Renderer,
    target: &wgpu::TextureView,
    size: [u32; 2],
    ratio: f32,
    jobs: &[egui::ClippedPrimitive],
) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: ratio };
    let extra = egui.update_buffers(&gpu.device, &gpu.queue, &mut encoder, jobs, &screen);
    {
        let to = wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(NOTHING), store: wgpu::StoreOp::Store },
        };
        let pass = wgpu::RenderPassDescriptor { color_attachments: &[Some(to)], ..Default::default() };
        egui.render(&mut encoder.begin_render_pass(&pass).forget_lifetime(), jobs, &screen);
    }
    gpu.queue.submit(extra.into_iter().chain([encoder.finish()]));
}

impl Painter {
    /// Comes back at once, while threads still make the programs for the card. `tell` is called whenever one of them is
    /// ready.
    pub fn new(
        gpu: Gpu,
        format: wgpu::TextureFormat,
        desk: &Desk,
        tell: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let egui = panels(&gpu, format);
        Self::over(gpu, format, egui, desk, tell)
    }
    /// One that goes on with what has drawn the panels so far, and has their letters.
    pub fn over(
        gpu: Gpu,
        format: wgpu::TextureFormat,
        egui: egui_wgpu::Renderer,
        desk: &Desk,
        tell: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let count = desk.stage.array.die.count;
        let all = levels(count);
        let bricks = all.last().map_or(1, |(n, first)| first + (n[0] * n[1]) as usize);
        let entities = desk.stage.model.entities.len();
        let (shop, began) = (Workshop::new(tell), Instant::now());
        // Both ways of drawing are made ready now, or the change from one to the other would hold up a frame.
        let scenes: Vec<_> = [Some(&desk.scene), desk.spare.as_ref()].into_iter().flatten().collect();
        let mut view = View::over(&gpu, format, &shop, &scenes);
        for scene in scenes {
            view.tracer.prepare(&gpu, scene);
        }
        Self {
            view,
            shop,
            began,
            states: States::new(&gpu, entities, bricks, PAGES),
            egui,
            origin: None,
            slots: Slots::new(PAGES),
            table: vec![u32::MAX; bricks],
            count,
            marks: vec![],
            last: None,
            extent: Extent::START,
            pace: Pace::START,
            sent: None,
            screen: None,
            gap: None,
            refresh: 1000.0 / 60.0,
            steady: false,
            held: None,
            rests: false,
            uploads: 0,
            drawn: [0; 2],
            scanned: false,
            gpu,
        }
    }
    /// How far the programs for the card are.
    pub fn state(&self) -> State {
        self.shop.state()
    }
    /// Until everything is there, or in words why it never will be.
    pub fn finish(&self) -> Result<(), String> {
        self.shop.finish()
    }
    /// Whether what the desk shows can be drawn.
    pub fn ready(&self, desk: &Desk) -> bool {
        self.view.ready(&desk.scene)
    }
    /// None once everything is there.
    pub fn waits(&self, desk: &Desk) -> Option<Waits> {
        let state = self.state();
        if state == State::Ready {
            return None;
        }
        let without = self.ready(desk).then(|| {
            let other = desk.spare.as_ref().is_none_or(|s| self.view.ready(s));
            match (self.view.outlines(&desk.scene), other, desk.by_electrons()) {
                (false, true, _) => "the line around a selected part",
                (true, _, false) => "the view with electrons",
                (true, _, true) => "the view in light",
                (false, false, false) => "the line around a selected part, and the view with electrons",
                (false, false, true) => "the line around a selected part, and the view in light",
            }
        });
        Some(Waits { state, without, since: self.began.elapsed() })
    }
    /// Samples behind every pixel on the screen.
    pub fn samples(&self) -> u32 {
        self.view.progress().0
    }

    fn marks(desk: &Desk) -> Vec<u32> {
        let m = &desk.stage.model.entities;
        let mut out = vec![0; m.len() + 1];
        let net = desk.net();
        let [low, high] = desk.heat_scale();
        let kelvin = desk.kelvin(desk.shown);
        let warm = |k: f64| mark(heat((k - low) / (high - low)), 0.75);
        for (e, to) in m.iter().zip(&mut out[1..]) {
            *to = match desk.look {
                Look::Net if net == Some(e.net.as_str()) => mark(Color32::from_rgb(0xff, 0xb2, 0x24), 0.5),
                Look::Heat if e.kind == "cell" || e.name.starts_with("U1 die") => warm(kelvin[0]),
                Look::Heat if e.name.starts_with("U1") => warm(kelvin[1]),
                Look::Parts if e.kind == "cell" => part(&e.name).map_or(0, |k| mark(PARTS[k].1, 0.65)),
                // Which voltage a part of the cell shows.
                Look::Cells if e.kind == "cell" => match e.net.as_str() {
                    "cell" => 1,
                    "BL" => 2,
                    "WL" => 3,
                    _ => 0,
                },
                _ => 0,
            };
        }
        out
    }
    /// Put bricks that arrived onto the card and point the table at them.
    fn pages(&mut self, desk: &Desk) {
        self.slots.tick();
        let mut table = vec![u32::MAX; self.table.len()];
        let all = levels(self.count);
        // The most important first, and the longest unused make way.
        for k in &desk.visible {
            let Some(values) = desk.bricks.get(k) else { continue };
            let page = match self.slots.find(k) {
                Some(i) => i,
                None => {
                    let Some(i) = self.slots.claim(*k) else { continue };
                    let bytes: Vec<u8> =
                        values.iter().map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8).collect();
                    self.states.page(&self.gpu, i, &bytes);
                    self.uploads += 1;
                    i
                }
            };
            table[Self::place(&all, k)] = page as u32;
        }
        if table != self.table {
            self.states.point(&self.gpu, &table);
            self.table = table;
        }
    }
    fn place(all: &[([u32; 2], usize)], k: &Key) -> usize {
        let (n, first) = all[k.level as usize];
        first + (k.at[1] as u32 * n[0] + k.at[0] as u32) as usize
    }

    /// One frame. Returns whether the next one would look different even if nobody touched anything.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        desk: &mut Desk,
        target: &wgpu::TextureView,
        size: [u32; 2],
        ratio: f32,
        jobs: &[egui::ClippedPrimitive],
        textures: &egui::TexturesDelta,
    ) -> bool {
        let gpu = &self.gpu;
        // Our own samples are timed on the card, but the rest of the frame and other programs' work there delay it as
        // well. So also look when the last frames were finished.
        _ = gpu.device.poll(wgpu::PollType::Poll);
        let laps = self.view.laps();
        if let (Some(screen), false) = (self.screen, self.steady) {
            self.pace = self.pace.after(News {
                now: self.view.now(),
                refresh: self.refresh,
                screen,
                gap: self.gap,
                gone: self.sent.map(|t| t.elapsed().as_secs_f32() * 1e3),
                waiting: self.view.waiting(),
                laps: &laps,
                rests: self.rests,
            });
        }
        for (id, delta) in &textures.set {
            for part in delta {
                self.egui.update_texture(&gpu.device, &gpu.queue, *id, part);
            }
        }
        if !self.ready(desk) {
            self.blank(target, size, ratio, jobs);
            for id in &textures.free {
                self.egui.free_texture(id);
            }
            return false;
        }
        let gpu = &self.gpu;
        let loading = desk.stream();
        let camera = desk.camera();
        let dress = (camera, desk.scene.lights.clone(), desk.scene.sky, desk.scene.clips.clone());
        let changed = self.last.as_ref() != Some(&dress);
        if changed {
            self.view.restart();
            self.last = Some(dress);
        }
        // Near the origin positions are exact, so it follows the focus, though not at every step.
        let far = |o: Vec3| {
            let d = sub(desk.orbit.focus, o);
            dot(d, d).sqrt() > 4.0 * desk.orbit.distance
        };
        let scans = desk.by_electrons();
        if scans != self.scanned {
            self.view.forget();
        }
        if self.origin.is_none_or(far) || scans != self.scanned {
            self.scanned = scans;
            self.view.tracer.load(gpu, &desk.scene, desk.orbit.focus);
            self.origin = Some(desk.orbit.focus);
        }
        let origin = self.origin.unwrap_or(desk.orbit.focus);
        let marks = Self::marks(desk);
        if marks != self.marks {
            self.states.mark(gpu, &marks);
            self.marks = marks;
        }
        self.pages(desk);
        let gpu = &self.gpu;

        let moving = changed && !self.steady;
        self.rests = !moving;
        let share = if moving { self.pace.share } else { self.pace.rest };
        if moving {
            // As many pixels as the time allows, changed only when it is clearly off.
            let full = size[0] as f32 * size[1] as f32 * 1e-6;
            let can = (share * self.refresh / (self.view.cost()[0] * full)).sqrt() * 8.0;
            self.extent = match self.held {
                Some(eighths) => Extent { eighths, ..Extent::START },
                None => self.extent.after(can, self.pace.late),
            };
        }
        let scaled = |n: u32| (n * self.extent.eighths / 8).next_multiple_of(8).max(64);
        let work = Work {
            size: if moving { size.map(scaled) } else { size },
            budget: if self.steady {
                60.0
            } else if moving {
                self.refresh * share
            } else {
                // Nothing moves, so a frame may come late.
                self.refresh * share * AT_REST
            },
            most: if self.steady { f32::INFINITY } else { 0.92 * self.refresh },
            whole: moving,
            exact: self.steady,
        };
        let small = self.together(desk);
        // To the beam the oxide between them is one more part of the pattern. In light the array is one dark sheet, and
        // the oxide around it is not.
        let between = desk.stage.insulation.filter(|_| desk.by_electrons()).unwrap_or(0);
        let shot = Shot {
            camera,
            size: work.size,
            seed: 1,
            bounces: 8,
            // One bright speck in a thousand samples would show for seconds. This trims it, and a little light.
            ceiling: if self.steady { 0.0 } else { 12.0 },
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let before = self.view.progress();
        let taken = if self.view.waiting() > 2 && self.pace.late {
            // The card is behind. Show what there is and let it catch up.
            0.0
        } else {
            self.view.trace(gpu, &mut encoder, &desk.scene, origin, &shot, work, small.then_some(between))
        };
        self.drawn = self.view.progress().1;
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: ratio };
        let extra = self.egui.update_buffers(&gpu.device, &gpu.queue, &mut encoder, jobs, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations::default(),
                    })],
                    timestamp_writes: if taken > 0.0 { self.view.mark() } else { None },
                    ..Default::default()
                })
                .forget_lifetime();
            self.view.draw(gpu, &mut pass, &self.states, &self.overlay(desk, size, small));
            self.egui.render(&mut pass, jobs, &screen);
        }
        let ready = encoder.finish();
        let begun = Instant::now();
        gpu.queue.submit(extra.into_iter().chain([ready]));
        if taken > 0.0 {
            self.sent = Some(begun);
            self.view.time(gpu, begun, taken, work.whole);
        }
        for id in &textures.free {
            self.egui.free_texture(id);
        }
        _ = gpu.device.poll(wgpu::PollType::Poll);
        moving || loading || taken > 0.0 || before.0 < gnostic_render::ENOUGH
    }
    /// The panels alone, as long as the picture cannot be drawn.
    fn blank(
        &mut self,
        target: &wgpu::TextureView,
        size: [u32; 2],
        ratio: f32,
        jobs: &[egui::ClippedPrimitive],
    ) {
        alone(&self.gpu, &mut self.egui, target, size, ratio, jobs);
        (self.drawn, self.rests, self.sent) = ([0; 2], false, None);
    }
    fn together(&self, desk: &Desk) -> bool {
        let pitch = desk.stage.array.die.pitch;
        pitch[0].min(pitch[1]) < 1.5 * desk.orbit.pixel(desk.width)
    }
    fn overlay(&self, desk: &Desk, size: [u32; 2], together: bool) -> Overlay {
        let [low, high] = desk.heat_scale();
        let share = |k: f64| ((k - low) / (high - low)) as f32;
        let k = desk.kelvin(desk.shown);
        let rings = [RINGS[0] as f32, RINGS[1] as f32, RINGS[2] as f32, f32::MAX];
        let (volts, word) = desk.row_volts();
        Overlay {
            exposure: desk.exposure as f32,
            // Close up, a line around every part of every cell would hide them.
            selected: match desk.picked.filter(|_| self.view.outlines(&desk.scene)) {
                Some(p) if !desk.whole_array(p) => p.entity,
                Some(_) if !desk.by_electrons() => u32::MAX,
                _ => 0,
            },
            copy: desk.picked.and_then(|p| p.copy),
            heat: (desk.look == Look::Heat)
                .then(|| (desk.chip(), rings, [share(k[2]), share(k[3]), share(k[4]), share(k[5])])),
            cells: (desk.look == Look::Cells).then_some(Cells {
                count: self.count,
                row: desk.open_row(),
                volts,
                word,
                near: desk.level as u32,
                fade: desk.fade,
                together,
            }),
            // In motion the noise would stand still while everything else moves.
            dose: if desk.by_electrons() && desk.look == Look::Plain && self.rests {
                DOSE as f32
            } else {
                0.0
            },
            gain: desk.scene.beam.map_or(0.0, |b| b.gain as f32),
            corner: [0.0; 2],
            out: size.map(|x| x as f32),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Sizes over `frames` frames on a card that slows its clock so far that every frame takes `least` milliseconds or
    /// more, and gets back to speed within some frames. `price`: milliseconds for a full picture at full speed.
    fn sizes(mut size: Extent, price: f32, least: f32, frames: usize) -> Vec<u32> {
        let area = |s: Extent| (s.eighths as f32 / 8.0).powi(2);
        let speed = |s: Extent| (price * area(s) / least).min(1.0);
        let (mut runs, mut cost) = (speed(size), price / speed(size));
        (0..frames)
            .map(|_| {
                runs += (speed(size) - runs) * 0.3;
                // As the marks on the card's clock are taken in.
                let new = price / runs;
                cost += (new - cost) * if new > cost { 0.5 } else { 0.2 };
                size = size.after((SHARE[0] * 16.7 / cost).sqrt() * 8.0, false);
                size.eighths
            })
            .collect()
    }
    #[test]
    fn a_card_that_slowed_its_clock_does_not_keep_the_picture_small() {
        // As measured at the package contact: 5.5 ms for each of the three smallest sizes.
        let small = Extent { eighths: 2, ..Extent::START };
        // Five is right, and there is almost room for six, so that is tried as well.
        let all = sizes(small, 18.5, 5.5, 1200);
        assert!(all[120..].iter().all(|e| [5, 6].contains(e)), "{all:?}");
        // Without a clock that slows there is one right size, and it is found as well.
        assert_eq!(sizes(small, 18.5, 0.1, 60).last(), Some(&5));
    }
    #[test]
    fn a_size_that_is_too_much_is_tried_less_and_less() {
        // Just enough room to try six, and not enough to stay.
        let all = sizes(Extent { eighths: 5, ..Extent::START }, 17.0, 9.0, 3600);
        let more = all.iter().filter(|e| **e == 6).count();
        let changes = all.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(all.iter().all(|e| [5, 6].contains(e)) && more < 200 && changes < 32, "{more} {changes}");
    }
    #[test]
    fn a_late_frame_ends_a_trial() {
        let tried = Extent { eighths: 5, tried: 3, ..Extent::START };
        assert_eq!(tried.after(4.6, false).eighths, 5);
        let after = tried.after(4.6, true);
        assert_eq!((after.eighths, after.wait), (4, 40));
    }
    #[test]
    fn a_busy_card_gets_less_work_and_later_the_same_again() {
        let mut s = SHARE[0];
        for _ in 0..12 {
            s = next(s, true);
        }
        assert_eq!(s, SHARE[1]);
        // One late frame in a hundred hardly matters.
        for k in 0..2000 {
            s = next(s, k % 100 == 99);
        }
        assert!(s > 0.45, "{s}");
        // Every tenth keeps it low.
        for k in 0..2000 {
            s = next(s, k % 10 == 9);
        }
        assert!(s < 0.2, "{s}");
    }

    const REFRESH: f64 = 1000.0 / 120.0;
    /// Handed over, begun on the card's clock, and milliseconds of work: frames as they were recorded on a GeForce RTX
    /// 5070 Ti through Vulkan with a screen of 120 Hz.
    type Record = [(f64, f64, f32)];
    /// Nothing else on the card. The screen keeps every picture for more than a refresh.
    const QUIET: &Record = &[
        (0.0, 11.1, 6.6),
        (7.7, 19.6, 6.4),
        (16.2, 27.9, 6.3),
        (24.4, 36.2, 6.3),
        (32.8, 45.1, 6.3),
        (41.1, 53.0, 6.4),
        (50.0, 61.4, 6.5),
        (57.9, 69.7, 6.5),
        (66.3, 78.1, 6.7),
        (74.5, 86.5, 6.5),
        (82.9, 95.6, 6.6),
        (92.3, 103.2, 6.4),
        (100.7, 111.6, 6.3),
        (109.6, 119.9, 6.5),
        (116.7, 128.4, 6.4),
        (124.7, 137.1, 6.5),
        (133.2, 145.1, 6.4),
        (142.3, 153.5, 6.4),
        (149.9, 162.1, 6.3),
        (158.5, 170.3, 6.6),
        (167.1, 178.5, 6.3),
        (175.5, 187.2, 6.2),
        (184.1, 195.3, 6.4),
        (192.1, 203.6, 6.3),
    ];
    /// Too much at first. Then the card catches up, one frame begins at once, and after it they wait for the screen again.
    const CAUGHT_UP: &Record = &[
        (0.0, 16.4, 10.3),
        (9.8, 27.5, 11.2),
        (21.3, 40.0, 11.8),
        (32.4, 53.0, 16.4),
        (45.2, 71.1, 18.7),
        (58.3, 91.1, 25.8),
        (75.9, 118.0, 15.0),
        (96.0, 134.3, 1.5),
        (122.9, 137.4, 1.3),
        (139.6, 139.6, 1.4),
        (143.6, 145.7, 1.5),
        (146.1, 154.6, 1.5),
        (150.4, 163.0, 1.5),
        (159.6, 171.0, 1.5),
        (168.3, 179.8, 1.5),
        (175.7, 187.8, 1.6),
    ];
    /// Another program begins to draw at the fourth frame.
    const BUSY: &Record = &[
        (0.0, 10.9, 6.9),
        (8.3, 19.3, 7.1),
        (16.8, 27.7, 6.7),
        (25.2, 36.0, 10.4),
        (32.9, 47.4, 8.2),
        (41.5, 56.2, 7.5),
        (52.9, 64.1, 7.7),
        (61.8, 72.3, 9.9),
        (71.1, 82.8, 7.1),
        (77.7, 90.4, 7.9),
        (89.2, 98.9, 8.2),
        (96.2, 107.6, 12.5),
        (104.6, 120.6, 11.0),
        (113.0, 132.2, 13.5),
        (126.8, 146.2, 10.8),
        (137.4, 157.5, 11.9),
        (151.5, 170.0, 9.4),
        (163.3, 179.9, 13.0),
        (176.1, 193.4, 12.6),
        (185.4, 209.6, 25.2),
    ];
    /// A quiet card. Now and then the screen gives a picture back late, and the frames after it catch up: gaps of 14.4,
    /// 3.4 and 7.1 ms, and no refresh is lost.
    const HICCUP: &Record = &[
        (0.0, 7.8, 2.5),
        (9.1, 16.2, 2.6),
        (17.0, 24.5, 2.5),
        (25.4, 33.0, 2.5),
        (33.5, 41.3, 2.6),
        (42.0, 49.5, 2.5),
        (50.8, 57.9, 2.7),
        (58.7, 66.4, 2.5),
        (67.3, 80.8, 2.5),
        (75.6, 84.1, 2.7),
        (90.1, 91.2, 2.6),
        (93.7, 99.7, 2.5),
        (100.5, 108.2, 2.5),
        (109.0, 116.4, 2.5),
        (117.5, 124.9, 2.5),
        (125.7, 133.3, 2.5),
        (134.3, 141.9, 2.4),
        (142.7, 150.1, 2.5),
        (151.1, 158.3, 2.5),
        (159.5, 166.7, 2.5),
        (167.7, 180.6, 2.5),
        (175.9, 183.9, 2.5),
        (190.2, 192.1, 2.7),
        (193.0, 200.1, 2.5),
        (201.4, 208.4, 2.6),
    ];
    fn news(gap: f64, waiting: u32, laps: &[Lap]) -> News<'_> {
        let refresh = REFRESH as f32;
        let gap = Some(gap as f32);
        let now = laps.last().map_or(0.0, |l| l.sent);
        News { now, refresh, screen: refresh, gap, gone: gap, waiting, laps, rests: false }
    }
    /// The pace after every frame of a record. Two more are always with the card.
    fn follow(record: &Record) -> Vec<Pace> {
        let mut p = Pace::START;
        let mut last = record[0].0 - REFRESH;
        let step = |&(sent, began, work): &(f64, f64, f32)| {
            p = p.after(news(sent - last, 2, &[Lap { sent, began, work, whole: true }]));
            last = sent;
            p
        };
        record.iter().map(step).collect()
    }
    /// A card and a screen, made up. The card may begin with a frame `wait` refreshes after it was handed over, does
    /// `other(k)` milliseconds for someone else before frame k, and needs 1.5 ms and the share for its own. `rests(k)`
    /// is whether frame k shows what the last one did. `rule` says the share in motion and at rest. Out come the time
    /// and the share of every frame.
    fn play(
        frames: usize,
        wait: f64,
        other: &dyn Fn(usize) -> f64,
        rests: &dyn Fn(usize) -> bool,
        rule: &mut dyn FnMut(News) -> [f32; 2],
    ) -> Vec<(f64, f32)> {
        let (mut all, mut out): (Vec<Lap>, Vec<(f64, f32)>) = (vec![], vec![]);
        let done = |l: &Lap| l.began + f64::from(l.work);
        let mut heard = 0;
        for k in 0..frames {
            let before = all.last().map_or(0.0, |l| l.sent);
            // No more pictures than the screen has.
            let free = k.checked_sub(3 + wait as usize).map_or(0.0, |j| done(&all[j]));
            let sent = (before + REFRESH).max(free);
            let new = all[heard..].iter().take_while(|l| done(l) <= sent).count();
            let rested = k > 0 && rests(k - 1);
            let waiting = (k - heard - new) as u32;
            let n =
                News { now: sent, rests: rested, ..news(sent - before, waiting, &all[heard..heard + new]) };
            let [moves, still] = rule(n);
            let share = if rests(k) { still } else { moves };
            heard += new;
            let began = (sent + wait * REFRESH).max(all.last().map_or(0.0, done)) + other(k);
            let budget = share * REFRESH as f32 * if rests(k) { AT_REST } else { 1.0 };
            all.push(Lap { sent, began, work: 1.5 + budget, whole: !rests(k) });
            out.push((sent, share));
        }
        out
    }
    fn now() -> impl FnMut(News) -> [f32; 2] {
        let mut p = Pace::START;
        move |n| {
            p = p.after(n);
            [p.share, p.rest]
        }
    }
    /// What it was before: late if the last frame is not finished about one refresh later, or two at rest.
    fn before() -> impl FnMut(News) -> [f32; 2] {
        let mut share = SHARE[0];
        move |n| {
            let slack = if n.rests { 1.9 } else { 0.9 };
            if n.waiting == 0 {
                share = next(share, false);
            } else if n.gone.is_some_and(|ms| ms > slack * n.refresh) {
                share = next(share, true);
            }
            [share; 2]
        }
    }
    const MOVES: &dyn Fn(usize) -> bool = &|_| false;
    fn shares(all: &[(f64, f32)]) -> Vec<f32> {
        all.iter().map(|x| x.1).collect()
    }
    #[test]
    fn waiting_for_the_screen_is_not_late() {
        for wait in [0.1, 1.0, 1.4, 2.0, 2.7, 3.0] {
            let s = shares(&play(600, wait, &|_| 0.0, MOVES, &mut now()));
            assert!(s.iter().all(|s| *s == SHARE[0]), "{wait}: {s:?}");
        }
        // The rule before took that wait for a busy card.
        assert_eq!(play(600, 2.0, &|_| 0.0, MOVES, &mut before())[599].1, SHARE[1]);
        assert!(follow(QUIET).iter().all(|p| !p.late));
    }
    #[test]
    fn one_late_picture_among_others_in_line_is_not_seen() {
        let all = follow(HICCUP);
        assert!(all.iter().all(|p| !p.late), "{all:?}");
        // With no other picture in line the screen has to show the last one again.
        let late = [Lap { sent: 8.0, began: 15.0, work: 2.0, whole: true }];
        let first = [Lap { sent: 0.0, began: 0.1, work: 2.0, whole: true }];
        let run =
            |waiting| Pace::START.after(news(8.0, waiting, &first)).after(news(8.0, waiting, &late)).late;
        assert!(run(1) && !run(2));
    }
    #[test]
    fn a_wait_that_changes_is_soon_the_usual_one() {
        let all = follow(CAUGHT_UP);
        assert!(all[1..7].iter().all(|p| p.late), "{all:?}");
        // The tenth was handed over two refreshes after the one before it.
        assert!(all[10..].iter().all(|p| !p.late), "{all:?}");
    }
    #[test]
    fn a_busy_card_is_noticed_within_a_few_frames() {
        let all = follow(BUSY);
        assert!(all[..3].iter().all(|p| !p.late) && all[3].late, "{all:?}");
        assert!(all[19].share < 0.2, "{all:?}");
        for wait in [0.1, 1.0, 2.0, 3.0] {
            // A load that comes at frame 200 and goes at frame 500.
            let load = |k| if (200..500).contains(&k) { 12.0 } else { 0.0 };
            let s = shares(&play(900, wait, &load, MOVES, &mut now()));
            assert!(s[199] == SHARE[0] && s[216] < 0.2, "{wait}: {:?}", &s[195..220]);
            assert!(s[220..500].iter().all(|s| *s < 0.2), "{wait}: {:?}", &s[220..500]);
            // Back within three seconds.
            assert!(s[860] > 0.5, "{wait}: {:?}", &s[500..]);
        }
    }
    #[test]
    fn without_a_wait_the_share_is_what_it_was_before() {
        let loads: [&dyn Fn(usize) -> f64; 5] = [
            &|_| 0.0,
            &|_| 12.0,
            &|k| if (200..500).contains(&k) { 12.0 } else { 0.0 },
            &|k| if k % 40 == 0 { 9.0 } else { 0.0 },
            &|k| [0.0, 6.0, 2.0, 9.0, 1.0][k % 5],
        ];
        for (n, other) in loads.into_iter().enumerate() {
            let [a, b] = [&mut now() as &mut dyn FnMut(News) -> [f32; 2], &mut before()]
                .map(|rule| play(1200, 0.1, other, MOVES, rule));
            let mean = |p: &[(f64, f32)]| p.iter().map(|x| x.1).sum::<f32>() / 1200.0;
            let slow = |p: &[(f64, f32)]| p.windows(2).filter(|w| w[1].0 - w[0].0 > 1.2 * REFRESH).count();
            if n == 3 {
                // Now and then something holds one frame up. Before, that was counted again for the frames in line behind it.
                assert!(mean(&a) > mean(&b) && slow(&a) <= slow(&b), "{} {}", slow(&a), slow(&b));
                continue;
            }
            let apart = a.iter().zip(&b).map(|(a, b)| (a.1 - b.1).abs()).sum::<f32>() / 1200.0;
            assert!(apart < 0.03, "load {n}: {apart}");
        }
    }
    #[test]
    fn one_disturbance_is_counted_at_most_once() {
        // Frame 50 waits for someone else for three refreshes, and so do the frames in line behind it.
        for wait in [0.1, 1.0, 2.0] {
            let other = |k| if k == 50 { 3.0 * REFRESH } else { 0.0 };
            let s = shares(&play(100, wait, &other, MOVES, &mut now()));
            let least = s.iter().fold(1f32, |a, b| a.min(*b));
            // With other pictures in line for the screen nobody sees it, and then it may not count at all.
            assert!(least > 0.8 * SHARE[0] && (wait > 0.5 || least < 0.9 * SHARE[0]), "{wait}: {least}");
        }
    }
    #[test]
    fn at_rest_a_load_that_stays_costs_no_samples() {
        let loads: [&dyn Fn(usize) -> f64; 6] =
            [&|_| 0.0, &|_| 5.0, &|_| 12.0, &|_| 20.0, &|k| [0.0, 6.0, 2.0, 9.0, 1.0][k % 5], &|k| {
                if k % 7 == 0 { 25.0 } else { 3.0 }
            }];
        for (n, other) in loads.into_iter().enumerate() {
            for wait in [0.1, 1.0, 2.0] {
                // It turns, rests, and turns again.
                let still = |k| (200..1400).contains(&k);
                let [a, b] = [&mut now() as &mut dyn FnMut(News) -> [f32; 2], &mut before()]
                    .map(|rule| play(1500, wait, other, &still, rule));
                // Samples in the first six seconds, and the frames that took more than two refreshes.
                let sum = |p: &[(f64, f32)]| {
                    let upto = p[200].0 + 6000.0;
                    let part: Vec<_> = p[200..1400].iter().take_while(|x| x.0 < upto).collect();
                    let slow = part.windows(2).filter(|w| w[1].0 - w[0].0 > 2.0 * REFRESH).count();
                    (part.iter().map(|x| x.1).sum::<f32>(), slow as f32 / part.len() as f32)
                };
                let always = play(1500, wait, other, MOVES, &mut now());
                let [(more, slow), (less, slow_before)] = [sum(&a), sum(&b)];
                assert!(more >= less, "load {n}, wait {wait}: {more} samples, {less} before");
                // The panels still move.
                assert!(slow < slow_before + 0.03, "load {n}, wait {wait}: {slow}, {slow_before} before");
                // The first frame of the next movement has about what one has that never rested, or soon will.
                let [first, soon, usual] = [a[1400].1, a[1420].1, always[1400].1];
                assert!(first < 1.3 * soon.max(usual), "load {n}, wait {wait}: {first}, {soon}, {usual}");
                assert!(first > 0.7 * soon.min(usual), "load {n}, wait {wait}: {first}, {soon}, {usual}");
            }
        }
    }
    #[test]
    fn missed_refreshes_count_without_a_clock_on_the_card() {
        let run = |gaps: &[f64]| {
            let each = |p: Pace, k: usize| p.after(news(gaps[k % gaps.len()] * REFRESH, 2, &[]));
            (0..240).fold(Pace::START, each).share
        };
        // A little late every time, and one long gap in fifty.
        assert!(run(&[1.2]) < 0.2);
        let mut one = [1.0; 50];
        one[7] = 2.0;
        assert!(run(&one) > 0.4 && run(&one) < SHARE[0]);
        // Noticed late and then early, and a screen half a percent slower than it says.
        assert_eq!(run(&[1.0, 1.7, 0.3, 1.0, 0.6, 1.4]), SHARE[0]);
        assert_eq!(run(&[1.005]), SHARE[0]);
        // Nothing was with the card: whoever was slow, it was not the card.
        assert_eq!(Pace::START.after(news(90.0, 0, &[])).share, SHARE[0]);
    }
}
