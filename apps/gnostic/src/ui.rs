//! Controls and gestures. Reads the session, returns `Command`s, and holds only what is open on screen.
use crate::overlay::{self, change, nm, percent, radius, ring_name};
use crate::session::{Command, Reading, Session};
use crate::style::{
    self, DIM, EDGE, MARK, Mark, PALE, PANEL, PLATE, Slide, TEXT, WARN, figures, lockup, medium, regular,
    tick,
};
use egui::{
    Align2, Area, Button, DragValue, Frame, Id, Key, Label, Margin, Order, PointerButton, Pos2, Rect,
    Response, RichText, Sense, Stroke, Ui, pos2, vec2,
};
use gnostic_rings::{
    ASSUMPTIONS, Action,
    scene::{Body, white_level},
};
use gnostic_store::Check;
use gnostic_world::{Kind, Mode, Quantity, show};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Ring,
    Lift,
    Light,
    Compare,
    Receipt,
    About,
}
const TOOLS: [(Tool, &str); 6] = [
    (Tool::Ring, "Ring"),
    (Tool::Lift, "Lift"),
    (Tool::Light, "Light"),
    (Tool::Compare, "Compare"),
    (Tool::Receipt, "Receipt"),
    (Tool::About, "About"),
];

/// Things only the platform can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Save,
    Open,
}

/// What the shell knows about the machine.
pub struct Machine<'a> {
    pub name: String,
    pub checks: &'a [Check],
    pub check_note: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Pan,
    Orbit,
    Divider,
    Inspect,
}

#[derive(Default)]
pub struct Controls {
    open: Option<Tool>,
    grip: Option<Grip>,
    /// The last thing that happened to a receipt.
    pub receipt_note: Option<Result<String, String>>,
    pub asks: Vec<Ask>,
    /// Where each control is, by its text, so that tests can press them.
    pub places: Vec<(String, Rect)>,
}

/// Seconds a press is held before it reads the point beneath it.
const HOLD: f64 = 0.35;

impl Controls {
    pub fn show(&mut self, ui: &mut Ui, session: &mut Session, machine: &Machine) {
        self.places.clear();
        let area = ui.max_rect();
        let narrow = area.width() < 720.0;
        let edge = if narrow { 14.0 } else { 20.0 };
        let reading = self.specimen(ui, session, area);

        let top = self.header(ui, session, area, narrow, edge);
        let free = Rect::from_min_max(pos2(area.left(), top), area.max);
        overlay::draw(session, ui.painter(), area, free);
        let floor = area.bottom() - edge - if narrow { 48.0 } else { 0.0 };
        overlay::scale_and_key(session, ui.painter(), pos2(area.left() + edge, floor));
        self.tools(ui, session, machine, area, narrow, edge);
        self.hint(ui, session, area, floor);
        if let Some((at, reading)) = reading {
            inspector(ui, session, at, reading, area);
        }
        self.keys(ui, session);
    }

    /// Gestures on the specimen itself. Returns a reading while the pointer is held still.
    fn specimen(
        &mut self,
        ui: &Ui,
        session: &mut Session,
        area: Rect,
    ) -> Option<(Pos2, Result<Reading, String>)> {
        let r = ui.interact(area, Id::unique("specimen"), Sense::click_and_drag());
        let ratio = session.viewport.ratio;
        let px = |p: Pos2| [(p.x - area.left()) as f64 * ratio, (p.y - area.top()) as f64 * ratio];
        let divider = session.comparing().map(|(_, d)| area.left() + area.width() * d as f32);
        let on_divider = |p: Pos2| divider.is_some_and(|x| (p.x - x).abs() < 14.0);

        if let Some(at) = r.hover_pos() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let factor = (-scroll as f64 * 0.0022).exp() / zoom as f64;
            if factor != 1.0 {
                let at = ui.input(|i| i.multi_touch().map_or(at, |t| t.center_pos));
                session.apply(Command::Zoom { at: px(at), factor });
            }
            if on_divider(at) || self.grip == Some(Grip::Divider) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }
        let two_fingers = ui.input(|i| i.multi_touch().map(|t| t.translation_delta));
        if let Some(d) = two_fingers.filter(|_| r.is_pointer_button_down_on()) {
            self.grip = Some(Grip::Pan);
            session.apply(Command::Pan([d.x as f64 * ratio, d.y as f64 * ratio]));
        } else if r.dragged() {
            let (d, shift, start, moved) = ui.input(|i| {
                let moved = i.pointer.total_drag_delta().unwrap_or_default().length() > 6.0;
                (i.pointer.delta(), i.modifiers.shift, i.pointer.press_origin(), moved)
            });
            let turn = shift || r.dragged_by(PointerButton::Secondary);
            let choose = || match start {
                Some(p) if on_divider(p) => Grip::Divider,
                _ if turn => Grip::Orbit,
                _ => Grip::Pan,
            };
            if self.grip.is_none() && moved {
                self.grip = Some(choose());
            }
            match self.grip {
                Some(Grip::Pan) if d != egui::Vec2::ZERO => {
                    session.apply(Command::Pan([d.x as f64 * ratio, d.y as f64 * ratio]));
                }
                Some(Grip::Orbit) if d != egui::Vec2::ZERO => {
                    let per_point = 0.006;
                    let (tilt, turn) = (-d.y as f64 * per_point, -d.x as f64 * per_point);
                    session.apply(Command::Orbit { tilt, turn });
                }
                Some(Grip::Divider) => {
                    if let Some(p) = r.interact_pointer_pos() {
                        session.apply(Command::Divide(((p.x - area.left()) / area.width()) as f64));
                    }
                }
                _ => {}
            }
        }
        let mut reading = None;
        if r.is_pointer_button_down_on() {
            let (since, now) = ui.input(|i| (i.pointer.press_start_time(), i.time));
            let held = since.map_or(0.0, |t| now - t);
            if self.grip.is_none() && held >= HOLD && !session.is_moving() {
                self.grip = Some(Grip::Inspect);
            }
            if self.grip.is_none() {
                ui.ctx().request_repaint_after_secs((HOLD - held).max(0.01) as f32);
            }
            if let (Some(Grip::Inspect), Some(p)) = (self.grip, r.interact_pointer_pos()) {
                reading = Some((p, session.inspect(px(p)).map_err(|e| e.reason)));
            }
        } else {
            if let Some(p) = r.interact_pointer_pos().filter(|_| r.clicked() && self.grip.is_none()) {
                session.apply(Command::Pick(px(p)));
                if session.selected.is_some() && session.notice.is_none() && self.open.is_none() {
                    self.open = Some(Tool::Ring);
                }
            }
            if !ui.input(|i| i.pointer.any_down()) {
                self.grip = None;
            }
        }
        reading
    }

    /// Mode, evidence, state and time. Always visible. Returns where it ends.
    fn header(&mut self, ui: &Ui, session: &mut Session, area: Rect, narrow: bool, edge: f32) -> f32 {
        // The mark, and the three views beside it or below it.
        let corner = area.min + vec2(edge, 10.0);
        let sign = Rect::from_min_size(corner, vec2(182.0, MARK + 16.0));
        ui.painter().rect_filled(sign, 0.0, PLATE);
        lockup(ui, corner + vec2(8.0, 8.0));
        let at = if narrow { sign.left_bottom() } else { sign.right_top() };
        let modes = Area::new(Id::unique("modes")).order(Order::Middle).fixed_pos(at);
        let room = Margin::symmetric(8, if narrow { 0 } else { 12 });
        let shown = modes.show(ui.ctx(), |ui| {
            Frame::new().fill(PLATE).inner_margin(room).show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 26.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    for (mode, key) in [(Mode::Instrument, "1"), (Mode::Section, "2"), (Mode::Field, "3")] {
                        let on = session.mode == mode;
                        let r = self.word(ui, mode.label(), on).on_hover_text(match mode {
                            Mode::Instrument => {
                                format!("What an ideal sensor would see from above. Key {key}")
                            }
                            Mode::Section => {
                                format!("Cut through the glass at the selected point. Key {key}")
                            }
                            Mode::Field => format!("Light between the surfaces, painted as data. Key {key}"),
                        });
                        if r.clicked() {
                            session.apply(Command::Look(mode));
                        }
                    }
                })
            });
        });
        let mut y = shown.response.rect.bottom() + 6.0;
        let p = ui.painter();
        let state = session.state();
        let trying = session.is_trying();
        let run = session.history.number(session.run).unwrap_or(0);
        let facts = format!("{} light, lens lifted {}", nm(state.wavelength.si), nm(state.lift.si));
        let time = if trying {
            "Trying a change. Release to record it.".to_owned()
        } else {
            format!("Run {run}. Static state, no time axis.")
        };
        let width = if narrow { area.width() - 2.0 * edge - 16.0 } else { 330.0f32.min(0.45 * area.width()) };
        let put = |y: f32, text: String, font, colour| {
            let g = p.layout(text, font, colour, width);
            let back = Rect::from_min_size(pos2(area.left() + edge, y), g.size() + vec2(16.0, 6.0));
            p.rect_filled(back, 0.0, PLATE);
            p.galley(back.min + vec2(8.0, 3.0), g, colour);
            back.bottom()
        };
        if narrow {
            y = put(y, format!("{facts}. {time}"), regular(12.5), TEXT) + 3.0;
        }
        y = put(y, evidence(session), regular(12.5), DIM);
        if !narrow {
            let right = pos2(area.right() - edge - 8.0, area.top() + 16.0);
            let a = p.layout_no_wrap(facts, figures(13.0), TEXT);
            let b = p.layout_no_wrap(time, regular(12.5), if trying { PALE } else { DIM });
            let w = a.size().x.max(b.size().x);
            let r = Rect::from_min_max(
                pos2(right.x - w - 8.0, right.y - 6.0),
                right + vec2(8.0, a.size().y + b.size().y + 8.0),
            );
            p.rect_filled(r, 0.0, PLATE);
            p.galley(right - vec2(a.size().x, 0.0), a.clone(), TEXT);
            p.galley(right + vec2(-b.size().x, a.size().y + 2.0), b, TEXT);
        }
        y + 4.0
    }

    fn hint(&self, ui: &Ui, session: &Session, area: Rect, floor: f32) {
        let text = match &session.notice {
            Some(n) => sentence(n),
            None if session.selected.is_none() && session.marks.is_empty() && self.open.is_none() => {
                "Click a dark ring. Scroll to zoom, hold to read a point.".into()
            }
            None => return,
        };
        let p = ui.painter();
        let g = p.layout(text, medium(13.5), TEXT, area.width() - 40.0);
        let y = if area.width() < 720.0 { floor - 78.0 } else { area.bottom() - 74.0 };
        let r = Align2::CENTER_BOTTOM.anchor_size(pos2(area.center().x, y), g.size());
        p.rect(r.expand2(vec2(12.0, 8.0)), 0.0, PANEL, Stroke::new(1.0, EDGE), egui::StrokeKind::Inside);
        p.galley(r.min, g, TEXT);
    }

    fn tools(&mut self, ui: &Ui, s: &mut Session, machine: &Machine, area: Rect, narrow: bool, edge: f32) {
        let (align, at) = if narrow {
            (Align2::CENTER_BOTTOM, pos2(area.center().x, area.bottom() - 6.0))
        } else {
            (Align2::RIGHT_BOTTOM, area.max - vec2(edge, 12.0))
        };
        let row = Area::new(Id::unique("tools")).order(Order::Middle).pivot(align).fixed_pos(at).show(
            ui.ctx(),
            |ui| {
                Frame::new().fill(PLATE).inner_margin(Margin::symmetric(14, 5)).show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 26.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = if narrow { 12.0 } else { 18.0 };
                        for (tool, name) in TOOLS {
                            if self.word(ui, name, self.open == Some(tool)).clicked() {
                                self.open = (self.open != Some(tool)).then_some(tool);
                            }
                        }
                    })
                });
            },
        );
        let Some(tool) = self.open else { return };
        let wide = if tool == Tool::Compare { 470.0 } else { 330.0f32 };
        let width = wide.min(area.width() - 2.0 * 10.0 - 32.0);
        let x = if narrow { area.center().x } else { area.right() - edge };
        let bottom = row.response.rect.top() - if narrow { 0.0 } else { 6.0 };
        let panel =
            Area::new(Id::unique("panel")).order(Order::Foreground).pivot(align).fixed_pos(pos2(x, bottom));
        panel.show(ui.ctx(), |ui| {
            let frame =
                Frame::new().fill(PANEL).stroke(Stroke::new(1.0, EDGE)).inner_margin(Margin::same(16));
            frame.show(ui, |ui| {
                ui.set_width(width);
                let tallest = (bottom - area.top() - 60.0).max(160.0);
                // The area remembers its last height. Without this the panel could never grow.
                ui.set_max_height(tallest);
                egui::ScrollArea::vertical().max_height(tallest).show(ui, |ui| match tool {
                    Tool::Ring => self.ring(ui, s),
                    Tool::Lift => self.lift(ui, s),
                    Tool::Light => self.light(ui, s),
                    Tool::Compare => self.compare(ui, s, narrow),
                    Tool::Receipt => self.receipt(ui, s),
                    Tool::About => about(ui, machine),
                });
            });
        });
    }

    fn ring(&mut self, ui: &mut Ui, s: &mut Session) {
        let film = s.film();
        let orders = film.dark_orders();
        let at = s.selected.map(|sel| (sel, sel.point.at[0].hypot(sel.point.at[1])));
        let current = at.and_then(|(sel, _)| sel.ring).or(s.ring());
        ui.horizontal(|ui| {
            let now = current.unwrap_or(0);
            if self.key(ui, "\u{2212}", "Previous ring").clicked() {
                s.apply(Command::SelectRing(now.saturating_sub(1).max(*orders.start())));
            }
            ui.add_sized(
                [112.0, 34.0],
                Label::new(
                    RichText::new(current.map_or("No ring yet".into(), ring_name))
                        .font(medium(15.0))
                        .color(TEXT),
                ),
            );
            if self.key(ui, "+", "Next ring").clicked() {
                let next = if current.is_none() { 1 } else { now + 1 };
                s.apply(Command::SelectRing(next.clamp(*orders.start(), *orders.end())));
            }
        });
        if let Some((sel, r)) = at {
            let gap = film.gap(r);
            facts(
                ui,
                &[
                    ("From the centre", radius(r, sel.blur)),
                    ("Gap there", nm(gap)),
                    ("Half waves in the gap", show::number((film.order(gap) * 100.0).round() / 100.0, 5)),
                    ("Reflects", percent(film.reflected(r))),
                ],
            );
            let locked = s.marks.iter().any(|m| {
                let p = m.bookmark.point.at;
                (p[0] - sel.point.at[0]).hypot(p[1] - sel.point.at[1]) < 1e-9
            });
            if !locked && self.button(ui, "Lock bookmark on the plate").clicked() {
                s.apply(Command::Lock);
            }
        }
        let mut wanted = None;
        for (i, m) in s.marks.iter().enumerate() {
            ui.horizontal(|ui| {
                let [x, y, _] = m.bookmark.point.at;
                ui.label(RichText::new(&m.bookmark.name).font(medium(13.5)).color(PALE));
                ui.label(RichText::new(format!("fixed at {}", radius(x.hypot(y), m.blur))).color(TEXT));
                if self.small(ui, "Go").clicked() {
                    wanted = Some(Command::GoTo(i));
                }
                if self.small(ui, "Remove").clicked() {
                    wanted = Some(Command::Remove(i));
                }
            });
        }
        if let Some(c) = wanted {
            s.apply(c);
        }
        let Some(order) = s.ring() else { return };
        ui.separator();
        let mut on = s.tracked.is_some();
        let text = format!("Track {}", ring_name(order).to_lowercase());
        let r = tick(ui, &mut on, &text);
        self.note("Track", &r);
        if r.changed() {
            s.apply(Command::Track(on));
        }
        if let Some(order) = s.tracked {
            match film.dark_radius(order) {
                Some(r) => {
                    let mut rows = vec![("Minimum is now at", radius(r, None))];
                    if let Some(m) = s.marks.last() {
                        let [x, y, _] = m.bookmark.point.at;
                        let d = r - x.hypot(y);
                        let way = if d < 0.0 { "inside" } else { "outside" };
                        let far = if d.abs() < 1e-9 {
                            "on the bookmark".into()
                        } else {
                            format!("{} {way}", show::length(d.abs(), 4))
                        };
                        rows.push(("From the bookmark", far));
                    }
                    facts(ui, &rows);
                    if self.small(ui, "Go to the minimum").clicked() {
                        s.apply(Command::GoToTracked);
                    }
                }
                None => _ = ui.label(format!("{} is no longer present.", ring_name(order))),
            }
        }
        ui.label("A ring is a place in the pattern. It moves over the glass, the bookmark does not.");
    }

    /// One number with a slider, typed entry and shortcuts. Dragging tries a value, letting go records it.
    #[allow(clippy::too_many_arguments)]
    fn dial(
        &mut self,
        ui: &mut Ui,
        s: &mut Session,
        now: f64,
        range: std::ops::RangeInclusive<f64>,
        step: f64,
        presets: &[(String, f64)],
        action: impl Fn(f64) -> Action,
    ) {
        let mut v = (now * 1e10).round() / 10.0;
        let mut last = None;
        ui.horizontal(|ui| {
            let typed = DragValue::new(&mut v)
                .speed(step)
                .suffix(RichText::new(" nm").font(figures(13.0)))
                .max_decimals(1)
                .update_while_editing(false);
            let r = ui.add_sized([110.0, 34.0], typed);
            self.note("Value", &r);
            last = Some(r);
        });
        ui.spacing_mut().slider_width = ui.available_width() - 4.0;
        let slider = Slide { range, logarithmic: false, step, unit: None }.show(ui, &mut v);
        self.note("Slider", &slider);
        for r in [last.expect("drawn above"), slider] {
            if r.dragged() && r.changed() {
                s.apply(Command::Try(action(v)));
            } else if r.drag_stopped() || (r.changed() && !r.dragged()) {
                s.apply(Command::Commit(action(v)));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (name, value) in presets {
                if self.small(ui, name).clicked() {
                    s.apply(Command::Commit(action(*value)));
                }
            }
        });
    }

    fn lift(&mut self, ui: &mut Ui, s: &mut Session) {
        title(ui, "Raise the lens");
        let quarter = s.state().wavelength.si * 1e9 / 4.0;
        let quarter = (quarter * 10.0).round() / 10.0;
        let presets = [
            ("Touching".to_owned(), 0.0),
            (format!("\u{bc} wave, {quarter} nm"), quarter),
            (format!("\u{bd} wave, {} nm", 2.0 * quarter), 2.0 * quarter),
        ];
        let now = s.state().lift.si;
        self.dial(ui, s, now, 0.0..=600.0, 0.5, &presets, |v| {
            Action::Lift(Quantity::declared(v / 1e9, Kind::Length))
        });
        effect(ui, s);
    }
    fn light(&mut self, ui: &mut Ui, s: &mut Session) {
        title(ui, "Wavelength in vacuum");
        let presets = [450.0, 550.0, 650.0].map(|v: f64| (format!("{v} nm"), v));
        let now = s.state().wavelength.si;
        self.dial(ui, s, now, 400.0..=700.0, 1.0, &presets, |v| {
            Action::Wavelength(Quantity::declared(v / 1e9, Kind::VacuumWavelength))
        });
        effect(ui, s);
    }

    fn compare(&mut self, ui: &mut Ui, s: &mut Session, narrow: bool) {
        let mut on = s.divider.is_some();
        let r = tick(ui, &mut on, "Split the view, before and after");
        self.note("Split", &r);
        if r.changed() {
            s.apply(Command::Compare(on));
        }
        let mark = s.marks.last().cloned();
        let order = s.tracked.or(mark.as_ref().and_then(|m| m.ring));
        let mut wanted = None;
        egui::Grid::new("runs").num_columns(6).spacing(vec2(if narrow { 9.0 } else { 16.0 }, 4.0)).show(
            ui,
            |ui| {
                ui.spacing_mut().interact_size.y = 22.0;
                let name = mark.as_ref().map_or("A".into(), |m| m.bookmark.name.clone());
                let ring = order.map_or("Ring".into(), |m| format!("Ring {m}"));
                for h in ["Run", "Lift", "Light", &format!("Gap at {name}"), "Reflects", &ring] {
                    ui.label(RichText::new(h).size(12.5).color(DIM));
                }
                ui.end_row();
                for (i, run) in s.history.runs().iter().enumerate() {
                    let shown = run.run == s.run;
                    let r = self.word(ui, &format!("{}", i + 1), shown);
                    if r.on_hover_text("Show this run").clicked() {
                        wanted = Some(run.run);
                    }
                    let read = mark.as_ref().map(|m| s.at_mark(run, m));
                    let value = |i: usize| read.as_ref()?.get(i)?.value.map(|q| q.si);
                    let cells = [
                        nm(run.state.lift.si),
                        nm(run.state.wavelength.si),
                        value(0).map_or("no bookmark".into(), nm),
                        value(1).map_or("".into(), percent),
                        match (order, run.state.film()) {
                            (Some(m), f) => f
                                .dark_radius(m)
                                .map_or("absent".into(), |r| show::length_to(r, 1e-3, "mm", 1e-7)),
                            _ => "".into(),
                        },
                    ];
                    for c in cells {
                        ui.label(RichText::new(c).font(figures(12.0)).color(if shown { TEXT } else { DIM }));
                    }
                    ui.end_row();
                }
            },
        );
        if let Some(id) = wanted {
            s.apply(Command::Show(id));
        }
        let text = match mark {
            Some(_) => "The bookmark stays on the same glass in every run. The ring does not.",
            None => "Lock a bookmark to read the same point in every run.",
        };
        ui.label(text);
    }

    fn receipt(&mut self, ui: &mut Ui, s: &Session) {
        title(ui, "Keep or reopen this experiment");
        let (runs, marks) = (s.history.runs().len(), s.marks.len());
        ui.label(format!(
            "Holds {}, {} and the readings at each one, with a digest that shows any later change.",
            count(runs, "run"),
            count(marks, "bookmark")
        ));
        ui.horizontal(|ui| {
            if self.button(ui, "Save receipt").clicked() {
                self.asks.push(Ask::Save);
            }
            if self.button(ui, "Open receipt").clicked() {
                self.asks.push(Ask::Open);
            }
        });
        match &self.receipt_note {
            Some(Ok(t)) => _ = ui.label(RichText::new(t).color(TEXT)),
            Some(Err(t)) => _ = ui.label(RichText::new(t).color(WARN)),
            None => {}
        }
    }

    fn keys(&mut self, ui: &Ui, s: &mut Session) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let pressed = |k| ui.input(|i| i.key_pressed(k) && !i.modifiers.command);
        for (key, command) in [
            (Key::Num1, Command::Look(Mode::Instrument)),
            (Key::Num2, Command::Look(Mode::Section)),
            (Key::Num3, Command::Look(Mode::Field)),
            (Key::B, Command::Lock),
            (Key::T, Command::Track(s.tracked.is_none())),
            (Key::C, Command::Compare(s.divider.is_none())),
            (Key::Num0, Command::Reset),
        ] {
            if pressed(key) {
                s.apply(command);
            }
        }
        let next = s.ring().map_or(1, |m| m + 1);
        if pressed(Key::CloseBracket) {
            s.apply(Command::SelectRing(next));
        }
        if pressed(Key::OpenBracket) && next > 1 {
            s.apply(Command::SelectRing(next - 2));
        }
        let middle = [0.5 * s.viewport.width, 0.5 * s.viewport.height];
        for (key, factor) in [(Key::Plus, 0.8), (Key::Equals, 0.8), (Key::Minus, 1.25)] {
            if pressed(key) {
                s.apply(Command::Zoom { at: middle, factor });
            }
        }
        // Arrow keys belong to a focused control first, such as a slider.
        if ui.memory(|m| m.focused().is_none()) {
            let d = 40.0 * s.viewport.ratio;
            for (key, delta) in [
                (Key::ArrowLeft, [d, 0.0]),
                (Key::ArrowRight, [-d, 0.0]),
                (Key::ArrowUp, [0.0, d]),
                (Key::ArrowDown, [0.0, -d]),
            ] {
                if pressed(key) {
                    s.apply(Command::Pan(delta));
                }
            }
        }
        if pressed(Key::Escape) {
            self.open = None;
        }
    }

    fn note(&mut self, name: &str, r: &Response) {
        self.places.push((name.to_owned(), r.rect));
    }
    /// A bare word that acts as a switch.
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
    fn small(&mut self, ui: &mut Ui, text: &str) -> Response {
        let r = ui.add(Button::new(RichText::new(text).font(regular(12.5))).min_size(vec2(0.0, 30.0)));
        self.note(text, &r);
        r
    }
    fn key(&mut self, ui: &mut Ui, text: &str, says: &str) -> Response {
        let r = ui.add_sized([38.0, 34.0], Button::new(RichText::new(text).font(medium(17.0))));
        self.note(says, &r);
        r.on_hover_text(says)
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(style::title(23.0)).color(TEXT));
}
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
fn sentence(s: &str) -> String {
    let mut c = s.chars();
    let first = c.next().map(|f| f.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{first}{}{}", c.as_str(), if s.ends_with('.') { "" } else { "." })
}
fn facts(ui: &mut Ui, rows: &[(&str, String)]) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        ui.spacing_mut().item_spacing.y = 5.0;
        for (name, value) in rows {
            ui.horizontal(|ui| {
                ui.label(*name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(value).font(figures(12.5)).color(TEXT));
                });
            });
        }
    });
}

/// What the current change does at the bookmark, beside what it does to the ring.
fn effect(ui: &mut Ui, s: &Session) {
    let film = s.film();
    let was = s.before().map(|b| b.state.film());
    let Some(m) = s.marks.last() else {
        let c = |f: &gnostic_rings::Film| percent(f.reflected(0.0));
        facts(ui, &[("The centre reflects", change(was.as_ref().map(c), c(&film)))]);
        ui.label("Lock a bookmark on a ring to follow one point of the glass.");
        return;
    };
    let [x, y, _] = m.bookmark.point.at;
    let r = x.hypot(y);
    let name = &m.bookmark.name;
    let (gap, light) = (format!("Gap at {name}"), format!("{name} reflects"));
    let read = |f: &gnostic_rings::Film| (nm(f.gap(r)), percent(f.reflected(r)));
    let (now, before) = (read(&film), was.as_ref().map(read));
    let (g, l) = before.unzip();
    facts(ui, &[(&gap, change(g, now.0)), (&light, change(l, now.1))]);
    if let Some(order) = s.tracked.or(m.ring) {
        let at = |f: &gnostic_rings::Film| {
            f.dark_radius(order).map_or("absent".into(), |r| show::length_to(r, 1e-3, "mm", 1e-6))
        };
        let label = format!("{} is at", ring_name(order));
        facts(ui, &[(&label, change(was.as_ref().map(at), at(&film)))]);
    }
}

fn about(ui: &mut Ui, machine: &Machine) {
    title(ui, "Why can a clear gap look black?");
    let text = |ui: &mut Ui, t: &str| _ = ui.label(RichText::new(t).color(TEXT));
    text(
        ui,
        "Light reflects from both sides of the gap. Where a whole number of half waves fits between them, the two reflections cancel and no light comes back. That place looks black, and all the light goes through.",
    );
    text(ui, "Raising the lens by a quarter wave turns every such place into the opposite one.");
    ui.separator();
    title(ui, "What this leaves out");
    for a in ASSUMPTIONS {
        ui.label(a);
    }
    ui.separator();
    title(ui, "How far to trust the picture");
    text(ui, &format!("Drawn by {}.", machine.name));
    match (machine.check_note, machine.checks) {
        (Some(note), _) => _ = ui.label(note),
        (None, []) => _ = ui.label("Comparing this GPU with the reference calculation."),
        (None, checks) => {
            let worst = checks.iter().map(|c| c.worst).fold(0.0, f64::max);
            let ok = checks.iter().all(Check::passed);
            let samples: usize = checks.iter().map(|c| c.samples).sum();
            let verdict = if ok { "within" } else { "outside" };
            ui.label(format!(
                "Its largest error against the 64-bit reference is {worst:.1e}, over {} samples. That is {verdict} the limit of 5e-5.",
                show::number(samples as f64, 9)
            ));
        }
    }
    ui.separator();
    title(ui, "Keys");
    ui.label("1, 2, 3 change the view. [ and ] step through rings. B locks a bookmark, T tracks, C compares. Plus and minus zoom, arrows move, 0 returns to the start. Drag with Shift or the right button to tilt.");
}

/// What kind of thing is on screen, and what it must not be taken for.
fn evidence(s: &Session) -> String {
    let (v, film) = (&s.view, s.film());
    let pixel = v.per_pixel(s.viewport);
    let mut out = match s.mode {
        Mode::Instrument => format!(
            "Simulated ideal image: no camera, aperture or noise. Black is 0%, full colour is {} reflected.",
            percent(white_level(&film))
        ),
        Mode::Section => "Reconstructed geometry in true proportions. The cut is only in the view. Outer faces of the glass are left out.".into(),
        Mode::Field => "Computed field in the section. Colour encodes the value and is not the colour of the light.".into(),
    };
    if s.mode == Mode::Instrument && v.field < 4.0 * film.wavelength {
        out += " Finer than light can resolve: this only enlarges.";
    } else if s.mode != Mode::Instrument && pixel < 1e-10 {
        out += " A pixel is smaller than an atom: this only enlarges an ideal surface.";
    }
    if v.tilt > 0.02 && v.tilt < 1.5 && !s.is_moving() {
        out += " The pattern is painted on the plate as computed for light from straight above.";
    }
    out
}

fn inspector(ui: &Ui, s: &Session, at: Pos2, reading: Result<Reading, String>, area: Rect) {
    let left = at.x > area.center().x;
    let pivot = Align2([
        if left { egui::Align::Max } else { egui::Align::Min },
        if at.y > area.center().y { egui::Align::Max } else { egui::Align::Min },
    ]);
    let corner = at + vec2(if left { -18.0 } else { 18.0 }, 0.0);
    let popup = Area::new(Id::unique("inspector")).order(Order::Tooltip).pivot(pivot).fixed_pos(corner);
    popup.interactable(false).show(ui.ctx(), |ui| {
        let frame = Frame::new().fill(PANEL).stroke(Stroke::new(1.0, PALE)).inner_margin(Margin::same(14));
        frame.show(ui, |ui| {
            ui.set_width(300.0f32.min(area.width() - 80.0));
            ui.spacing_mut().item_spacing.y = 5.0;
            let r = match reading {
                Err(why) => {
                    ui.label(RichText::new(sentence(&why)).color(TEXT));
                    return;
                }
                Ok(r) => r,
            };
            title(ui, r.body.label());
            let [main, gap] = [&r.probes[0], &r.probes[1]];
            let film = s.film();
            // The gap changes across the pixel by its slope, so digits finer than that would be invented.
            let blur = (r.radius / film.sphere * r.pixel).max(1e-10);
            let gap = gap.value.map_or("unknown".into(), |q| show::length_to(q.si, 1e-9, "nm", blur));
            let value = main.value.map(|q| q.si);
            let mut rows = match r.body {
                Body::PlateSurface => vec![
                    ("Reflects", value.map_or("unknown".into(), percent)),
                    ("Averaged over", format!("{} square", show::length(r.pixel, 2))),
                ],
                _ => vec![
                    ("Field squared, relative", value.map_or("unknown".into(), |v| show::number(v, 3))),
                    (
                        "Height above the plate",
                        show::length_to(r.point.at[2], 1e-9, "nm", r.pixel.max(1e-10)),
                    ),
                    ("Read at", "a single point".into()),
                ],
            };
            rows.push(("Gap here", gap));
            rows.push(("From the centre", radius(r.radius, Some(r.pixel))));
            rows.push(("Time", "static, no interval".into()));
            rows.push(("Origin", main.evidence.label().to_lowercase()));
            let error = main.numerical_error.map_or("unknown".into(), |e| format!("below {}", scientific(e)));
            rows.push(("Numerical error", error));
            rows.push(("Input uncertainty", "unknown, inputs are declared".into()));
            facts(ui, &rows);
        });
    });
}
fn scientific(v: f64) -> String {
    format!("{v:.0e}")
}
