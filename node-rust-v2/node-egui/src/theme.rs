use eframe::egui::{self, Color32, Stroke, Ui};

pub const APP_BG: Color32 = Color32::from_rgb(33, 33, 33);
pub const CHROME: Color32 = Color32::from_rgb(23, 23, 23);
pub const CANVAS: Color32 = Color32::from_rgb(16, 16, 16);
pub const TEXT: Color32 = Color32::from_rgb(236, 236, 236);
pub const MUTED: Color32 = Color32::from_rgb(180, 180, 180);
pub const DOT: Color32 = Color32::from_rgb(58, 58, 58);
pub const HAIRLINE: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
pub const BUTTON: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);
pub const HOVER: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
pub const SELECTED: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
pub const START_FILL: Color32 = Color32::from_rgba_unmultiplied_const(16, 185, 129, 38);
pub const START_TEXT: Color32 = Color32::from_rgb(110, 231, 183);
pub const DEBUG_FILL: Color32 = Color32::from_rgba_unmultiplied_const(251, 191, 36, 38);
pub const DEBUG_TEXT: Color32 = Color32::from_rgb(253, 230, 138);

pub fn apply_theme(ui: &Ui) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = CHROME;
    visuals.extreme_bg_color = CANVAS;
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, HAIRLINE);
    ui.ctx().set_visuals(visuals);
}
