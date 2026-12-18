use super::{DevHub, componentes::*, tema::*};
use crate::modelo::{Prioridade, StatusTarefa, Tarefa};
use eframe::egui;

#[derive(Default)]
pub(super) struct Kanban {
    projeto: Option<u32>,
    etapa: Option<String>,
    formulario: Option<Formulario>,
    excluir: Option<u32>,
}

impl Kanban {
    /// Mostra o quadro do projeto indicado.
    pub(super) fn focar(&mut self, projeto: u32) {
        if self.projeto != Some(projeto) {
            *self = Kanban {
                projeto: Some(projeto),
                ..Default::default()
            };
        }
    }
}

#[derive(Default)]
struct Formulario {
    id: Option<u32>,
    titulo: String,
    descricao: String,
    etapa: String,
    prioridade: Prioridade,
    status: StatusTarefa,
}

fn escolher_status(ui: &mut egui::Ui, id: impl std::hash::Hash, valor: &mut StatusTarefa) -> bool {
    let mut mudou = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(valor.texto())
        .show_ui(ui, |ui| {
            for s in [
                StatusTarefa::Pendente,
                StatusTarefa::EmAndamento,
                StatusTarefa::Bloqueada,
                StatusTarefa::Concluida,
            ] {
                let texto = s.texto().to_owned();
                mudou |= ui.selectable_value(valor, s, texto).changed();
            }
        });
    mudou
}

fn escolher_prioridade(ui: &mut egui::Ui, valor: &mut Prioridade) {
    egui::ComboBox::from_id_salt("prioridade_form")
        .selected_text(valor.texto())
        .show_ui(ui, |ui| {
            for p in [
                Prioridade::Baixa,
                Prioridade::Media,
                Prioridade::Alta,
                Prioridade::Urgente,
            ] {
                if ui
                    .selectable_label(valor.texto() == p.texto(), p.texto())
                    .clicked()
                {
                    *valor = p;
                }
            }
        });
}

impl DevHub {
    pub(super) fn tarefas(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Tarefas e Roadmap",
            "Organize as atividades de cada projeto.",
        );
        if self.dados.projetos.is_empty() {
            self.kanban = Kanban::default();
            ui.label("Cadastre um projeto primeiro.");
            return;
        }
        let estado = &mut self.kanban;
        if !self
            .dados
            .projetos
            .iter()
            .any(|p| Some(p.id) == estado.projeto)
        {
            *estado = Kanban {
                projeto: Some(self.dados.projetos[0].id),
                ..Default::default()
            };
        }
        let anterior = estado.projeto;
        let nome = self
            .dados
            .projetos
            .iter()
            .find(|p| Some(p.id) == estado.projeto)
            .map(|p| p.nome.as_str())
            .unwrap_or("");
        ui.label("Projeto");
        egui::ComboBox::from_id_salt("kanban_projeto")
            .selected_text(nome)
            .show_ui(ui, |ui| {
                for p in &self.dados.projetos {
                    ui.selectable_value(&mut estado.projeto, Some(p.id), &p.nome);
                }
            });
        if anterior != estado.projeto {
            estado.etapa = None;
            estado.formulario = None;
            estado.excluir = None;
        }
        let Some(projeto) = self
            .dados
            .projetos
            .iter_mut()
            .find(|p| Some(p.id) == estado.projeto)
        else {
            return;
        };
        let mut mudou = false;
        let mut erro = None;
        ui.label(format!(
            "{} de {} tarefas concluídas",
            projeto.tarefas_concluidas(),
            projeto.tarefas.len()
        ));
        progresso(ui, projeto.progresso_tarefas() as f32);
        let mut etapas: Vec<String> = projeto.tarefas.iter().map(|t| t.etapa.clone()).collect();
        etapas.sort();
        etapas.dedup();
        if estado.etapa.as_ref().is_some_and(|e| !etapas.contains(e)) {
            estado.etapa = None;
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("kanban_etapa")
                .selected_text(
                    estado
                        .etapa
                        .as_deref()
                        .map(|e| if e.is_empty() { "Sem etapa" } else { e })
                        .unwrap_or("Todas as etapas"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut estado.etapa, None, "Todas as etapas");
                    for e in etapas {
                        let texto = if e.is_empty() {
                            "Sem etapa".to_owned()
                        } else {
                            e.clone()
                        };
                        ui.selectable_value(&mut estado.etapa, Some(e), texto);
                    }
                });
            if botao_primario(ui, "+ Nova tarefa").clicked() {
                estado.formulario = Some(Formulario::default());
                estado.excluir = None;
            }
        });
        if let Some(mut f) = estado.formulario.take() {
            let mut salvar = false;
            let mut cancelar = false;
            cartao(ui, |ui| {
                ui.heading(if f.id.is_some() {
                    "Editar tarefa"
                } else {
                    "Nova tarefa"
                });
                ui.label("Título");
                ui.text_edit_singleline(&mut f.titulo);
                ui.label("Descrição");
                ui.text_edit_multiline(&mut f.descricao);
                ui.label("Etapa do roadmap");
                ui.text_edit_singleline(&mut f.etapa);
                ui.label("Prioridade");
                escolher_prioridade(ui, &mut f.prioridade);
                ui.label("Status");
                escolher_status(ui, "status_form", &mut f.status);
                ui.horizontal(|ui| {
                    salvar = ui
                        .add_enabled(
                            !f.titulo.trim().is_empty(),
                            egui::Button::new("Salvar tarefa"),
                        )
                        .clicked();
                    cancelar = ui.button("Cancelar").clicked();
                });
            });
            if salvar {
                if let Some(id) = f.id {
                    if let Some(t) = projeto.tarefas.iter_mut().find(|t| t.id == id) {
                        t.titulo = f.titulo.trim().to_owned();
                        t.descricao = f.descricao;
                        t.etapa = f.etapa.trim().to_owned();
                        t.prioridade = f.prioridade;
                        t.status = f.status;
                        mudou = true;
                    }
                } else {
                    let maior = projeto.tarefas.iter().map(|t| t.id).max().unwrap_or(0);
                    let id = projeto
                        .proximo_id_tarefa
                        .max(maior.saturating_add(1))
                        .max(1);
                    if let Some(proximo) = id.checked_add(1) {
                        projeto.tarefas.push(Tarefa {
                            id,
                            titulo: f.titulo.trim().to_owned(),
                            descricao: f.descricao,
                            etapa: f.etapa.trim().to_owned(),
                            prioridade: f.prioridade,
                            status: f.status,
                        });
                        projeto.proximo_id_tarefa = proximo;
                        mudou = true;
                    } else {
                        erro = Some("Limite de IDs atingido.");
                        estado.formulario = Some(f);
                    }
                }
            } else if !cancelar {
                estado.formulario = Some(f);
            }
        }
        if let Some(id) = estado.excluir {
            if let Some(t) = projeto.tarefas.iter().find(|t| t.id == id) {
                ui.colored_label(ERRO, format!("Excluir a tarefa '{}' ?", t.titulo));
                ui.horizontal(|ui| {
                    if ui.button("Confirmar exclusão").clicked() {
                        projeto.tarefas.retain(|t| t.id != id);
                        estado.excluir = None;
                        estado.formulario = None;
                        mudou = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        estado.excluir = None;
                    }
                });
            } else {
                estado.excluir = None;
            }
        }
        ui.add_space(8.0);
        // Snapshot dos IDs: cada tarefa aparece uma única vez por frame,
        // mesmo quando seu status é alterado durante a renderização.
        let colunas = [
            (StatusTarefa::Pendente, SECUNDARIO),
            (StatusTarefa::EmAndamento, DESTAQUE),
            (StatusTarefa::Bloqueada, ERRO),
            (StatusTarefa::Concluida, SUCESSO),
        ];
        let grupos: Vec<Vec<u32>> = colunas
            .iter()
            .map(|(s, _)| {
                projeto
                    .tarefas
                    .iter()
                    .filter(|t| {
                        &t.status == s && estado.etapa.as_ref().is_none_or(|e| &t.etapa == e)
                    })
                    .map(|t| t.id)
                    .collect()
            })
            .collect();
        let largura = ((ui.available_width() - 36.0) / 4.0 - 24.0).max(180.0);
        egui::ScrollArea::horizontal()
            .id_salt("kanban_horizontal")
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for ((status, cor), ids) in colunas.into_iter().zip(grupos) {
                        egui::Frame::new()
                            .fill(MENU)
                            .corner_radius(12)
                            .inner_margin(10)
                            .show(ui, |ui| {
                                ui.set_width(largura);
                                ui.vertical(|ui| {
                                    ui.colored_label(
                                        cor,
                                        format!("{} ({})", status.texto(), ids.len()),
                                    );
                                    if ids.is_empty() {
                                        ui.weak("Sem tarefas");
                                    }
                                    for id in ids {
                                        let Some(t) =
                                            projeto.tarefas.iter_mut().find(|t| t.id == id)
                                        else {
                                            continue;
                                        };
                                        ui.push_id((projeto.id, id), |ui| {
                                            cartao(ui, |ui| {
                                                ui.set_width((largura - 34.0).max(100.0));
                                                ui.label(egui::RichText::new(&t.titulo).strong());
                                                if !t.descricao.is_empty() {
                                                    ui.label(&t.descricao);
                                                }
                                                ui.weak(format!(
                                                    "Etapa: {}",
                                                    if t.etapa.is_empty() {
                                                        "Sem etapa"
                                                    } else {
                                                        &t.etapa
                                                    }
                                                ));
                                                ui.weak(format!(
                                                    "Prioridade: {}",
                                                    t.prioridade.texto()
                                                ));
                                                mudou |= escolher_status(
                                                    ui,
                                                    "status_card",
                                                    &mut t.status,
                                                );
                                                ui.horizontal_wrapped(|ui| {
                                                    if ui.button("Editar").clicked() {
                                                        estado.formulario = Some(Formulario {
                                                            id: Some(t.id),
                                                            titulo: t.titulo.clone(),
                                                            descricao: t.descricao.clone(),
                                                            etapa: t.etapa.clone(),
                                                            prioridade: match t.prioridade {
                                                                Prioridade::Baixa => {
                                                                    Prioridade::Baixa
                                                                }
                                                                Prioridade::Media => {
                                                                    Prioridade::Media
                                                                }
                                                                Prioridade::Alta => {
                                                                    Prioridade::Alta
                                                                }
                                                                Prioridade::Urgente => {
                                                                    Prioridade::Urgente
                                                                }
                                                            },
                                                            status: match t.status {
                                                                StatusTarefa::Pendente => {
                                                                    StatusTarefa::Pendente
                                                                }
                                                                StatusTarefa::EmAndamento => {
                                                                    StatusTarefa::EmAndamento
                                                                }
                                                                StatusTarefa::Bloqueada => {
                                                                    StatusTarefa::Bloqueada
                                                                }
                                                                StatusTarefa::Concluida => {
                                                                    StatusTarefa::Concluida
                                                                }
                                                            },
                                                        });
                                                        estado.excluir = None;
                                                    }
                                                    if ui.button("Excluir").clicked() {
                                                        estado.excluir = Some(t.id);
                                                    }
                                                });
                                            });
                                        });
                                    }
                                });
                            });
                    }
                });
            });
        if mudou {
            self.alterado = true;
            self.salvar();
        }
        if let Some(erro) = erro {
            self.mensagem = erro.to_owned();
        }
        if self.alterado && ui.button("Salvar alterações pendentes").clicked() {
            self.salvar();
        }
    }
}
