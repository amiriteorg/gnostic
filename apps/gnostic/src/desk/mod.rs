//! The experiment on the desk: where the eye is, what is selected, which instant of which run is shown. Nothing here
//! draws, and nothing the eye does changes a value.
pub mod beside;
pub mod charts;
pub mod film;
pub mod hands;
pub mod journey;
pub mod lag;
pub mod measure;
pub mod motion;
pub mod paint;
pub mod shell;
pub mod signal;
pub mod trips;
pub mod ui;

use gnostic_coupler::Recording;
use gnostic_dram::design::TICK_S;
use gnostic_experiments::{
    out,
    runs::{self, Comparison, Finished, Origin},
    stage::{Anchor, Cut, SoftBox, Stage, Studio, beam, by_electrons, camera, photograph},
    states::{Cells, LEVELS, OPEN, Pattern, fade, level},
    timeline::Moment,
};
use gnostic_frames::{Vec3, add, dot, scale, sub};
use gnostic_navigation::Orbit;
use gnostic_reference::{Camera, Clip, Kind, Scene, Solid};
use gnostic_store::Fixtures;
use gnostic_workers::{Bricks, Key};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc,
    },
};

static SERIAL: AtomicU64 = AtomicU64::new(0);

/// Bytes of cell states kept in memory unless told otherwise.
pub const BUDGET: usize = 512 << 20;
/// Outer radii of the board's bodies in the heat model, in metres.
pub const RINGS: [f64; 3] = [5e-3, 12e-3, 30e-3];
/// The memory chip in the drawings.
const CHIP: &str = "U1";

/// A finished run with its reads in memory.
pub struct Run {
    pub dir: PathBuf,
    pub name: String,
    pub done: Finished,
    /// One recording for every moment.
    pub reads: Vec<Recording>,
    pub cycle: i64,
    /// Never given twice, so that states of different runs cannot be mistaken for each other.
    serial: u64,
}
impl Run {
    pub fn open(dir: &Path) -> Result<Self, String> {
        let done = Finished::open(dir)?;
        let r = &done.receipt;
        let setup = gnostic_experiments::board_read::Setup::new(&r.experiment, &r.derived, r.refine)?;
        let (cycle, one) = (setup.cycle(), out::wave(&setup)?);
        let reads = done.summary.moments.iter().map(|m| {
            let mut read = done.curves(m.tick, m.tick + cycle)?;
            // The bit on its trace is worked out from the read, not part of the log.
            if out::out(&setup, &one, &read, m.tick)? != m.sent {
                return Err(format!(
                    "{}: the bit that was sent is not the one the read found",
                    dir.display()
                ));
            }
            let names = out::CURVES.map(String::from);
            read.curves.extend(names.into_iter().zip(out::curves(&setup, &one, &m.sent, m.tick)));
            Ok(read)
        });
        let reads = reads.collect::<Result<Vec<_>, String>>()?;
        let name = dir.file_name().map_or("run".into(), |n| n.to_string_lossy().into_owned());
        Ok(Self { dir: dir.into(), name, done, reads, cycle, serial: SERIAL.fetch_add(1, Relaxed) })
    }
    pub fn moments(&self) -> &[Moment] {
        &self.done.summary.moments
    }
    pub fn film(&self) -> f64 {
        self.done.receipt.experiment.parameters["heat.h_W_m2K"]
    }
    /// Kelvin of all six bodies, from the die outwards, at `seconds`.
    pub fn kelvin(&self, seconds: f64) -> [f64; 6] {
        let w = &self.done.summary.warming;
        let k = w.partition_point(|r| r[0] < seconds).clamp(1, w.len().max(2) - 1);
        let (a, b) = (&w[k - 1], &w[k]);
        let s = ((seconds - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
        std::array::from_fn(|i| a[i + 1] + (b[i + 1] - a[i + 1]) * s)
    }
}

/// Which clock the playhead runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Span {
    /// Inside one read, solved in full.
    Read,
    /// The quarter of an hour of repeated reads.
    Warming,
}
/// The shown instant. It only ever points at recorded states.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clock {
    pub span: Span,
    pub moment: usize,
    /// Femtoseconds since the read began.
    pub inside: f64,
    pub seconds: f64,
    pub playing: bool,
    /// Relative rate, from 0.01 to 2.
    pub rate: f64,
    /// Part of the read that repeats, in femtoseconds.
    pub repeat: Option<[f64; 2]>,
}
impl Clock {
    /// Simulated seconds per second on the wall.
    pub fn ratio(&self) -> f64 {
        self.rate
            * match self.span {
                Span::Read => 2e-9,
                Span::Warming => 60.0,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    pub entity: u32,
    /// Copy in the drawing, and the row and column it stands for.
    pub copy: Option<[u32; 2]>,
    pub cell: Option<[u32; 2]>,
    pub at: Vec3,
    pub on_cut: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    /// As it would look under the lamps.
    Plain,
    Net,
    Heat,
    Cells,
    /// The parts of a memory cell, told apart by colour.
    Parts,
}
/// A place and an instant to come back to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub name: String,
    pub orbit: Orbit,
    pub cut: Option<Cut>,
    pub studio: Studio,
    pub pick: Option<Pick>,
    pub clock: Clock,
    pub look: Look,
}
struct Flight {
    from: (Orbit, Option<Cut>, Studio),
    to: (Orbit, Option<Cut>, Studio),
    gone: f64,
    takes: f64,
}
/// A branch being solved beside the interface.
pub struct Job {
    pub film: f64,
    pub says: Vec<String>,
    from: mpsc::Receiver<Result<String, Box<Result<Run, String>>>>,
}

pub struct Desk {
    pub stage: Stage,
    pub scene: Scene,
    /// The other one of two: what light shows, and what electrons do.
    spare: Option<Scene>,
    pub root: PathBuf,
    pub runs: Vec<Run>,
    /// Which of them is shown.
    pub shown: usize,
    pub comparison: Option<Comparison>,
    pub job: Option<Job>,
    pub orbit: Orbit,
    pub cut: Option<Cut>,
    pub studio: Studio,
    pub exposure: f64,
    flight: Option<Flight>,
    /// The stop the eye was last sent to, until it moves by hand.
    pub stop: Option<usize>,
    pub picked: Option<Pick>,
    pub look: Look,
    pub clock: Clock,
    pub bookmarks: Vec<Bookmark>,
    pub notice: Option<String>,
    /// Point held under the pointer while it scrolls, and seconds since the last step.
    held: Option<(Vec3, [f64; 2], f64)>,
    /// Where the lens is sharp just now. It is pulled to what is picked, or to the point the eye turns around.
    sharp: Vec3,
    /// Aspect ratio and width in physical pixels of the last frame.
    pub aspect: f64,
    pub width: f64,
    cells: Arc<RwLock<HashMap<u64, Arc<Cells>>>>,
    pub bricks: Bricks,
    pub level: u8,
    /// How far the picture is on its way to the next coarser level, from 0 to 1.
    pub fade: f32,
    /// For tests: a level to keep to whatever the distance, and whether levels blend.
    pub hold: Option<(u8, bool)>,
    /// Bricks of the picture, the most important first.
    pub visible: Vec<Key>,
}

fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn mix_box(a: &SoftBox, b: &SoftBox, s: f64) -> SoftBox {
    use std::f64::consts::PI;
    let m = |p: f64, q: f64| p + (q - p) * s;
    let turn = (b.turn - a.turn + PI).rem_euclid(2.0 * PI) - PI;
    SoftBox {
        turn: a.turn + turn * s,
        height: m(a.height, b.height),
        half: a.half * (b.half / a.half).powf(s),
        power: m(a.power, b.power),
    }
}

impl Desk {
    pub fn open(root: &Path, dirs: &[PathBuf], budget: usize) -> Result<Self, String> {
        let stage = Stage::read(&Fixtures::open(&root.join("fixtures"))?)?;
        let runs = dirs.iter().map(|d| Run::open(d)).collect::<Result<Vec<_>, _>>()?;
        if runs.is_empty() {
            return Err("name the folder of a finished run".into());
        }
        let first = stage.anchors[0].clone();
        let studio = Studio::around(&first.orbit, first.cut);
        let scene = stage.dressed(&first.orbit, &studio, first.cut);
        let spare = Some(stage.electrons(&first.orbit, &studio, first.cut));
        let cells: Arc<RwLock<HashMap<u64, Arc<Cells>>>> = Arc::default();
        let known = cells.clone();
        let make = Arc::new(move |k: Key, stop: &gnostic_workers::Stop| {
            let c = known.read().ok()?.get(&k.state)?.clone();
            c.brick(k.level, k.at, stop)
        });
        let mut desk = Self {
            root: root.into(),
            scene,
            spare,
            runs: vec![],
            shown: 0,
            comparison: None,
            job: None,
            orbit: first.orbit,
            cut: first.cut,
            studio,
            exposure: 1.0,
            flight: None,
            stop: Some(0),
            picked: None,
            look: Look::Plain,
            clock: Clock {
                span: Span::Read,
                moment: 0,
                inside: 0.0,
                seconds: 0.0,
                playing: false,
                rate: 1.0,
                repeat: None,
            },
            bookmarks: vec![],
            notice: None,
            held: None,
            sharp: first.orbit.focus,
            aspect: 1.6,
            width: 1280.0,
            cells,
            bricks: Bricks::new(3, budget, make),
            level: LEVELS - 1,
            fade: 0.0,
            hold: None,
            visible: vec![],
            stage,
        };
        runs.into_iter().try_for_each(|r| desk.add(r))?;
        desk.shown = 0;
        Ok(desk)
    }
    fn add(&mut self, r: Run) -> Result<(), String> {
        let e = &r.done.receipt.experiment.parameters;
        let n = self.stage.array.die.count;
        if e["dram.columns_n"] != n[1] as f64 {
            return Err(format!(
                "{} reads {} columns; the drawn array has {}",
                r.name, e["dram.columns_n"], n[1]
            ));
        }
        let ones = (e["dram.ones_ratio"] * n[1] as f64).round() as u32;
        let pattern = Pattern { rows: n[0], columns: n[1], ones };
        let setup = gnostic_experiments::board_read::Setup::new(
            &r.done.receipt.experiment,
            &r.done.receipt.derived,
            r.done.receipt.refine,
        )?;
        let run = self.runs.len();
        let mut all = self.cells.write().map_err(|_| "a worker died")?;
        for (k, m) in r.moments().iter().enumerate() {
            let c = Cells::of(&setup.design, &setup.timing, pattern, m);
            all.insert(Self::state(&r, k), Arc::new(c));
        }
        drop(all);
        if let Some(first) = self.runs.first() {
            match runs::compare(&first.done, &r.done) {
                Ok(c) => self.comparison = Some(c),
                Err(e) => {
                    self.notice = Some(format!("{} and {} cannot be compared: {e}", first.name, r.name))
                }
            }
        }
        self.runs.push(r);
        self.shown = run;
        Ok(())
    }
    /// The number that stands for a run at a moment in the cache.
    fn state(r: &Run, moment: usize) -> u64 {
        r.serial * 16 + moment as u64
    }
    pub fn run(&self) -> &Run {
        &self.runs[self.shown]
    }
    pub fn moment(&self) -> &Moment {
        &self.run().moments()[self.clock.moment]
    }
    /// The array at the shown moment.
    pub fn array(&self) -> Arc<Cells> {
        self.cells.read().expect("no writer panics")[&Self::state(self.run(), self.clock.moment)].clone()
    }
    /// A recorded curve of the current read at the playhead.
    pub fn read(&self, run: usize, name: &str) -> f64 {
        let r = &self.runs[run];
        let start = r.moments()[self.clock.moment].tick;
        r.reads[self.clock.moment].at(name, start + self.clock.inside as i64)
    }
    /// Seconds since the start of the run at the playhead.
    pub fn now(&self) -> f64 {
        match self.clock.span {
            Span::Read => self.moment().seconds + self.clock.inside * TICK_S,
            Span::Warming => self.clock.seconds,
        }
    }
    pub fn kelvin(&self, run: usize) -> [f64; 6] {
        self.runs[run].kelvin(self.now())
    }
    /// Lowest and highest of the heat scale: the same for every run and instant, so that colours can be compared.
    pub fn heat_scale(&self) -> [f64; 2] {
        let all = || self.runs.iter().flat_map(|r| r.done.summary.warming.iter());
        let low = all().flat_map(|w| w[1..].to_vec()).fold(f64::MAX, f64::min).floor();
        [low, all().map(|w| w[1]).fold(low + 1.0, f64::max).ceil()]
    }
    /// As it looks, through a lens. Values that are painted on stay sharp everywhere.
    pub fn camera(&self) -> Camera {
        match self.look {
            Look::Plain => photograph(&self.orbit, self.cut, Some(self.focus(0.0)), self.aspect),
            _ => camera(&self.orbit, self.aspect),
        }
    }
    /// Where the lens is sharp once `dt` more seconds have gone by.
    fn focus(&self, dt: f64) -> Vec3 {
        let pinhole = camera(&self.orbit, 1.0);
        let on_screen = |p: Vec3| {
            let d = sub(p, pinhole.eye);
            let z = dot(d, pinhole.into);
            let off = |v: Vec3| dot(d, v).abs() / (dot(v, v) * z);
            z > 0.0 && off(pinhole.right) < 1.0 && off(pinhole.up) < 1.0
        };
        let goal = self.picked.map(|p| p.at).filter(|p| on_screen(*p)).unwrap_or(self.orbit.focus);
        let off = sub(self.sharp, goal);
        let far = dot(off, off).sqrt() / self.orbit.distance;
        if !(1e-4..=0.3).contains(&far) { goal } else { add(goal, scale(off, (-dt / 0.12).exp())) }
    }

    // The eye.
    pub fn stops(&self) -> &[Anchor] {
        &self.stage.anchors
    }
    fn send(&mut self, orbit: Orbit, cut: Option<Cut>, studio: Studio) {
        let (a, b) = (&self.orbit, &orbit);
        let zoom = (b.distance / a.distance).log10().abs();
        let slide = sub(b.focus, a.focus);
        let slide = dot(slide, slide).sqrt() / a.distance.max(b.distance);
        let takes = (0.7 + 0.45 * zoom + 0.5 * slide.min(2.0)).min(4.0);
        self.flight = Some(Flight {
            from: (self.orbit, self.cut, self.studio),
            to: (orbit, cut, studio),
            gone: 0.0,
            takes,
        });
    }
    pub fn go(&mut self, stop: usize) {
        let a = self.stage.anchors[stop].clone();
        self.send(a.orbit, a.cut, Studio::around(&a.orbit, a.cut));
        self.stop = Some(stop);
        self.notice = None;
    }
    /// Choose what a stop is about, as a click on it would.
    pub fn pick_stop(&mut self, stop: usize) {
        let a = &self.stage.anchors[stop];
        let Some(entity) = self.stage.model.find(&a.entity) else { return };
        let cell = a.cell;
        // Some stops look at more than the part they are named after. Then the middle of the part counts, on the cut.
        let near = |s: &&Solid| s.id == entity && s.kind != Kind::Lattice;
        let apart = |s: &Solid| {
            let d = sub(s.centre, a.orbit.focus);
            dot(d, d)
        };
        let part = self.stage.model.solids.iter().filter(near).min_by(|p, q| apart(p).total_cmp(&apart(q)));
        let mut at = a.orbit.focus;
        if let Some(s) = part.filter(|s| {
            let (low, high) = s.bounds();
            (0..3).any(|k| at[k] < low[k] - 1e-6 || at[k] > high[k] + 1e-6)
        }) {
            at = s.centre;
            if let Some(c) = a.cut {
                at = add(at, scale(c.normal, dot(sub(c.at, at), c.normal)));
            }
        }
        self.picked = Some(Pick {
            entity,
            copy: cell.map(|c| self.stage.array.address(c)),
            cell,
            at,
            on_cut: a.cut.is_some(),
        });
    }
    pub fn flying(&self) -> bool {
        self.flight.is_some()
    }
    /// Jump to the end of a flight.
    pub fn land(&mut self) {
        if let Some(f) = self.flight.take() {
            (self.orbit, self.cut, self.studio) = f.to;
        }
        self.sharp = self.orbit.focus;
        self.sharp = self.focus(f64::MAX);
        self.dress();
    }
    /// Where a ray through a point of the picture ends, from -1 to 1 right and up. In double precision.
    pub fn see(&self, x: f64, y: f64) -> Option<Pick> {
        let ray = self.camera().ray(x, y);
        let hit = self.scene.hit(&ray, 1e-12, f64::MAX)?;
        let copy = hit.cell;
        Some(Pick {
            entity: self.scene.solids[hit.solid as usize].id,
            copy,
            cell: copy.map(|c| self.stage.array.address(c)),
            at: ray.at(hit.t),
            on_cut: hit.cut,
        })
    }
    pub fn click(&mut self, x: f64, y: f64) {
        self.picked = self.see(x, y).filter(|p| p.entity > 0).map(|p| self.under_mask(x, y, p).unwrap_or(p));
        self.notice = None;
    }
    /// The solder mask is clear. Where copper lies right under it, that is what one sees there and means.
    fn under_mask(&self, x: f64, y: f64, seen: Pick) -> Option<Pick> {
        // The mask is 20 um thick there.
        const DEEP: f64 = 30e-6;
        let ray = self.camera().ray(x, y);
        let top = self.scene.hit(&ray, 1e-12, f64::MAX)?;
        let part = |solid: u32| self.stage.entity(self.scene.solids[solid as usize].id);
        if part(top.solid)?.kind != "solder mask" {
            return None;
        }
        let mask = self.scene.solids[top.solid as usize].matter;
        let hit = self.scene.hit_without(&ray, top.t, f64::MAX, Some(mask))?;
        let at = ray.at(hit.t);
        let copper = (at[2] - seen.at[2]).abs() < DEEP && !part(hit.solid)?.net.is_empty();
        copper.then(|| Pick { entity: self.scene.solids[hit.solid as usize].id, at, on_cut: false, ..seen })
    }
    /// Look at the picked point from where the eye is, closer if it is far away.
    pub fn centre(&mut self) {
        let Some(p) = self.picked else { return };
        let to = Orbit { focus: p.at, distance: self.orbit.distance * 0.35, ..self.orbit };
        self.send(to, self.cut, self.studio);
        self.stop = None;
    }
    fn by_hand(&mut self) {
        if let Some(f) = self.flight.take() {
            // Whatever cut was on its way arrives; the eye stays where the hand caught it.
            self.cut = f.to.1;
        }
        self.stop = None;
    }
    pub fn turn(&mut self, dx: f64, dy: f64) {
        self.by_hand();
        self.orbit = self.orbit.turned(-dx, -dy);
    }
    pub fn slide(&mut self, dx: f64, dy: f64) {
        self.by_hand();
        self.orbit = self.orbit.slid(dx, dy, self.width);
    }
    /// Zoom about whatever is under the pointer. Successive steps keep to the point the first one found.
    pub fn zoom(&mut self, factor: f64, x: f64, y: f64) {
        self.by_hand();
        let at = match self.held {
            Some((p, q, age)) if q == [x, y] && age < 0.4 => p,
            _ => self.see(x, y).map_or_else(
                || add(self.orbit.eye(), scale(self.orbit.along(x, y, self.aspect), self.orbit.distance)),
                |p| p.at,
            ),
        };
        self.held = Some((at, [x, y], 0.0));
        let before = self.orbit.distance;
        self.orbit = self.orbit.zoomed(factor, at);
        if self.orbit.distance == before {
            self.notice = Some(if factor < 1.0 {
                "The nearest point: nothing smaller is modelled here.".into()
            } else {
                "The farthest point.".into()
            });
        }
    }
    /// A section through the picked point, or the focus, that faces the eye or lies level.
    pub fn section(&mut self, level: bool) {
        let at = self.picked.map_or(self.orbit.focus, |p| p.at);
        let back = self.orbit.back();
        let normal = if level {
            [0.0, 0.0, if back[2] < 0.0 { -1.0 } else { 1.0 }]
        } else {
            // Upright, along whichever axis of the board the eye is nearest to.
            let k = (back[1].abs() >= back[0].abs()) as usize;
            let mut n = [0.0; 3];
            n[k] = back[k].signum();
            n
        };
        self.cut = Some(Cut { at, normal });
        self.dress();
    }
    pub fn move_cut(&mut self, metres: f64) {
        if let Some(c) = &mut self.cut {
            c.at = add(c.at, scale(c.normal, metres));
        }
        self.dress();
    }
    pub fn mark(&mut self) {
        let name = match (self.picked, self.stop) {
            (Some(p), _) => self.name(p.entity).to_string(),
            (_, Some(s)) => self.stage.anchors[s].name.to_string(),
            _ => "View".into(),
        };
        let name = format!("{name}, {}", self.instant());
        self.bookmarks.push(Bookmark {
            name,
            orbit: self.orbit,
            cut: self.cut,
            studio: self.studio,
            pick: self.picked,
            clock: Clock { playing: false, ..self.clock },
            look: self.look,
        });
    }
    pub fn recall(&mut self, k: usize) {
        let b = self.bookmarks[k].clone();
        self.send(b.orbit, b.cut, b.studio);
        (self.stop, self.picked, self.clock, self.look) = (None, b.pick, b.clock, b.look);
    }
    /// The next stop along the net of the picked part: for the supply towards the memory, for the bit away from it.
    pub fn along_net(&self) -> Option<usize> {
        let net = self.net()?;
        let on: Vec<usize> = (0..self.stage.anchors.len())
            .filter(|k| {
                let id = self.stage.model.find(&self.stage.anchors[*k].entity);
                id.and_then(|id| self.stage.entity(id)).is_some_and(|e| e.net == net)
            })
            .collect();
        let here = self.stop.filter(|s| on.contains(s));
        match here {
            Some(s) => on.iter().copied().find(|k| *k > s),
            None => on.first().copied(),
        }
    }
    /// Middle of a stop's own cell, on the capacitor that stores its charge.
    pub fn cell_spot(&self, stop: usize) -> Option<Vec3> {
        let a = &self.stage.anchors[stop];
        self.stage.array.part(self.stage.model.find(&a.entity)?, a.cell?)
    }
    pub fn name(&self, id: u32) -> &str {
        self.stage.entity(id).map_or("nothing", |e| &e.name)
    }
    /// Whether a pick means the array and not one of its cells.
    pub fn whole_array(&self, p: Pick) -> bool {
        p.cell.is_none() && self.stage.entity(p.entity).is_some_and(|e| e.kind == "cell")
    }
    pub fn net(&self) -> Option<&str> {
        let e = self.stage.entity(self.picked?.entity)?;
        (!e.net.is_empty() && e.kind != "cell").then_some(e.net.as_str())
    }

    // Time.
    pub fn choose_moment(&mut self, k: usize) {
        self.clock.moment = k.min(self.run().moments().len() - 1);
        self.clock.seconds = self.moment().seconds;
    }
    pub fn seek(&mut self, inside: f64) {
        self.clock.span = Span::Read;
        self.clock.inside = inside.clamp(0.0, self.run().cycle as f64);
        self.clock.playing = false;
    }
    pub fn seek_warming(&mut self, seconds: f64) {
        self.clock.span = Span::Warming;
        let end = self.run().done.receipt.until_s;
        self.clock.seconds = seconds.clamp(0.0, end);
        // The full read that this instant comes after.
        let done = self.run().moments().iter().rposition(|m| m.seconds <= self.clock.seconds + 1e-6);
        self.clock.moment = done.unwrap_or(0);
    }
    /// To the next or the previous accepted step of the solver.
    pub fn step(&mut self, forward: bool) {
        self.clock.playing = false;
        self.clock.span = Span::Read;
        let start = self.moment().tick;
        let c = &self.run().reads[self.clock.moment].curves["dram.vdd"];
        let now = start + self.clock.inside.round() as i64;
        let next = if forward { c.iter().find(|p| p.0 > now) } else { c.iter().rev().find(|p| p.0 < now) };
        if let Some(p) = next {
            self.clock.inside = (p.0 - start) as f64;
        }
    }
    /// The shown instant in words.
    pub fn instant(&self) -> String {
        match self.clock.span {
            Span::Read => {
                format!(
                    "{:.2} ns into the read at {} s",
                    self.clock.inside * 1e-6,
                    self.moment().seconds.round()
                )
            }
            Span::Warming => format!("{:.0} s", self.clock.seconds),
        }
    }

    /// Move whatever moves by `dt` seconds of the wall. True while something does.
    pub fn tick(&mut self, dt: f64) -> bool {
        if let Some(h) = &mut self.held {
            h.2 += dt;
        }
        let mut moving = false;
        if let Some(f) = &mut self.flight {
            f.gone += dt;
            let s = ease(f.gone / f.takes);
            self.orbit = f.from.0.between(&f.to.0, s);
            self.studio = Studio {
                key: mix_box(&f.from.2.key, &f.to.2.key, s),
                fill: mix_box(&f.from.2.fill, &f.to.2.fill, s),
                glow: f.from.2.glow + (f.to.2.glow - f.from.2.glow) * s,
                aim: [0, 1, 2].map(|k| f.from.2.aim[k] + (f.to.2.aim[k] - f.from.2.aim[k]) * s),
                // By equal shares, since it goes from half a metre to a centimetre.
                far: f.from.2.far * (f.to.2.far / f.from.2.far).powf(s),
            };
            if f.gone >= f.takes {
                self.land();
            }
            moving = true;
        }
        if self.clock.playing {
            let by = dt * self.clock.ratio();
            match self.clock.span {
                Span::Read => {
                    let [low, high] = self.clock.repeat.unwrap_or([0.0, self.run().cycle as f64]);
                    let next = self.clock.inside + by / TICK_S;
                    // Back to the recorded start, never backwards through the physics.
                    self.clock.inside = if next >= high || next < low { low } else { next };
                }
                Span::Warming => {
                    let end = self.run().done.receipt.until_s;
                    let next = self.clock.seconds + by;
                    self.seek_warming(next);
                    self.clock.playing = next < end;
                }
            }
        }
        let sharp = self.focus(dt);
        moving |= self.look == Look::Plain && sharp != self.sharp;
        self.sharp = sharp;
        self.hear();
        self.dress();
        moving || self.clock.playing || self.job.is_some()
    }
    /// Whether the picture is made with electrons.
    pub fn by_electrons(&self) -> bool {
        self.scene.beam.is_some()
    }
    /// Lamps and cuts of the scene as they stand now. Close up, electrons take the place of light from one frame to the
    /// next: nothing in between would be true.
    fn dress(&mut self) {
        let close = by_electrons(&self.orbit);
        if close != self.by_electrons()
            && let Some(other) = &mut self.spare
        {
            std::mem::swap(&mut self.scene, other);
        }
        if close {
            let cut = self.flight.as_ref().map_or(self.cut, |f| f.to.1);
            self.scene.beam = Some(beam(&self.orbit, cut));
        }
        (self.scene.lights, self.scene.sky) = self.stage.lights(&self.studio);
        let clip = |c: Cut, out: f64| Clip { at: add(c.at, scale(c.normal, out)), normal: c.normal };
        self.scene.clips = match &self.flight {
            None => self.cut.iter().map(|c| clip(*c, 0.0)).collect(),
            Some(f) if f.from.1 == f.to.1 => f.to.1.iter().map(|c| clip(*c, 0.0)).collect(),
            Some(f) => {
                // The new cut slides in before the old one leaves, so that the eye stays in the open.
                let s = f.gone / f.takes;
                let far = 1.5 * f.from.0.distance.max(f.to.0.distance);
                let both = f.to.1.is_some() && f.from.1.is_some();
                let new = f.to.1.map(|c| clip(c, far * (1.0 - ease(s / 0.55)).powi(2)));
                let leaves = if both { 0.55 } else { 0.35 };
                let gone = ease((s - leaves) / (1.0 - leaves)).powi(2);
                let old = f.from.1.filter(|_| gone < 1.0).map(|c| clip(c, far * gone));
                old.into_iter().chain(new).collect()
            }
        };
        self.stage.furnish(&mut self.scene, &self.orbit);
    }

    // Interventions.
    /// Repeat the same reads with another cooling, beside the interface.
    pub fn cool(&mut self, film: f64) {
        if self.job.is_some() {
            return;
        }
        let parent = self.runs[0].dir.clone();
        let name = format!("{}-h{film}", self.runs[0].name);
        let dir = parent.with_file_name(&name);
        if let Some(k) = self.runs.iter().position(|r| r.dir == dir) {
            self.shown = k;
            return;
        }
        let (tx, from) = mpsc::channel();
        let root = self.root.clone();
        std::thread::spawn(move || {
            let say = |t: &str| _ = tx.send(Ok(t.to_string()));
            let made = || -> Result<Run, String> {
                if !dir.join("summary.json").exists() {
                    let set = [("heat.h_W_m2K".to_string(), film)];
                    runs::branch(&parent, &set, &Origin::here(&root)?, &dir, say)?;
                }
                Run::open(&dir)
            };
            _ = tx.send(Err(Box::new(made())));
        });
        self.job = Some(Job { film, says: vec![], from });
    }
    fn hear(&mut self) {
        let Some(job) = &mut self.job else { return };
        let end = loop {
            match job.from.try_recv() {
                Ok(Ok(line)) => job.says.push(line),
                Ok(Err(end)) => break *end,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    break Err("the solver stopped without a word".into());
                }
            }
        };
        self.job = None;
        // One branch at a time stands beside the first run. Its states are forgotten with it.
        if end.is_ok() && self.runs.len() > 1 {
            let stays = self.runs[0].serial;
            self.runs.truncate(1);
            (self.shown, self.comparison) = (0, None);
            self.bricks.forget(|k| k.state / 16 != stays);
            if let Ok(mut all) = self.cells.write() {
                all.retain(|k, _| k / 16 == stays);
            }
        }
        // The last valid run stays on the desk if this failed.
        if let Err(e) = end.and_then(|r| self.add(r)) {
            self.notice = Some(format!("The branch failed: {e}. The first run is unchanged."));
        }
    }

    // Streaming.
    /// Decide which bricks the picture needs. True when some are still on their way.
    pub fn stream(&mut self) -> bool {
        self.visible.clear();
        if self.look != Look::Cells {
            self.bricks.want(vec![], vec![]);
            return false;
        }
        let pitch = self.stage.array.die.pitch;
        let state = Self::state(self.run(), self.clock.moment);
        let (nx, ny) = (28, 16);
        let mut seen: Vec<([u32; 2], f64)> = vec![];
        let camera = self.camera();
        for j in 0..ny {
            for i in 0..nx {
                let x = (i as f64 + 0.5) / nx as f64 * 2.0 - 1.0;
                let y = 1.0 - (j as f64 + 0.5) / ny as f64 * 2.0;
                let ray = camera.ray(x, y);
                let Some(hit) = self.scene.hit(&ray, 1e-12, f64::MAX) else { continue };
                let Some(copy) = hit.cell else { continue };
                seen.push((self.stage.array.address(copy), hit.t));
            }
        }
        let top = Key { state, level: LEVELS - 1, at: [0, 0] };
        let mut wanted: Vec<Key> = vec![];
        if let Some(near) = seen.iter().map(|s| s.1).min_by(f64::total_cmp) {
            let wide = 2.0 * (self.orbit.wide / 2.0).tan() / self.width;
            let cell = pitch[0].min(pitch[1]) / (near * wide);
            let (fits, blend) = self.hold.unwrap_or((level(self.level, cell), true));
            self.level = fits;
            self.fade = if blend { fade(self.level, cell) as f32 } else { 0.0 };
            let bricks = |l: u8| [0, 1].map(|k| self.stage.array.die.count[k].div_ceil(1 << l).div_ceil(64));
            // Coarse levels first, so that something is there early; each with a margin of neighbours.
            for l in (self.level..LEVELS - 1).rev() {
                let n = bricks(l);
                let mut here: HashMap<[u16; 2], u32> = HashMap::new();
                for (cell, _) in &seen {
                    let b = [0, 1].map(|k| (cell[k] >> l) / 64);
                    *here.entry(b.map(|v| v as u16)).or_default() += 8;
                    for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let c = [b[0] as i32 + dx, b[1] as i32 + dy];
                        if c[0] >= 0 && c[1] >= 0 && (c[0] as u32) < n[0] && (c[1] as u32) < n[1] {
                            *here.entry(c.map(|v| v as u16)).or_default() += 1;
                        }
                    }
                }
                let mut here: Vec<_> = here.into_iter().collect();
                here.sort_by_key(|(at, n)| (std::cmp::Reverse(*n), *at));
                wanted.extend(here.into_iter().take(200).map(|(at, _)| Key { state, level: l, at }));
            }
        }
        self.bricks.want(wanted.clone(), vec![top]);
        self.bricks.take();
        self.visible = std::iter::once(top).chain(wanted).collect();
        self.bricks.pending() > 0
    }
    /// Voltages of the open row as shares of the supply, for the overlay.
    pub fn row_volts(&self) -> ([f32; 4], f32) {
        let supply = self.run().done.receipt.experiment.parameters["supply.voltage_V"];
        if self.clock.span == Span::Warming {
            return ([1.0, 0.0, 0.5, 0.5], 0.0);
        }
        let v = |n: &str| (self.read(self.shown, n) / supply) as f32;
        let word = self.read(self.shown, "dram.word line") / 2.5;
        ([v("dram.cell0"), v("dram.cell1"), v("dram.BL0"), v("dram.BL1")], word as f32)
    }
    pub fn chip(&self) -> [f64; 2] {
        let id = self.stage.model.find(&format!("{CHIP} die"));
        let s = self.stage.model.solids.iter().find(|s| Some(s.id) == id);
        s.map_or([0.0; 2], |s| [s.centre[0], s.centre[1]])
    }
    pub fn open_row(&self) -> u32 {
        OPEN
    }
}
