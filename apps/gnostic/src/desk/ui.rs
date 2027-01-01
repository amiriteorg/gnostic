//! Everything written over the picture. The specimen fills the window; words keep to the edges, panels open on demand.
use super::{
    Desk, Look, Span,
    charts::{Chart, Line, Moved, SERIES},
    paint::{PARTS, Waits, charge, heat},
    signal::{self, Row},
};
use crate::style::{
    self, AMBER, DIM, EDGE, MARK, Mark, PANEL, PLATE, RULE, Slide, TEXT, WARN, figures, lockup, medium,
    regular, title,
};
use egui::{
    Align2, Area, Button, Color32, Frame, Id, Key, Label, Margin, Order, Rect, Response, RichText, Sense,
    Stroke, Ui, UiBuilder, pos2, vec2,
};
use gnostic_board::{
    dress::{note, note_electrons},
    look::{self, Level},
    scan::KEV,
};
use gnostic_dram::design::TICK_S;
use gnostic_experiments::stage::{Optics, READ};
use gnostic_render::State;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Read,
    Heat,
    Cooling,
    Light,
    Section,
    Export,
    About,
}
pub const TOOLS: [(Tool, &str); 7] = [
    (Tool::Read, "Read"),
    (Tool::Heat, "Heat"),
    (Tool::Cooling, "Cooling"),
    (Tool::Light, "Light"),
    (Tool::Section, "Section"),
    (Tool::Export, "Export"),
    (Tool::About, "About"),
];
pub const LOOKS: [(Look, &str, &str); 5] = [
    (
        Look::Plain,
        "As it looks",
        "Light from the lamps, traced through the solids. Where the picture is narrower than 0.29 mm, what an electron microscope would show. Nothing is painted on.",
    ),
    (Look::Net, "Net", "Tints every part of the selected net."),
    (Look::Heat, "Heat", "Paints the temperature of six bodies: die, package and four rings of board."),
    (Look::Cells, "Volts", "Paints the voltage of storage cells, bit lines and the word line."),
    (
        Look::Parts,
        "Parts",
        "Adds a colour to each part of a memory cell. Nothing there has a colour of its own.",
    ),
];

/// What must be known to read any picture of the desk. Shown at the edges, written beside every export.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub run: String,
    pub run_digest: String,
    pub observation: String,
    pub source: String,
    pub evidence: String,
    pub time: String,
    /// Simulated seconds per second of playback, 0 while paused.
    pub playback_ratio: f64,
    pub playback: String,
    /// Width of the picture at the focus, in metres.
    pub field_width_m: f64,
}
/// An amount with a unit that suits it, to three figures.
pub fn metres(v: f64) -> String {
    let (k, unit) = match v.abs() {
        x if x >= 0.0995 => (1e2, "cm"),
        x if x >= 0.995e-3 => (1e3, "mm"),
        x if x >= 0.995e-6 => (1e6, "µm"),
        _ => (1e9, "nm"),
    };
    let x = v * k;
    let digits = if x.abs() >= 99.5 {
        0
    } else if x.abs() >= 9.95 {
        1
    } else {
        2
    };
    format!("{x:.digits$} {unit}")
}
fn pace(ratio: f64) -> String {
    if ratio >= 1.0 {
        return format!("1 s here is {ratio:.0} s there, {ratio:.0} times faster");
    }
    let slower = 1.0 / ratio;
    let (n, word) = if slower >= 1e9 { (slower / 1e9, "billion") } else { (slower / 1e6, "million") };
    let ps = ratio * 1e12;
    let there = if ps >= 1000.0 { format!("{:.1} ns", ps / 1000.0) } else { format!("{ps:.0} ps") };
    format!("1 s here is {there} there, {n:.*} {word} times slower", (n < 10.0) as usize)
}
/// What the picture is taken with.
fn lens(d: &Desk) -> String {
    if d.by_electrons() {
        return format!("computed electron microscope, {KEV:.0} keV beam, detector beside the sample");
    }
    let of = Optics::of(&d.orbit, d.cut);
    if of.lens(&d.orbit, d.cut, d.orbit.focus).is_none() {
        return "drawn without a lens".into();
    }
    if of.focal > 0.0 {
        return format!("{:.0} mm macro lens at f/{:.0}", of.focal * 1e3, of.stop);
    }
    "stereo microscope".into()
}
/// How well the look of what was picked is known. The sources are under "About".
fn surface(d: &Desk, p: &super::Pick) -> Option<String> {
    let all = d.stage.matters_of(p.entity, d.by_electrons());
    // A cut along the die's face leaves its skin there.
    let die = d.stage.entity(p.entity).is_some_and(|e| matches!(e.kind, "cell" | "insulator"));
    let matter = if p.on_cut && !die { all.last() } else { all.first() }?;
    let mut out = String::new();
    for level in Level::ALL {
        let of = look::of(*matter, d.by_electrons()).filter(|c| c.level == level);
        let mut what: Vec<_> =
            of.map(|c| if c.what == "all" { "colour and gloss" } else { c.what }).collect();
        // The array shares the die's surface, and both have a colour.
        let mut told = vec![];
        what.retain(|w| {
            !told.contains(w) && {
                told.push(*w);
                true
            }
        });
        if !what.is_empty() {
            out += &format!(" {}: {}.", sentence(level.words()), what.join(", "));
        }
    }
    Some(format!("{}.{out}", look::of(*matter, d.by_electrons()).next()?.surface))
}
pub fn status(d: &Desk) -> Status {
    let observation = match (d.look, d.cut) {
        (Look::Plain, None) => format!("Outside view, {}", lens(d)),
        (Look::Plain, Some(_)) => format!("Section, cut open for viewing only, {}", lens(d)),
        (Look::Parts, _) if d.by_electrons() => format!("Colour added by part, over a {}", lens(d)),
        (Look::Parts, _) => "Colour added by part".into(),
        (Look::Net, _) => "Parts of one net, tinted".into(),
        (Look::Heat, _) => "Temperature, painted on".into(),
        (Look::Cells, _) => "Voltage, painted on".into(),
    };
    let [measured, fitted, sheet, calculated, chosen] = look::count();
    let surfaces = format!(
        "L1 shapes. Surfaces: {measured} measured, {fitted} fitted, {sheet} from data sheets, {calculated} calculated, {chosen} \
         chosen, L0"
    );
    let (source, evidence) = match (d.look, d.clock.span) {
        (Look::Plain | Look::Net | Look::Parts, _) => {
            ("Static drawings: board file, package table, layout file", surfaces.as_str())
        }
        (Look::Heat, Span::Warming) => {
            ("Recorded run, reduced model between full reads", "L2, awaiting an independent review")
        }
        (Look::Heat, Span::Read) => ("Recorded run", "L2, awaiting an independent review"),
        (Look::Cells, _) => (
            "Open row: recorded run. Other rows: reduced model, leakage only",
            "L2 for the circuit; the device is made up",
        ),
    };
    let r = d.run();
    Status {
        run: r.name.clone(),
        run_digest: r.done.digest.to_string(),
        observation,
        source: source.into(),
        evidence: evidence.into(),
        time: d.instant(),
        playback_ratio: if d.clock.playing { d.clock.ratio() } else { 0.0 },
        playback: if d.clock.playing { pace(d.clock.ratio()) } else { "paused".into() },
        field_width_m: d.orbit.pixel(d.width) * d.width,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Export,
}
#[derive(Default)]
pub struct Controls {
    pub open: Option<Tool>,
    /// Film coefficient chosen for the next branch.
    film: Option<f64>,
    pub asks: Vec<Ask>,
    pub said: Option<Result<String, String>>,
    /// Where each control is, by its text, so that tests can press them.
    pub places: Vec<(String, Rect)>,
    /// No panels: only what an export must carry.
    pub bare: bool,
    /// What of the picture is not there yet.
    pub waits: Option<Waits>,
    dragged: bool,
}

/// From the edge of the window to what stands beside it.
const SIDE: f32 = 14.0;
/// From the time bar to what stands above it.
const GAP: f32 = 10.0;
/// Height of the scale bar.
const SCALE: f32 = 26.0;
/// Where the plate at the top left begins, and how much room it leaves around what is on it.
const CORNER: egui::Vec2 = vec2(SIDE, 10.0);
const ROOM: egui::Vec2 = vec2(14.0, 12.0);

impl Controls {
    pub fn show(&mut self, ui: &mut Ui, d: &mut Desk, samples: u32) {
        self.places.clear();
        let area = ui.max_rect();
        let ratio = ui.ctx().pixels_per_point() as f64;
        d.aspect = area.width() as f64 / area.height().max(1.0) as f64;
        d.width = area.width() as f64 * ratio;
        if self.bare {
            return caption(ui, d, area, samples);
        }
        // Nobody can point at what is not there.
        let blank = self.waits.as_ref().is_some_and(|w| w.without.is_none());
        if !blank {
            self.specimen(ui, d, area);
        }
        self.keys(ui, d);
        let bar = self.time(ui, d, area);
        let head = self.head(ui, d, area);
        self.stops(ui, d, area, bar);
        let tools = self.tools(ui, d, area, [head, bar]);
        if blank {
            return self.wait(ui, area, bar);
        }
        let scale = scale_bar(ui, d, pos2(area.left() + SIDE, bar - GAP));
        self.places.push(("Scale bar".into(), scale));
        self.notice(ui, d, area, [scale, tools]);
    }
    fn note(&mut self, name: &str, r: &Response) {
        // What is scrolled out of sight cannot be pressed.
        if r.interact_rect.is_positive() {
            self.places.push((name.into(), r.rect));
        }
    }
    fn word(&mut self, ui: &mut Ui, text: &str, on: bool) -> Response {
        let r = style::word(ui, text, medium(13.5), on, Mark::Below);
        self.note(text, &r);
        r
    }
    fn button(&mut self, ui: &mut Ui, text: &str) -> Response {
        let r = ui.add(Button::new(RichText::new(text).font(medium(13.5))));
        self.note(text, &r);
        r
    }

    fn specimen(&mut self, ui: &Ui, d: &mut Desk, area: Rect) {
        let r = ui.interact(area, Id::unique("specimen"), Sense::click_and_drag());
        let ratio = ui.ctx().pixels_per_point() as f64;
        let place = |p: egui::Pos2| {
            let x = ((p.x - area.left()) / area.width()) as f64 * 2.0 - 1.0;
            (x, 1.0 - ((p.y - area.top()) / area.height()) as f64 * 2.0)
        };
        if let Some(p) = r.hover_pos() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let factor = (-scroll as f64 * 0.0028).exp() / zoom as f64;
            if factor != 1.0 {
                let (x, y) = place(p);
                d.zoom(factor, x, y);
            }
        }
        if r.dragged() {
            let (by, shift, moved) = ui.input(|i| {
                let far = i.pointer.total_drag_delta().unwrap_or_default().length() > 4.0;
                (i.pointer.delta(), i.modifiers.shift, far)
            });
            self.dragged |= moved;
            if self.dragged && by != egui::Vec2::ZERO {
                if shift || r.dragged_by(egui::PointerButton::Secondary) {
                    d.slide(by.x as f64 * ratio, by.y as f64 * ratio);
                } else {
                    d.turn(by.x as f64 * 0.006, by.y as f64 * 0.006);
                }
            }
        } else if !ui.input(|i| i.pointer.any_down()) {
            if let Some(p) = r.interact_pointer_pos().filter(|_| !self.dragged) {
                let (x, y) = place(p);
                if r.double_clicked() {
                    d.click(x, y);
                    d.centre();
                } else if r.clicked() {
                    d.click(x, y);
                }
            }
            self.dragged = false;
        }
    }
    fn keys(&mut self, ui: &Ui, d: &mut Desk) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let hit = |k: Key| ui.input(|i| i.key_pressed(k));
        if hit(Key::Space) {
            d.clock.playing = !d.clock.playing;
        }
        if hit(Key::Escape) && self.open.take().is_none() {
            d.picked = None;
        }
        let (left, right) = (hit(Key::ArrowLeft), hit(Key::ArrowRight));
        if left != right {
            if ui.input(|i| i.modifiers.shift) {
                d.turn(if left { 0.1 } else { -0.1 }, 0.0)
            } else {
                d.step(right)
            }
        }
        if hit(Key::B) {
            d.mark();
        }
        if hit(Key::F) && d.picked.is_some() {
            d.centre();
        }
        for (z, k) in [(0.8, Key::Plus), (0.8, Key::Equals), (1.25, Key::Minus)] {
            if hit(k) {
                d.zoom(z, 0.0, 0.0);
            }
        }
        let numbers = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        for (k, key) in numbers.into_iter().enumerate() {
            if hit(key) {
                d.go(k);
                d.pick_stop(k);
            }
        }
    }

    /// Run, observation and evidence, always there. Returns where it ends.
    fn head(&mut self, ui: &Ui, d: &mut Desk, area: Rect) -> f32 {
        let s = status(d);
        let at = pos2(area.right() - SIDE, area.top() + CORNER.y);
        let head = Area::new(Id::unique("head")).order(Order::Middle).pivot(Align2::RIGHT_TOP).fixed_pos(at);
        let shown = head.show(ui.ctx(), |ui| {
            Frame::new().fill(PLATE).inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                ui.set_max_width(430.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                    ui.spacing_mut().interact_size.y = 24.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        for (look, name, tip) in LOOKS.iter().rev() {
                            let r = self.word(ui, name, d.look == *look).on_hover_text(*tip);
                            if r.clicked() {
                                d.look = *look;
                                if *look == Look::Net && d.net().is_none() {
                                    d.notice = Some("Select a pad, a via or a ball first.".into());
                                }
                            }
                        }
                    });
                    if d.runs.len() > 1 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 18.0;
                            for k in (0..d.runs.len()).rev() {
                                let text = format!("{}, {}", d.runs[k].name, cooling(d.runs[k].film()));
                                let r = style::word(ui, &text, figures(12.5), d.shown == k, Mark::Below);
                                self.note(&text, &r);
                                if r.clicked() {
                                    d.shown = k;
                                }
                            }
                        });
                    } else {
                        ui.add_space(2.0);
                        ui.label(RichText::new(format!("Run {}", s.run)).font(figures(12.5)).color(TEXT));
                    }
                    ui.add_space(2.0);
                    for text in [&s.observation, &s.source, &s.evidence] {
                        ui.label(RichText::new(text).font(regular(12.0)).color(DIM));
                    }
                });
            });
        });
        // Below the panel, however many lines it has.
        legend(ui, d, area, shown.response.rect.bottom() + 8.0);
        self.places.push(("Header".into(), shown.response.rect));
        shown.response.rect.bottom()
    }
    /// The mark, the nine stops, the places that were kept, and the card of what is picked.
    fn stops(&mut self, ui: &Ui, d: &mut Desk, area: Rect, bar: f32) {
        // A low window has less air, so that the card keeps its room.
        let low = area.height() < 720.0;
        let (high, air) = if low { (23.0, 8.0) } else { (27.0, 12.0) };
        let place = Area::new(Id::unique("stops")).order(Order::Middle).fixed_pos(area.min + CORNER);
        place.show(ui.ctx(), |ui| {
            let room = Margin { left: ROOM.x as i8, right: ROOM.x as i8, top: ROOM.y as i8, bottom: 8 };
            Frame::new().fill(PLATE).inner_margin(room).show(ui, |ui| {
                ui.set_width(WIDE);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().button_padding = vec2(10.0, 3.0);
                ui.spacing_mut().interact_size.y = high;
                let (sign, _) = ui.allocate_exact_size(vec2(WIDE, MARK), Sense::hover());
                lockup(ui, sign.min);
                ui.add_space(air);
                let names: Vec<&str> = d.stops().iter().map(|a| a.name).collect();
                for (k, name) in names.into_iter().enumerate() {
                    let r = style::word(ui, name, medium(13.5), d.stop == Some(k), Mark::Beside(WIDE));
                    ui.painter().hline(r.rect.x_range(), r.rect.top(), Stroke::new(1.0, RULE));
                    self.note(name, &r);
                    if r.clicked() {
                        d.go(k);
                        if k > 0 {
                            d.pick_stop(k);
                        }
                    }
                }
                for k in 0..d.bookmarks.len() {
                    let name = d.bookmarks[k].name.clone();
                    let r = style::word(ui, &name, regular(12.0), false, Mark::Beside(WIDE));
                    ui.painter().hline(r.rect.x_range(), r.rect.top(), Stroke::new(1.0, RULE));
                    self.note(&name, &r);
                    if r.clicked() {
                        d.recall(k);
                    }
                }
                if d.picked.is_some() {
                    ui.add_space(0.5 * air);
                    // As the line around the part in the picture.
                    let (line, _) = ui.allocate_exact_size(vec2(WIDE, 2.0), Sense::hover());
                    ui.painter().rect_filled(line, 0.0, AMBER);
                    // Down to the scale bar and no further, less the margin of the frame.
                    let end = bar - GAP - SCALE - 8.0 - 8.0;
                    let left = (end - ui.next_widget_position().y).max(80.0);
                    let shown = scrolled(ui, left, |ui| self.card(ui, d, if low { 6.0 } else { 10.0 }));
                    self.places.push(("Card".into(), shown));
                }
            });
        });
    }
    /// What was picked, what is known about it at the playhead, and last why it looks the way it does.
    fn card(&mut self, ui: &mut Ui, d: &mut Desk, air: f32) {
        let Some(p) = d.picked else { return };
        let Some(e) = d.stage.entity(p.entity).cloned() else { return };
        let small = |ui: &mut Ui, text: String, size: f32| {
            ui.add(Label::new(RichText::new(text).font(regular(size)).color(DIM)).wrap());
        };
        ui.scope(|ui| {
            ui.set_width(WIDE);
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.add_space(air - 5.0);
            let (name, which) = match p.cell {
                Some([row, column]) => (sentence(&e.name), Some(format!("row {row}, column {column}"))),
                None if d.whole_array(p) => {
                    let n = d.stage.array.die.count;
                    ("Memory array".into(), Some(format!("{} rows by {} columns", n[0], n[1])))
                }
                None => (sentence(&e.name), None),
            };
            // Words as a title, the marks of a part and what counts it as figures.
            let mark = name.contains(|c: char| c.is_ascii_digit());
            let font = if mark { figures(15.0) } else { title(23.0) };
            ui.add(Label::new(RichText::new(name).font(font).color(TEXT)).wrap());
            if let Some(which) = which {
                ui.add(Label::new(RichText::new(which).font(figures(12.5)).color(TEXT)).wrap());
            }
            let mut what = format!("{}. Shape from the {}.", sentence(e.kind), e.origin);
            if p.on_cut {
                what += " Seen on the cut face.";
            }
            let [first, more] = groups(d);
            // Where a bit is, it comes before everything else.
            let bit = d.net() == Some(READ);
            if !bit {
                small(ui, what.clone(), 12.0);
            }
            rows(ui, &first);
            if bit && self.button(ui, "Go to the middle of the bit").clicked() {
                d.seek(signal::middle(d));
            }
            if let Some(net) = d.net().map(String::from) {
                match d.along_net() {
                    Some(next) => {
                        let to = d.stops()[next].name.to_lowercase();
                        if self.button(ui, &format!("Follow {net} to the {to}")).clicked() {
                            d.go(next);
                            d.pick_stop(next);
                            d.look = Look::Net;
                        }
                    }
                    None => small(ui, format!("Net {net}"), 12.0),
                }
            }
            rows(ui, &more);
            if bit {
                small(ui, what, 12.0);
            }
            // From here on only the look.
            if let Some(why) = seen_as(d, e.kind, &e.name, p.on_cut) {
                small(ui, why.into(), 12.0);
            }
            if d.look == Look::Plain {
                let extra = if d.by_electrons() { note_electrons(e.kind) } else { note(e.kind, &e.name) };
                if let Some(extra) = extra {
                    small(ui, format!("For the eye only: {extra}. No solver reads it."), 12.0);
                }
                if let Some(text) = surface(d, &p) {
                    small(ui, text, 11.5);
                }
            }
        });
    }

    /// The bar along the bottom. Returns its upper edge.
    fn time(&mut self, ui: &mut Ui, d: &mut Desk, area: Rect) -> f32 {
        let bar = Rect::from_min_max(pos2(area.left(), area.bottom() - BAR), area.max);
        ui.painter().rect_filled(bar, 0.0, Color32::from_black_alpha(235));
        ui.painter().hline(bar.x_range(), bar.top(), Stroke::new(1.0, RULE));
        let inside = bar.shrink2(vec2(14.0, 8.0));
        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.spacing_mut().interact_size.y = 26.0;
                let r = icon(ui, if d.clock.playing { Icon::Pause } else { Icon::Play });
                self.note("Play", &r);
                if r.on_hover_text("Play or pause. Space").clicked() {
                    d.clock.playing = !d.clock.playing;
                    if d.clock.playing
                        && d.clock.span == Span::Warming
                        && d.now() >= d.run().done.receipt.until_s
                    {
                        d.seek_warming(0.0);
                        d.clock.playing = true;
                    }
                }
                for (forward, name) in [(false, "Step back"), (true, "Step on")] {
                    let r = icon(ui, if forward { Icon::Next } else { Icon::Back });
                    self.note(name, &r);
                    if r.on_hover_text("One accepted step of the solver. Arrow keys").clicked() {
                        d.step(forward);
                    }
                }
                ui.add_space(8.0);
                for (span, name, tip) in [
                    (Span::Read, "One read", "46 ns, solved in full at five instants"),
                    (Span::Warming, "15 minutes", "The same read repeated, and the assembly warming up"),
                ] {
                    if self.word(ui, name, d.clock.span == span).on_hover_text(tip).clicked() {
                        d.clock.span = span;
                        d.clock.seconds = d.moment().seconds;
                        d.clock.playing = false;
                    }
                }
                ui.add_space(8.0);
                ui.label(RichText::new("Read at").font(regular(13.0)).color(DIM));
                for k in 0..d.run().moments().len() {
                    let name = format!("{:.0} s", d.run().moments()[k].seconds);
                    let r = style::word(ui, &name, figures(13.0), d.clock.moment == k, Mark::Below);
                    self.note(&name, &r);
                    if r.clicked() {
                        d.choose_moment(k);
                    }
                }
                ui.add_space(10.0);
                ui.label(RichText::new(d.instant()).font(figures(13.0)).color(TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().slider_width = 90.0;
                    let speed = Slide { range: 0.01..=2.0, logarithmic: true, step: 0.0, unit: None };
                    let r =
                        speed.show(ui, &mut d.clock.rate).on_hover_text("Speed, from a hundredth to double");
                    self.note("Speed", &r);
                    let wide = ui.available_width();
                    let text = pace(d.clock.ratio());
                    let short = text.split(',').next().unwrap_or("").to_string();
                    let text = if wide > 380.0 { text } else { short };
                    if wide > 170.0 {
                        ui.label(RichText::new(text).font(regular(12.5)).color(DIM));
                    }
                });
            });
        });
        bar.top()
    }

    /// The row of tools, and the panel of the open one between the header and the time bar.
    /// Returns where the row is.
    fn tools(&mut self, ui: &Ui, d: &mut Desk, area: Rect, [head, bar]: [f32; 2]) -> Rect {
        let at = pos2(area.right() - SIDE, bar - GAP);
        let row =
            Area::new(Id::unique("tools")).order(Order::Middle).pivot(Align2::RIGHT_BOTTOM).fixed_pos(at);
        let row = row.show(ui.ctx(), |ui| {
            Frame::new().fill(PLATE).inner_margin(Margin::symmetric(14, 5)).show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 26.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    for (tool, name) in TOOLS {
                        let r = self.word(ui, name, self.open == Some(tool));
                        // Some tools share their name with a look.
                        self.note(&format!("Panel {name}"), &r);
                        if r.clicked() {
                            self.open = (self.open != Some(tool)).then_some(tool);
                        }
                    }
                });
            });
        });
        let row = row.response.rect;
        let Some(tool) = self.open else { return row };
        let bottom = row.top() - 8.0;
        let width = if matches!(tool, Tool::Read | Tool::Cooling) { 470.0 } else { 380.0f32 };
        let width = width.min(area.width() - 60.0);
        let panel = Area::new(Id::unique("panel"))
            .order(Order::Foreground)
            .fade_in(false)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(pos2(at.x, bottom));
        let shown = panel.show(ui.ctx(), |ui| {
            let frame =
                Frame::new().fill(PANEL).stroke(Stroke::new(1.0, EDGE)).inner_margin(Margin::same(16));
            frame.show(ui, |ui| {
                ui.set_width(width);
                // Less the frame's own margins.
                let tallest = (bottom - head - 8.0 - 34.0).max(120.0);
                ui.set_max_height(tallest);
                scrolled(ui, tallest, |ui| match tool {
                    Tool::Read => self.reads(ui, d),
                    Tool::Heat => self.heat(ui, d),
                    Tool::Cooling => self.cooling(ui, d),
                    Tool::Light => self.light(ui, d),
                    Tool::Section => self.section(ui, d),
                    Tool::Export => self.export(ui, d),
                    Tool::About => about(ui, d),
                });
            });
        });
        self.places.push(("Open panel".into(), shown.response.rect));
        self.places.push(("Toolbar".into(), row));
        row
    }

    fn reads(&mut self, ui: &mut Ui, d: &mut Desk) {
        let m = d.moment().clone();
        let shown = d.shown;
        let curve = |d: &Desk, run: usize, name: &str| -> Vec<(f64, f64)> {
            let start = d.runs[run].moments()[d.clock.moment].tick;
            d.runs[run].reads[d.clock.moment].curves[name]
                .iter()
                .map(|p| ((p.0 - start) as f64 * TICK_S * 1e9, p.1))
                .collect()
        };
        let base = Chart {
            title: "",
            unit: "V",
            height: 170.0,
            across: [0.0, d.run().cycle as f64 * TICK_S * 1e9],
            place: |ns| format!("{ns:.*} ns", (ns.fract() != 0.0) as usize * 2),
            digits: 4,
            playhead: (d.clock.span == Span::Read).then_some(d.clock.inside * 1e-6),
            parts: true,
            repeat: d.clock.repeat.map(|r| r.map(|v| v * 1e-6)),
            dots: &[],
        };
        let mut lines = vec![];
        for (k, (name, label)) in [("pcb.pad.V", "At the pad"), ("dram.vdd", "At the die")].iter().enumerate()
        {
            lines.push(Line { name: label, colour: SERIES[k], points: curve(d, shown, name), other: false });
            if d.runs.len() > 1 {
                let run = (shown + 1) % d.runs.len();
                lines.push(Line { name: "", colour: SERIES[k], points: curve(d, run, name), other: true });
            }
        }
        let top = ui.next_widget_position();
        let a = Chart { title: "Supply beside the memory", ..base }.show(ui, "supply", &lines);
        self.places
            .push(("Supply chart".into(), Rect::from_min_size(top, vec2(ui.available_width(), base.height))));
        ui.add_space(4.0);
        // The columns that hold what the picked cell holds.
        let one = d.picked.and_then(|p| p.cell).is_none_or(|c| d.array().at(c).one);
        let g = !one as usize;
        let lines: Vec<Line> = [("BL", "Bit line"), ("BLB", "Its partner"), ("cell", "Cell")]
            .iter()
            .enumerate()
            .map(|(k, (name, label))| Line {
                name: label,
                colour: SERIES[k],
                points: curve(d, shown, &format!("dram.{name}{g}")),
                other: false,
            })
            .collect();
        let title = if one { "A column that holds a one" } else { "A column that holds a zero" };
        let b = Chart { title, ..base }.show(ui, "column", &lines);
        match a.or(b) {
            Some(Moved::To(ns)) => d.seek(ns * 1e6),
            Some(Moved::Repeat([a, b])) if b - a > 0.05 => d.clock.repeat = Some([a * 1e6, b * 1e6]),
            _ => {}
        }
        ui.add_space(2.0);
        row(ui, "Between the bit lines when the amplifiers start", &format!("{:.2} mV", m.margin_mv));
        if let Some(t) = m.sensed_ps {
            row(ui, "One recognised after", &format!("{:.2} ns", t * 1e-3));
        }
        if let Some(t) = m.restored_ps {
            row(ui, "Cell full again after", &format!("{:.2} ns", t * 1e-3));
        }
        if d.runs.len() > 1 {
            para(ui, &format!("Dashed: {} at the same instants.", other(d).name));
        }
        if d.clock.repeat.is_some() {
            if self.button(ui, "Play the whole read again").clicked() {
                d.clock.repeat = None;
            }
        } else {
            para(
                ui,
                "The same read ended just before 0 ns, so the supply starts in mid-swing, above its 1.0 V setting. Drag to seek. Shift and drag to repeat a part. 8192 columns are solved as two groups: those that hold a one and those that hold a zero.",
            );
        }
    }
    fn heat(&mut self, ui: &mut Ui, d: &mut Desk) {
        let mut lines = vec![];
        for (k, r) in d.runs.iter().enumerate() {
            let w = &r.done.summary.warming;
            for (body, name, colour) in [(0, "Die", 0), (1, "Package", 1), (2, "Board", 2)] {
                let other = k != d.shown;
                lines.push(Line {
                    name: if other { "" } else { name },
                    colour: SERIES[colour],
                    points: w.iter().map(|row| (row[0], row[body + 1])).collect(),
                    other,
                });
            }
        }
        let dots: Vec<f64> = d.run().moments().iter().map(|m| m.seconds).collect();
        let chart = Chart {
            title: "Temperature while the same row is read again and again",
            unit: "K",
            height: 210.0,
            across: [0.0, d.run().done.receipt.until_s],
            place: |s| format!("{s:.0} s"),
            digits: 2,
            playhead: Some(d.now()),
            parts: false,
            repeat: None,
            dots: &dots,
        };
        if let Some(Moved::To(t)) = chart.show(ui, "warming", &lines) {
            d.seek_warming(t);
        }
        if d.runs.len() > 1 {
            para(ui, &format!("Dashed: {}.", other(d).name));
        }
        let k = d.kelvin(d.shown);
        let names = [
            "Die",
            "Package",
            "Board within 5 mm",
            "Board within 12 mm",
            "Board within 30 mm",
            "Board beyond",
        ];
        for (name, k) in names.iter().zip(k) {
            row(ui, name, &format!("{k:.2} K"));
        }
        para(
            ui,
            "Six bodies, joined by a conduction field that was solved once from the drawings. Each has one temperature, so edges between colours are edges of bodies, not of heat.",
        );
        if d.look != Look::Heat && self.button(ui, "Paint it on the board").clicked() {
            d.look = Look::Heat;
        }
    }
    fn cooling(&mut self, ui: &mut Ui, d: &mut Desk) {
        head(ui, "Change the cooling");
        let first = d.runs[0].film();
        let mut film = self.film.unwrap_or(if first < 25.0 { 25.0 } else { 10.0 });
        ui.spacing_mut().slider_width = 250.0;
        let slide = Slide { range: 5.0..=100.0, logarithmic: true, step: 1.0, unit: Some((" W/m²K", 0)) };
        let r = ui.horizontal(|ui| slide.show(ui, &mut film)).inner;
        self.note("Film", &r);
        self.film = Some(film);
        para(
            ui,
            &format!(
                "{} against {} in run {}. About 10 is still air, 25 a slow fan, 100 a strong one. The reads stay exactly the same.",
                sentence(&cooling(film)),
                cooling(first),
                d.runs[0].name
            ),
        );
        if let Some(job) = &d.job {
            para(
                ui,
                &format!(
                    "Solving 15 minutes with {}. Run {} stays on screen.",
                    cooling(job.film),
                    d.run().name
                ),
            );
            for line in job.says.iter().rev().take(3).rev() {
                ui.label(RichText::new(line).font(figures(11.5)).color(DIM));
            }
            ui.ctx().request_repaint_after_secs(0.1);
        } else if ui
            .add_enabled_ui(film != first, |ui| self.button(ui, "Repeat the same reads"))
            .inner
            .clicked()
        {
            d.cool(film);
        }
        let Some(c) = &d.comparison else { return };
        ui.add_space(8.0);
        let k = d.clock.moment.min(c.rows.len() - 1);
        let (a, b) = (&c.rows[k].a, &c.rows[k].b);
        head(ui, "The same read in both runs");
        let lost = |m: &gnostic_experiments::timeline::Moment| 1000.0 - m.pad_least_v * 1e3;
        let rows = [
            ("Lowest voltage at the pad, below 1 V", lost(a), lost(b), "mV", 2),
            ("Margin of a one after 64 ms", a.margin_after_refresh_mv, b.margin_after_refresh_mv, "mV", 3),
            ("A one keeps half its margin for", a.holds_s, b.holds_s, "s", 2),
            ("Die", a.die_k, b.die_k, "K", 2),
            ("Package", a.package_k, b.package_k, "K", 2),
            ("Board under the chip", a.board_k, b.board_k, "K", 2),
        ];
        egui::Grid::new("compare").num_columns(4).spacing(vec2(14.0, 6.0)).min_row_height(18.0).show(
            ui,
            |ui| {
                ui.label(
                    RichText::new(format!("Read at {:.0} s", a.seconds)).font(figures(12.0)).color(TEXT),
                );
                for r in &d.runs {
                    ui.label(RichText::new(&r.name).font(figures(12.0)).color(TEXT));
                }
                ui.label(RichText::new("Change").font(figures(12.0)).color(TEXT));
                ui.end_row();
                for (name, a, b, unit, digits) in rows {
                    ui.label(RichText::new(name).font(regular(12.5)).color(DIM));
                    let value = |t: String| RichText::new(t).font(figures(12.0)).color(TEXT);
                    for v in [a, b] {
                        ui.label(value(format!("{v:.digits$} {unit}")));
                    }
                    ui.label(value(format!("{:+.digits$}", b - a)));
                    ui.end_row();
                }
            },
        );
        para(
            ui,
            "Same instants, same probes, same workload. The voltage at the pad changes by only a few times its numerical error, so read that row as nearly unchanged.",
        );
    }
    fn light(&mut self, ui: &mut Ui, d: &mut Desk) {
        ui.spacing_mut().slider_width = 200.0;
        let full = std::f64::consts::PI;
        for (name, lamp) in [("Key lamp", &mut d.studio.key), ("Fill lamp", &mut d.studio.fill)] {
            head(ui, name);
            lamp.turn = (lamp.turn + full).rem_euclid(2.0 * full) - full;
            let mut set = |ui: &mut Ui, text: &str, v: &mut f64, range, k: f64, unit| {
                let mut shown = *v * k;
                let unit = Some((unit, (k == 1.0) as usize));
                let slide = Slide { range, logarithmic: false, step: 0.0, unit };
                let r = beside(ui, text, slide, &mut shown);
                self.places.push((format!("{name} {text}"), r.inner.rect));
                if r.inner.changed() {
                    *v = shown / k;
                }
            };
            set(ui, "Around", &mut lamp.turn, -180.0..=180.0, 180.0 / full, "°");
            set(ui, "Height", &mut lamp.height, -85.0..=85.0, 180.0 / full, "°");
            set(ui, "Strength", &mut lamp.power, 0.0..=60.0, 1.0, "");
        }
        ui.add_space(4.0);
        let slide = |range, logarithmic| Slide { range, logarithmic, step: 0.0, unit: Some(("", 2)) };
        beside(ui, "Room", slide(0.0..=1.5, false), &mut d.studio.glow);
        beside(ui, "Exposure", slide(0.25..=4.0, true), &mut d.exposure);
        para(ui, "The lamps change the picture and nothing else. No value of the run depends on them.");
    }
    fn section(&mut self, ui: &mut Ui, d: &mut Desk) {
        head(ui, "Cut open");
        ui.horizontal_wrapped(|ui| {
            if self.button(ui, "Upright").clicked() {
                d.section(false);
            }
            if self.button(ui, "Level").clicked() {
                d.section(true);
            }
            if d.cut.is_some() && self.button(ui, "Close").clicked() {
                d.cut = None;
            }
        });
        if let Some(c) = d.cut {
            if c.normal[0] * c.normal[1] != 0.0 {
                // Between the two axes of the board: how far its line is turned from the x axis.
                let turned = (-c.normal[0] / c.normal[1]).atan().to_degrees();
                row(ui, "Plane", &format!("upright, turned by {turned:.0}° from x"));
            } else {
                let axis = c.normal.iter().position(|n| *n != 0.0).unwrap_or(2);
                row(ui, &format!("Plane at {}", ["x", "y", "z"][axis]), &metres(c.at[axis]));
            }
            let step = d.orbit.distance * 0.02;
            ui.horizontal(|ui| {
                if self.button(ui, "Deeper").clicked() {
                    d.move_cut(-step);
                }
                if self.button(ui, "Shallower").clicked() {
                    d.move_cut(step);
                }
                ui.label(RichText::new(format!("by {}", metres(step))).font(figures(12.5)).color(DIM));
            });
        }
        para(
            ui,
            "The cut goes through the selected point and is only a way of looking: the run was solved with everything whole. Proportions are real. In the electron picture the oxide between the memory cells is etched back by 80 nm, as is usual, so that they can be seen.",
        );
    }
    fn export(&mut self, ui: &mut Ui, d: &mut Desk) {
        head(ui, "Export this frame");
        para(
            ui,
            "A picture with its caption, and a file beside it with the run, the instant, the scale, the playback ratio and the evidence level.",
        );
        ui.horizontal(|ui| {
            if self.button(ui, "Export frame").clicked() {
                self.asks.push(Ask::Export);
            }
            if self.button(ui, "Keep this view").clicked() {
                d.mark();
            }
        });
        match &self.said {
            Some(Ok(path)) => para(ui, &format!("Saved {path}, and a file with the details beside it.")),
            Some(Err(t)) => _ = ui.label(RichText::new(format!("Not exported: {t}")).color(WARN)),
            None => {}
        }
    }
    /// In place of the picture, what it waits for.
    fn wait(&self, ui: &Ui, area: Rect, bar: f32) {
        let Some(w) = &self.waits else { return };
        let (title, lines, marks) = match &w.state {
            State::Failed(e) => {
                let more = "Without it there is no picture. The whole message is in the terminal once this window is closed.";
                ("The picture cannot be drawn", vec![short(e, 700), more.into()], None)
            }
            State::Preparing { ready, of } => (
                "Preparing the picture",
                vec![
                    format!(
                        "The driver of the graphics card is translating the programs that work out the light. Ready: {ready} of {of} parts, after {} s.",
                        w.since.as_secs()
                    ),
                    "The first start takes longest, because drivers usually keep the result. Meanwhile this window can be moved, resized and closed.".into(),
                ],
                Some((*ready, *of)),
            ),
            State::Ready => return,
        };
        if marks.is_some() {
            // The seconds go on.
            ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        }
        instead(ui, area, bar, title, marks, lines);
    }
    fn notice(&self, ui: &Ui, d: &Desk, area: Rect, [scale, tools]: [Rect; 2]) {
        let hint = d.picked.is_none() && d.stop == Some(0) && self.open.is_none() && !d.flying();
        let text = match (&d.notice, &self.waits) {
            (Some(n), _) => n.clone(),
            (None, Some(w)) => still(w),
            _ if hint => "Click a part to select it. Drag to turn, scroll to go in.".into(),
            _ => return,
        };
        let p = ui.painter();
        let g = p.layout(text, medium(13.5), TEXT, 460.0);
        let around = vec2(12.0, 8.0);
        // Between the scale and the tools, or above them if that is too narrow.
        let free = tools.left() - scale.right() - 2.0 * GAP;
        let fits = free >= g.size().x + 2.0 * around.x;
        let x = if fits { 0.5 * (scale.right() + tools.left()) } else { area.center().x };
        let y = if fits { scale.bottom() } else { tools.top() - GAP };
        let r = Align2::CENTER_BOTTOM.anchor_size(pos2(x, y - around.y), g.size());
        p.rect(r.expand2(around), 0.0, PANEL, Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
        p.galley(r.min, g, TEXT);
    }
}

/// Height of the bar along the bottom.
const BAR: f32 = 52.0;
/// Width of the list of stops and of the card below it.
const WIDE: f32 = 250.0;
/// Scrolls what is higher than `tallest`. The bar stands in the margin of the plate, beside the content and never on it.
fn scrolled<R>(ui: &mut Ui, tallest: f32, content: impl FnOnce(&mut Ui) -> R) -> Rect {
    let wide = ui.available_width();
    let beside = Margin { right: -(ui.spacing().scroll.bar_width as i8), ..Margin::ZERO };
    let room = egui::ScrollArea::vertical().max_height(tallest).min_scrolled_height(tallest);
    let room = room.auto_shrink([false, true]);
    let shown = Frame::new().outer_margin(beside).show(ui, |ui| {
        room.show(ui, |ui| {
            ui.set_max_width(wide);
            content(ui)
        })
    });
    shown.inner.inner_rect
}
/// What the window says before there is a run to show.
pub fn reads(ui: &Ui) {
    let area = ui.max_rect();
    // Where it will stay.
    lockup(ui, area.min + CORNER + ROOM);
    let line = "Its log is checked and its curves are unpacked.";
    instead(ui, area, area.bottom() - BAR, "Reading the run", None, vec![line.into()]);
}
/// A title and lines where the picture will be, and between them how many parts are ready.
fn instead(ui: &Ui, area: Rect, bar: f32, title: &str, marks: Option<(usize, usize)>, lines: Vec<String>) {
    let p = ui.painter();
    let wide = 440f32.min(area.width() - 40.0);
    let title = p.layout(title.into(), style::title(36.0), TEXT, wide);
    let lines = lines.into_iter().zip([TEXT, DIM]).map(|(t, c)| p.layout(t, regular(14.0), c, wide));
    let lines: Vec<_> = lines.collect();
    let high = title.size().y + lines.iter().map(|g| 12.0 + g.size().y).sum::<f32>();
    let high = high + marks.map_or(0.0, |_| 26.0);
    let middle = pos2(area.center().x, 0.5 * (area.top() + bar));
    let mut at = middle - vec2(0.5 * wide, 0.5 * high);
    let step = title.size().y + 12.0;
    p.galley(at, title, TEXT);
    at.y += step;
    if let Some((ready, of)) = marks {
        // One mark for every part, not a length that would promise a time.
        for k in 0..of {
            let r = Rect::from_min_size(at + vec2(16.0 * k as f32, 0.0), vec2(11.0, 11.0));
            if k < ready {
                p.rect_filled(r, 0.0, AMBER);
            } else {
                p.rect_stroke(r, 0.0, Stroke::new(1.0, DIM), egui::StrokeKind::Inside);
            }
        }
        at.y += 26.0;
    }
    for g in lines {
        let step = g.size().y + 12.0;
        p.galley(at, g, TEXT);
        at.y += step;
    }
}
/// What is said over a picture that lacks something.
fn still(w: &Waits) -> String {
    let what = w.without.unwrap_or("the picture");
    match &w.state {
        State::Preparing { ready, of } => {
            format!("Not ready yet: {what}. Ready: {ready} of {of} parts.")
        }
        State::Failed(e) => format!("Missing: {what}. {}", short(e, 240)),
        State::Ready => String::new(),
    }
}
/// The beginning of a message, for a small place. The whole of it goes to the terminal.
fn short(text: &str, most: usize) -> String {
    // Compilers frame the line they mean with characters that this font lacks.
    let text = text.replace(|c| ('\u{2500}'..='\u{257f}').contains(&c), " ").replace('`', "\"");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{} …", &text[..end]),
        None => text,
    }
}

/// What a view shows, why it looks as it does, and what in it is assumed.
fn seen_as(d: &Desk, kind: &str, name: &str, on_cut: bool) -> Option<&'static str> {
    const PACKAGE: [&str; 5] = ["solder", "bump", "via", "trace", "package"];
    let die = matches!(kind, "cell" | "insulator");
    Some(if d.by_electrons() && die && d.cut.is_some() {
        "These parts are smaller than a wavelength of light, 550 nm, so light cannot show them, however strong the lens. This is computed instead: what a microscope would record that scans the section with electrons. The section is as a beam of ions would cut it. Bright means that many electrons come out: from heavy or conducting material, from slopes and from edges. Gaps are dark because electrons get caught in them."
    } else if d.by_electrons() && die {
        "These parts are smaller than a wavelength of light, 550 nm, so light cannot show them, however strong the lens. This is computed instead: what a microscope would record that scans the surface with electrons. Bright means that many electrons come out: from slopes and edges above all."
    } else if d.by_electrons() {
        return None;
    } else if die {
        "The wiring side of the bare chip. Nothing here is coloured: some light comes back from the top of the clear oxide, some from the silicon or the memory cells below it, and the two cancel in some colours and add up in others. Which ones depends on the thickness and on the angle, so the colours change as you turn it. They are calculated; the thickness, 1.8 µm, is assumed. A finished chip has more layers of wiring on top."
    } else if on_cut && PACKAGE.contains(&kind) && !name.ends_with("joint") {
        "The package cut open and polished, as under a light microscope: from the middle of a solder ball to the middle of the post that it feeds. Current comes up through the ball and the via, runs along a trace that lies mostly beside the cut, and enters the chip through the post. Assumed are the glass cloth in the substrate, the grey balls of silica in the black compound, and the grain of the solder. Between package and board there is only air: the package file has no filling there."
    } else if on_cut && name == "plane In1.Cu" {
        "The sheet of copper that carries the current back, seen from below. All that lies under it is taken away for this view. The round gaps let vias of other nets pass without touching it."
    } else {
        return None;
    })
}
fn other(d: &Desk) -> &super::Run {
    &d.runs[(d.shown + 1) % d.runs.len()]
}
fn cooling(film: f64) -> String {
    format!("{film:.0} W/m²K")
}
pub fn sentence(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
fn head(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(title(23.0)).color(TEXT));
}
fn beside(ui: &mut Ui, name: &str, slide: Slide, value: &mut f64) -> egui::InnerResponse<Response> {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(66.0, 26.0), Sense::hover());
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, name, regular(12.5), DIM);
        slide.show(ui, value)
    })
}
fn para(ui: &mut Ui, text: &str) {
    ui.add(Label::new(RichText::new(text).font(regular(12.5)).color(DIM)).wrap());
}
fn row(ui: &mut Ui, name: &str, value: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).font(regular(12.5)).color(DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(value).font(figures(12.5)).color(TEXT));
            });
        });
    });
}

/// Values that belong to the picked part at the playhead: name, value, and where it comes from.
/// Every value on the card with its name and where it comes from.
pub fn readings(d: &Desk) -> Vec<Row> {
    groups(d).concat()
}
/// The same in two parts: what matters most, and what stands below the buttons.
fn groups(d: &Desk) -> [Vec<Row>; 2] {
    let Some(p) = d.picked else { return Default::default() };
    let Some(e) = d.stage.entity(p.entity) else { return Default::default() };
    let mv = |v: f64| format!("{:.1} mV", v * 1e3);
    let mut out = vec![];
    if let Some(cell) = p.cell {
        let c = d.array().at(cell);
        let kind = if c.one { "one" } else { "zero" };
        if cell[0] == d.open_row() && d.clock.span == Span::Read {
            let k = !c.one as usize;
            let of = format!(
                "Recorded run. One of {:.0} columns with a {kind}, solved as one.",
                d.array().pattern.ones
            );
            out.push(("Cell", mv(d.read(d.shown, &format!("dram.cell{k}"))), of));
            out.push(("Its bit line", mv(d.read(d.shown, &format!("dram.BL{k}"))), String::new()));
            out.push(("Word line", format!("{:.2} V", d.read(d.shown, "dram.word line")), String::new()));
        } else {
            let age = if c.age_s > 0.0 {
                format!(
                    "Holds a {kind}. Leakage alone, {:.1} ms after its refresh. Not part of the coupled run.",
                    c.age_s * 1e3
                )
            } else {
                format!("Holds a {kind}, as the last read left it.")
            };
            out.push(("Cell", mv(c.volts), age));
            out.push(("Margin if read now", mv(c.margin_v), String::new()));
        }
        return [out, vec![]];
    }
    let near = "Recorded run, at the pads under the chip.";
    let far = "Recorded run, where the supply enters the board.";
    if e.net == "VDD" && d.clock.span == Span::Read {
        let (name, curve, place) = if e.name.starts_with("J1") {
            ("Supply here", "pcb.in.V", far)
        } else if e.name.starts_with("U1") && e.kind != "pad" && !e.name.contains("ball") {
            ("Supply at the die", "dram.vdd", "Recorded run, on the die side of the package.")
        } else {
            ("Supply at the chip", "pcb.pad.V", near)
        };
        let v = d.read(d.shown, curve);
        out.push((name, mv(v), format!("{place}{}", swing(d, v))));
        out.push(("Lowest in this read", mv(d.moment().pad_least_v), "At the pads under the chip.".into()));
    }
    let k = d.kelvin(d.shown);
    let warm = if e.name.starts_with("U1 die") || e.kind == "cell" {
        ("Die", k[0])
    } else if e.name.starts_with("U1") {
        ("Package", k[1])
    } else {
        let c = d.chip();
        let r = (p.at[0] - c[0]).hypot(p.at[1] - c[1]);
        ("Board here", k[2 + super::RINGS.iter().take_while(|x| r > **x).count()])
    };
    let warm = (warm.0, format!("{:.2} K", warm.1), "Recorded run, mean of the whole body.".into());
    if let Some([first, mut more]) = signal::rows(d, &p, &e.net) {
        more.push(warm);
        return [first, more];
    }
    out.push(warm);
    [out, vec![]]
}
fn rows(ui: &mut Ui, all: &[Row]) {
    for (name, value, source) in all {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(*name).font(regular(12.5)).color(DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(value).font(figures(13.5)).color(TEXT));
            });
        });
        if !source.is_empty() {
            ui.add(Label::new(RichText::new(source).font(regular(11.5)).color(DIM)).wrap());
        }
    }
}
/// Why the supply can stand above its own setting: words for a reader who would take it for a mistake.
fn swing(d: &Desk, volts: f64) -> String {
    let set = d.run().done.receipt.experiment.parameters["supply.voltage_V"];
    if volts <= set {
        return String::new();
    }
    // The amplifiers start to draw here. What swings before that was set going by the read before.
    let draws = gnostic_dram::design::Timing::default().sense as f64;
    let from = if d.clock.inside < draws { "the read before this one" } else { "the amplifiers' draw" };
    format!(" Above the {set:.1} V setting because board and package still swing back from {from}.")
}
fn about(ui: &mut Ui, d: &Desk) {
    head(ui, "What this is");
    para(
        ui,
        "One read of a memory, solved together with its supply, board, package and heat, and repeated for 15 minutes.",
    );
    para(
        ui,
        "The board is a made-up reference design. Its copper, vias and layers come from a board file, the package from a table of positions, the cells from a layout file. The memory device stands for no product.",
    );
    let r = &d.run().done.receipt;
    row(ui, "Receipt", d.run().done.digest.short().as_str());
    row(ui, "Source", r.source.short().as_str());
    row(ui, "Solved on", &r.machine);
    row(ui, "Evidence", "L2");
    para(ui, &r.evidence);
    para(ui, "No network is used.");
    head(ui, "Where the look comes from");
    para(
        ui,
        "Solder fillets, ink, laser marks, glass cloth, grain and rounded edges are drawn for the eye. The solvers use the plain shapes of the files.",
    );
    let mut last = "";
    for c in look::CARDS {
        if c.surface != last {
            ui.add_space(4.0);
            ui.label(RichText::new(c.surface).font(medium(13.0)).color(TEXT));
            last = c.surface;
        }
        let what = if c.what == "all" { String::new() } else { format!("{}: ", sentence(c.what)) };
        para(ui, &format!("{what}{}. {}: {}.", c.value, sentence(c.level.words()), c.source));
    }
}
fn legend(ui: &Ui, d: &Desk, area: Rect, top: f32) {
    let p = ui.painter();
    let wide = 190.0;
    let at = pos2(area.right() - SIDE - wide - 20.0, top);
    match d.look {
        Look::Plain | Look::Net => return,
        Look::Parts => {
            let high = 36.0 + 20.0 * PARTS.len() as f32;
            p.rect_filled(Rect::from_min_size(at, vec2(wide + 20.0, high)), 0.0, PLATE);
            p.text(at + vec2(10.0, 8.0), Align2::LEFT_TOP, "Added colour", regular(12.0), DIM);
            for (k, (name, colour)) in PARTS.iter().enumerate() {
                let y = 38.0 + 20.0 * k as f32;
                p.add(style::square(at + vec2(16.0, y), 12.0, *colour));
                p.text(at + vec2(30.0, y), Align2::LEFT_CENTER, *name, regular(12.5), TEXT);
            }
            return;
        }
        Look::Heat | Look::Cells => {}
    }
    p.rect_filled(Rect::from_min_size(at, vec2(wide + 20.0, 48.0)), 0.0, PLATE);
    let strip = Rect::from_min_size(at + vec2(10.0, 10.0), vec2(wide, 9.0));
    let n = 48;
    for k in 0..n {
        let t = k as f64 / (n - 1) as f64;
        let colour = if d.look == Look::Heat { heat(t) } else { charge(t) };
        let x = strip.left() + wide * k as f32 / n as f32;
        p.rect_filled(
            Rect::from_min_size(pos2(x, strip.top()), vec2(wide / n as f32 + 0.6, 9.0)),
            0.0,
            colour,
        );
    }
    let [low, high] = d.heat_scale();
    let (a, m, b) = if d.look == Look::Heat {
        (format!("{low:.0} K"), format!("{:.1} K", 0.5 * (low + high)), format!("{high:.0} K"))
    } else {
        ("0 V".into(), "0.5 V".into(), "1 V".into())
    };
    for (x, align, text) in [
        (strip.left(), Align2::LEFT_TOP, a),
        (strip.center().x, Align2::CENTER_TOP, m),
        (strip.right(), Align2::RIGHT_TOP, b),
    ] {
        p.text(pos2(x, strip.bottom() + 5.0), align, text, figures(12.0), TEXT);
    }
}
/// A length in the picture with its size, on a plate that begins at `at`, its lower left corner.
fn scale_bar(ui: &Ui, d: &Desk, at: egui::Pos2) -> Rect {
    let point = d.orbit.pixel(d.width) * ui.ctx().pixels_per_point() as f64;
    let most = 150.0 * point;
    let ten = 10f64.powf(most.log10().floor());
    let long = ten * [5.0, 2.0, 1.0].into_iter().find(|m| m * ten <= most).unwrap_or(1.0);
    let wide = (long / point) as f32;
    let p = ui.painter();
    let g = p.layout_no_wrap(format!("{} at the focus", metres(long)), figures(12.5), TEXT);
    let size = vec2(wide + g.size().x + 32.0, SCALE);
    let back = Rect::from_min_size(pos2(at.x, at.y - SCALE), size);
    p.rect_filled(back, 0.0, PLATE);
    let (x, y) = (back.left() + 10.0, back.center().y);
    let s = Stroke::new(1.5, TEXT);
    p.hline(x..=x + wide, y, s);
    p.vline(x, y - 4.0..=y + 4.0, s);
    p.vline(x + wide, y - 4.0..=y + 4.0, s);
    p.galley(pos2(x + wide + 12.0, y - 0.5 * g.size().y), g, TEXT);
    back
}
/// The strip that every exported picture carries.
fn caption(ui: &Ui, d: &Desk, area: Rect, samples: u32) {
    let s = status(d);
    let p = ui.painter();
    let lines = [
        format!("{}. {}. {}.", s.observation, s.source, s.evidence),
        format!(
            "Run {} ({}), {}, {}. {} across at the focus, {}.",
            s.run,
            &s.run_digest[..12.min(s.run_digest.len())],
            s.time,
            s.playback,
            metres(s.field_width_m),
            if samples < 2 { "in motion, smoothed".into() } else { format!("{samples} samples per pixel") }
        ),
    ];
    let wide = area.width() - 2.0 * SIDE;
    let lines = lines.into_iter().zip([TEXT, DIM]).map(|(t, c)| p.layout(t, regular(12.0), c, wide));
    let lines: Vec<_> = lines.collect();
    let high = lines.iter().map(|g| g.size().y + 3.0).sum::<f32>() + 13.0;
    let bar = Rect::from_min_max(pos2(area.left(), area.bottom() - high), area.max);
    p.rect_filled(bar, 0.0, Color32::from_black_alpha(235));
    let mut at = bar.min + vec2(SIDE, 8.0);
    for g in lines {
        let step = g.size().y + 3.0;
        p.galley(at, g, TEXT);
        at.y += step;
    }
    scale_bar(ui, d, pos2(area.left() + SIDE, bar.top() - GAP));
    legend(ui, d, area, area.top() + 150.0);
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Pause,
    Back,
    Next,
}
fn icon(ui: &mut Ui, what: Icon) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let p = ui.painter();
    // Amber while the time runs, and while a button is held.
    let on = matches!(what, Icon::Pause) || response.is_pointer_button_down_on();
    let (fill, edge, ink) = match (on, response.hovered() || response.has_focus()) {
        (true, _) => (AMBER, AMBER, Color32::BLACK),
        (false, true) => (Color32::from_gray(0x2b), TEXT, TEXT),
        (false, false) => (PANEL, EDGE, TEXT),
    };
    p.rect(r, 0.0, fill, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let c = r.center();
    let triangle = |x: f32, dir: f32, size: f32| {
        let q = vec![
            pos2(x - dir * size * 0.5, c.y - size),
            pos2(x + dir * size, c.y),
            pos2(x - dir * size * 0.5, c.y + size),
        ];
        egui::Shape::convex_polygon(q, ink, Stroke::NONE)
    };
    let slab = |x: f32| Rect::from_center_size(pos2(x, c.y), vec2(3.0, 13.0));
    match what {
        Icon::Play => _ = p.add(triangle(c.x - 1.0, 1.0, 7.0)),
        Icon::Pause => [c.x - 3.5, c.x + 3.5].iter().for_each(|x| _ = p.rect_filled(slab(*x), 0.0, ink)),
        Icon::Next => {
            p.add(triangle(c.x - 1.0, 1.0, 5.5));
            p.rect_filled(slab(c.x + 6.5), 0.0, ink);
        }
        Icon::Back => {
            p.add(triangle(c.x + 1.0, -1.0, 5.5));
            p.rect_filled(slab(c.x - 6.5), 0.0, ink);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn lengths_and_speeds_read_well() {
        assert_eq!(metres(0.12), "12.0 cm");
        assert_eq!(metres(3.0e-7), "300 nm");
        assert_eq!(metres(1.6e-3), "1.60 mm");
        assert_eq!(pace(2e-9), "1 s here is 2.0 ns there, 500 million times slower");
        assert_eq!(pace(2e-11), "1 s here is 20 ps there, 50 billion times slower");
        assert_eq!(pace(60.0), "1 s here is 60 s there, 60 times faster");
    }

    fn waits(state: State, without: Option<&'static str>) -> Waits {
        Waits { state, without, since: Duration::from_millis(35_400) }
    }
    /// Every text that stands in the window's place for the picture.
    fn said(w: Waits) -> String {
        let controls = Controls { waits: Some(w), ..Default::default() };
        texts(|ui| controls.wait(ui, ui.max_rect(), 800.0))
    }
    fn texts(show: impl FnMut(&mut Ui)) -> String {
        let ctx = egui::Context::default();
        crate::style::apply(&ctx);
        let area = Rect::from_min_size(egui::Pos2::ZERO, vec2(1440.0, 900.0));
        let raw = egui::RawInput { screen_rect: Some(area), ..Default::default() };
        let mut out = ctx.run_ui(raw, show);
        out.textures_delta.clear();
        let texts = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        });
        texts.collect::<Vec<_>>().join("\n")
    }
    #[test]
    fn says_that_the_run_is_read() {
        assert!(texts(|ui| reads(ui)).starts_with("Reading the run\n"));
    }
    #[test]
    fn says_how_far_the_first_picture_is() {
        let text = said(waits(State::Preparing { ready: 4, of: 16 }, None));
        assert!(text.contains("Preparing the picture"), "{text}");
        assert!(text.contains("Ready: 4 of 16 parts, after 35 s."), "{text}");
        assert!(!text.contains('%'), "{text}");
        assert_eq!(said(waits(State::Ready, None)), "");
    }
    #[test]
    fn says_why_there_is_no_picture() {
        let why = format!(
            "The part \"picture, light\" could not be prepared. In line 7:\n  ┌─ wgsl:7:1\n  │ `{}`",
            "x".repeat(2000)
        );
        let text = said(waits(State::Failed(why), None));
        assert!(
            text.contains("The picture cannot be drawn") && text.contains("In line 7: wgsl:7:1 \"x"),
            "{text}"
        );
        // What does not fit is in the terminal.
        assert!(text.len() < 1200 && text.contains(" …"), "{text}");
    }
    #[test]
    fn says_what_a_picture_lacks() {
        let line = Some("the line around a selected part");
        let text = still(&waits(State::Preparing { ready: 14, of: 16 }, line));
        assert_eq!(text, "Not ready yet: the line around a selected part. Ready: 14 of 16 parts.");
        let text = still(&waits(State::Failed("The driver gave up.".into()), line));
        assert_eq!(text, "Missing: the line around a selected part. The driver gave up.");
    }
}
