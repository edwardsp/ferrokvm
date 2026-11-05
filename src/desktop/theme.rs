use eframe::egui;

pub const WINDOW: [f32; 2] = [1000.0, 680.0];
pub const MIN_WINDOW: [f32; 2] = [560.0, 360.0];
pub const MINIMAL_MIN: [f32; 2] = [320.0, 220.0];
pub const GAP: f32 = 8.0;
pub const UNIT: f32 = 4.0;
pub const INSET: i8 = 16;
pub const CONTROL_HEIGHT: f32 = 32.0;
pub const CAPTURE_WIDTH: f32 = 136.0;
pub const COMPACT_WIDTH: f32 = 720.0;
pub const HEADING: f32 = 22.0;
pub const BODY: f32 = 14.0;
pub const SMALL: f32 = 12.0;
pub const RADIUS: u8 = 6;
pub const SURFACE: egui::Color32 = egui::Color32::from_rgb(25, 30, 35);
pub const RAISED: egui::Color32 = egui::Color32::from_rgb(37, 44, 50);
pub const HOVER: egui::Color32 = egui::Color32::from_rgb(49, 58, 65);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(55, 64, 71);
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(231, 238, 241);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(158, 174, 183);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(151, 224, 192);
pub const ACTIVE: egui::Color32 = egui::Color32::from_rgb(38, 65, 58);
pub const WARNING: egui::Color32 = egui::Color32::from_rgb(232, 198, 140);
pub const NOTICE: egui::Color32 = egui::Color32::from_rgb(48, 39, 32);
pub const CANVAS: egui::Color32 = egui::Color32::from_rgb(12, 14, 17);
pub const ERROR: egui::Color32 = egui::Color32::from_rgb(255, 166, 158);

pub fn apply(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.style_mut(|style| {
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::proportional(HEADING),
        );
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(BODY));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(BODY));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(SMALL));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(SMALL));
        style.spacing.item_spacing = egui::vec2(GAP, GAP);
        style.spacing.button_padding = egui::vec2(GAP * 1.5, GAP);
        style.spacing.interact_size.y = CONTROL_HEIGHT;
        style.visuals.panel_fill = SURFACE;
        style.visuals.window_fill = SURFACE;
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.selection.bg_fill = ACTIVE;
        style.visuals.selection.stroke = egui::Stroke::new(1.0, BORDER);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(RADIUS);
            widget.bg_stroke = egui::Stroke::NONE;
            widget.fg_stroke = egui::Stroke::new(1.0, TEXT);
        }
        style.visuals.widgets.inactive.weak_bg_fill = RAISED;
        style.visuals.widgets.hovered.weak_bg_fill = HOVER;
        style.visuals.widgets.active.weak_bg_fill = ACTIVE;
        style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    });
}

pub fn panel() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .inner_margin(egui::Margin::symmetric(INSET, 12))
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::NONE
        .fill(RAISED)
        .corner_radius(UNIT)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).monospace().color(color));
        });
}

pub fn icon_rgba() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(32 * 32 * 4);
    for row in 0..32 {
        for column in 0..32 {
            let monitor = (4..28).contains(&column) && (5..23).contains(&row);
            let screen = (7..25).contains(&column) && (8..20).contains(&row);
            let stand = (14..18).contains(&column) && (23..27).contains(&row);
            let base = (10..22).contains(&column) && row == 27;
            let color = if screen {
                [47, 67, 78, 255]
            } else if monitor || stand || base {
                [224, 232, 236, 255]
            } else {
                [0, 0, 0, 0]
            };
            pixels.extend_from_slice(&color);
        }
    }
    pixels
}
