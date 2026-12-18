//! Biblioteca de comandos do projeto: cadastro, organização e cópia.
//! Os comandos são apenas documentação; nada aqui executa programas.

use std::collections::HashSet;

use super::{DevHub, componentes::*, tema::*};
use crate::comandos::{self, Rascunho};
use crate::modelo::{CategoriaComando, Projeto};
use eframe::egui;

#[derive(Default)]
pub(super) struct Biblioteca {
    /// Projeto ao qual o estado abaixo se refere.
    projeto: Option<u32>,
    /// `Some(None)` = novo comando; `Some(Some(id))` = editando `id`.
    formulario: Option<Option<u32>>,
    rascunho: Rascunho,
    erro: String,
    confirmar_exclusao: Option<u32>,
    selecionados: HashSet<u32>,
}

#[cfg(test)]
impl Biblioteca {
    pub(super) fn selecionar_todos(&mut self, ids: &[u32]) {
        self.selecionados.extend(ids);
    }
}

enum Acao {
    Novo,
    Editar(u32),
    Salvar,
    Cancelar,
    Copiar(Vec<u32>),
    Alternar(u32),
    Mover(u32, bool),
    PedirExclusao(u32),
    Excluir(u32),
    CancelarExclusao,
}

/// Bloco de código em fonte monoespaçada, sem edição.
pub(super) fn bloco_codigo(ui: &mut egui::Ui, texto: &str) {
    egui::Frame::new()
        .fill(FUNDO)
        .stroke(egui::Stroke::new(1.0_f32, BORDA))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(egui::RichText::new(texto).monospace().color(TEXTO)).wrap());
        });
}

impl DevHub {
    pub(super) fn biblioteca_comandos(&mut self, ui: &mut egui::Ui, id: u32) {
        if self.biblioteca.projeto != Some(id) {
            self.biblioteca = Biblioteca {
                projeto: Some(id),
                ..Default::default()
            };
        }
        let Some(projeto) = self.dados.projetos.iter().find(|p| p.id == id) else {
            return;
        };

        let mut acao = None;
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "BIBLIOTECA DE COMANDOS");
            ui.label(
                egui::RichText::new(
                    "Comandos para copiar e colar no terminal. O FranksDevHub não executa nenhum deles.",
                )
                .color(SECUNDARIO),
            );
            ui.add_space(8.0);
            let mut escolhas = vec![barra_acoes(ui, projeto, &self.biblioteca)];
            if self.biblioteca.formulario.is_some() {
                ui.add_space(8.0);
                escolhas.push(formulario(ui, projeto, &mut self.biblioteca));
            }
            ui.add_space(8.0);
            escolhas.push(lista(ui, projeto, &self.biblioteca));
            acao = escolhas.into_iter().flatten().next();
        });

        if let Some(acao) = acao {
            self.aplicar_acao_comando(ui.ctx(), id, acao);
        }
    }

    fn aplicar_acao_comando(&mut self, ctx: &egui::Context, id: u32, acao: Acao) {
        let Some(projeto) = self.dados.projetos.iter_mut().find(|p| p.id == id) else {
            return;
        };
        let b = &mut self.biblioteca;
        let mut gravar = false;
        match acao {
            Acao::Novo => {
                b.formulario = Some(None);
                b.rascunho = Rascunho::default();
                b.erro.clear();
            }
            Acao::Editar(cid) => {
                if let Some(c) = projeto.comandos.iter().find(|c| c.id == cid) {
                    b.formulario = Some(Some(cid));
                    b.rascunho = Rascunho::de(c);
                    b.erro.clear();
                }
            }
            Acao::Cancelar => {
                b.formulario = None;
                b.erro.clear();
            }
            Acao::Salvar => {
                let resultado = match b.formulario {
                    Some(Some(cid)) => comandos::atualizar(projeto, cid, &b.rascunho),
                    _ => comandos::adicionar(projeto, &b.rascunho).map(|_| ()),
                };
                match resultado {
                    Ok(()) => {
                        b.formulario = None;
                        b.erro.clear();
                        gravar = true;
                    }
                    Err(e) => b.erro = e,
                }
            }
            Acao::Copiar(ids) => {
                // Na ordem pedida (a da tela), não na ordem de cadastro.
                let escolhidos: Vec<_> = ids
                    .iter()
                    .filter_map(|id| projeto.comandos.iter().find(|c| c.id == *id))
                    .collect();
                if !escolhidos.is_empty() {
                    ctx.copy_text(comandos::texto_para_copiar(&escolhidos));
                    self.mensagem = if escolhidos.len() == 1 {
                        "Comando copiado para a área de transferência.".into()
                    } else {
                        format!(
                            "{} comandos copiados para a área de transferência.",
                            escolhidos.len()
                        )
                    };
                }
            }
            Acao::Alternar(cid) => {
                if !b.selecionados.remove(&cid) {
                    b.selecionados.insert(cid);
                }
            }
            Acao::Mover(cid, acima) => gravar = comandos::mover(projeto, cid, acima),
            Acao::PedirExclusao(cid) => b.confirmar_exclusao = Some(cid),
            Acao::CancelarExclusao => b.confirmar_exclusao = None,
            Acao::Excluir(cid) => {
                b.confirmar_exclusao = None;
                b.selecionados.remove(&cid);
                if b.formulario == Some(Some(cid)) {
                    b.formulario = None;
                }
                gravar = comandos::remover(projeto, cid);
            }
        }
        if gravar {
            self.alterado = true;
            self.salvar();
        }
    }
}

fn barra_acoes(ui: &mut egui::Ui, projeto: &Projeto, b: &Biblioteca) -> Option<Acao> {
    let mut acao = None;
    ui.horizontal_wrapped(|ui| {
        if b.formulario.is_none() && botao_primario(ui, "+ Novo comando").clicked() {
            acao = Some(Acao::Novo);
        }
        // Na ordem em que aparecem: por categoria.
        let na_tela: Vec<u32> = comandos::por_categoria(&projeto.comandos)
            .into_iter()
            .flat_map(|(_, l)| l.into_iter().map(|c| c.id))
            .collect();
        let selecionados: Vec<u32> = na_tela
            .iter()
            .copied()
            .filter(|id| b.selecionados.contains(id))
            .collect();
        if !selecionados.is_empty()
            && ui
                .button(format!("Copiar selecionados ({})", selecionados.len()))
                .clicked()
        {
            acao = Some(Acao::Copiar(selecionados));
        }
        if na_tela.len() > 1 && ui.button("Copiar todos").clicked() {
            acao = Some(Acao::Copiar(na_tela));
        }
    });
    acao
}

fn formulario(ui: &mut egui::Ui, projeto: &Projeto, b: &mut Biblioteca) -> Option<Acao> {
    let mut acao = None;
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0_f32, DESTAQUE))
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let titulo = if matches!(b.formulario, Some(Some(_))) {
                "EDITAR COMANDO"
            } else {
                "NOVO COMANDO"
            };
            rotulo_secao(ui, titulo);
            ui.add_space(4.0);

            ui.label("Categoria");
            egui::ComboBox::from_id_salt("categoria_comando")
                .selected_text(b.rascunho.categoria.texto())
                .show_ui(ui, |ui| {
                    for cat in CategoriaComando::TODAS {
                        ui.selectable_value(&mut b.rascunho.categoria, cat, cat.texto());
                    }
                });

            ui.label("Título");
            ui.add(
                egui::TextEdit::singleline(&mut b.rascunho.titulo)
                    .desired_width(f32::INFINITY)
                    .hint_text(texto_dica("Ex.: Rodar em modo de desenvolvimento")),
            );

            ui.label("Comando");
            ui.add(
                egui::TextEdit::multiline(&mut b.rascunho.comando)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text(texto_dica("Ex.: cargo run --bin desktop")),
            );

            ui.label("Pasta (relativa ao diretório do projeto)");
            ui.add(
                egui::TextEdit::singleline(&mut b.rascunho.pasta)
                    .desired_width(f32::INFINITY)
                    .hint_text(texto_dica("Ex.: frontend ou src/app — vazio = raiz do projeto")),
            );
            let pasta = comandos::normalizar_pasta(&b.rascunho.pasta);
            if !projeto.diretorio.trim().is_empty() {
                ui.label(
                    egui::RichText::new(format!(
                        "Neste computador: {}",
                        comandos::pasta_exibida(&projeto.diretorio, &pasta)
                    ))
                    .size(12.0)
                    .color(SECUNDARIO),
                );
            }

            ui.label("Observação");
            ui.add(
                egui::TextEdit::multiline(&mut b.rascunho.observacao)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text(texto_dica("Opcional: pré-requisitos, variáveis de ambiente...")),
            );

            ui.label(
                egui::RichText::new(
                    "Não registre senhas, tokens ou chaves: comandos com credenciais são recusados.",
                )
                .size(12.0)
                .color(SECUNDARIO),
            );
            if !b.erro.is_empty() {
                ui.colored_label(ERRO, &b.erro);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if botao_primario(ui, "Salvar comando").clicked() {
                    acao = Some(Acao::Salvar);
                }
                if ui.button("Cancelar").clicked() {
                    acao = Some(Acao::Cancelar);
                }
            });
        });
    acao
}

fn lista(ui: &mut egui::Ui, projeto: &Projeto, b: &Biblioteca) -> Option<Acao> {
    if projeto.comandos.is_empty() {
        ui.weak("Nenhum comando cadastrado.");
        return None;
    }
    let mut acao = None;
    for (categoria, comandos_cat) in comandos::por_categoria(&projeto.comandos) {
        ui.add_space(6.0);
        rotulo_secao(
            ui,
            &format!(
                "{} ({})",
                categoria.texto().to_uppercase(),
                comandos_cat.len()
            ),
        );
        let total = comandos_cat.len();
        for (i, c) in comandos_cat.into_iter().enumerate() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let mut marcado = b.selecionados.contains(&c.id);
                if ui
                    .checkbox(&mut marcado, "")
                    .on_hover_text("Selecionar para copiar junto")
                    .changed()
                {
                    acao = Some(Acao::Alternar(c.id));
                }
                ui.label(egui::RichText::new(&c.titulo).strong().color(TEXTO));
                if !c.pasta.is_empty() {
                    ui.label(
                        egui::RichText::new(format!("pasta: {}", c.pasta))
                            .size(12.0)
                            .color(SECUNDARIO),
                    );
                }
            });
            bloco_codigo(ui, &c.comando);
            if !c.observacao.is_empty() {
                ui.label(
                    egui::RichText::new(&c.observacao)
                        .size(12.0)
                        .color(SECUNDARIO),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copiar").clicked() {
                    acao = Some(Acao::Copiar(vec![c.id]));
                }
                if ui.button("Editar").clicked() {
                    acao = Some(Acao::Editar(c.id));
                }
                if ui
                    .add_enabled(i > 0, egui::Button::new("Subir"))
                    .on_hover_text("Subir na categoria")
                    .clicked()
                {
                    acao = Some(Acao::Mover(c.id, true));
                }
                if ui
                    .add_enabled(i + 1 < total, egui::Button::new("Descer"))
                    .on_hover_text("Descer na categoria")
                    .clicked()
                {
                    acao = Some(Acao::Mover(c.id, false));
                }
                if ui.button("Excluir").clicked() {
                    acao = Some(Acao::PedirExclusao(c.id));
                }
            });
            if b.confirmar_exclusao == Some(c.id) {
                ui.colored_label(ERRO, format!("Excluir o comando \"{}\"?", c.titulo));
                ui.horizontal(|ui| {
                    if ui.button("Confirmar exclusão").clicked() {
                        acao = Some(Acao::Excluir(c.id));
                    }
                    if ui.button("Cancelar").clicked() {
                        acao = Some(Acao::CancelarExclusao);
                    }
                });
            }
        }
    }
    acao
}
