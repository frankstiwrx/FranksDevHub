use eframe::egui;

use super::componentes::*;
use super::tema::*;
use super::{DevHub, Pagina};

use crate::modelo::Status;
use crate::sessoes;

impl DevHub {
    pub(super) fn dashboard(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(ui, "Dashboard", "Seu ambiente de desenvolvimento.");

        let total = self.dados.projetos.len();

        let ativos = self
            .dados
            .projetos
            .iter()
            .filter(|p| p.status == Status::EmDesenvolvimento)
            .count();

        let tarefas: usize = self.dados.projetos.iter().map(|p| p.tarefas.len()).sum();

        let concluidas: usize = self
            .dados
            .projetos
            .iter()
            .map(|p| p.tarefas_concluidas())
            .sum();

        let largura = ui.available_width();

        let largura_cartao = ((largura - 36.0) / 4.0 - 36.0).max(100.0);

        ui.horizontal_wrapped(|ui| {
            indicador(ui, "Projetos", total, largura_cartao);
            indicador(ui, "Ativos", ativos, largura_cartao);
            indicador(ui, "Tarefas", tarefas, largura_cartao);
            indicador(ui, "Concluídas", concluidas, largura_cartao);
        });

        ui.add_space(12.0);

        self.resumo_sessao(ui);

        ui.add_space(25.0);

        ui.horizontal(|ui| {
            ui.heading("Meus projetos");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if botao_primario(ui, "+ Novo projeto").clicked() {
                    self.pagina = Pagina::Projetos;
                    self.selecionado = None;
                    self.confirmar_exclusao = false;
                }
            });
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

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Abrir >").clicked() {
                            abrir = Some(projeto.id);
                        }
                    });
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

                if let Some(info) = self.git.info(projeto.id) {
                    ui.label(
                        egui::RichText::new(super::git::resumo(info))
                            .size(12.0)
                            .color(SECUNDARIO),
                    );
                }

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

    /// Sessão em andamento ou, na falta dela, onde a última sessão parou.
    fn resumo_sessao(&mut self, ui: &mut egui::Ui) {
        let agora = sessoes::agora();
        let nome = |id: u32| {
            self.dados
                .projetos
                .iter()
                .find(|p| p.id == id)
                .map_or("Projeto removido", |p| p.nome.as_str())
        };

        let mut abrir = false;

        if let Some(ativa) = &self.dados.sessao_ativa {
            let (estado, cor) = if ativa.em_execucao() {
                ("SESSÃO EM ANDAMENTO", SUCESSO)
            } else {
                ("SESSÃO PAUSADA", DESTAQUE)
            };
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(estado).size(11.0).strong().color(cor));
                        ui.label(
                            egui::RichText::new(nome(ativa.projeto_id))
                                .size(18.0)
                                .strong()
                                .color(TEXTO),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        abrir = ui.button("Abrir diário >").clicked();
                        ui.label(
                            egui::RichText::new(sessoes::formatar_cronometro(ativa.duracao(agora)))
                                .size(26.0)
                                .monospace()
                                .strong()
                                .color(DESTAQUE),
                        );
                    });
                });
            });
        } else if let Some(ultima) = self.dados.sessoes.iter().max_by_key(|s| s.inicio) {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    rotulo_secao(ui, "ÚLTIMA SESSÃO");
                    ui.weak(format!(
                        "{} · {} · {}",
                        sessoes::formatar_data(ultima.inicio),
                        nome(ultima.projeto_id),
                        sessoes::formatar_duracao(ultima.duracao)
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        abrir = ui.button("Abrir diário >").clicked();
                    });
                });
                let onde = ultima.notas.onde_paramos.trim();
                let passos = ultima.notas.proximos_passos.trim();
                if !onde.is_empty() {
                    ui.label(format!("Onde paramos: {}", onde));
                }
                if !passos.is_empty() {
                    ui.label(
                        egui::RichText::new(format!("Próximos passos: {}", passos))
                            .color(SECUNDARIO),
                    );
                }
            });
        }

        if abrir {
            self.pagina = Pagina::Sessoes;
        }
    }
}
