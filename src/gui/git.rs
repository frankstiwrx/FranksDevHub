use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;

use super::{DevHub, componentes::*, tema::*};
use crate::git::{self, Consulta, InfoRepositorio};
use crate::sessoes::{agora, formatar_data, formatar_hora};
#[cfg(feature = "completa")]
use crate::sistema;

const LIMITE_ALTERACOES: usize = 40;

/// Estado da tela de Git. As consultas rodam em segundo plano para não
/// travar a interface.
pub(super) struct PainelGit {
    projeto: Option<u32>,
    cache: HashMap<u32, Consulta>,
    carregando: HashSet<u32>,
    enviar: Sender<(u32, Consulta)>,
    receber: Receiver<(u32, Consulta)>,
    iniciado: bool,
}

impl Default for PainelGit {
    fn default() -> Self {
        let (enviar, receber) = channel();
        Self {
            projeto: None,
            cache: HashMap::new(),
            carregando: HashSet::new(),
            enviar,
            receber,
            iniciado: false,
        }
    }
}

impl PainelGit {
    /// Informações já carregadas de um projeto, se houver.
    pub(super) fn info(&self, projeto_id: u32) -> Option<&InfoRepositorio> {
        self.cache.get(&projeto_id).and_then(|c| c.as_ref().ok())
    }
}

/// Uma linha curta para o dashboard.
pub(super) fn resumo(info: &InfoRepositorio) -> String {
    let mut partes = vec![format!("Branch {}", info.ramo.nome)];
    partes.push(match info.alteracoes.len() {
        0 => "sem alterações pendentes".to_string(),
        1 => "1 alteração pendente".to_string(),
        n => format!("{} alterações pendentes", n),
    });
    if let Some(c) = info.commits.first() {
        partes.push(format!("último commit em {}", formatar_data(c.data)));
    }
    partes.join(" · ")
}

fn sincronizacao(info: &InfoRepositorio) -> String {
    let ramo = &info.ramo;
    match &ramo.upstream {
        None => "Sem branch remota configurada".into(),
        Some(up) => match (ramo.a_frente, ramo.atras) {
            (0, 0) => format!("Em dia com {} (desde a última atualização remota)", up),
            (f, 0) => format!("{} commit(s) à frente de {}", f, up),
            (0, a) => format!("{} commit(s) atrás de {}", a, up),
            (f, a) => format!("{} à frente e {} atrás de {}", f, a, up),
        },
    }
}

fn linha_info(ui: &mut egui::Ui, rotulo: &str, valor: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(rotulo).color(SECUNDARIO));
        ui.label(valor);
    });
}

impl DevHub {
    fn atualizar_git(&mut self, ctx: &egui::Context, projeto_id: u32) {
        let painel = &mut self.git;
        if painel.carregando.contains(&projeto_id) {
            return;
        }
        let Some(projeto) = self.dados.projetos.iter().find(|p| p.id == projeto_id) else {
            return;
        };
        let diretorio = projeto.diretorio.clone();
        painel.carregando.insert(projeto_id);
        let enviar = painel.enviar.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let resultado = git::consultar(&diretorio, agora());
            let _ = enviar.send((projeto_id, resultado));
            ctx.request_repaint();
        });
    }

    fn atualizar_git_todos(&mut self, ctx: &egui::Context) {
        let ids: Vec<u32> = self
            .dados
            .projetos
            .iter()
            .filter(|p| !p.diretorio.trim().is_empty())
            .map(|p| p.id)
            .collect();
        for id in ids {
            self.atualizar_git(ctx, id);
        }
    }

    /// Recebe os resultados das consultas e faz a leitura inicial.
    pub(super) fn manter_git(&mut self, ctx: &egui::Context) {
        while let Ok((id, resultado)) = self.git.receber.try_recv() {
            self.git.carregando.remove(&id);
            self.git.cache.insert(id, resultado);
        }
        if !self.git.iniciado {
            self.git.iniciado = true;
            self.atualizar_git_todos(ctx);
        }
        let existentes: HashSet<u32> = self.dados.projetos.iter().map(|p| p.id).collect();
        self.git.cache.retain(|id, _| existentes.contains(id));
    }

    pub(super) fn repositorios(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Git e GitHub",
            "Situação dos repositórios locais dos seus projetos (somente leitura).",
        );

        if self.dados.projetos.is_empty() {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Nenhum projeto cadastrado.");
            });
            return;
        }

        if !self
            .git
            .projeto
            .is_some_and(|id| self.dados.projetos.iter().any(|p| p.id == id))
        {
            self.git.projeto = self.dados.projetos.first().map(|p| p.id);
        }
        let Some(projeto_id) = self.git.projeto else {
            return;
        };
        let Some(projeto) = self.dados.projetos.iter().find(|p| p.id == projeto_id) else {
            return;
        };
        let nome = projeto.nome.clone();
        let diretorio = projeto.diretorio.trim().to_owned();
        #[cfg(feature = "completa")]
        let repositorio = projeto.repositorio.trim().to_owned();

        let mut atualizar = false;
        let mut atualizar_todos = false;
        #[cfg(feature = "completa")]
        let mut abrir = None;
        let carregando = self.git.carregando.contains(&projeto_id);

        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("git_projeto")
                .selected_text(&nome)
                .width(220.0)
                .show_ui(ui, |ui| {
                    for p in &self.dados.projetos {
                        ui.selectable_value(&mut self.git.projeto, Some(p.id), &p.nome);
                    }
                });
            atualizar = ui
                .add_enabled(!carregando, egui::Button::new("Atualizar"))
                .clicked();
            atualizar_todos = ui.button("Atualizar todos").clicked();
            if carregando {
                ui.spinner();
                ui.weak("Consultando...");
            }
        });

        #[cfg(feature = "completa")]
        self.barra_ferramentas(ui, projeto_id);
        ui.add_space(8.0);

        match self.git.cache.get(&projeto_id) {
            None if diretorio.is_empty() => {
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label("Diretório local não informado.");
                    ui.weak(
                        "Informe o diretório do projeto na tela de projetos e clique em Atualizar.",
                    );
                });
            }
            None => {
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label("Informações ainda não carregadas.");
                    ui.weak("Clique em Atualizar para consultar o repositório.");
                });
            }
            Some(Err(erro)) => {
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.colored_label(ERRO, erro);
                    if !diretorio.is_empty() && !erro.contains(&diretorio) {
                        ui.weak(format!("Diretório: {}", diretorio));
                    }
                });
            }
            Some(Ok(info)) => {
                #[cfg(feature = "completa")]
                let url = info
                    .url_navegador()
                    .or_else(|| git::url_navegador(&repositorio));
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        rotulo_secao(ui, "REPOSITÓRIO");
                        #[cfg(feature = "completa")]
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            #[cfg(feature = "completa")]
                            if let Some(url) = &url
                                && ui.button("Abrir no navegador").clicked()
                            {
                                abrir = Some(url.clone());
                            }
                        });
                    });
                    ui.label(
                        egui::RichText::new(&info.ramo.nome)
                            .size(22.0)
                            .strong()
                            .color(DESTAQUE),
                    );
                    ui.weak(sincronizacao(info));
                    ui.add_space(4.0);
                    linha_info(ui, "Diretório:", &diretorio);
                    linha_info(
                        ui,
                        "Remoto:",
                        info.remoto
                            .as_deref()
                            .unwrap_or("Nenhum remoto configurado"),
                    );
                    match info.commits.first() {
                        Some(c) => linha_info(
                            ui,
                            "Último commit:",
                            &format!(
                                "{} às {} · {}",
                                formatar_data(c.data),
                                formatar_hora(c.data),
                                c.mensagem
                            ),
                        ),
                        None => linha_info(ui, "Último commit:", "Nenhum commit ainda"),
                    }
                    ui.weak(format!(
                        "Atualizado às {}",
                        formatar_hora(info.atualizado_em)
                    ));
                });

                ui.add_space(8.0);
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    rotulo_secao(
                        ui,
                        &format!("ALTERAÇÕES PENDENTES ({})", info.alteracoes.len()),
                    );
                    if info.alteracoes.is_empty() {
                        ui.colored_label(SUCESSO, "Nenhuma alteração pendente.");
                    }
                    egui::Grid::new("git_alteracoes")
                        .num_columns(2)
                        .spacing([16.0, 4.0])
                        .show(ui, |ui| {
                            for a in info.alteracoes.iter().take(LIMITE_ALTERACOES) {
                                let cor = match a.descricao() {
                                    "Novo" | "Adicionado" => SUCESSO,
                                    "Removido" | "Conflito" => ERRO,
                                    _ => DESTAQUE,
                                };
                                ui.label(egui::RichText::new(a.descricao()).size(12.0).color(cor));
                                ui.label(egui::RichText::new(&a.caminho).monospace());
                                ui.end_row();
                            }
                        });
                    if info.alteracoes.len() > LIMITE_ALTERACOES {
                        ui.weak(format!(
                            "e mais {} arquivo(s)",
                            info.alteracoes.len() - LIMITE_ALTERACOES
                        ));
                    }
                });

                ui.add_space(8.0);
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    rotulo_secao(ui, "COMMITS RECENTES");
                    if info.commits.is_empty() {
                        ui.weak("Nenhum commit encontrado.");
                    }
                    egui::Grid::new("git_commits")
                        .num_columns(3)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            for c in &info.commits {
                                ui.label(egui::RichText::new(&c.hash).monospace().color(DESTAQUE));
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} {}",
                                        formatar_data(c.data),
                                        formatar_hora(c.data)
                                    ))
                                    .color(SECUNDARIO),
                                );
                                ui.label(format!("{}  ·  {}", c.mensagem, c.autor));
                                ui.end_row();
                            }
                        });
                });
            }
        }

        let ctx = ui.ctx().clone();
        if atualizar {
            self.atualizar_git(&ctx, projeto_id);
        }
        if atualizar_todos {
            self.atualizar_git_todos(&ctx);
        }
        #[cfg(feature = "completa")]
        if let Some(url) = abrir {
            self.mensagem = match sistema::abrir_url(&url) {
                Ok(()) => format!("Abrindo {}", url),
                Err(erro) => erro,
            };
        }
    }
}
