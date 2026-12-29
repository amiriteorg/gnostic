//! Everything the observer has done and is looking at. Input arrives as `Command`s and nothing here draws, so
//! the whole journey can be replayed in a test.
use gnostic_navigation::{Bookmark, Flight, View, Viewport};
use gnostic_rings::{
    ASSUMPTIONS, Action, Film, Observable, Rings, RingsState,
    model::PLATE,
    scene::{self, Body, LIMITS, Request, Uniforms},
};
use gnostic_store::{
    Backend, Check, Diagnostic, History, Model, Receipt, Replay, Sealed,
    receipt::{REPLAY_TOLERANCE, SCHEMA},
};
use gnostic_world::{FramePoint, Mode, Probe, RunId, Snapshot, Support, show};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

/// A pick within this many layout points of a dark ring lands on the ring.
const SNAP: f64 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Look(Mode),
    /// Select what is under a pixel.
    Pick([f64; 2]),
    SelectRing(u32),
    /// Fix a bookmark to the plate at the selection.
    Lock,
    Remove(usize),
    GoTo(usize),
    Track(bool),
    GoToTracked,
    Zoom {
        at: [f64; 2],
        factor: f64,
    },
    Pan([f64; 2]),
    Orbit {
        tilt: f64,
        turn: f64,
    },
    /// Show a change without recording it, while a control is being dragged.
    Try(Action),
    /// Record a change as a new run.
    Commit(Action),
    Show(RunId),
    Compare(bool),
    /// Move the comparison divider, as a fraction of the width.
    Divide(f64),
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub point: FramePoint,
    /// The dark ring it was placed on, in the run where it was placed.
    pub ring: Option<u32>,
    /// Width of a pixel when it was picked. `None` when the place was computed instead of pointed at.
    pub blur: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub bookmark: Bookmark,
    pub ring: Option<u32>,
    pub blur: Option<f64>,
}

/// The part of a session a receipt keeps besides the runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub run: RunId,
    pub view: View,
    pub overhead: View,
    pub mode: Mode,
    pub selected: Option<Selection>,
    pub marks: Vec<Mark>,
    pub tracked: Option<u32>,
    pub divider: Option<f64>,
}

pub struct Reading {
    pub body: Body,
    pub point: FramePoint,
    pub radius: f64,
    /// Pixel width at the time of reading, which bounds how well the position is known.
    pub pixel: f64,
    pub probes: Vec<Probe<Observable>>,
}

struct Move {
    flight: Flight,
    seconds: f64,
    elapsed: f64,
}

pub struct Session {
    pub history: History<Rings>,
    pub viewport: Viewport,
    pub view: View,
    pub mode: Mode,
    pub run: RunId,
    pub selected: Option<Selection>,
    pub marks: Vec<Mark>,
    pub tracked: Option<u32>,
    /// Place of the comparison divider while comparing.
    pub divider: Option<f64>,
    /// The last refusal or limit reached, for the observer.
    pub notice: Option<String>,
    pub still: bool,
    overhead: View,
    trial: Option<RingsState>,
    moving: Option<Move>,
}

pub fn opening_view() -> View {
    View { target: FramePoint { frame: PLATE, at: [0.0; 3] }, field: 0.012, tilt: 0.0, azimuth: 0.0 }
}

impl Default for Session {
    fn default() -> Self {
        let history = History::new(RingsState::default()).expect("the reference case is valid");
        Self::with(history)
    }
}

impl Session {
    fn with(history: History<Rings>) -> Self {
        Self {
            run: history.first().run,
            history,
            viewport: Viewport { width: 1280.0, height: 800.0, ratio: 1.0 },
            view: opening_view(),
            overhead: opening_view(),
            mode: Mode::Instrument,
            selected: None,
            marks: vec![],
            tracked: None,
            divider: None,
            notice: None,
            still: false,
            trial: None,
            moving: None,
        }
    }

    pub fn snapshot(&self) -> &Snapshot<RingsState> {
        self.history.get(self.run).expect("the shown run is always in the history")
    }
    /// What is on screen: the recorded state, or the change being tried.
    pub fn state(&self) -> &RingsState {
        self.trial.as_ref().unwrap_or(&self.snapshot().state)
    }
    pub fn is_trying(&self) -> bool {
        self.trial.is_some()
    }
    pub fn film(&self) -> Film {
        self.state().film()
    }
    /// The state a change is compared with: the parent run, or the recorded state while a change is tried.
    pub fn before(&self) -> Option<&Snapshot<RingsState>> {
        if self.is_trying() { Some(self.snapshot()) } else { self.history.get(self.snapshot().parent?) }
    }
    pub fn comparing(&self) -> Option<(&Snapshot<RingsState>, f64)> {
        Some((self.before()?, self.divider?))
    }
    /// The ring being discussed: tracked, else the selected one, else the last bookmark's.
    pub fn ring(&self) -> Option<u32> {
        self.tracked.or_else(|| self.selected?.ring).or_else(|| self.marks.last()?.ring)
    }
    /// The film whose rings are drawn at a horizontal pixel position.
    pub fn film_at(&self, x: f64) -> Film {
        match self.comparing() {
            Some((b, d)) if x < d * self.viewport.width => b.state.film(),
            _ => self.film(),
        }
    }
    pub fn is_moving(&self) -> bool {
        self.moving.is_some()
    }
    pub fn uniforms(&self) -> Uniforms {
        Uniforms::new(Request {
            view: &self.view,
            viewport: self.viewport,
            state: self.state(),
            before: self.comparing().map(|(b, d)| (&b.state, d * self.viewport.width)),
            paint_field: self.mode == Mode::Field,
            average: true,
        })
    }

    pub fn apply(&mut self, command: Command) {
        self.notice = None;
        if let Err(problem) = self.try_apply(command) {
            self.notice = Some(problem.to_string());
        }
    }

    fn try_apply(&mut self, command: Command) -> Result<(), Diagnostic> {
        match command {
            Command::Look(Mode::Instrument) => {
                self.mode = Mode::Instrument;
                self.fly(self.overhead);
            }
            Command::Look(mode) => {
                self.mode = mode;
                if self.view.tilt < 1.5 || self.is_moving() {
                    self.dive();
                }
            }
            Command::Pick(px) => {
                let film = self.film_at(px[0]);
                let (_, point) = scene::pick(&film, &self.view, self.viewport, px)
                    .ok_or_else(|| Diagnostic::new("selection", "there is no glass there"))?;
                self.selected = Some(self.snapped(&film, point));
            }
            Command::SelectRing(order) => {
                let place = self.on_ring(order)?;
                self.selected = Some(place);
                if self.mode != Mode::Instrument {
                    self.dive();
                }
            }
            Command::Lock => {
                let s = self.selected.ok_or_else(|| Diagnostic::new("bookmark", "select a point first"))?;
                let [x, y, _] = s.point.at;
                let letter = |i: usize| char::from(b'A' + (i % 26) as u8).to_string();
                let used = |n: &String| self.marks.iter().any(|m| m.bookmark.name == *n);
                let name = (0..26).map(letter).find(|n| !used(n));
                let name = name.ok_or_else(|| Diagnostic::new("bookmark", "26 is the most this holds"))?;
                let point = FramePoint { frame: PLATE, at: [x, y, 0.0] };
                let bookmark = Bookmark { name, body: "plate".into(), point };
                self.marks.push(Mark { bookmark, ring: s.ring, blur: s.blur });
            }
            Command::Remove(i) if i < self.marks.len() => _ = self.marks.remove(i),
            Command::GoTo(i) if i < self.marks.len() => {
                let m = &self.marks[i];
                self.centre_on(Selection { point: m.bookmark.point, ring: m.ring, blur: m.blur });
            }
            Command::Remove(_) | Command::GoTo(_) => {
                return Err(Diagnostic::new("bookmark", "it no longer exists"));
            }
            Command::Track(true) => {
                let none = || Diagnostic::new("tracking", "select a dark ring first");
                self.tracked = Some(self.ring().ok_or_else(none)?);
            }
            Command::Track(false) => self.tracked = None,
            Command::GoToTracked => {
                let order = self.tracked.ok_or_else(|| Diagnostic::new("tracking", "nothing is tracked"))?;
                self.centre_on(self.on_ring(order)?);
            }
            Command::Zoom { at, factor } => {
                self.moving = None;
                let used = self.view.zoom(self.viewport, at, factor, LIMITS);
                if (used - 1.0).abs() < 1e-9 {
                    let end = if factor < 1.0 { "closest" } else { "widest" };
                    return Err(Diagnostic::new(
                        "zoom",
                        format!("this is the {end} view the model supports"),
                    ));
                }
                self.keep_near_glass();
            }
            Command::Pan(delta) => {
                self.moving = None;
                self.view.pan(self.viewport, delta);
                self.keep_near_glass();
            }
            Command::Orbit { tilt, turn } => {
                self.moving = None;
                if self.view.tilt == 0.0 {
                    self.overhead = self.view;
                }
                let pivot = self.view.target.at;
                self.view.orbit(pivot, self.view.tilt + tilt, self.view.azimuth + turn);
                self.mode = match (self.view.tilt, self.mode) {
                    (0.0, _) => Mode::Instrument,
                    (_, Mode::Instrument) => Mode::Section,
                    (_, m) => m,
                };
            }
            Command::Try(action) => {
                self.trial = Some(Rings::intervene(&self.snapshot().state, action)?);
            }
            Command::Commit(action) => {
                self.trial = None;
                let next = Rings::intervene(&self.snapshot().state, action)?;
                if next != self.snapshot().state {
                    self.run = self.history.fork(self.run, next)?;
                }
            }
            Command::Show(id) => {
                let missing = || Diagnostic::new("run", "it is not in this history");
                self.run = self.history.get(id).ok_or_else(missing)?.run;
                self.trial = None;
            }
            Command::Compare(false) => self.divider = None,
            Command::Compare(true) => {
                self.divider = Some(0.5);
                if self.before().is_none() {
                    self.divider = None;
                    return Err(Diagnostic::new("comparison", "change the lift or the light first"));
                }
            }
            Command::Divide(x) => {
                if self.divider.is_some() {
                    self.divider = Some(x.clamp(0.02, 0.98));
                }
            }
            Command::Reset => {
                self.mode = Mode::Instrument;
                self.overhead = opening_view();
                self.fly(opening_view());
            }
        }
        Ok(())
    }

    fn on_ring(&self, order: u32) -> Result<Selection, Diagnostic> {
        let run = self.snapshot();
        let film = self.film();
        let Some(r) = film.dark_radius(order) else {
            let probe = Rings::sample(run, Support::Specimen, &Observable::DarkRadius { order })?;
            return Err(Diagnostic::new("ring", probe.validity));
        };
        // Stay in the direction already being looked at.
        let angle = self.anchor().map_or(0.0, |[x, y, _]| y.atan2(x));
        let point = FramePoint { frame: PLATE, at: [r * angle.cos(), r * angle.sin(), 0.0] };
        Ok(Selection { point, ring: Some(order), blur: None })
    }

    /// A picked point, moved onto a dark ring if one passes within a few points of it.
    fn snapped(&self, film: &Film, point: FramePoint) -> Selection {
        let pixel = self.view.per_pixel(self.viewport);
        let [x, y, z] = point.at;
        let r = x.hypot(y);
        let near = film.nearest_dark(r).filter(|(m, ring)| {
            // Towards the rim the rings crowd together, and a snap there would pick one at random.
            let spacing = film.dark_radius(m + 1).map_or(f64::INFINITY, |n| n - ring);
            let reach = (SNAP * self.viewport.ratio * pixel).min(0.3 * spacing);
            (r - ring).abs() < reach && spacing > 6.0 * pixel && self.view.tilt == 0.0
        });
        match near {
            Some((m, ring)) => {
                let k = if r > 0.0 { ring / r } else { 0.0 };
                let at = [x * k, y * k, z];
                Selection { point: FramePoint { at, ..point }, ring: Some(m), blur: None }
            }
            None => Selection { point, ring: None, blur: Some(pixel) },
        }
    }

    fn anchor(&self) -> Option<[f64; 3]> {
        self.selected.map(|s| s.point.at).or_else(|| Some(self.marks.last()?.bookmark.point.at))
    }

    /// Fly into a true-scale section through the selected point, along the radius there.
    fn dive(&mut self) {
        if self.view.tilt == 0.0 && !self.is_moving() {
            self.overhead = self.view;
        }
        let [x, y, _] = self.anchor().unwrap_or(self.view.target.at);
        let r = x.hypot(y).min(self.film().clear);
        let gap = self.film().gap(r);
        // The gap takes a bit under a third of the height, and all of a wave fits when it is closed.
        let height = (gap / 0.3).max(1.2e-6);
        let to = View {
            target: FramePoint { frame: PLATE, at: [x, y, 0.5 * gap] },
            field: (height * self.viewport.width / self.viewport.height).min(LIMITS.widest),
            tilt: FRAC_PI_2,
            azimuth: if r > 0.0 { y.atan2(x) } else { 0.0 },
        };
        self.fly(to);
    }
    /// Bring a place to the centre of whichever view is open.
    fn centre_on(&mut self, place: Selection) {
        self.selected = Some(place);
        if self.mode == Mode::Instrument {
            let [x, y, _] = place.point.at;
            let mut to = self.view;
            to.target.at = [x, y, 0.0];
            self.fly(to);
        } else {
            self.dive();
        }
    }
    fn fly(&mut self, to: View) {
        let flight = Flight { from: self.view, to };
        let depth = (flight.from.field / to.field).ln().abs();
        if self.still || flight.from == to {
            self.view = to;
            self.moving = None;
        } else {
            self.moving = Some(Move { flight, seconds: (0.5 + 0.25 * depth).min(2.4), elapsed: 0.0 });
        }
    }
    /// Move a flight on. Returns whether the picture is still changing.
    pub fn tick(&mut self, seconds: f64) -> bool {
        let Some(m) = &mut self.moving else { return false };
        m.elapsed += seconds;
        let t = m.elapsed / m.seconds;
        self.view = m.flight.at(t);
        if t >= 1.0 {
            self.moving = None;
        }
        self.is_moving()
    }
    /// Never let the specimen be lost off screen.
    fn keep_near_glass(&mut self) {
        let reach = 1.2 * self.film().clear;
        let at = &mut self.view.target.at;
        let r = at[0].hypot(at[1]);
        if r > reach {
            (at[0], at[1]) = (at[0] * reach / r, at[1] * reach / r);
        }
        at[2] = at[2].clamp(-reach, reach);
    }

    /// Everything the model can say about what is under a pixel.
    pub fn inspect(&self, px: [f64; 2]) -> Result<Reading, Diagnostic> {
        let compared =
            self.comparing().filter(|(_, d)| px[0] < d * self.viewport.width).map(|(b, _)| b.clone());
        let trial = self.trial.map(|s| Rings::snapshot(Some(self.run), s)).transpose()?;
        let run = compared.or(trial).unwrap_or_else(|| self.snapshot().clone());
        let film = run.state.film();
        let (body, point) = scene::pick(&film, &self.view, self.viewport, px)
            .ok_or_else(|| Diagnostic::new("inspection", "nothing is modelled here"))?;
        let pixel = self.view.per_pixel(self.viewport);
        let main = match body {
            Body::PlateSurface => {
                (Support::Square { at: point, width: pixel }, Observable::ReflectedFraction)
            }
            _ => (Support::Point(point), Observable::FieldIntensity),
        };
        let probes = [main, (Support::Point(point), Observable::Gap)]
            .iter()
            .map(|(support, o)| Rings::sample(&run, *support, o))
            .collect::<Result<_, _>>()?;
        Ok(Reading { body, point, radius: point.at[0].hypot(point.at[1]), pixel, probes })
    }

    /// Gap and reflected fraction at a bookmark, and the radius of its ring, in one run.
    pub fn at_mark(&self, run: &Snapshot<RingsState>, mark: &Mark) -> Vec<Probe<Observable>> {
        let at = Support::Point(mark.bookmark.point);
        let ring =
            self.tracked.or(mark.ring).map(|order| (Support::Specimen, Observable::DarkRadius { order }));
        [(at, Observable::Gap), (at, Observable::ReflectedFraction)]
            .into_iter()
            .chain(ring)
            .map(|(s, o)| Rings::sample(run, s, &o).expect("bookmarks are placed inside the aperture"))
            .collect()
    }

    pub fn receipt(&self, backend: Backend, checks: &[Check]) -> Sealed<Rings, Saved> {
        let probes = self.history.runs().iter();
        let probes = probes.flat_map(|r| self.marks.iter().flat_map(move |m| self.at_mark(r, m))).collect();
        Receipt {
            schema: SCHEMA.into(),
            pack: Rings::NAME.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            backend,
            assumptions: ASSUMPTIONS.map(String::from).into(),
            seeds: vec![],
            replay_tolerance: REPLAY_TOLERANCE,
            log: vec!["Readings come from the closed-form model on the CPU, not from the picture.".into()],
            runs: self.history.runs().to_vec(),
            probes,
            checks: checks.to_vec(),
            view: Some(Saved {
                run: self.run,
                view: self.view,
                overhead: self.overhead,
                mode: self.mode,
                selected: self.selected,
                marks: self.marks.clone(),
                tracked: self.tracked,
                divider: self.divider,
            }),
        }
        .seal()
    }

    /// Replace this session with a recorded one, after recomputing every reading in it.
    pub fn reopen(&mut self, text: &str) -> Result<Replay, Diagnostic> {
        let sealed = Sealed::<Rings, Saved>::from_json(text)?;
        let (history, replay) = sealed.replay()?;
        let mut next = Self { viewport: self.viewport, still: self.still, ..Self::with(history) };
        if let Some(v) = sealed.receipt.view {
            let refuse = |why: &str| Err(Diagnostic::new("view", why));
            let places = v.marks.iter().map(|m| m.bookmark.point).chain(v.selected.map(|s| s.point));
            if next.history.get(v.run).is_none() {
                return refuse("the run it shows is missing");
            }
            for view in [&v.view, &v.overhead] {
                let numbers = [view.field, view.tilt, view.azimuth];
                let ok = numbers.iter().chain(&view.target.at).all(|n| n.is_finite())
                    && (LIMITS.closest..=LIMITS.widest).contains(&view.field)
                    && (0.0..=FRAC_PI_2).contains(&view.tilt)
                    && view.target.frame == PLATE;
                if !ok {
                    return refuse("its camera is out of range");
                }
            }
            for p in places {
                Rings::sample(next.history.first(), Support::Point(p), &Observable::Gap)?;
            }
            next.divider = v.divider.map(|d| d.clamp(0.02, 0.98));
            (next.run, next.view, next.overhead, next.mode) = (v.run, v.view, v.overhead, v.mode);
            (next.selected, next.marks, next.tracked) = (v.selected, v.marks, v.tracked);
        }
        *self = next;
        Ok(replay)
    }

    /// The state in words, for screen readers.
    pub fn summary(&self) -> String {
        let f = self.film();
        let mut out = format!(
            "{} view, field {} wide. Light {}, lens lifted {}.",
            self.mode.label(),
            show::length(self.view.field, 3),
            show::length(f.wavelength, 4),
            show::length(f.lift, 4)
        );
        if let Some(s) = self.selected {
            let r = s.point.at[0].hypot(s.point.at[1]);
            let name = s.ring.map_or("Point".into(), |m| format!("Dark ring {m} position"));
            out += &format!(" {name} selected at radius {}.", show::length(r, 4));
        }
        for m in &self.marks {
            let r = m.bookmark.point.at[0].hypot(m.bookmark.point.at[1]);
            out += &format!(
                " Bookmark {}: gap {}, {} percent reflected.",
                m.bookmark.name,
                show::length(f.gap(r), 5),
                show::number(100.0 * f.reflected(r), 3)
            );
        }
        if let Some(m) = self.tracked {
            out += &match f.dark_radius(m) {
                Some(r) => format!(" Dark ring {m} is now at radius {}.", show::length(r, 4)),
                None => format!(" Dark ring {m} is no longer present."),
            };
        }
        if let Some(n) = &self.notice {
            out += &format!(" {n}.");
        }
        out
    }
}
