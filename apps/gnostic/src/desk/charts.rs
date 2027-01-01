//! Curves of recorded values with a playhead. One axis each, thin lines, names at the line ends.
use crate::style::{AMBER, DIM, EDGE, PALE, PANEL, RULE, TEXT, diamond, figures, medium, regular, square};
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

/// Told apart by people with any kind of colour vision on the panel's background, checked by calculation.
pub const SERIES: [Color32; 3] = [
    Color32::from_rgb(0x39, 0x87, 0xe5),
    Color32::from_rgb(0x1b, 0xaf, 0x7a),
    Color32::from_rgb(0xd9, 0x59, 0x26),
];

pub struct Line<'a> {
    pub name: &'a str,
    pub colour: Color32,
    pub points: Vec<(f64, f64)>,
    /// The second of two runs.
    pub other: bool,
}
pub struct Chart<'a> {
    pub title: &'a str,
    pub unit: &'a str,
    pub height: f32,
    /// Horizontal extent, and how to write a place on it.
    pub across: [f64; 2],
    pub place: fn(f64) -> String,
    /// Decimals of a value.
    pub digits: usize,
    pub playhead: Option<f64>,
    /// Whether a part can be drawn that repeats, and the one that does.
    pub parts: bool,
    pub repeat: Option<[f64; 2]>,
    /// Marked places: the full reads on the slow axis.
    pub dots: &'a [f64],
}
/// What the pointer did: moved the playhead, or drew a part to repeat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moved {
    To(f64),
    Repeat([f64; 2]),
}

/// Round values inside a range, three to five of them.
pub fn ticks(low: f64, high: f64) -> Vec<f64> {
    let raw = (high - low) / 4.0;
    let ten = 10f64.powf(raw.log10().floor());
    let step = ten * [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().find(|m| m * ten >= raw * 0.999).unwrap_or(10.0);
    let first = (low / step - 1e-9).ceil() as i64;
    (first..first + 8).map(|k| k as f64 * step).take_while(|v| *v <= high + 1e-9 * step).collect()
}
fn at(points: &[(f64, f64)], x: f64) -> Option<f64> {
    let k = points.partition_point(|p| p.0 < x).clamp(1, points.len().checked_sub(1)?);
    let (a, b) = (points[k - 1], points[k]);
    let s = if b.0 > a.0 { ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 1.0 };
    Some(a.1 + (b.1 - a.1) * s)
}

impl Chart<'_> {
    pub fn show(&self, ui: &mut Ui, id: &str, lines: &[Line]) -> Option<Moved> {
        let wide = ui.available_width();
        let (rect, r) = ui.allocate_exact_size(vec2(wide, self.height), Sense::click_and_drag());
        let p = ui.painter().clone();
        let title = format!("{}, {}", self.title, self.unit);
        p.text(rect.left_top(), Align2::LEFT_TOP, title, medium(13.0), TEXT);
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for v in lines.iter().flat_map(|l| &l.points) {
            (low, high) = (low.min(v.1), high.max(v.1));
        }
        if low >= high {
            (low, high) = (low - 0.5, low + 0.5);
        }
        let air = 0.06 * (high - low);
        (low, high) = (low - air, high + air);
        let digits = self.digits;
        let marks = ticks(low, high);
        let label = |v: f64| {
            let step = if marks.len() > 1 { marks[1] - marks[0] } else { 1.0 };
            format!("{v:.*}", (-(step.log10() - 1e-6).floor()).clamp(0.0, 4.0) as usize)
        };
        let gutter = 46.0;
        // Room on the right for the names of the lines.
        let names = lines.iter().map(|l| p.layout_no_wrap(l.name.into(), regular(12.5), TEXT).size().x);
        let right = names.fold(0.0, f32::max) + 16.0;
        let plot =
            Rect::from_min_max(rect.min + vec2(gutter, 26.0), rect.max - vec2(right.min(0.4 * wide), 20.0));
        let [from, to] = self.across;
        let x = |v: f64| plot.left() + ((v - from) / (to - from)) as f32 * plot.width();
        let y = |v: f64| plot.bottom() - ((v - low) / (high - low)) as f32 * plot.height();
        for v in &marks {
            p.hline(plot.x_range(), y(*v), Stroke::new(1.0, RULE));
            p.text(pos2(plot.left() - 7.0, y(*v)), Align2::RIGHT_CENTER, label(*v), figures(11.5), DIM);
        }
        for v in ticks(from, to) {
            p.text(pos2(x(v), plot.bottom() + 4.0), Align2::CENTER_TOP, (self.place)(v), figures(11.5), DIM);
        }
        if let Some([a, b]) = self.repeat {
            let part = Rect::from_x_y_ranges(x(a)..=x(b), plot.y_range());
            p.rect_filled(part, 0.0, AMBER.gamma_multiply(0.14));
            for end in [part.left(), part.right()] {
                p.vline(end, plot.y_range(), Stroke::new(1.0, AMBER.gamma_multiply(0.7)));
            }
        }
        let mut ends: Vec<(f32, &Line)> = vec![];
        for l in lines {
            let q = thin(&l.points, |v| Pos2::new(x(v.0), y(v.1)), plot);
            let stroke = Stroke::new(if l.other { 1.5 } else { 2.0 }, l.colour);
            if l.other {
                p.extend(Shape::dashed_line(&q, stroke, 5.0, 4.0));
            } else {
                p.add(Shape::line(q, stroke));
            }
            if let Some(v) = l.points.last() {
                ends.push((y(v.1), l));
            }
        }
        // Names beside the ends, pushed apart where they would touch.
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut above = f32::MIN;
        let last = ends.len();
        for (k, (want, l)) in ends.into_iter().enumerate() {
            let room = plot.bottom() - 15.0 * (last - 1 - k) as f32;
            let here = want.min(room).max(above + 15.0);
            above = here;
            let side = pos2(plot.right() + 6.0, here);
            if !l.name.is_empty() {
                p.add(square(side + vec2(2.0, 0.0), 6.0, l.colour));
            }
            p.text(side + vec2(9.0, 0.0), Align2::LEFT_CENTER, l.name, regular(12.5), TEXT);
        }
        for d in self.dots {
            p.add(diamond(pos2(x(*d), plot.bottom()), 5.0, PANEL, Stroke::new(1.5, DIM)));
        }
        if let Some(t) = self.playhead {
            p.vline(x(t), plot.y_range(), Stroke::new(1.5, PALE));
            p.add(diamond(pos2(x(t), plot.top()), 5.0, AMBER, Stroke::NONE));
        }
        let back = |q: Pos2| from + ((q.x - plot.left()) / plot.width()).clamp(0.0, 1.0) as f64 * (to - from);
        if let Some(q) = r.hover_pos().filter(|q| plot.expand(6.0).contains(*q)) {
            let t = back(q);
            p.vline(x(t), plot.y_range(), Stroke::new(1.0, EDGE));
            let mut rows = vec![(None, (self.place)(t))];
            for l in lines {
                if let Some(v) = at(&l.points, t) {
                    p.add(square(pos2(x(t), y(v)), 11.0, PANEL));
                    p.add(square(pos2(x(t), y(v)), 7.0, l.colour));
                    rows.push((Some(l.colour), format!("{v:.digits$} {}  {}", self.unit, l.name)));
                }
            }
            tip(ui, id, pos2(x(t), plot.top()), rect, &rows);
        }
        // Shift and drag draws a part to repeat. Everything else moves the playhead.
        let (shift, start) = ui.input(|i| (i.modifiers.shift, i.pointer.press_origin()));
        let q = r.interact_pointer_pos().filter(|_| r.dragged() || r.clicked())?;
        Some(match start.filter(|_| shift && self.parts) {
            Some(s) => {
                let (a, b) = (back(s), back(q));
                Moved::Repeat([a.min(b), a.max(b)])
            }
            None => Moved::To(back(q)),
        })
    }
}
/// At most four points for every pixel column: first, lowest, highest, last. Nothing the eye could see is lost.
fn thin(points: &[(f64, f64)], to: impl Fn(&(f64, f64)) -> Pos2, plot: Rect) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = vec![];
    let mut column: Vec<Pos2> = vec![];
    let mut close = |c: &mut Vec<Pos2>| {
        if c.len() <= 4 {
            out.append(c);
            return;
        }
        let find = |up: bool| {
            let v = |k: &usize| if up { -c[*k].y } else { c[*k].y };
            (0..c.len()).min_by(|a, b| v(a).total_cmp(&v(b))).unwrap_or(0)
        };
        let mut keep = [0, find(true), find(false), c.len() - 1];
        keep.sort();
        out.extend(keep.iter().map(|k| c[*k]));
        c.clear();
    };
    for v in points {
        let q = to(v);
        if q.x < plot.left() - 1.0 || q.x > plot.right() + 1.0 {
            continue;
        }
        if column.first().is_some_and(|f| f.x.floor() != q.x.floor()) {
            close(&mut column);
        }
        column.push(q);
    }
    close(&mut column);
    out
}
fn tip(ui: &Ui, id: &str, at: Pos2, inside: Rect, rows: &[(Option<Color32>, String)]) {
    let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique(id)));
    let laid: Vec<_> = rows.iter().map(|r| p.layout_no_wrap(r.1.clone(), figures(12.0), TEXT)).collect();
    let wide = laid.iter().map(|g| g.size().x).fold(0.0, f32::max) + 30.0;
    let size = vec2(wide, 17.0 * laid.len() as f32 + 12.0);
    let left = if at.x + size.x + 12.0 > inside.right() { at.x - size.x - 10.0 } else { at.x + 10.0 };
    let r = Rect::from_min_size(pos2(left, at.y), size);
    p.rect(r, 0.0, PANEL, Stroke::new(1.0, EDGE), egui::StrokeKind::Outside);
    for (k, (g, row)) in laid.into_iter().zip(rows).enumerate() {
        let y = r.top() + 6.0 + 17.0 * k as f32;
        if let Some(c) = row.0 {
            p.add(square(pos2(r.left() + 11.0, y + 8.0), 7.0, c));
        }
        p.galley(pos2(r.left() + if row.0.is_some() { 21.0 } else { 9.0 }, y), g, TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_are_round_and_inside() {
        assert_eq!(ticks(0.0, 46.0), [0.0, 20.0, 40.0]);
        let near = |a: Vec<f64>, b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12)
        };
        assert!(near(ticks(0.91, 1.01), &[0.925, 0.95, 0.975, 1.0]));
        assert!(near(ticks(0.90, 0.98), &[0.90, 0.92, 0.94, 0.96, 0.98]));
        assert!(ticks(299.4, 315.2).iter().all(|v| (299.4..=315.2).contains(v)));
    }
    #[test]
    fn thinning_keeps_every_peak() {
        let mut p: Vec<_> = (0..10_000).map(|k| (k as f64, 0.0)).collect();
        p[5432].1 = 1.0;
        p[77].1 = -1.0;
        let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
        let q = thin(&p, |v| pos2(v.0 as f32 / 50.0, v.1 as f32), plot);
        assert!(q.len() < 900);
        assert!(q.iter().any(|v| v.y == 1.0) && q.iter().any(|v| v.y == -1.0));
        assert!(q.windows(2).all(|w| w[0].x <= w[1].x));
    }
}
