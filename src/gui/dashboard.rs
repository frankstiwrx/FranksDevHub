
use eframe::egui;

use super::{DevHub, Pagina};
use super::componentes::*;
use super::tema::*;

use crate::modelo::Status;

impl DevHub {
    pub(super) fn dashboard(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Dashboard",
            "Seu ambiente de desenvolvimento.",
        );

        let total = self.dados.projetos.len();

        let ativos = self.dados.projetos
            .iter()
            .filter(|p| p.status == Status::EmDesenvolvimento)
            .count();

        let tarefas: usize = self.dados.projetos
            .iter()
            .map(|p| p.tarefas.len())
            .sum();

        let concluidas: usize = self.dados.projetos
            .iter()
            .map(|p| p.tarefas_concluidas())
            .sum();

        let largura = ui.available_width();

        let largura_cartao =
            ((largura - 36.0) / 4.0 - 36.0).max(100.0);

        ui.horizontal_wrapped(|ui| {
            indicador(ui, "Projetos", total, largura_cartao);
            indicador(ui, "Ativos", ativos, largura_cartao);
            indicador(ui, "Tarefas", tarefas, largura_cartao);
            indicador(ui, "Concluídas", concluidas, largura_cartao);
        });

        ui.add_space(25.0);

        ui.horizontal(|ui| {
            ui.heading("Meus projetos");

            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if botao_primario(ui, "+ Novo projeto").clicked() {
                        self.pagina = Pagina::Projetos;
                        self.selecionado = None;
                        self.confirmar_exclusao = false;
                    }
                },
            );
        });

        ui.add_space(10.0);

        if self.dados.projetos.is_empty() {
            cartao(ui, |ui| {
                ui.label("Nenhum projeto cadastrado.");
                ui.weak("Comece criando seu primeiro projeto.");
            });
        }

        let mut abrir = None;

        for projeto in &self.dados.projetos {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&projeto.nome)
                            .size(20.0)
                            .strong()
                            .color(TEXTO),
                    );

                    ui.with_layout(
                        egui::Layout::right_to_left(
                            egui::Align::Center,
                        ),
                        |ui| {
                            if ui.button("Abrir >").clicked() {
                                abrir = Some(projeto.id);
                            }
                        },
                    );
                });

                ui.label(
                    egui::RichText::new(format!(
                        "{} | {} | Prioridade: {}",
                        projeto.linguagem,
                        projeto.status.texto(),
                        projeto.prioridade.texto(),
                    ))
                    .color(SECUNDARIO),
                );

                ui.add_space(6.0);

                progresso(ui, projeto.progresso as f32);
            });

            ui.add_space(4.0);
        }

        if let Some(id) = abrir {
            self.selecionado = Some(id);
            self.confirmar_exclusao = false;
            self.pagina = Pagina::Projetos;
        }
    }
}
