//! Tela "Git local": leitura dos repositórios pelo leitor próprio
//! (`git_local`), sem rede e sem programas externos.
//!
//! As consultas rodam em segundo plano e ficam em cache. Elas só são refeitas
//! quando o usuário pede (Atualizar), quando o diretório muda e uma vez ao
//! abrir o aplicativo — nunca a cada quadro desenhado.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;

use super::{DevHub, componentes::*, tema::*};
use crate::git_local::{self, Alteracao, ErroGit, InfoLocal};
use crate::sessoes::{agora, formatar_data, formatar_hora};
#[cfg(feature = "completa")]
use crate::sistema;

const LIMITE_LISTA_ARQUIVOS: usize = 40;

type Consulta = Result<InfoLocal, ErroGit>;

pub(super) struct PainelGit {
    projeto: Option<u32>,
    cache: HashMap<u32, Consulta>,
    carregando: HashSet<u32>,
    enviar: Sender<(u32, Consulta)>,
    receber: Receiver<(u32, Consulta)>,
    iniciado: bool,
    /// Diretório em edição (projeto, texto).
    diretorio: Option<(u32, String)>,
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
            diretorio: None,
        }
    }
}

impl PainelGit {
    /// Informações já carregadas de um projeto, se houver.
    pub(super) fn info(&self, projeto_id: u32) -> Option<&InfoLocal> {
        self.cache.get(&projeto_id).and_then(|c| c.as_ref().ok())
    }
}

/// Uma linha curta para o dashboard.
pub(super) fn resumo(info: &InfoLocal) -> String {
    let mut partes = vec![format!("Branch {}", info.cabeca.texto())];
    match &info.alteracoes {
        Ok(a) if a.limpo() => partes.push("sem alterações pendentes".into()),
        Ok(a) => partes.push(format!("{} alteração(ões) pendente(s)", a.total())),
        Err(_) => partes.push("alterações indisponíveis".into()),
    }
    if let Some(c) = info.ultimo_commit() {
        partes.push(format!("último commit em {}", formatar_data(c.data)));
    }
    partes.join(" · ")
}

fn estado(info: &InfoLocal) -> (String, egui::Color32) {
    if let Some(op) = &info.operacao {
        return (op.clone(), DESTAQUE);
    }
    match &info.alteracoes {
        Ok(a) if !a.conflitos.is_empty() => ("Com conflitos".into(), ERRO),
        Ok(a) if a.limpo() => ("Limpo".into(), SUCESSO),
        Ok(_) => ("Com alterações pendentes".into(), DESTAQUE),
        Err(_) => ("Alterações indisponíveis".into(), SECUNDARIO),
    }
}

fn linha_info(ui: &mut egui::Ui, rotulo: &str, valor: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(rotulo).color(SECUNDARIO));
        ui.label(valor);
    });
}

fn lista_arquivos(ui: &mut egui::Ui, titulo: &str, itens: &[(String, &str, egui::Color32)]) {
    if itens.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(format!("{} ({})", titulo, itens.len()))
            .strong()
            .color(TEXTO),
    );
    egui::Grid::new(titulo)
        .num_columns(2)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            for (caminho, tipo, cor) in itens.iter().take(LIMITE_LISTA_ARQUIVOS) {
                ui.label(egui::RichText::new(*tipo).size(12.0).color(*cor));
                ui.label(egui::RichText::new(caminho).monospace());
                ui.end_row();
            }
        });
    if itens.len() > LIMITE_LISTA_ARQUIVOS {
        ui.weak(format!(
            "e mais {} arquivo(s)",
            itens.len() - LIMITE_LISTA_ARQUIVOS
        ));
    }
}

fn cor_alteracao(a: &Alteracao) -> egui::Color32 {
    use git_local::TipoAlteracao::*;
    match a.tipo {
        Adicionado => SUCESSO,
        Removido => ERRO,
        Modificado => DESTAQUE,
    }
}

/// Barras de commits por dia (mais antigo à esquerda, hoje à direita).
fn grafico_dias(ui: &mut egui::Ui, por_dia: &[usize]) {
    let maior = por_dia.iter().copied().max().unwrap_or(0).max(1) as f32;
    let largura = ui.available_width().max(100.0);
    let altura = 70.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(largura, altura), egui::Sense::hover());
    let n = por_dia.len().max(1) as f32;
    let passo = rect.width() / n;
    for (i, total) in por_dia.iter().rev().enumerate() {
        let h = (*total as f32 / maior) * (altura - 6.0);
        let x = rect.left() + i as f32 * passo;
        let barra = egui::Rect::from_min_max(
            egui::pos2(x + 1.0, rect.bottom() - h.max(2.0)),
            egui::pos2(x + passo - 1.0, rect.bottom()),
        );
        let cor = if *total > 0 { DESTAQUE } else { BORDA };
        ui.painter().rect_filled(barra, 2, cor);
    }
    ui.horizontal(|ui| {
        ui.weak(format!("há {} dias", por_dia.len().saturating_sub(1)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak("hoje");
        });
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
            let resultado = git_local::consultar(&diretorio, agora());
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

    /// Recebe os resultados das consultas e faz a leitura inicial (uma vez).
    pub(super) fn manter_git(&mut self, ctx: &egui::Context) {
        while let Ok((id, resultado)) = self.git.receber.try_recv() {
            self.git.carregando.remove(&id);
            self.git.cache.insert(id, resultado);
        }
        if !self.git.iniciado {
            self.git.iniciado = true;
            self.atualizar_git_todos(ctx);
        }
        if self.git.cache.len() > self.dados.projetos.len() {
            let existentes: HashSet<u32> = self.dados.projetos.iter().map(|p| p.id).collect();
            self.git.cache.retain(|id, _| existentes.contains(id));
        }
    }

    pub(super) fn repositorios(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Git local",
            "Leitura dos repositórios no seu computador, sem rede e sem programas externos.",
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
        let diretorio_atual = projeto.diretorio.trim().to_owned();
        if self
            .git
            .diretorio
            .as_ref()
            .is_none_or(|(id, _)| *id != projeto_id)
        {
            self.git.diretorio = Some((projeto_id, diretorio_atual.clone()));
        }

        let ctx = ui.ctx().clone();
        let mut atualizar = false;
        let mut atualizar_todos = false;
        let mut salvar_diretorio = false;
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
                ui.weak("Lendo o repositório...");
            }
        });

        ui.add_space(8.0);
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "DIRETÓRIO DO REPOSITÓRIO");
            ui.horizontal(|ui| {
                if let Some((_, texto)) = self.git.diretorio.as_mut() {
                    ui.add(
                        egui::TextEdit::singleline(texto)
                            .hint_text(texto_dica("Ex.: C:\\Projetos\\meu-projeto"))
                            .desired_width(ui.available_width() - 120.0),
                    );
                    let mudou = texto.trim() != diretorio_atual;
                    salvar_diretorio = ui.add_enabled(mudou, egui::Button::new("Salvar")).clicked();
                }
            });
        });

        #[cfg(feature = "completa")]
        self.barra_ferramentas(ui, projeto_id);
        ui.add_space(8.0);

        #[cfg(feature = "completa")]
        let mut abrir: Option<String> = None;

        match self.git.cache.get(&projeto_id) {
            None if diretorio_atual.is_empty() => {
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label("Diretório do repositório não informado.");
                    ui.weak("Informe a pasta do projeto acima e clique em Salvar.");
                });
            }
            None => {
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label("Informações ainda não carregadas.");
                    ui.weak("Clique em Atualizar para ler o repositório.");
                });
            }
            Some(Err(erro)) => {
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.colored_label(ERRO, erro.to_string());
                });
            }
            Some(Ok(info)) => {
                let (texto_estado, cor_estado) = estado(info);
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        rotulo_secao(ui, "REPOSITÓRIO");
                        ui.label(
                            egui::RichText::new(&texto_estado)
                                .size(12.0)
                                .strong()
                                .color(cor_estado),
                        );
                    });
                    ui.label(
                        egui::RichText::new(info.cabeca.texto())
                            .size(22.0)
                            .strong()
                            .color(DESTAQUE),
                    );
                    match info.ultimo_commit() {
                        Some(c) => {
                            linha_info(
                                ui,
                                "Último commit:",
                                &format!("{}  {}", c.oid.curto(), c.mensagem),
                            );
                            linha_info(
                                ui,
                                "Autor:",
                                &format!(
                                    "{} · {} às {}",
                                    c.autor,
                                    formatar_data(c.data),
                                    formatar_hora(c.data)
                                ),
                            );
                        }
                        None => linha_info(ui, "Último commit:", "Nenhum commit ainda"),
                    }
                    if let Some(t) = info.ultima_atividade {
                        linha_info(
                            ui,
                            "Última atividade:",
                            &format!("{} às {}", formatar_data(t), formatar_hora(t)),
                        );
                    }
                    if let Some(remoto) = &info.remoto {
                        linha_info(ui, "Remoto (somente texto):", remoto);
                        #[cfg(feature = "completa")]
                        if let Some(url) = crate::git::url_navegador(remoto)
                            && ui.button("Abrir no navegador").clicked()
                        {
                            abrir = Some(url);
                        }
                    }
                    ui.weak(format!(
                        "Lido às {}. Use Atualizar para ler de novo.",
                        formatar_hora(info.atualizado_em)
                    ));
                });

                ui.add_space(8.0);
                let h = &info.historico;
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    rotulo_secao(ui, "COMMITS");
                    if h.contagens_completas {
                        let largura = ((ui.available_width() - 36.0) / 4.0 - 36.0).max(90.0);
                        let total = match h.total {
                            Some(t) => t.to_string(),
                            None => format!("+{}", git_local::LIMITE_HISTORICO),
                        };
                        ui.horizontal_wrapped(|ui| {
                            indicador(ui, "Hoje", h.hoje, largura);
                            indicador(ui, "Últimos 7 dias", h.semana, largura);
                            indicador(ui, "Últimos 30 dias", h.mes, largura);
                            indicador_texto(ui, "Total", &total, largura);
                        });
                        ui.add_space(4.0);
                        grafico_dias(ui, &h.por_dia);
                    } else {
                        ui.colored_label(
                            DESTAQUE,
                            format!(
                                "O repositório tem mais de {} commits recentes; as contagens \
                                 por período não são exibidas para não mostrar números \
                                 incorretos.",
                                git_local::LIMITE_HISTORICO
                            ),
                        );
                    }
                    if h.raso {
                        ui.colored_label(
                            DESTAQUE,
                            "Clone raso: o histórico local está incompleto e as contagens \
                             refletem apenas os commits baixados.",
                        );
                    }
                });

                ui.add_space(8.0);
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    rotulo_secao(ui, "ALTERAÇÕES PENDENTES");
                    match &info.alteracoes {
                        Err(erro) => {
                            ui.colored_label(ERRO, erro.to_string());
                        }
                        Ok(a) if a.limpo() => {
                            ui.colored_label(SUCESSO, "Nenhuma alteração pendente.");
                        }
                        Ok(a) => {
                            let conv =
                                |v: &[Alteracao]| -> Vec<(String, &'static str, egui::Color32)> {
                                    v.iter()
                                        .map(|x| {
                                            (x.caminho.clone(), x.tipo.texto(), cor_alteracao(x))
                                        })
                                        .collect()
                                };
                            let conflitos: Vec<_> = a
                                .conflitos
                                .iter()
                                .map(|c| (c.clone(), "Conflito", ERRO))
                                .collect();
                            let novos: Vec<_> = a
                                .novos
                                .iter()
                                .map(|c| (c.clone(), "Novo", SUCESSO))
                                .collect();
                            lista_arquivos(ui, "Conflitos", &conflitos);
                            lista_arquivos(ui, "Preparadas para commit", &conv(&a.preparadas));
                            lista_arquivos(ui, "Não preparadas", &conv(&a.nao_preparadas));
                            lista_arquivos(ui, "Arquivos novos", &novos);
                            if a.limite_atingido {
                                ui.colored_label(
                                    DESTAQUE,
                                    "A busca por arquivos novos parou no limite de arquivos \
                                     visitados; a lista de novos pode estar incompleta.",
                                );
                            }
                        }
                    }
                });

                ui.add_space(8.0);
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());
                    rotulo_secao(ui, "HISTÓRICO RECENTE");
                    if h.recentes.is_empty() {
                        ui.weak("Nenhum commit encontrado.");
                    }
                    egui::Grid::new("git_commits")
                        .num_columns(3)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            for c in &h.recentes {
                                ui.label(
                                    egui::RichText::new(c.oid.curto())
                                        .monospace()
                                        .color(DESTAQUE),
                                );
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

        if salvar_diretorio
            && let Some((_, texto)) = self.git.diretorio.clone()
            && let Some(p) = self.dados.projetos.iter_mut().find(|p| p.id == projeto_id)
        {
            p.diretorio = texto.trim().to_owned();
            self.git.cache.remove(&projeto_id);
            self.salvar();
            atualizar = !texto.trim().is_empty();
        }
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
