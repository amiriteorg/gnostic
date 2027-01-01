//! Marks drawn over the specimen: selection, bookmarks, measurements, the tracked minimum and the scale.
use crate::session::{Mark, Session};
use crate::style::{AMBER, DIM, PALE, PLATE, TEXT, diamond, figures, medium, regular};
use egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use gnostic_navigation::scale_bar;
use gnostic_observe::srgb8;
use gnostic_rings::{Film, scene::FIELD_MAP};
use gnostic_world::{Mode, Vec3, frame::add, frame::dot, frame::scale, frame::sub, show};

pub fn nm(si: f64) -> String {
    show::length_to(si, 1e-9, "nm", 1e-10).replace(".0 nm", " nm")
}
/// A radius, to the nanometre when computed and to the pixel when pointed at.
pub fn radius(si: f64, blur: Option<f64>) -> String {
    show::length_to(si, 1e-3, "mm", blur.unwrap_or(1e-9).max(1e-9))
}
pub fn percent(fraction: f64) -> String {
    let p = (100.0 * fraction * 10.0).round() / 10.0;
    format!("{}%", show::number(p, 3))
}
pub fn ring_name(order: u32) -> String {
    if order == 0 { "Dark centre".into() } else { format!("Dark ring {order}") }
}
/// "1,100 nm", or "1,100 nm → 1,237.5 nm" when the two states differ.
pub fn change(before: Option<String>, now: String) -> String {
    match before {
        Some(b) if b != now => format!("{b} \u{2192} {now}"),
        _ => now,
    }
}

struct Pen<'a> {
    s: &'a Session,
    p: &'a Painter,
    ratio: f64,
    area: Rect,
}

pub fn draw(session: &Session, painter: &Painter, area: Rect, free: Rect) {
    let pen = Pen { s: session, p: painter, ratio: session.viewport.ratio, area };
    let tilt = session.view.tilt;
    if session.is_moving() {
        // In flight only the point being approached or left stays marked.
        if let Some(m) = session.marks.last() {
            pen.dot(pen.at(m.bookmark.point.at));
        }
    } else if tilt < 0.6 {
        pen.overhead();
    } else if tilt > 1.4 {
        pen.section();
    } else {
        for m in &session.marks {
            pen.dot(pen.at(m.bookmark.point.at));
        }
    }
    if let Some((before, d)) = session.comparing() {
        let x = area.left() + area.width() * d as f32;
        painter.vline(x, area.y_range(), Stroke::new(1.0, Color32::from_white_alpha(150)));
        let y = area.center().y;
        let handle = Rect::from_center_size(pos2(x, y), vec2(22.0, 22.0));
        painter.rect(handle, 0.0, PLATE, Stroke::new(1.0, TEXT), egui::StrokeKind::Inside);
        for side in [-1.0, 1.0] {
            let tip = pos2(x + side * 6.5, y);
            painter.line_segment([tip, tip + vec2(-side * 3.0, -3.0)], Stroke::new(1.2, TEXT));
            painter.line_segment([tip, tip + vec2(-side * 3.0, 3.0)], Stroke::new(1.2, TEXT));
        }
        let (was, now) = (before.state.film(), session.film());
        let name = |f: &Film| {
            let light =
                if was.wavelength == now.wavelength { String::new() } else { nm(f.wavelength) + ", " };
            format!("{light}lift {}", nm(f.lift))
        };
        let top = free.top() + 8.0;
        pen.label(pos2(x - 10.0, top), Align2::RIGHT_TOP, &[(format!("Before: {}", name(&was)), TEXT)]);
        pen.label(pos2(x + 10.0, top), Align2::LEFT_TOP, &[(format!("After: {}", name(&now)), TEXT)]);
    }
}

impl Pen<'_> {
    fn at(&self, p: Vec3) -> Pos2 {
        let [x, y] = self.s.view.project(self.s.viewport, p);
        self.area.min + vec2((x / self.ratio) as f32, (y / self.ratio) as f32)
    }
    fn shown(&self, p: Pos2) -> bool {
        self.area.contains(p)
    }
    fn dot(&self, at: Pos2) {
        self.p.add(diamond(at, 11.0, Color32::TRANSPARENT, Stroke::new(3.5, Color32::from_black_alpha(160))));
        self.p.add(diamond(at, 11.0, Color32::TRANSPARENT, Stroke::new(1.5, AMBER)));
        self.p.add(diamond(at, 6.0, AMBER, Stroke::new(1.5, Color32::from_black_alpha(200))));
    }
    /// Text on a dark plate, so it reads over bright rings. Keeps itself on screen.
    fn label(&self, at: Pos2, align: Align2, lines: &[(String, Color32)]) -> Rect {
        let galleys: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(i, (t, c))| {
                let font = if i == 0 { medium(13.5) } else { regular(12.5) };
                self.p.layout_no_wrap(t.clone(), font, *c)
            })
            .collect();
        let size = galleys.iter().fold(vec2(0.0, 0.0), |s, g| vec2(s.x.max(g.size().x), s.y + g.size().y));
        let pad = vec2(8.0, 5.0);
        let mut r = align.anchor_size(at, size + 2.0 * pad);
        let keep = self.area.shrink(6.0);
        r = r.translate(vec2(
            (keep.left() - r.left()).max(0.0) + (keep.right() - r.right()).min(0.0),
            (keep.top() - r.top()).max(0.0) + (keep.bottom() - r.bottom()).min(0.0),
        ));
        self.p.rect_filled(r, 0.0, PLATE);
        let mut y = r.top() + pad.y;
        for g in galleys {
            let h = g.size().y;
            self.p.galley(pos2(r.left() + pad.x, y), g, TEXT);
            y += h;
        }
        r
    }
    fn before_film(&self) -> Option<Film> {
        self.s.comparing().map(|(b, _)| b.state.film())
    }
    /// Gap and reflection at a mark, showing the change while comparing.
    fn reading(&self, r: f64) -> [String; 2] {
        let (now, was) = (self.s.film(), self.before_film());
        [
            format!("Gap {}", change(was.map(|f| nm(f.gap(r))), nm(now.gap(r)))),
            format!("Reflects {}", change(was.map(|f| percent(f.reflected(r))), percent(now.reflected(r)))),
        ]
    }

    /// The visible part of a circle of radius `r` around the lens axis, lying on the plate.
    fn circle(&self, r: f64) -> Vec<Pos2> {
        let t = self.s.view.target.at;
        let size = r / self.s.view.per_pixel(self.s.viewport) / self.ratio;
        let reach = self.area.size().length() as f64;
        // Far in, only a short arc near the view can be on screen, and it needs its own fine steps.
        let half = (1.5 * reach / size).min(std::f64::consts::PI);
        let mid = t[1].atan2(t[0]);
        (0..=240)
            .map(|i| {
                let a = mid + half * (i as f64 / 120.0 - 1.0);
                self.at([r * a.cos(), r * a.sin(), 0.0])
            })
            .collect()
    }

    fn overhead(&self) {
        let s = self.s;
        if let Some(order) = s.tracked {
            let sides = match s.comparing() {
                Some((b, d)) => {
                    let x = self.area.left() + self.area.width() * d as f32;
                    let (l, r) = self.area.split_left_right_at_x(x);
                    vec![(b.state.film(), l), (s.film(), r)]
                }
                None => vec![(s.film(), self.area)],
            };
            for (film, clip) in sides {
                let Some(r) = film.dark_radius(order) else { continue };
                let p = self.p.with_clip_rect(clip);
                let path = self.circle(r);
                p.extend(Shape::dashed_line(
                    &path,
                    Stroke::new(3.0, Color32::from_black_alpha(150)),
                    7.0,
                    6.0,
                ));
                p.extend(Shape::dashed_line(&path, Stroke::new(1.5, AMBER), 7.0, 6.0));
            }
        }
        for m in &s.marks {
            let ([x, y, _], at) = (m.bookmark.point.at, self.at(m.bookmark.point.at));
            if self.shown(at) {
                self.dot(at);
                let [gap, light] = self.reading(x.hypot(y));
                let title = format!("{}  {gap}", m.bookmark.name);
                let left = at.x > self.area.right() - 210.0;
                let (dx, align) =
                    if left { (-18.0, Align2::RIGHT_CENTER) } else { (18.0, Align2::LEFT_CENTER) };
                self.label(at + vec2(dx, 0.0), align, &[(title, TEXT), (light, DIM)]);
            }
        }
        if let Some(sel) = s.selected.filter(|sel| !s.marks.iter().any(|m| same_place(m, sel.point.at))) {
            let [x, y, _] = sel.point.at;
            let (r, at) = (x.hypot(y), self.at(sel.point.at));
            let on = sel.ring.filter(|m| s.film().dark_radius(*m).is_some_and(|now| (now - r).abs() < 1e-9));
            if on.is_some_and(|m| m > 0) {
                self.p.add(Shape::line(self.circle(r), Stroke::new(1.0, AMBER.gamma_multiply(0.7))));
            }
            if self.shown(at) {
                let shade = Stroke::new(3.5, Color32::from_black_alpha(160));
                self.p.add(diamond(at, 9.0, Color32::TRANSPARENT, shade));
                self.p.add(diamond(at, 9.0, Color32::TRANSPARENT, Stroke::new(1.5, AMBER)));
                let title = on.map_or("Point on the plate".into(), ring_name);
                let detail = format!("{} from centre, gap {}", radius(r, sel.blur), nm(s.film().gap(r)));
                self.label(at + vec2(16.0, 0.0), Align2::LEFT_CENTER, &[(title, TEXT), (detail, DIM)]);
            }
        }
    }

    fn section(&self) {
        let (s, b, target) = (self.s, self.s.view.basis(), self.s.view.target.at);
        let film = s.film();
        // Name the bodies at the left edge, beside the surfaces they belong to.
        let edge = add(target, scale(b.right, -0.5 * s.view.field));
        let r = edge[0].hypot(edge[1]);
        if r < film.clear {
            let here = self.s.film_at(0.0);
            let (plate, lens) = (self.at([edge[0], edge[1], 0.0]), self.at([edge[0], edge[1], here.gap(r)]));
            let x = self.area.left() + 20.0;
            let name = |y: f32, text: &str| {
                if self.area.shrink(70.0).y_range().contains(y) {
                    crate::style::plate(
                        self.p,
                        pos2(x + 6.0, y),
                        Align2::LEFT_CENTER,
                        text.into(),
                        regular(12.5),
                        DIM,
                    );
                }
            };
            name(lens.y - 16.0, "Lens, glass");
            name(plate.y + 16.0, "Plate, glass");
            if plate.y - lens.y > 26.0 {
                name(0.5 * (plate.y + lens.y), "Air");
            }
        }
        // A bookmark's gap is measured only where the section passes through it.
        let in_plane = |p: Vec3| {
            let off = dot(sub([p[0], p[1], 0.0], [target[0], target[1], 0.0]), b.away).abs();
            off < s.view.per_pixel(s.viewport).max(1e-9)
        };
        let marks: Vec<(Vec3, String)> = s
            .marks
            .iter()
            .map(|m| (m.bookmark.point.at, m.bookmark.name.clone() + "  "))
            .chain(
                s.selected
                    .filter(|sel| !s.marks.iter().any(|m| same_place(m, sel.point.at)))
                    .map(|sel| (sel.point.at, String::new())),
            )
            .filter(|(p, _)| in_plane(*p))
            .collect();
        for (p, name) in marks {
            let r = p[0].hypot(p[1]);
            let foot = self.at([p[0], p[1], 0.0]);
            if !self.area.expand(40.0).contains(foot) {
                continue;
            }
            let both = self.before_film().map(|f| (f, -14.0));
            for (f, dx) in both.into_iter().chain([(film, if both.is_some() { 14.0 } else { 0.0 })]) {
                let top = self.at([p[0], p[1], f.gap(r)]);
                let (a, z) = (foot + vec2(dx, 0.0), pos2(foot.x + dx, top.y));
                let line = Stroke::new(1.5, AMBER);
                self.p.line_segment([a, z], line);
                for end in [a, z] {
                    self.p.line_segment([end - vec2(5.0, 0.0), end + vec2(5.0, 0.0)], line);
                }
                let mid = pos2(a.x, 0.5 * (a.y + z.y));
                let (at, align) = if dx < 0.0 {
                    (mid - vec2(12.0, 0.0), Align2::RIGHT_CENTER)
                } else {
                    (mid + vec2(12.0, 0.0), Align2::LEFT_CENTER)
                };
                let waves = show::number((film_order(&f, r) * 100.0).round() / 100.0, 4);
                let title = format!("{name}{}", nm(f.gap(r)));
                self.label(
                    at,
                    align,
                    &[
                        (title, TEXT),
                        (format!("{waves} half waves, reflects {}", percent(f.reflected(r))), DIM),
                    ],
                );
            }
            self.dot(foot);
        }
        if let Some((order, r)) = s.tracked.and_then(|m| Some((m, film.dark_radius(m)?))) {
            self.tracked_in_section(order, r, target, b.right);
        }
    }

    /// The tracked ring is a circle, so the section may cross it to either side of the view, or not at all.
    fn tracked_in_section(&self, order: u32, r: f64, target: Vec3, right: Vec3) {
        let along = dot([target[0], target[1], 0.0], right);
        let miss2 = target[0] * target[0] + target[1] * target[1] - along * along;
        if r * r < miss2 {
            return;
        }
        let half = (r * r - miss2).sqrt();
        let step = [half - along, -half - along].into_iter().min_by(|a, b| a.abs().total_cmp(&b.abs()));
        let step = step.expect("two crossings");
        let p = add([target[0], target[1], 0.0], scale(right, step));
        let (foot, top) = (self.at(p), self.at([p[0], p[1], self.s.film().gap(r)]));
        if self.area.x_range().contains(foot.x) {
            let line = [foot, pos2(foot.x, top.y.min(foot.y - 4.0))];
            self.p.extend(Shape::dashed_line(&line, Stroke::new(1.5, AMBER), 5.0, 4.0));
            let at = pos2(foot.x, foot.y + 16.0);
            self.label(at, Align2::CENTER_TOP, &[(format!("{} minimum", ring_name(order)), PALE)]);
        } else {
            let left = step < 0.0;
            let (x, align, arrow) = if left {
                (self.area.left() + 12.0, Align2::LEFT_CENTER, "\u{2190} ")
            } else {
                (self.area.right() - 12.0, Align2::RIGHT_CENTER, "\u{2192} ")
            };
            let text = format!("{arrow}{} minimum", ring_name(order));
            let far = format!("{} away", show::length(step.abs(), 3));
            let y = self.area.center().y + 0.16 * self.area.height();
            self.label(pos2(x, y), align, &[(text, PALE), (far, DIM)]);
        }
    }
}

fn film_order(f: &Film, r: f64) -> f64 {
    f.order(f.gap(r))
}
fn same_place(m: &Mark, p: Vec3) -> bool {
    let [x, y, _] = m.bookmark.point.at;
    (x - p[0]).hypot(y - p[1]) < 1e-9
}

/// Scale bar with its reference plane, and the colour key when a field is painted.
pub fn scale_and_key(session: &Session, p: &Painter, corner: Pos2) {
    let (v, vp) = (&session.view, session.viewport);
    let per_point = v.per_pixel(vp) * vp.ratio;
    let bar = scale_bar(150.0 * per_point);
    let width = (bar / per_point) as f32;
    let plane = match v.tilt {
        t if t < 0.01 => "on the plate surface",
        t if t > 1.55 => "on the section plane",
        _ => "on the plane through the centre",
    };
    let line = Stroke::new(1.5, TEXT);
    let long = p.layout_no_wrap(show::length(bar, 2), figures(12.5), TEXT);
    let field = format!("Field {} wide, {plane}", show::length(v.field, 3));
    let field = p.layout_no_wrap(field, regular(12.5), DIM);
    let wide = field.size().x.max(width + 12.0 + long.size().x) + 20.0;
    let back = Rect::from_min_max(corner - vec2(0.0, 48.0), corner + vec2(wide, 0.0));
    p.rect_filled(back, 0.0, PLATE);
    let (x, y) = (corner.x + 10.0, back.top() + 14.0);
    p.hline(x..=x + width, y, line);
    for x in [x, x + width] {
        p.vline(x, y - 4.0..=y + 4.0, line);
    }
    p.galley(pos2(x + width + 12.0, y - 0.5 * long.size().y), long, TEXT);
    p.galley(pos2(x, back.bottom() - 6.0 - field.size().y), field, DIM);
    if session.mode == Mode::Field {
        let (w, h) = (180.0, 10.0);
        let map = FIELD_MAP;
        let name = p.layout_no_wrap(map.quantity.into(), regular(12.5), TEXT);
        let size = vec2(name.size().x.max(w) + 20.0, 64.0);
        let back = Rect::from_min_size(back.min - vec2(0.0, 72.0), size);
        p.rect_filled(back, 0.0, PLATE);
        let r = Rect::from_min_size(back.min + vec2(10.0, 27.0), vec2(w, h));
        for i in 0..90 {
            let t = (i as f64 + 0.5) / 90.0;
            let [cr, cg, cb] = srgb8(map.colour(map.range[0] + t * (map.range[1] - map.range[0])));
            let cell = Rect::from_min_size(r.min + vec2(i as f32 * w / 90.0, 0.0), vec2(w / 90.0 + 0.5, h));
            p.rect_filled(cell, 0.0, Color32::from_rgb(cr, cg, cb));
        }
        p.galley(back.min + vec2(10.0, 6.0), name, TEXT);
        for t in [0.0, 1.0 / map.range[1], 1.0] {
            let value = show::number(t * map.range[1], 3);
            let align = if t == 1.0 { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
            p.text(pos2(r.left() + t as f32 * w, r.bottom() + 4.0), align, value, figures(12.0), DIM);
        }
    }
}
