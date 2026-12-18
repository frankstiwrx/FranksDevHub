use eframe::egui;

use super::{DevHub, componentes::*, tema::*};
use crate::armazenamento;
use crate::contexto::{self, Formato, Modelo, Opcoes};
use crate::sessoes::agora;

use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Exportador {
    projeto: Option<u32>,
    modelo: Modelo,
    formato: Formato,
    opcoes: Opcoes,
    cache: Option<Previa>,
}

#[cfg(test)]
impl DevHub {
    pub(super) fn exportador_tem_opcao_marcada(&mut self) -> bool {
        self.exportador.opcoes.itens_mut().iter().any(|(_, v)| **v)
    }
}

impl Exportador {
    /// Prepara a exportação do projeto indicado.
    pub(super) fn focar(&mut self, projeto: u32) {
        if self.projeto != Some(projeto) {
            self.projeto = Some(projeto);
            self.cache = None;
        }
    }
}

/// Contexto já gerado. É refeito quando as opções mudam ou a cada segundo,
/// e não a cada quadro desenhado.
struct Previa {
    chave: String,
    quando: Instant,
    texto: String,
    secoes: usize,
    omitidas: usize,
}

impl DevHub {
    pub(super) fn exportar_contexto(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Exportar contexto",
            "Gere um resumo do projeto para continuar o trabalho com um agente de IA.",
        );

        if self.dados.projetos.is_empty() {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Nenhum projeto cadastrado.");
                ui.weak("Cadastre um projeto para exportar o contexto.");
            });
            return;
        }

        let estado = &mut self.exportador;
        if !estado
            .projeto
            .is_some_and(|id| self.dados.projetos.iter().any(|p| p.id == id))
        {
            estado.projeto = self.dados.projetos.first().map(|p| p.id);
        }
        let Some(projeto_id) = estado.projeto else {
            return;
        };
        let nome = self
            .dados
            .projetos
            .iter()
            .find(|p| p.id == projeto_id)
            .map(|p| p.nome.clone())
            .unwrap_or_default();

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            // Em janelas estreitas, os seletores ficam um abaixo do outro.
            let disposicao = if ui.available_width() < 700.0 {
                egui::Layout::top_down(egui::Align::LEFT)
            } else {
                egui::Layout::left_to_right(egui::Align::TOP)
            };
            ui.with_layout(disposicao, |ui| {
                ui.vertical(|ui| {
                    rotulo_secao(ui, "PROJETO");
                    egui::ComboBox::from_id_salt("contexto_projeto")
                        .selected_text(&nome)
                        .width(200.0)
                        .show_ui(ui, |ui| {
                            for p in &self.dados.projetos {
                                ui.selectable_value(&mut estado.projeto, Some(p.id), &p.nome);
                            }
                        });
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    rotulo_secao(ui, "MODELO");
                    egui::ComboBox::from_id_salt("contexto_modelo")
                        .selected_text(estado.modelo.texto())
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for m in Modelo::TODOS {
                                ui.selectable_value(&mut estado.modelo, m, m.texto());
                            }
                        });
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    rotulo_secao(ui, "FORMATO");
                    ui.horizontal(|ui| {
                        for f in Formato::TODOS {
                            ui.selectable_value(&mut estado.formato, f, f.texto());
                        }
                    });
                });
            });

            ui.add_space(8.0);
            ui.separator();

            ui.horizontal(|ui| {
                rotulo_secao(ui, "INFORMAÇÕES INCLUÍDAS");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Desmarcar todas").clicked() {
                        for (_, v) in estado.opcoes.itens_mut() {
                            *v = false;
                        }
                    }
                    if ui.small_button("Marcar todas").clicked() {
                        for (_, v) in estado.opcoes.itens_mut() {
                            *v = true;
                        }
                    }
                });
            });

            let colunas = if ui.available_width() > 640.0 { 3 } else { 2 };
            let mut itens = estado.opcoes.itens_mut();
            let por_coluna = itens.len().div_ceil(colunas);
            ui.columns(colunas, |cols| {
                for (i, (rotulo, valor)) in itens.iter_mut().enumerate() {
                    cols[i / por_coluna].checkbox(valor, *rotulo);
                }
            });

            ui.add_enabled_ui(estado.opcoes.sessoes, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Quantidade de sessões recentes").color(SECUNDARIO),
                    );
                    ui.add(egui::DragValue::new(&mut estado.opcoes.limite_sessoes).range(1..=20));
                });
            });
        });

        let instante = agora();
        let chave = format!(
            "{}|{:?}|{:?}|{:?}",
            projeto_id, estado.modelo, estado.formato, estado.opcoes
        );
        let atualizada = estado
            .cache
            .as_ref()
            .is_some_and(|c| c.chave == chave && c.quando.elapsed() < Duration::from_secs(1));
        if !atualizada {
            let Some(gerado) = contexto::montar(
                &self.dados,
                projeto_id,
                &estado.opcoes,
                estado.modelo,
                instante,
            ) else {
                return;
            };
            estado.cache = Some(Previa {
                chave,
                quando: Instant::now(),
                texto: contexto::renderizar(&gerado, estado.formato),
                secoes: gerado.secoes.len(),
                omitidas: gerado.linhas_omitidas,
            });
        }
        let Some(previa) = estado.cache.as_ref() else {
            return;
        };
        let texto = previa.texto.clone();
        let total_secoes = previa.secoes;
        let omitidas = previa.omitidas;
        let formato = estado.formato;
        let modelo = estado.modelo;

        ui.add_space(12.0);

        let mut copiar = false;
        let mut salvar = false;

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                rotulo_secao(ui, "PRÉ-VISUALIZAÇÃO");
                ui.weak(format!(
                    "{} seção(ões) · {} caracteres",
                    total_secoes,
                    texto.chars().count()
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    salvar = ui.button("Salvar arquivo").clicked();
                    copiar = botao_primario(ui, "Copiar para a área de transferência").clicked();
                });
            });

            if omitidas > 0 {
                ui.colored_label(
                    DESTAQUE,
                    format!(
                        "{} linha(s) com possível credencial foram omitidas do contexto.",
                        omitidas
                    ),
                );
            }

            egui::ScrollArea::vertical()
                .id_salt("previa_contexto")
                .max_height(460.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut texto.as_str())
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(20)
                            .desired_width(f32::INFINITY),
                    );
                });
        });

        if copiar {
            ui.ctx().copy_text(texto.clone());
            self.mensagem = format!(
                "Contexto copiado para a área de transferência ({} caracteres).",
                texto.chars().count()
            );
        }

        if salvar {
            let origem = format!("{}_{}", nome, modelo.chave());
            let arquivo =
                armazenamento::nome_arquivo("contexto", &origem, formato.extensao(), instante);
            self.mensagem = match armazenamento::salvar_exportacao(&arquivo, &texto) {
                Ok(caminho) => format!("Contexto salvo em {}", caminho.display()),
                Err(erro) => format!("Erro ao salvar o contexto: {}", erro),
            };
        }
    }
}
