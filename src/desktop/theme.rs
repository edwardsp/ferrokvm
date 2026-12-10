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
pub const SETUP_WIDTH: f32 = 1008.0;
pub const SETUP_COLUMNS: f32 = 880.0;
pub const SETUP_TOP: f32 = 64.0;
pub const SECTION_GAP: f32 = 24.0;
pub const SETUP_TITLE: f32 = 32.0;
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
        style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, BORDER);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(RADIUS);
            widget.bg_stroke = egui::Stroke::NONE;
            widget.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
        }
        style.visuals.widgets.inactive.weak_bg_fill = RAISED;
        style.visuals.widgets.hovered.weak_bg_fill = HOVER;
        style.visuals.widgets.active.weak_bg_fill = ACTIVE;
        style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    });
}

pub fn panel() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .inner_margin(egui::Margin::symmetric(INSET, 12))
}

pub fn setup_content(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width().min(SETUP_WIDTH);
    let offset = (ui.available_width() - width) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(offset);
        ui.allocate_ui_with_layout(
            egui::vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.set_width(width);
                content(ui);
            },
        );
    });
}

#[cfg(feature = "hardware")]
pub fn setup_section(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(SURFACE)
        .corner_radius(RADIUS)
        .inner_margin(INSET)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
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
