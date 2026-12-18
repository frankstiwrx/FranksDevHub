use std::collections::HashMap;

use eframe::egui;

use super::componentes::*;
use super::tema::*;
use super::{DevHub, Pagina};

use crate::modelo::Status;
use crate::sessoes;

impl DevHub {
    pub(super) fn dashboard(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(ui, "Dashboard", "Seu ambiente de desenvolvimento.");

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

        let horas_semana =
            sessoes::estatisticas(&self.dados.sessoes, None, sessoes::agora()).ultimos_7_dias;

        ui.horizontal_wrapped(|ui| {
            indicador(ui, "Projetos ativos", ativos, largura_cartao);
            indicador(
                ui,
                "Tarefas pendentes",
                tarefas - concluidas,
                largura_cartao,
            );
            indicador(ui, "Tarefas concluídas", concluidas, largura_cartao);
            indicador_texto(
                ui,
                "Horas (7 dias)",
                &sessoes::formatar_duracao(horas_semana),
                largura_cartao,
            );
        });

        ui.add_space(12.0);

        self.resumo_sessao(ui);

        ui.add_space(12.0);
        self.produtividade(ui);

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
        let mut retomar = None;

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
                        if botao_primario(ui, "Retomar")
                            .on_hover_text("Onde paramos, próximo passo, tarefas e comandos")
                            .clicked()
                        {
                            retomar = Some(projeto.id);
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
                if !projeto.tarefas.is_empty() {
                    let feitas = projeto.tarefas_concluidas();
                    ui.label(
                        egui::RichText::new(format!(
                            "{} tarefa(s) pendente(s) · {} concluída(s)",
                            projeto.tarefas.len() - feitas,
                            feitas
                        ))
                        .size(12.0)
                        .color(SECUNDARIO),
                    );
                }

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
        if let Some(id) = retomar {
            self.retomar(id);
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

    /// Atividade recente e commits por projeto.
    fn produtividade(&mut self, ui: &mut egui::Ui) {
        let agora = sessoes::agora();

        // Uma única passada por sessões e anotações (nada de laços aninhados
        // por projeto, que ficariam lentos com milhares de registros).
        let mut ultima_sessao: HashMap<u32, i64> = HashMap::new();
        for s in &self.dados.sessoes {
            let t = ultima_sessao.entry(s.projeto_id).or_insert(s.fim);
            *t = (*t).max(s.fim);
        }
        let mut ultima_nota: HashMap<u32, i64> = HashMap::new();
        for a in &self.dados.anotacoes {
            let t = ultima_nota.entry(a.projeto_id).or_insert(a.atualizada_em);
            *t = (*t).max(a.atualizada_em);
        }

        // Atividade mais recente de cada projeto e de onde ela veio.
        let mut atividades: Vec<(i64, &str, &str)> = self
            .dados
            .projetos
            .iter()
            .filter_map(|p| {
                let mut melhor: Option<(i64, &str)> = None;
                let mut considerar = |t: i64, origem: &'static str| {
                    if melhor.is_none_or(|(m, _)| t > m) {
                        melhor = Some((t, origem));
                    }
                };
                if self
                    .dados
                    .sessao_ativa
                    .as_ref()
                    .is_some_and(|a| a.projeto_id == p.id)
                {
                    considerar(agora, "sessão em andamento");
                }
                if let Some(t) = ultima_sessao.get(&p.id) {
                    considerar(*t, "sessão");
                }
                if let Some(t) = ultima_nota.get(&p.id) {
                    considerar(*t, "anotação");
                }
                if let Some(t) = self.git.info(p.id).and_then(|i| i.ultima_atividade) {
                    considerar(t, "repositório");
                }
                melhor.map(|(t, origem)| (t, p.nome.as_str(), origem))
            })
            .collect();
        atividades.sort_by_key(|a| std::cmp::Reverse(a.0));

        // Commits por projeto (somente repositórios já lidos e com contagens exatas).
        let mut commits: Vec<(&str, usize, usize, usize)> = self
            .dados
            .projetos
            .iter()
            .filter_map(|p| {
                let h = &self.git.info(p.id)?.historico;
                h.contagens_completas
                    .then_some((p.nome.as_str(), h.hoje, h.semana, h.mes))
            })
            .collect();
        commits.sort_by(|a, b| b.3.cmp(&a.3).then(b.2.cmp(&a.2)));

        if atividades.is_empty() && commits.is_empty() {
            return;
        }

        let mut ir_git = false;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "ATIVIDADE RECENTE");
            if atividades.is_empty() {
                ui.weak("Nenhuma atividade registrada ainda.");
            }
            egui::Grid::new("atividade_recente")
                .num_columns(3)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    for (t, nome, origem) in atividades.iter().take(5) {
                        ui.label(egui::RichText::new(*nome).strong().color(TEXTO));
                        ui.label(egui::RichText::new(*origem).color(SECUNDARIO));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} às {}",
                                sessoes::formatar_data(*t),
                                sessoes::formatar_hora(*t)
                            ))
                            .color(SECUNDARIO),
                        );
                        ui.end_row();
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                rotulo_secao(ui, "COMMITS POR PROJETO");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ir_git = ui.small_button("Git local >").clicked();
                });
            });
            if commits.is_empty() {
                ui.weak(
                    "Nenhum repositório lido. Informe o diretório dos projetos na tela Git local.",
                );
            } else {
                egui::Grid::new("commits_por_projeto")
                    .num_columns(4)
                    .spacing([24.0, 6.0])
                    .show(ui, |ui| {
                        for titulo in ["Projeto", "Hoje", "7 dias", "30 dias"] {
                            ui.label(egui::RichText::new(titulo).size(12.0).color(SECUNDARIO));
                        }
                        ui.end_row();
                        for (nome, hoje, semana, mes) in commits.iter().take(8) {
                            ui.label(*nome);
                            ui.label(hoje.to_string());
                            ui.label(semana.to_string());
                            ui.label(egui::RichText::new(mes.to_string()).color(DESTAQUE));
                            ui.end_row();
                        }
                    });
            }
        });

        if ir_git {
            self.pagina = Pagina::Git;
        }
    }
}
