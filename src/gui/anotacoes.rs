use std::time::{Duration, Instant};

use eframe::egui;

use super::{DevHub, Pagina, componentes::*, tema::*};
use crate::anotacoes::{self, Edicao, Filtro};
use crate::armazenamento;
use crate::modelo::{CategoriaAnotacao, Projeto};
use crate::sessoes::{agora, formatar_data, formatar_hora};

/// Tempo sem digitar antes do salvamento automático.
const ESPERA_SALVAMENTO: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub(super) struct Caderno {
    filtro: Filtro,
    editor: Option<Editor>,
    excluir: bool,
    focar_titulo: bool,
    /// Quantidade de anotações exibidas na lista.
    limite: usize,
}

impl Caderno {
    /// Filtra o caderno pelo projeto indicado.
    pub(super) fn focar(&mut self, projeto: u32) {
        self.filtro.projeto = Some(projeto);
    }
}

/// Anotações exibidas por vez na lista.
const PAGINA_LISTA: usize = 100;

struct Editor {
    id: u32,
    edicao: Edicao,
    pendente: Option<Instant>,
}

fn nome_projeto(projetos: &[Projeto], id: u32) -> &str {
    projetos
        .iter()
        .find(|p| p.id == id)
        .map_or("Projeto removido", |p| p.nome.as_str())
}

fn data_hora(timestamp: i64) -> String {
    format!("{} {}", formatar_data(timestamp), formatar_hora(timestamp))
}

fn resumo(texto: &str) -> String {
    let linha = texto.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut resumo: String = linha.trim().chars().take(70).collect();
    if linha.trim().chars().count() > 70 {
        resumo.push('…');
    }
    resumo
}

fn escolher_categoria(
    ui: &mut egui::Ui,
    id: &str,
    valor: &mut Option<CategoriaAnotacao>,
    todas: bool,
) -> bool {
    let antes = *valor;
    let texto = match valor {
        Some(c) => c.texto(),
        None => "Todas as categorias",
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(texto)
        .width(170.0)
        .show_ui(ui, |ui| {
            if todas {
                ui.selectable_value(valor, None, "Todas as categorias");
            }
            for c in CategoriaAnotacao::TODAS {
                ui.selectable_value(valor, Some(c), c.texto());
            }
        });
    antes != *valor
}

fn escolher_projeto(
    ui: &mut egui::Ui,
    id: &str,
    projetos: &[Projeto],
    valor: &mut Option<u32>,
    todos: bool,
) -> bool {
    let antes = *valor;
    let texto = match valor {
        Some(p) => nome_projeto(projetos, *p),
        None => "Todos os projetos",
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(texto)
        .width(180.0)
        .show_ui(ui, |ui| {
            if todos {
                ui.selectable_value(valor, None, "Todos os projetos");
            }
            for p in projetos {
                ui.selectable_value(valor, Some(p.id), &p.nome);
            }
        });
    antes != *valor
}

enum Acao {
    Nova,
    Selecionar(u32),
    Fixar,
    Copiar,
    PedirExclusao,
    Excluir,
    CancelarExclusao,
    Exportar(&'static str),
}

impl DevHub {
    /// Grava o rascunho da anotação em edição. Sem `forcar`, só depois de
    /// uma pausa na digitação.
    pub(super) fn salvar_rascunho_anotacao(&mut self, forcar: bool) {
        let Some(editor) = self.caderno.editor.as_mut() else {
            return;
        };
        let Some(editado_em) = editor.pendente else {
            return;
        };
        if !forcar && editado_em.elapsed() < ESPERA_SALVAMENTO {
            return;
        }
        editor.pendente = None;
        match anotacoes::atualizar(&mut self.dados, editor.id, &editor.edicao, agora()) {
            Ok(true) => self.salvar_silencioso(),
            Ok(false) => {}
            Err(erro) => self.mensagem = erro,
        }
    }

    /// Salvamento automático: após a pausa na digitação, ao sair da página
    /// e ao fechar a janela.
    pub(super) fn manter_anotacoes(&mut self, ctx: &egui::Context) {
        let fechando = ctx.input(|i| i.viewport().close_requested());
        let forcar = fechando || self.pagina != Pagina::Anotacoes;
        self.salvar_rascunho_anotacao(forcar);

        if self
            .caderno
            .editor
            .as_ref()
            .is_some_and(|e| e.pendente.is_some())
        {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
    }

    fn abrir_anotacao(&mut self, id: u32) {
        self.salvar_rascunho_anotacao(true);
        self.caderno.excluir = false;
        self.caderno.editor = self
            .dados
            .anotacoes
            .iter()
            .find(|a| a.id == id)
            .map(|a| Editor {
                id,
                edicao: Edicao::de(a),
                pendente: None,
            });
    }

    pub(super) fn anotacoes(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Caderno de anotações",
            "Ideias, comandos, decisões e lembretes de cada projeto.",
        );

        if self.dados.projetos.is_empty() {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Nenhum projeto cadastrado.");
                ui.weak("Cadastre um projeto para criar anotações.");
            });
            return;
        }

        // A anotação aberta pode ter sido removida (ex.: exclusão do projeto).
        if let Some(editor) = &self.caderno.editor
            && !self.dados.anotacoes.iter().any(|a| a.id == editor.id)
        {
            self.caderno.editor = None;
        }

        let mut acao = None;
        self.barra_anotacoes(ui, &mut acao);
        ui.add_space(8.0);

        if ui.available_width() > 760.0 {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    self.lista_anotacoes(ui, &mut acao);
                });
                ui.vertical(|ui| {
                    self.editor_anotacao(ui, &mut acao);
                });
            });
        } else if self.caderno.editor.is_some() {
            // Janela estreita: a anotação aberta vem antes da lista.
            self.editor_anotacao(ui, &mut acao);
            ui.add_space(8.0);
            self.lista_anotacoes(ui, &mut acao);
        } else {
            self.lista_anotacoes(ui, &mut acao);
            ui.add_space(8.0);
            self.editor_anotacao(ui, &mut acao);
        }

        if let Some(acao) = acao {
            self.executar_acao_anotacao(ui.ctx(), acao);
        }
    }

    fn barra_anotacoes(&mut self, ui: &mut egui::Ui, acao: &mut Option<Acao>) {
        let filtro = &mut self.caderno.filtro;
        ui.horizontal_wrapped(|ui| {
            escolher_projeto(
                ui,
                "filtro_anotacao_projeto",
                &self.dados.projetos,
                &mut filtro.projeto,
                true,
            );
            escolher_categoria(ui, "filtro_anotacao_categoria", &mut filtro.categoria, true);
            ui.add(
                egui::TextEdit::singleline(&mut filtro.busca)
                    .hint_text(texto_dica("Pesquisar título e conteúdo..."))
                    .desired_width(220.0),
            );
            if botao_primario(ui, "+ Nova anotação").clicked() {
                *acao = Some(Acao::Nova);
            }
            ui.menu_button("Exportar", |ui| {
                if ui.button("Markdown (.md)").clicked() {
                    *acao = Some(Acao::Exportar("md"));
                    ui.close_menu();
                }
                if ui.button("Texto (.txt)").clicked() {
                    *acao = Some(Acao::Exportar("txt"));
                    ui.close_menu();
                }
            });
        });
    }

    fn lista_anotacoes(&mut self, ui: &mut egui::Ui, acao: &mut Option<Acao>) {
        let lista = anotacoes::filtrar(&self.dados.anotacoes, &self.caderno.filtro);
        let aberta = self.caderno.editor.as_ref().map(|e| e.id);

        ui.weak(format!("{} anotação(ões)", lista.len()));

        if lista.is_empty() {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Nenhuma anotação encontrada.");
                ui.weak("Crie uma nova ou ajuste os filtros.");
            });
            return;
        }

        let total = lista.len();
        let limite = self.caderno.limite.max(PAGINA_LISTA);

        for a in lista.into_iter().take(limite) {
            let selecionada = aberta == Some(a.id);
            let resposta = egui::Frame::new()
                .fill(if selecionada { HOVER } else { CARTAO })
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    if selecionada { DESTAQUE } else { BORDA },
                ))
                .corner_radius(10)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if a.fixada {
                            ui.label(
                                egui::RichText::new("FIXADA")
                                    .size(10.0)
                                    .strong()
                                    .color(DESTAQUE),
                            );
                        }
                        ui.add(
                            egui::Label::new(egui::RichText::new(&a.titulo).strong().color(TEXTO))
                                .truncate(),
                        );
                    });
                    let previa = resumo(&a.conteudo);
                    if !previa.is_empty() {
                        ui.add(
                            egui::Label::new(egui::RichText::new(previa).color(SECUNDARIO))
                                .truncate(),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {} · {}",
                            a.categoria.texto(),
                            nome_projeto(&self.dados.projetos, a.projeto_id),
                            formatar_data(a.atualizada_em)
                        ))
                        .size(11.0)
                        .color(SECUNDARIO),
                    );
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);

            if resposta.clicked() && !selecionada {
                *acao = Some(Acao::Selecionar(a.id));
            }
            ui.add_space(2.0);
        }

        if total > limite {
            ui.weak(format!("Mostrando {} de {}.", limite, total));
            if ui.button("Mostrar mais").clicked() {
                self.caderno.limite = limite + PAGINA_LISTA;
            }
        }
    }

    fn editor_anotacao(&mut self, ui: &mut egui::Ui, acao: &mut Option<Acao>) {
        let focar = std::mem::take(&mut self.caderno.focar_titulo);
        let excluir = self.caderno.excluir;

        let Some(editor) = self.caderno.editor.as_mut() else {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Selecione uma anotação para ler ou editar.");
                ui.weak("As alterações são salvas automaticamente.");
            });
            return;
        };
        let Some(original) = self.dados.anotacoes.iter().find(|a| a.id == editor.id) else {
            return;
        };

        let mut mudou = false;

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());

            let titulo = ui.add(
                egui::TextEdit::singleline(&mut editor.edicao.titulo)
                    .hint_text(texto_dica("Título"))
                    .font(egui::FontId::proportional(22.0))
                    .frame(false)
                    .desired_width(f32::INFINITY),
            );
            if focar {
                titulo.request_focus();
            }
            mudou |= titulo.changed();

            ui.horizontal_wrapped(|ui| {
                let mut projeto = Some(editor.edicao.projeto_id);
                if escolher_projeto(
                    ui,
                    "editor_anotacao_projeto",
                    &self.dados.projetos,
                    &mut projeto,
                    false,
                ) && let Some(p) = projeto
                {
                    editor.edicao.projeto_id = p;
                    mudou = true;
                }

                let mut categoria = Some(editor.edicao.categoria);
                if escolher_categoria(ui, "editor_anotacao_categoria", &mut categoria, false)
                    && let Some(c) = categoria
                {
                    editor.edicao.categoria = c;
                    mudou = true;
                }
            });

            // Linha própria para que os botões não mudem de lugar.
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if original.fixada {
                        "Desafixar"
                    } else {
                        "Fixar"
                    })
                    .clicked()
                {
                    *acao = Some(Acao::Fixar);
                }
                if ui.button("Copiar conteúdo").clicked() {
                    *acao = Some(Acao::Copiar);
                }
                if ui.button("Excluir").clicked() {
                    *acao = Some(Acao::PedirExclusao);
                }
            });

            let estado = if editor.pendente.is_some() {
                "Salvando..."
            } else {
                "Salvo"
            };
            ui.label(
                egui::RichText::new(format!(
                    "Criada em {} · Atualizada em {} · {}",
                    data_hora(original.criada_em),
                    data_hora(original.atualizada_em),
                    estado
                ))
                .size(12.0)
                .color(SECUNDARIO),
            );

            if excluir {
                ui.colored_label(
                    ERRO,
                    "Excluir esta anotação? Esta ação não pode ser desfeita.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Confirmar exclusão").clicked() {
                        *acao = Some(Acao::Excluir);
                    }
                    if ui.button("Cancelar").clicked() {
                        *acao = Some(Acao::CancelarExclusao);
                    }
                });
            }

            ui.separator();

            mudou |= ui
                .add(
                    egui::TextEdit::multiline(&mut editor.edicao.conteudo)
                        .hint_text(texto_dica("Escreva livremente..."))
                        .desired_rows(18)
                        .desired_width(f32::INFINITY),
                )
                .changed();
        });

        if mudou {
            editor.pendente = Some(Instant::now());
        }
    }

    fn executar_acao_anotacao(&mut self, ctx: &egui::Context, acao: Acao) {
        match acao {
            Acao::Nova => {
                self.salvar_rascunho_anotacao(true);
                let projeto = self
                    .caderno
                    .filtro
                    .projeto
                    .or_else(|| self.dados.projetos.first().map(|p| p.id));
                let Some(projeto) = projeto else {
                    return;
                };
                let categoria = self.caderno.filtro.categoria.unwrap_or_default();
                match anotacoes::criar(&mut self.dados, projeto, categoria, agora()) {
                    Ok(id) => {
                        self.caderno.filtro.busca.clear();
                        self.abrir_anotacao(id);
                        self.caderno.focar_titulo = true;
                        self.salvar_silencioso();
                    }
                    Err(erro) => self.mensagem = erro,
                }
            }
            Acao::Selecionar(id) => self.abrir_anotacao(id),
            Acao::Fixar => {
                self.salvar_rascunho_anotacao(true);
                if let Some(id) = self.caderno.editor.as_ref().map(|e| e.id)
                    && let Some(fixada) = anotacoes::alternar_fixada(&mut self.dados, id)
                {
                    self.salvar_silencioso();
                    self.mensagem = if fixada {
                        "Anotação fixada.".into()
                    } else {
                        "Anotação desafixada.".into()
                    };
                }
            }
            Acao::Copiar => {
                if let Some(editor) = &self.caderno.editor {
                    ctx.copy_text(editor.edicao.conteudo.clone());
                    self.mensagem = "Conteúdo copiado para a área de transferência.".into();
                }
            }
            Acao::PedirExclusao => self.caderno.excluir = true,
            Acao::CancelarExclusao => self.caderno.excluir = false,
            Acao::Excluir => {
                self.caderno.excluir = false;
                if let Some(editor) = self.caderno.editor.take()
                    && anotacoes::excluir(&mut self.dados, editor.id)
                {
                    self.salvar_silencioso();
                    self.mensagem = "Anotação excluída.".into();
                }
            }
            Acao::Exportar(extensao) => {
                self.salvar_rascunho_anotacao(true);
                self.exportar_anotacoes(extensao);
            }
        }
    }

    fn exportar_anotacoes(&mut self, extensao: &str) {
        let lista = anotacoes::filtrar(&self.dados.anotacoes, &self.caderno.filtro);
        if lista.is_empty() {
            self.mensagem = "Nenhuma anotação para exportar.".into();
            return;
        }
        let instante = agora();
        let conteudo = if extensao == "md" {
            anotacoes::exportar_markdown(&lista, &self.dados.projetos, instante)
        } else {
            anotacoes::exportar_txt(&lista, &self.dados.projetos, instante)
        };
        let origem = match self.caderno.filtro.projeto {
            Some(id) => nome_projeto(&self.dados.projetos, id),
            None => "todas",
        };
        let nome = anotacoes::nome_exportacao(origem, extensao, instante);
        self.mensagem = match armazenamento::salvar_exportacao(&nome, &conteudo) {
            Ok(caminho) => format!("Exportado para {}", caminho.display()),
            Err(erro) => format!("Erro ao exportar: {}", erro),
        };
    }
}
