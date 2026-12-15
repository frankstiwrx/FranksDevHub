use std::path::PathBuf;

use eframe::egui;

use super::{DevHub, Pagina, componentes::*, tema::*};
use crate::armazenamento;
use crate::backup;
use crate::configuracoes;
#[cfg(feature = "completa")]
use crate::ferramentas::{self, Ferramenta};
use crate::modelo::Dados;
use crate::sessoes::{agora, formatar_data, formatar_hora};
use crate::validacao;

#[derive(Default)]
pub(super) struct Recuperacao {
    confirmar: Option<Confirmacao>,
    erro: Option<String>,
}

enum Confirmacao {
    Restaurar { caminho: PathBuf, resumo: String },
    ComecarVazio,
}

enum Acao {
    PedirRestauracao(PathBuf),
    ConfirmarRestauracao(PathBuf),
    PedirInicioVazio,
    ConfirmarInicioVazio,
    Cancelar,
    PastaPadrao,
    #[cfg(feature = "completa")]
    AbrirPasta,
}

fn tamanho(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

impl DevHub {
    /// Libera o uso normal do aplicativo com os dados informados.
    fn sair_da_recuperacao(&mut self, mut dados: Dados, mensagem: String) {
        // Uma sessão salva como "em execução" não pode contar o tempo parado.
        if let Some(ativa) = dados.sessao_ativa.as_mut() {
            ativa.recuperar();
        }
        self.dados = dados;
        self.bloqueio = None;
        self.recuperacao = Recuperacao::default();
        self.pagina = Pagina::Dashboard;
        self.mensagem = mensagem;
    }

    /// Preserva o arquivo atual (se existir) antes de gravar os novos dados.
    fn gravar_com_preservacao(&mut self, novos: &Dados) -> Result<Option<PathBuf>, String> {
        let caminho = armazenamento::caminho_dados();
        let caminho = std::path::absolute(&caminho).unwrap_or(caminho);
        let preservado = if caminho.exists() {
            Some(backup::preservar_arquivo_invalido(&caminho, agora())?)
        } else {
            None
        };
        armazenamento::salvar_em(&caminho, novos).map_err(|e| e.to_string())?;
        Ok(preservado)
    }

    pub(super) fn tela_recuperacao(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Recuperação de dados",
            "Os dados não puderam ser abertos. Nada foi alterado ou apagado.",
        );

        let erro = self.bloqueio.clone().unwrap_or_default();
        let pasta = armazenamento::pasta_dados();
        let caminho = std::path::absolute(armazenamento::caminho_dados())
            .unwrap_or_else(|_| armazenamento::caminho_dados());
        let pasta_ausente = !pasta.is_dir();
        let backups = backup::listar(&pasta);
        let mut acao = None;

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "PROBLEMA ENCONTRADO");
            ui.colored_label(ERRO, &erro);
            ui.add_space(4.0);
            ui.weak(format!("Arquivo: {}", caminho.display()));
            ui.label(
                "Enquanto este problema não for resolvido, o FranksDevHub não grava nada, \
                 para não sobrescrever o arquivo original.",
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                #[cfg(feature = "completa")]
                if !pasta_ausente && ui.button("Abrir pasta de dados").clicked() {
                    acao = Some(Acao::AbrirPasta);
                }
                if pasta_ausente && ui.button("Voltar a usar a pasta do aplicativo").clicked() {
                    acao = Some(Acao::PastaPadrao);
                }
            });
        });

        ui.add_space(12.0);

        if let Some(confirmacao) = &self.recuperacao.confirmar {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                rotulo_secao(ui, "CONFIRMAÇÃO");
                match confirmacao {
                    Confirmacao::Restaurar { caminho, resumo } => {
                        ui.label(format!(
                            "Restaurar o backup {}?",
                            caminho.file_name().unwrap_or_default().to_string_lossy()
                        ));
                        ui.weak(format!("Conteúdo: {}", resumo));
                        ui.weak(
                            "O arquivo atual será renomeado (com a data no nome) e mantido \
                             na mesma pasta.",
                        );
                        ui.horizontal(|ui| {
                            if botao_primario(ui, "Confirmar restauração").clicked() {
                                acao = Some(Acao::ConfirmarRestauracao(caminho.clone()));
                            }
                            if ui.button("Cancelar").clicked() {
                                acao = Some(Acao::Cancelar);
                            }
                        });
                    }
                    Confirmacao::ComecarVazio => {
                        ui.label("Começar com dados vazios?");
                        ui.weak(
                            "O arquivo atual será renomeado (com a data no nome) e mantido \
                             na mesma pasta. Você poderá tentar recuperá-lo depois.",
                        );
                        ui.horizontal(|ui| {
                            if botao_primario(ui, "Confirmar").clicked() {
                                acao = Some(Acao::ConfirmarInicioVazio);
                            }
                            if ui.button("Cancelar").clicked() {
                                acao = Some(Acao::Cancelar);
                            }
                        });
                    }
                }
            });
            ui.add_space(12.0);
        }

        if let Some(erro) = &self.recuperacao.erro {
            ui.colored_label(ERRO, erro);
            ui.add_space(8.0);
        }

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "BACKUPS DISPONÍVEIS");
            if backups.is_empty() {
                ui.weak("Nenhum backup encontrado na pasta de dados.");
            }
            for b in &backups {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&b.nome).monospace());
                    ui.weak(format!(
                        "{} · {} {} · {}",
                        b.tipo.texto(),
                        formatar_data(b.modificado),
                        formatar_hora(b.modificado),
                        tamanho(b.tamanho)
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Restaurar").clicked() {
                            acao = Some(Acao::PedirRestauracao(b.caminho.clone()));
                        }
                    });
                });
            }
        });

        ui.add_space(12.0);
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "OUTRAS OPÇÕES");
            ui.horizontal(|ui| {
                if ui.button("Começar com dados vazios").clicked() {
                    acao = Some(Acao::PedirInicioVazio);
                }
                ui.weak("O arquivo atual é preservado com outro nome.");
            });
        });

        let Some(acao) = acao else {
            return;
        };
        self.recuperacao.erro = None;
        match acao {
            Acao::Cancelar => self.recuperacao.confirmar = None,
            Acao::PedirInicioVazio => {
                self.recuperacao.confirmar = Some(Confirmacao::ComecarVazio);
            }
            Acao::PedirRestauracao(caminho) => match backup::ler(&caminho) {
                Ok(dados) => {
                    self.recuperacao.confirmar = Some(Confirmacao::Restaurar {
                        caminho,
                        resumo: validacao::resumo(&dados),
                    });
                }
                Err(e) => self.recuperacao.erro = Some(format!("Backup inválido: {}", e)),
            },
            Acao::ConfirmarRestauracao(caminho) => {
                let resultado = backup::ler(&caminho)
                    .and_then(|novos| self.gravar_com_preservacao(&novos).map(|p| (novos, p)));
                match resultado {
                    Ok((novos, preservado)) => {
                        let msg = match preservado {
                            Some(p) => format!(
                                "Backup restaurado. O arquivo anterior foi mantido em {}",
                                p.display()
                            ),
                            None => "Backup restaurado.".into(),
                        };
                        self.sair_da_recuperacao(novos, msg);
                    }
                    Err(e) => self.recuperacao.erro = Some(e),
                }
            }
            Acao::ConfirmarInicioVazio => {
                let novos = Dados::default();
                match self.gravar_com_preservacao(&novos) {
                    Ok(preservado) => {
                        let msg = match preservado {
                            Some(p) => format!(
                                "Iniciado com dados vazios. O arquivo anterior foi mantido em {}",
                                p.display()
                            ),
                            None => "Iniciado com dados vazios.".into(),
                        };
                        self.sair_da_recuperacao(novos, msg);
                    }
                    Err(e) => self.recuperacao.erro = Some(e),
                }
            }
            Acao::PastaPadrao => {
                let mut novas = self.configuracoes.clone();
                novas.pasta_dados.clear();
                if let Err(e) = configuracoes::salvar(&novas) {
                    self.recuperacao.erro = Some(format!("Erro ao salvar as configurações: {}", e));
                    return;
                }
                self.configuracoes = novas;
                armazenamento::definir_pasta_dados(None);
                match armazenamento::carregar() {
                    Ok(dados) => {
                        self.sair_da_recuperacao(dados, "Usando a pasta do aplicativo.".into())
                    }
                    Err(e) => self.bloqueio = Some(e.to_string()),
                }
            }
            #[cfg(feature = "completa")]
            Acao::AbrirPasta => {
                let pasta = std::path::absolute(&pasta).unwrap_or(pasta);
                if let Err(e) = ferramentas::abrir(
                    Ferramenta::Explorer,
                    &pasta.display().to_string(),
                    &self.configuracoes.ferramentas,
                ) {
                    self.recuperacao.erro = Some(e);
                }
            }
        }
    }
}
