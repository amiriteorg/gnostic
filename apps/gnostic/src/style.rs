//! The look of the shell: near-black surround, warm white type, amber for whatever is selected.
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, vec2};
use std::sync::Arc;

pub const TEXT: Color32 = Color32::from_rgb(0xef, 0xe8, 0xdc);
pub const DIM: Color32 = Color32::from_rgb(0xb0, 0xa8, 0x9b);
pub const RULE: Color32 = Color32::from_rgb(0x3a, 0x35, 0x2e);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb2, 0x24);
pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x13, 0x10);
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x22, 0x1d);

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    let files: [(&str, &'static [u8]); 2] = [
        ("regular", include_bytes!("../../../assets/fonts/IBMPlexSans-Regular.ttf")),
        ("medium", include_bytes!("../../../assets/fonts/IBMPlexSans-Medium.ttf")),
    ];
    for (name, bytes) in files {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let both = |a: &str, b: &str| vec![a.to_owned(), b.to_owned()];
    fonts.families.insert(FontFamily::Proportional, both("regular", "medium"));
    fonts.families.insert(FontFamily::Monospace, both("regular", "medium"));
    fonts.families.insert(FontFamily::Name("medium".into()), both("medium", "regular"));
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
        o.max_passes = std::num::NonZeroUsize::MIN;
    });
    ctx.global_style_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, medium(20.0)),
            (TextStyle::Body, regular(14.0)),
            (TextStyle::Button, regular(14.0)),
            (TextStyle::Small, regular(13.0)),
            (TextStyle::Monospace, regular(14.0)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 7.0);
        s.spacing.interact_size = vec2(36.0, 34.0);
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = PANEL;
        v.extreme_bg_color = Color32::from_rgb(0x0c, 0x0b, 0x09);
        v.selection.bg_fill = Color32::from_rgb(0x5c, 0x42, 0x12);
        v.selection.stroke = Stroke::new(1.0, AMBER);
        v.slider_trailing_fill = true;
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        let looks = [
            (&mut v.widgets.noninteractive, PANEL, RULE, DIM),
            (&mut v.widgets.inactive, RAISED, RAISED, TEXT),
            (&mut v.widgets.hovered, Color32::from_rgb(0x36, 0x30, 0x28), RULE, Color32::WHITE),
            (&mut v.widgets.active, Color32::from_rgb(0x44, 0x3c, 0x31), AMBER, Color32::WHITE),
            (&mut v.widgets.open, RAISED, RULE, TEXT),
        ];
        for (w, fill, edge, text) in looks {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, edge);
            w.fg_stroke = Stroke::new(1.0, text);
            w.corner_radius = CornerRadius::same(4);
            w.expansion = 0.0;
        }
    });
}
