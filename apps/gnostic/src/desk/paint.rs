//! The desk on the graphics card: decides what each frame may cost, keeps the brick pages filled, draws.
use super::{Desk, Look, RINGS};
use egui::Color32;
use gnostic_experiments::stage::DOSE;
use gnostic_frames::{Vec3, dot, sub};
use gnostic_reference::{Camera, Clip, Light, Sky};
use gnostic_render::{Cells, Gpu, Overlay, Shot, States, View, Work, levels};
use gnostic_workers::{Key, Slots};
use std::time::Instant;

/// Share of the time between two refreshes of the screen that new samples may take, at most and at least. The rest is
/// for the filter, the overlays, the panels and other programs.
const SHARE: [f32; 2] = [0.55, 0.12];
/// How much more of it at rest.
const AT_REST: f32 = 1.4;
/// Pages of 64 x 64 cells on the graphics card.
const PAGES: usize = 768;
const MOTION_BOUNCES: u32 = 5;

type Dress = (Camera, Vec<Light>, Sky, Vec<Clip>);

pub struct Painter {
    pub gpu: Gpu,
    pub view: View,
    states: States,
    egui: egui_wgpu::Renderer,
    /// Positions on the card are counted from here.
    origin: Option<Vec3>,
    slots: Slots,
    table: Vec<u32>,
    count: [u32; 2],
    marks: Vec<u32>,
    last: Option<Dress>,
    /// Size of the picture in motion, in eighths of the window.
    eighths: u32,
    /// Milliseconds between two refreshes of the screen.
    pub refresh: f32,
    /// Share of that time for new samples: less while the card also works for other programs.
    share: f32,
    /// When the last frame went to the card.
    sent: Option<Instant>,
    /// Always the full picture, for exports and tests.
    pub steady: bool,
    /// Eighths of the window's size that a picture in motion always has, for tests.
    pub held: Option<u32>,
    /// The last frame showed what the one before it did.
    rests: bool,
    /// Frames in a row that would have had time for more pixels.
    room: u32,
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

impl Painter {
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat, desk: &Desk) -> Self {
        let count = desk.stage.array.die.count;
        let all = levels(count);
        let bricks = all.last().map_or(1, |(n, first)| first + (n[0] * n[1]) as usize);
        let entities = desk.stage.model.entities.len();
        let egui = egui_wgpu::Renderer::new(&gpu.device, format, Default::default());
        let mut view = View::new(&gpu, format);
        // Both ways of drawing are made ready now, or the change from one to the other would hold up a frame.
        for scene in [Some(&desk.scene), desk.spare.as_ref()].into_iter().flatten() {
            view.tracer.prepare(&gpu, scene);
        }
        Self {
            view,
            states: States::new(&gpu, entities, bricks, PAGES),
            egui,
            origin: None,
            slots: Slots::new(PAGES),
            table: vec![u32::MAX; bricks],
            count,
            marks: vec![],
            last: None,
            eighths: 6,
            share: SHARE[0],
            sent: None,
            refresh: 1000.0 / 60.0,
            steady: false,
            held: None,
            rests: false,
            room: 0,
            uploads: 0,
            drawn: [0; 2],
            scanned: false,
            gpu,
        }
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
        // Our own work is timed on the card, but other programs' work there delays it as well. So also look whether
        // the last frame is finished by now.
        _ = gpu.device.poll(wgpu::PollType::Poll);
        let gone = self.sent.map(|t| t.elapsed().as_secs_f32() * 1e3);
        let slack = if self.rests { 1.9 } else { 0.9 };
        if self.view.waiting() == 0 {
            self.share = next(self.share, false);
        } else if gone.is_some_and(|ms| ms > slack * self.refresh) {
            self.share = next(self.share, true);
        }
        for (id, delta) in &textures.set {
            for part in delta {
                self.egui.update_texture(&gpu.device, &gpu.queue, *id, part);
            }
        }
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
        if moving {
            // As many pixels as the time allows, changed only when it is clearly off.
            let full = size[0] as f32 * size[1] as f32 * 1e-6;
            let can = (self.share * self.refresh / (self.view.cost()[0] * full)).sqrt() * 8.0;
            let now = self.eighths as f32;
            // A card with little to do slows its clock, and each pixel then looks dearer than it is. So with some room
            // left for a while, try the next size.
            self.room = if can > now + 0.35 { self.room + 1 } else { 0 };
            if let Some(n) = self.held {
                self.eighths = n;
            } else if can < now || can > now + 1.3 {
                self.eighths = (can as u32).clamp(2, 8);
            } else if self.room > 20 {
                (self.eighths, self.room) = ((self.eighths + 1).min(8), 0);
            }
        }
        let scaled = |n: u32| (n * self.eighths / 8).next_multiple_of(8).max(64);
        let work = Work {
            size: if moving { size.map(scaled) } else { size },
            budget: if self.steady {
                60.0
            } else if moving {
                self.refresh * self.share
            } else {
                // Nothing moves, so a frame may come late.
                self.refresh * self.share * AT_REST
            },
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
            bounces: if moving { MOTION_BOUNCES } else { 8 },
            // One bright speck in a thousand samples would show for seconds. This trims it, and a little light.
            ceiling: if self.steady { 0.0 } else { 12.0 },
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let before = self.view.progress();
        let taken = if self.view.waiting() > 2 {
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
                    ..Default::default()
                })
                .forget_lifetime();
            self.view.draw(gpu, &mut pass, &self.states, &self.overlay(desk, size, small));
            self.egui.render(&mut pass, jobs, &screen);
        }
        gpu.queue.submit(extra.into_iter().chain([encoder.finish()]));
        if taken > 0.0 {
            self.sent = Some(Instant::now());
            self.view.time(gpu, taken, work.whole);
        }
        for id in &textures.free {
            self.egui.free_texture(id);
        }
        _ = gpu.device.poll(wgpu::PollType::Poll);
        moving || loading || taken > 0.0 || before.0 < gnostic_render::ENOUGH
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
            selected: match desk.picked {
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
}
