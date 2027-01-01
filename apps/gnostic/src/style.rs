//! The look of the shell, from the brand kit: black, white and grey, amber for whatever is selected or active, squares and
//! diamonds, no rounded corners. Three typefaces: one for titles, one for text and one for figures.
use egui::{
    Align2, Color32, CornerRadius, DragValue, FontData, FontDefinitions, FontFamily, FontId, Id, Pos2, Rect,
    Response, Sense, Shape, Slider, Stroke, TextStyle, TextureHandle, TextureOptions, Ui, WidgetInfo, pos2,
    vec2,
};
use std::{ops::RangeInclusive, sync::Arc};

pub const TEXT: Color32 = Color32::WHITE;
pub const DIM: Color32 = Color32::from_gray(0xb0);
/// Lines that only divide.
pub const RULE: Color32 = Color32::from_gray(0x3a);
/// Edges of what can be pressed.
pub const EDGE: Color32 = Color32::from_gray(0x80);
/// Areas and marks of whatever is selected or active.
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xac, 0x00);
/// The same for thin lines and small text on black.
pub const PALE: Color32 = Color32::from_rgb(0xff, 0xc9, 0x49);
/// Something went wrong. Always beside a word that says so.
pub const WARN: Color32 = Color32::from_rgb(0xff, 0x8a, 0x70);
pub const PANEL: Color32 = Color32::BLACK;
/// Behind everything that is written over the picture. Dark enough that small grey text can be read over a white one.
pub const PLATE: Color32 = Color32::from_black_alpha(210);
const HOVER: Color32 = Color32::from_gray(0x2b);

/// For titles. Its figures hang below the line and are small, so what counts something is set in [`figures`].
pub fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn figures(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    let files: [(&str, &'static [u8]); 4] = [
        ("regular", include_bytes!("../../../assets/fonts/Inter-Regular.ttf")),
        ("medium", include_bytes!("../../../assets/fonts/Inter-Medium.ttf")),
        ("title", include_bytes!("../../../assets/fonts/CormorantGaramond-Regular.ttf")),
        ("figures", include_bytes!("../../../assets/fonts/DMMono-Regular.ttf")),
    ];
    for (name, bytes) in files {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    // Inter has every sign that is used here. The other two borrow from it what they lack.
    let pair = |a: &str, b: &str| vec![a.to_owned(), b.to_owned()];
    fonts.families.insert(FontFamily::Proportional, pair("regular", "medium"));
    fonts.families.insert(FontFamily::Monospace, pair("figures", "regular"));
    fonts.families.insert(FontFamily::Name("medium".into()), pair("medium", "regular"));
    fonts.families.insert(FontFamily::Name("title".into()), pair("title", "regular"));
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
        o.max_passes = std::num::NonZeroUsize::MIN;
    });
    ctx.global_style_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, title(22.0)),
            (TextStyle::Body, regular(13.5)),
            (TextStyle::Button, medium(13.5)),
            (TextStyle::Small, regular(12.5)),
            (TextStyle::Monospace, figures(13.0)),
        ]
        .into();
        s.drag_value_text_style = TextStyle::Monospace;
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 7.0);
        s.spacing.interact_size = vec2(36.0, 32.0);
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, EDGE);
        v.window_corner_radius = CornerRadius::ZERO;
        v.menu_corner_radius = CornerRadius::ZERO;
        v.popup_shadow = egui::Shadow::NONE;
        v.extreme_bg_color = Color32::from_gray(0x16);
        v.selection.bg_fill = Color32::from_rgb(0x5c, 0x3e, 0x00);
        v.selection.stroke = Stroke::new(1.0, PALE);
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        let looks = [
            (&mut v.widgets.noninteractive, PANEL, RULE, DIM),
            (&mut v.widgets.inactive, PANEL, EDGE, TEXT),
            (&mut v.widgets.hovered, HOVER, TEXT, TEXT),
            (&mut v.widgets.active, AMBER, AMBER, Color32::BLACK),
            (&mut v.widgets.open, PANEL, TEXT, TEXT),
        ];
        for (w, fill, edge, text) in looks {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, edge);
            w.fg_stroke = Stroke::new(1.0, text);
            w.corner_radius = CornerRadius::ZERO;
            w.expansion = 0.0;
        }
    });
}

/// A square that stands on its corner, `r` from its middle to a corner.
pub fn diamond(at: Pos2, r: f32, fill: Color32, line: Stroke) -> Shape {
    let of = [vec2(0.0, -r), vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0)];
    Shape::convex_polygon(of.map(|d| at + d).to_vec(), fill, line)
}
#[cfg(not(target_arch = "wasm32"))]
pub fn square(at: Pos2, side: f32, fill: Color32) -> Shape {
    Shape::rect_filled(Rect::from_center_size(at, vec2(side, side)), 0.0, fill)
}

/// Where the mark of a chosen word stands.
#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    /// In a row of words: a line below it.
    Below,
    /// In a list as wide as this: a square at its right end.
    #[cfg(not(target_arch = "wasm32"))]
    Beside(f32),
}
/// A bare word that acts as a switch. The chosen one is white and has an amber mark, so it is known without its colour too.
pub fn word(ui: &mut Ui, text: &str, font: FontId, on: bool, mark: Mark) -> Response {
    let g = ui.painter().layout_no_wrap(text.into(), font, Color32::PLACEHOLDER);
    let high = ui.spacing().interact_size.y;
    let wide = match mark {
        Mark::Below => g.size().x,
        #[cfg(not(target_arch = "wasm32"))]
        Mark::Beside(w) => w,
    };
    let (r, response) = ui.allocate_exact_size(vec2(wide, high), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, text));
    if !ui.is_rect_visible(r) {
        return response;
    }
    let p = ui.painter();
    let colour = if on || response.hovered() || response.has_focus() { TEXT } else { DIM };
    p.galley(pos2(r.left(), r.center().y - 0.5 * g.size().y), g, colour);
    if on {
        p.add(match mark {
            Mark::Below => {
                Shape::rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 2.0), r.max), 0.0, AMBER)
            }
            #[cfg(not(target_arch = "wasm32"))]
            Mark::Beside(_) => square(pos2(r.right() - 4.0, r.center().y), 8.0, AMBER),
        });
    }
    if response.has_focus() {
        p.rect_stroke(r.expand(2.0), 0.0, Stroke::new(1.0, PALE), egui::StrokeKind::Outside);
    }
    response
}
/// A thin line with a diamond on it. The part up to the diamond is white. With `unit`, the value stands behind it, and can
/// be typed there.
pub struct Slide<'a> {
    pub range: RangeInclusive<f64>,
    pub logarithmic: bool,
    pub step: f64,
    pub unit: Option<(&'a str, usize)>,
}
impl Slide<'_> {
    pub fn show(self, ui: &mut Ui, value: &mut f64) -> Response {
        let (low, high) = (*self.range.start(), *self.range.end());
        // The slider itself comes from egui, with its keys and its choice of round values. Only its look is drawn here.
        let line = ui.scope(|ui| {
            let looks = &mut ui.visuals_mut().widgets;
            for w in [&mut looks.inactive, &mut looks.hovered, &mut looks.active, &mut looks.noninteractive] {
                (w.bg_fill, w.bg_stroke, w.fg_stroke) = (Color32::TRANSPARENT, Stroke::NONE, Stroke::NONE);
            }
            ui.spacing_mut().interact_size.y = 20.0;
            let s = Slider::new(value, self.range.clone()).show_value(false).logarithmic(self.logarithmic);
            let s = s.trailing_fill(false).handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 1.0 });
            ui.add(if self.step > 0.0 { s.step_by(self.step) } else { s })
        });
        let line = line.inner;
        let t = if self.logarithmic {
            (*value / low).ln() / (high / low).ln()
        } else {
            (*value - low) / (high - low)
        };
        let (r, p) = (line.rect, ui.painter());
        let x = r.x_range().shrink(0.4 * r.height());
        let at = pos2(egui::lerp(x.min..=x.max, t.clamp(0.0, 1.0) as f32), r.center().y);
        p.hline(x, at.y, Stroke::new(2.0, EDGE));
        p.hline(x.min..=at.x, at.y, Stroke::new(2.0, TEXT));
        let held = line.is_pointer_button_down_on() || line.has_focus();
        let edge = if held || line.hovered() { TEXT } else { Color32::BLACK };
        p.add(diamond(at, 7.5, AMBER, Stroke::new(1.0, edge)));
        let Some((unit, digits)) = self.unit else { return line };
        // All in one typeface, and all as wide as each other.
        let unit = egui::RichText::new(unit).font(figures(13.0));
        let v =
            DragValue::new(value).range(self.range).suffix(unit).min_decimals(digits).max_decimals(digits);
        let typed = ui.scope(|ui| {
            ui.spacing_mut().interact_size = vec2(68.0, 28.0);
            ui.add(v.speed((high - low) / 400.0))
        });
        line.union(typed.inner)
    }
}

/// A box to tick. Amber once it is.
pub fn tick(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    ui.scope(|ui| {
        if *on {
            let looks = &mut ui.visuals_mut().widgets;
            for w in [&mut looks.inactive, &mut looks.hovered] {
                (w.bg_fill, w.weak_bg_fill, w.fg_stroke.color) = (AMBER, AMBER, Color32::BLACK);
            }
        }
        ui.checkbox(on, egui::RichText::new(text).color(TEXT))
    })
    .inner
}

/// The lockup of the kit in one ink. Its mark is `MARK` high and stands with its corner at `at`.
pub fn lockup(ui: &Ui, at: Pos2) -> Rect {
    /// The mark and the letters in the units of the file, and how high the mark is there.
    const INK: Rect = Rect::from_min_max(pos2(18.0, 18.0), pos2(420.0, 106.0));
    let ratio = ui.ctx().pixels_per_point();
    let scale = MARK / INK.height();
    let size = (INK.size() * scale * ratio).ceil();
    let id = Id::unique("lockup");
    let have = ui.data(|d| d.get_temp::<(u32, TextureHandle)>(id)).filter(|t| t.0 == ratio.to_bits());
    let (_, picture) = have.unwrap_or_else(|| {
        let file = include_str!("../../../assets/lockup-white.svg");
        let image = crate::mark::draw(file, [size.x as u16, size.y as u16], INK.min, scale * ratio);
        let of = (ratio.to_bits(), ui.ctx().load_texture("lockup", image, TextureOptions::NEAREST));
        ui.data_mut(|d| d.insert_temp(id, of.clone()));
        of
    });
    // On whole pixels, so that the edges of the squares are sharp.
    let r = Rect::from_min_size((at * ratio).round() / ratio, size / ratio);
    let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    ui.painter().image(picture.id(), r, all, Color32::WHITE);
    r
}
/// Height of the mark in the lockup. The whole lockup is 166 points wide with its clear space; the kit asks for 160.
pub const MARK: f32 = 34.0;

/// Text on a plate.
pub fn plate(p: &egui::Painter, at: Pos2, align: Align2, text: String, font: FontId, colour: Color32) {
    let g = p.layout_no_wrap(text, font, colour);
    let r = align.anchor_size(at, g.size());
    p.rect_filled(r.expand2(vec2(6.0, 3.0)), 0.0, PLATE);
    p.galley(r.min, g, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn light(c: Color32) -> f64 {
        let of = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * of(c.r()) + 0.7152 * of(c.g()) + 0.0722 * of(c.b())
    }
    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    /// What a plate makes of what lies behind it. The window mixes encoded values.
    fn over(back: Color32) -> Color32 {
        let left = 1.0 - PLATE.a() as f32 / 255.0;
        Color32::from_rgb(
            (back.r() as f32 * left).round() as u8,
            (back.g() as f32 * left).round() as u8,
            (back.b() as f32 * left).round() as u8,
        )
    }
    #[test]
    fn small_text_can_be_read_on_every_ground() {
        // The brightest picture there can be makes the brightest plate.
        let grounds = [PANEL, HOVER, over(Color32::WHITE)];
        for ground in grounds {
            for ink in [TEXT, DIM, PALE, WARN] {
                let c = contrast(ink, ground);
                assert!(c >= 4.5, "{ink:?} on {ground:?}: {c:.2}");
            }
        }
        assert!(contrast(Color32::BLACK, AMBER) >= 4.5);
        // Edges and marks need less.
        for ground in grounds {
            for mark in [AMBER, EDGE] {
                let c = contrast(mark, ground);
                assert!(c >= 3.0, "{mark:?} on {ground:?}: {c:.2}");
            }
        }
    }
    #[test]
    fn every_sign_is_in_a_font() {
        let ctx = egui::Context::default();
        apply(&ctx);
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        for font in [title(20.0), medium(13.0), regular(13.0), figures(13.0)] {
            ctx.fonts_mut(|f| {
                for c in "µ²³·→←−¼½…°×’“”éö⁻".chars() {
                    assert!(f.has_glyph(&font, c), "{font:?} lacks {c}");
                }
            });
        }
    }
}
