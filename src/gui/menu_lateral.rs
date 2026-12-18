use eframe::egui;

use super::tema::*;
use super::{DevHub, Pagina};
use crate::sessoes;

fn item_menu(ui: &mut egui::Ui, texto: &str, selecionado: bool) -> bool {
    let fundo = if selecionado { HOVER } else { MENU };

    let cor = if selecionado { DESTAQUE } else { TEXTO };

    ui.add_sized(
        [ui.available_width(), 42.0],
        egui::Button::new(egui::RichText::new(texto).size(15.0).color(cor))
            .fill(fundo)
            .stroke(egui::Stroke::NONE)
            .corner_radius(8),
    )
    .clicked()
}

impl DevHub {
    pub(super) fn menu_lateral(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("menu_lateral")
            .resizable(false)
            .exact_width(220.0)
            .frame(egui::Frame::new().fill(MENU).inner_margin(16))
            .show(ctx, |ui| {
                // O rodapé fica fixo embaixo; o restante rola quando a janela
                // é baixa (ex.: 850×600 ou escalas maiores).
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(
                        egui::RichText::new("Powered by Rust")
                            .size(12.0)
                            .color(SECUNDARIO),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "FranksDevHub {} v{}",
                            crate::modelo::EDICAO,
                            env!("CARGO_PKG_VERSION")
                        ))
                        .size(12.0)
                        .color(DESTAQUE),
                    );
                    ui.add_space(4.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        // Barra flutuante: não rouba largura dos itens.
                        ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
                        egui::ScrollArea::vertical()
                            .id_salt("menu_lateral_itens")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.itens_menu(ui));
                    });
                });
            });
    }

    fn itens_menu(&mut self, ui: &mut egui::Ui) {
        ui.add_space(15.0);

        ui.label(
            egui::RichText::new("FRANKS")
                .size(30.0)
                .strong()
                .color(DESTAQUE),
        );

        ui.label(
            egui::RichText::new("DEV HUB")
                .size(20.0)
                .strong()
                .color(TEXTO),
        );

        ui.label(
            egui::RichText::new("Developer Workspace")
                .size(12.0)
                .color(SECUNDARIO),
        );

        ui.add_space(20.0);
        ui.separator();
        ui.add_space(12.0);

        ui.label(
            egui::RichText::new("WORKSPACE")
                .size(11.0)
                .strong()
                .color(SECUNDARIO),
        );

        if item_menu(ui, "Dashboard", self.pagina == Pagina::Dashboard) {
            self.pagina = Pagina::Dashboard;
        }

        if item_menu(ui, "Retomar projeto", self.pagina == Pagina::Retomada) {
            self.pagina = Pagina::Retomada;
        }

        if item_menu(ui, "Projetos", self.pagina == Pagina::Projetos) {
            self.pagina = Pagina::Projetos;
        }

        if item_menu(ui, "Tarefas e Roadmap", self.pagina == Pagina::Tarefas) {
            self.pagina = Pagina::Tarefas;
        }

        if item_menu(ui, "Diário de sessões", self.pagina == Pagina::Sessoes) {
            self.pagina = Pagina::Sessoes;
        }

        if let Some(ativa) = &self.dados.sessao_ativa {
            let (estado, cor) = if ativa.em_execucao() {
                ("Sessão em andamento", SUCESSO)
            } else {
                ("Sessão pausada", DESTAQUE)
            };
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.label(egui::RichText::new(estado).size(12.0).color(cor));
                ui.label(
                    egui::RichText::new(sessoes::formatar_cronometro(
                        ativa.duracao(sessoes::agora()),
                    ))
                    .size(12.0)
                    .monospace()
                    .color(TEXTO),
                );
            });
        }

        if item_menu(ui, "Caderno de anotações", self.pagina == Pagina::Anotacoes) {
            self.pagina = Pagina::Anotacoes;
        }

        if item_menu(ui, "Exportar contexto", self.pagina == Pagina::Contexto) {
            self.pagina = Pagina::Contexto;
        }

        if item_menu(ui, "Git local", self.pagina == Pagina::Git) {
            self.pagina = Pagina::Git;
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(4.0);

        if item_menu(ui, "Configurações", self.pagina == Pagina::Configuracoes) {
            self.pagina = Pagina::Configuracoes;
        }
    }
}
