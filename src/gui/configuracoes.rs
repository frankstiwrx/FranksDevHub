//! Tela de configurações. A seção de ferramentas externas existe somente na
//! edição completa (feature `completa`).

#[cfg(feature = "completa")]
use std::path::Path;

use eframe::egui;

#[cfg(feature = "completa")]
use super::tema::*;
use super::{DevHub, componentes::*};
#[cfg(feature = "completa")]
use crate::configuracoes::{self, CaminhosFerramentas};
#[cfg(feature = "completa")]
use crate::ferramentas::Ferramenta;

#[cfg(feature = "completa")]
#[derive(Default)]
pub(super) struct TelaConfiguracoes {
    rascunho: Option<CaminhosFerramentas>,
    erro: Option<String>,
}

#[cfg(feature = "completa")]
fn status(ui: &mut egui::Ui, caminho: Option<String>) {
    match caminho {
        Some(c) => ui.label(
            egui::RichText::new(format!("Encontrado: {}", c))
                .size(12.0)
                .color(SUCESSO),
        ),
        None => ui.label(egui::RichText::new("Não encontrado").size(12.0).color(ERRO)),
    };
}

#[cfg(feature = "completa")]
fn validar(nome: &str, caminho: &str) -> Result<(), String> {
    let caminho = caminho.trim().trim_matches('"');
    if caminho.is_empty() || Path::new(caminho).is_file() {
        Ok(())
    } else {
        Err(format!(
            "O caminho informado para {} não existe: {}",
            nome, caminho
        ))
    }
}

impl DevHub {
    pub(super) fn configuracoes(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(ui, "Configurações", "Preferências do FranksDevHub.");

        #[cfg(feature = "completa")]
        self.cartao_ferramentas(ui);

        #[cfg(not(feature = "completa"))]
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "EDIÇÃO CORE");
            ui.label(
                "Esta edição funciona somente com arquivos locais: não abre programas \
                 externos, navegadores nem terminais, e não usa a rede.",
            );
            ui.weak(
                "Os atalhos para VS Code, terminais, Claude Code e navegador fazem parte \
                 da edição completa.",
            );
        });

        ui.add_space(12.0);
        self.secao_dados(ui);
    }

    #[cfg(feature = "completa")]
    fn cartao_ferramentas(&mut self, ui: &mut egui::Ui) {
        let mut rascunho = self
            .tela_config
            .rascunho
            .take()
            .unwrap_or_else(|| self.configuracoes.ferramentas.clone());
        let alterado = rascunho != self.configuracoes.ferramentas;

        let mut salvar = false;
        let mut detectar = false;
        let mut descartar = false;

        let encontrados: Vec<(Ferramenta, Option<String>)> = Ferramenta::TODAS
            .iter()
            .map(|f| (*f, self.caminho_ferramenta(*f)))
            .collect();
        let encontrado = |f: Ferramenta| {
            encontrados
                .iter()
                .find(|(x, _)| *x == f)
                .and_then(|(_, c)| c.clone())
        };

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "FERRAMENTAS DE DESENVOLVIMENTO");
            ui.weak(
                "Deixe o caminho em branco para detectar automaticamente. \
                 Informe o executável apenas se a ferramenta não for encontrada.",
            );
            ui.add_space(8.0);

            for (nome, campo, ferramenta, dica) in [
                (
                    "VS Code",
                    &mut rascunho.vscode,
                    Ferramenta::VsCode,
                    "Ex.: C:\\...\\Microsoft VS Code\\Code.exe",
                ),
                (
                    "PowerShell",
                    &mut rascunho.powershell,
                    Ferramenta::PowerShell,
                    "Ex.: C:\\Program Files\\PowerShell\\7\\pwsh.exe",
                ),
                (
                    "Claude Code",
                    &mut rascunho.claude,
                    Ferramenta::ClaudeCode,
                    "Ex.: C:\\Users\\voce\\.local\\bin\\claude.exe",
                ),
            ] {
                ui.label(egui::RichText::new(nome).strong().color(TEXTO));
                status(ui, encontrado(ferramenta));
                ui.add(
                    egui::TextEdit::singleline(campo)
                        .hint_text(texto_dica(dica))
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
            }

            ui.separator();
            for (nome, ferramenta) in [
                ("Explorador de arquivos", Ferramenta::Explorer),
                ("Prompt de comando", Ferramenta::Cmd),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(nome).strong().color(TEXTO));
                    status(ui, encontrado(ferramenta));
                });
            }

            if let Some(erro) = &self.tela_config.erro {
                ui.colored_label(ERRO, erro);
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                salvar = ui
                    .add_enabled(
                        alterado,
                        egui::Button::new(egui::RichText::new("Salvar").strong().color(FUNDO))
                            .fill(DESTAQUE)
                            .corner_radius(8),
                    )
                    .clicked();
                descartar = ui
                    .add_enabled(alterado, egui::Button::new("Descartar alterações"))
                    .clicked();
                detectar = ui.button("Detectar novamente").clicked();
            });

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Segurança: o FranksDevHub nunca executa comandos vindos de anotações ou \
                     de arquivos dos projetos. Os terminais abrem vazios no diretório do projeto.",
                )
                .size(12.0)
                .color(SECUNDARIO),
            );
        });

        ui.add_space(12.0);

        if descartar {
            self.tela_config.erro = None;
            return;
        }

        if salvar {
            let validacao = validar("o VS Code", &rascunho.vscode)
                .and_then(|_| validar("o PowerShell", &rascunho.powershell))
                .and_then(|_| validar("o Claude Code", &rascunho.claude));
            match validacao {
                Err(erro) => self.tela_config.erro = Some(erro),
                Ok(()) => {
                    let mut novas = self.configuracoes.clone();
                    novas.ferramentas = rascunho.clone();
                    match configuracoes::salvar(&novas) {
                        Ok(()) => {
                            self.configuracoes = novas;
                            self.tela_config.erro = None;
                            self.detectar_ferramentas();
                            self.mensagem = "Configurações salvas.".into();
                            return;
                        }
                        Err(erro) => {
                            self.tela_config.erro =
                                Some(format!("Erro ao salvar as configurações: {}", erro));
                        }
                    }
                }
            }
        }

        if detectar {
            self.detectar_ferramentas();
            self.mensagem = "Ferramentas detectadas novamente.".into();
        }

        self.tela_config.rascunho = Some(rascunho);
    }
}
