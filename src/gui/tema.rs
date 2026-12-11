use eframe::egui;

pub const FUNDO: egui::Color32 = egui::Color32::from_rgb(17, 21, 29);

pub const MENU: egui::Color32 = egui::Color32::from_rgb(23, 28, 38);

pub const CARTAO: egui::Color32 = egui::Color32::from_rgb(32, 38, 49);

pub const DESTAQUE: egui::Color32 = egui::Color32::from_rgb(227, 154, 96);

pub const TEXTO: egui::Color32 = egui::Color32::from_rgb(229, 231, 235);

pub const SECUNDARIO: egui::Color32 = egui::Color32::from_rgb(160, 170, 187);

pub const BORDA: egui::Color32 = egui::Color32::from_rgb(54, 63, 78);

pub const HOVER: egui::Color32 = egui::Color32::from_rgb(48, 56, 71);

pub const SUCESSO: egui::Color32 = egui::Color32::from_rgb(129, 185, 154);

pub const ERRO: egui::Color32 = egui::Color32::from_rgb(235, 115, 115);

/// Texto de exemplo dentro de campos vazios (mais apagado que o secundário,
/// para não parecer um valor já preenchido).
pub const DICA: egui::Color32 = egui::Color32::from_rgb(110, 118, 133);

pub fn aplicar(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);

    let mut estilo = (*ctx.style()).clone();

    estilo.visuals = egui::Visuals::dark();

    estilo.visuals.panel_fill = FUNDO;
    estilo.visuals.window_fill = MENU;
    estilo.visuals.extreme_bg_color = MENU;
    estilo.visuals.faint_bg_color = CARTAO;

    estilo.visuals.override_text_color = Some(TEXTO);

    estilo.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, SECUNDARIO);

    estilo.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDA);

    estilo.visuals.widgets.inactive.bg_fill = CARTAO;
    estilo.visuals.widgets.inactive.weak_bg_fill = CARTAO;
    estilo.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXTO);

    estilo.visuals.widgets.hovered.bg_fill = HOVER;
    estilo.visuals.widgets.hovered.weak_bg_fill = HOVER;

    estilo.visuals.widgets.active.bg_fill = HOVER;

    estilo.visuals.selection.bg_fill = HOVER;
    estilo.visuals.selection.stroke = egui::Stroke::new(1.0_f32, DESTAQUE);

    estilo.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);

    estilo.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);

    estilo.visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);

    estilo.spacing.item_spacing = egui::vec2(12.0, 12.0);
    estilo.spacing.button_padding = egui::vec2(14.0, 10.0);
    estilo.spacing.interact_size = egui::vec2(40.0, 32.0);

    estilo
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));

    estilo
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));

    estilo
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(26.0));

    estilo.spacing.scroll = egui::style::ScrollStyle::solid();

    estilo.spacing.scroll.bar_width = 6.0;
    estilo.spacing.scroll.bar_inner_margin = 8.0;
    estilo.spacing.scroll.bar_outer_margin = 4.0;

    estilo.spacing.scroll.foreground_color = false;
    ctx.set_style(estilo);
}
