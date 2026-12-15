use super::tema::*;
use eframe::egui;

pub fn cartao(ui: &mut egui::Ui, conteudo: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(CARTAO)
        .stroke(egui::Stroke::new(1.0_f32, BORDA))
        .corner_radius(12)
        .inner_margin(16)
        .show(ui, conteudo);
}

pub fn titulo_pagina(ui: &mut egui::Ui, titulo: &str, subtitulo: &str) {
    ui.label(egui::RichText::new(titulo).size(32.0).strong().color(TEXTO));

    ui.label(egui::RichText::new(subtitulo).size(14.0).color(SECUNDARIO));

    ui.add_space(16.0);
}

pub fn indicador(ui: &mut egui::Ui, titulo: &str, valor: usize, largura: f32) {
    indicador_texto(ui, titulo, &valor.to_string(), largura);
}

pub fn indicador_texto(ui: &mut egui::Ui, titulo: &str, valor: &str, largura: f32) {
    // Valores longos (ex.: "83h 30min") usam fonte menor para caber no cartão.
    let tamanho = if valor.chars().count() > 6 {
        26.0
    } else {
        36.0
    };
    cartao(ui, |ui| {
        ui.set_width(largura);
        ui.set_min_height(80.0);

        ui.vertical(|ui| {
            ui.label(egui::RichText::new(titulo).size(14.0).color(SECUNDARIO));

            ui.add_space(4.0);

            ui.label(
                egui::RichText::new(valor)
                    .size(tamanho)
                    .strong()
                    .color(DESTAQUE),
            );
        });
    });
}

pub fn botao_primario(ui: &mut egui::Ui, texto: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(texto).strong().color(FUNDO))
            .fill(DESTAQUE)
            .corner_radius(8),
    )
}

pub fn progresso(ui: &mut egui::Ui, percentual: f32) {
    let percentual = percentual.clamp(0.0, 100.0);
    barra(ui, "Progresso", &format!("{:.0}%", percentual), percentual);
}

/// Barra horizontal com rótulo à esquerda e valor à direita.
pub fn barra(ui: &mut egui::Ui, rotulo: &str, valor: &str, percentual: f32) {
    let percentual = percentual.clamp(0.0, 100.0);

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(rotulo).color(SECUNDARIO));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(valor);
        });
    });

    let largura = ui.available_width().max(1.0);

    let (rect, _) = ui.allocate_exact_size(egui::vec2(largura, 7.0), egui::Sense::hover());

    ui.painter().rect_filled(rect, 4, BORDA);

    if percentual > 0.0 {
        let preenchimento = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * percentual / 100.0, rect.height()),
        );

        ui.painter().rect_filled(preenchimento, 4, DESTAQUE);
    }
}

/// Texto de exemplo para campos vazios.
pub fn texto_dica(texto: &str) -> egui::RichText {
    egui::RichText::new(texto).color(DICA)
}

pub fn rotulo_secao(ui: &mut egui::Ui, texto: &str) {
    ui.label(
        egui::RichText::new(texto)
            .size(11.0)
            .strong()
            .color(SECUNDARIO),
    );
}

/// Gráfico de barras por dia. `valores[0]` é hoje; o mais antigo fica à esquerda.
pub fn grafico_barras(ui: &mut egui::Ui, valores: &[f32]) {
    let maior = valores
        .iter()
        .copied()
        .fold(0.0_f32, f32::max)
        .max(f32::EPSILON);
    let largura = ui.available_width().max(100.0);
    let altura = 70.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(largura, altura), egui::Sense::hover());
    let passo = rect.width() / valores.len().max(1) as f32;
    for (i, valor) in valores.iter().rev().enumerate() {
        let h = (valor / maior) * (altura - 6.0);
        let x = rect.left() + i as f32 * passo;
        let barra = egui::Rect::from_min_max(
            egui::pos2(x + 1.0, rect.bottom() - h.max(2.0)),
            egui::pos2(x + passo - 1.0, rect.bottom()),
        );
        let cor = if *valor > 0.0 { DESTAQUE } else { BORDA };
        ui.painter().rect_filled(barra, 2, cor);
    }
    ui.horizontal(|ui| {
        ui.weak(format!("há {} dias", valores.len().saturating_sub(1)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak("hoje");
        });
    });
}
