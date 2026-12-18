//! Tela "Retomar projeto": onde paramos, próximo passo, tarefas, sessões,
//! anotações fixadas, comandos e últimos commits de um projeto, num só lugar.
//! Só lê os dados; a única gravação possível é adotar a sugestão de próximo
//! passo, por clique explícito.

use eframe::egui;

use super::comandos::bloco_codigo;
use super::{DevHub, Pagina, componentes::*, tema::*};
use crate::modelo::StatusTarefa;
use crate::retomada::{self, CommitResumo, Nota, Origem};
use crate::sessoes::{agora, formatar_data, formatar_duracao};

const LIMITE_COMMITS: usize = 5;
/// Largura a partir da qual os cartões ficam em duas colunas.
const LARGURA_DUAS_COLUNAS: f32 = 760.0;

enum Acao {
    Selecionar(u32),
    Ir(Pagina),
    UsarSugestao(String),
    AtualizarGit,
    Copiar(Vec<u32>),
}

fn cor_status(s: &StatusTarefa) -> egui::Color32 {
    match s {
        StatusTarefa::EmAndamento => SUCESSO,
        StatusTarefa::Bloqueada => ERRO,
        StatusTarefa::Pendente => SECUNDARIO,
        StatusTarefa::Concluida => SUCESSO,
    }
}

fn texto_secundario(ui: &mut egui::Ui, texto: impl Into<String>) {
    ui.label(
        egui::RichText::new(texto.into())
            .size(12.0)
            .color(SECUNDARIO),
    );
}

fn texto_principal(ui: &mut egui::Ui, texto: &str) {
    ui.add(egui::Label::new(egui::RichText::new(texto).size(16.0).color(TEXTO)).wrap());
}

fn origem_nota(nota: &Nota, agora: i64) -> String {
    match nota.quando {
        None => "Sessão em andamento".into(),
        Some(q) => format!(
            "Sessão de {} ({})",
            formatar_data(q),
            retomada::tempo_relativo(q, agora)
        ),
    }
}

/// Cartão com rótulo e largura total da coluna.
fn bloco(ui: &mut egui::Ui, rotulo: &str, conteudo: impl FnOnce(&mut egui::Ui)) {
    cartao(ui, |ui| {
        ui.set_width(ui.available_width());
        rotulo_secao(ui, rotulo);
        ui.add_space(6.0);
        conteudo(ui);
    });
    ui.add_space(10.0);
}

/// Duas colunas em janelas largas; uma embaixo da outra nas estreitas.
fn colunas(
    ui: &mut egui::Ui,
    esquerda: impl FnOnce(&mut egui::Ui),
    direita: impl FnOnce(&mut egui::Ui),
) {
    if ui.available_width() >= LARGURA_DUAS_COLUNAS {
        ui.columns(2, |c| {
            esquerda(&mut c[0]);
            direita(&mut c[1]);
        });
    } else {
        esquerda(ui);
        direita(ui);
    }
}

impl DevHub {
    /// Projeto mostrado na central: o escolhido, o selecionado em outra tela
    /// ou, na falta deles, o de atividade mais recente.
    fn projeto_retomada(&self, instante: i64) -> Option<u32> {
        let existe = |id: &u32| self.dados.projetos.iter().any(|p| p.id == *id);
        self.retomada
            .filter(existe)
            .or(self.selecionado.filter(existe))
            .or_else(|| {
                self.dados
                    .projetos
                    .iter()
                    .max_by_key(|p| {
                        retomada::montar(
                            &self.dados,
                            p.id,
                            self.commit_resumo(p.id).as_ref(),
                            instante,
                        )
                        .and_then(|r| r.ultima_atividade.map(|a| a.quando))
                        .unwrap_or(i64::MIN)
                    })
                    .map(|p| p.id)
            })
    }

    fn commit_resumo(&self, projeto_id: u32) -> Option<CommitResumo> {
        self.git
            .info(projeto_id)
            .and_then(|i| i.ultimo_commit())
            .map(|c| CommitResumo {
                data: c.data,
                mensagem: c.mensagem.clone(),
            })
    }

    /// Abre a central já no projeto indicado.
    pub(super) fn retomar(&mut self, id: u32) {
        self.retomada = Some(id);
        self.pagina = Pagina::Retomada;
    }

    pub(super) fn tela_retomada(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Retomar projeto",
            "Onde paramos e o que fazer agora, reunidos em um só lugar.",
        );

        if self.dados.projetos.is_empty() {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Nenhum projeto cadastrado.");
                ui.weak("Cadastre um projeto em Projetos para começar.");
            });
            return;
        }

        let instante = agora();
        let Some(id) = self.projeto_retomada(instante) else {
            return;
        };
        self.retomada = Some(id);
        let commit = self.commit_resumo(id);
        let Some(r) = retomada::montar(&self.dados, id, commit.as_ref(), instante) else {
            return;
        };
        let mut acao = None;

        // ----- Seleção do projeto e atalhos -----
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("projeto_retomada")
                .selected_text(egui::RichText::new(&r.projeto.nome).strong())
                .width(240.0)
                .show_ui(ui, |ui| {
                    for p in &self.dados.projetos {
                        if ui.selectable_label(p.id == id, &p.nome).clicked() {
                            acao = Some(Acao::Selecionar(p.id));
                        }
                    }
                });
            texto_secundario(
                ui,
                format!(
                    "{} · Prioridade {} · {}%",
                    r.projeto.status.texto(),
                    r.projeto.prioridade.texto(),
                    r.projeto.progresso
                ),
            );
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (texto, pagina) in [
                ("Editar projeto", Pagina::Projetos),
                ("Tarefas", Pagina::Tarefas),
                ("Sessões", Pagina::Sessoes),
                ("Anotações", Pagina::Anotacoes),
                ("Git local", Pagina::Git),
                ("Exportar contexto", Pagina::Contexto),
            ] {
                if ui.button(texto).clicked() {
                    acao = Some(Acao::Ir(pagina));
                }
            }
        });
        ui.add_space(14.0);

        // ----- Onde paramos e próximo passo -----
        colunas(
            ui,
            |ui| {
                bloco(ui, "ONDE PARAMOS", |ui| match &r.onde_paramos {
                    Some(n) => {
                        texto_principal(ui, &n.texto);
                        ui.add_space(4.0);
                        texto_secundario(ui, origem_nota(n, instante));
                    }
                    None => {
                        ui.weak("Nenhuma sessão registrou onde paramos.");
                        texto_secundario(
                            ui,
                            "Preencha \"Onde paramos\" ao encerrar uma sessão no Diário.",
                        );
                    }
                });
            },
            |ui| {
                bloco(ui, "PRÓXIMO PASSO", |ui| {
                    let passo = r.projeto.proximo_passo.trim();
                    if passo.is_empty() {
                        ui.weak("Nenhum próximo passo definido no projeto.");
                    } else {
                        texto_principal(ui, passo);
                    }
                    if let Some(s) = &r.sugestao_proximo {
                        ui.add_space(8.0);
                        texto_secundario(
                            ui,
                            format!("Anotado na {}:", origem_nota(s, instante).to_lowercase()),
                        );
                        ui.add(egui::Label::new(egui::RichText::new(&s.texto).color(TEXTO)).wrap());
                        if ui
                            .button("Usar como próximo passo")
                            .on_hover_text("Grava este texto no campo Próximo passo do projeto")
                            .clicked()
                        {
                            acao = Some(Acao::UsarSugestao(s.texto.clone()));
                        }
                    }
                });
            },
        );

        // ----- Tarefas e atividade -----
        colunas(
            ui,
            |ui| {
                let rotulo = format!("TAREFAS PRIORITÁRIAS ({} ABERTAS)", r.tarefas_abertas);
                bloco(ui, &rotulo, |ui| {
                    if r.tarefas.is_empty() {
                        ui.weak("Nenhuma tarefa aberta.");
                    }
                    for t in &r.tarefas {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(t.status.texto())
                                    .size(12.0)
                                    .strong()
                                    .color(cor_status(&t.status)),
                            );
                            ui.label(egui::RichText::new(&t.titulo).color(TEXTO));
                        });
                        let mut detalhes = format!("Prioridade {}", t.prioridade.texto());
                        if !t.etapa.trim().is_empty() {
                            detalhes.push_str(&format!(" · {}", t.etapa.trim()));
                        }
                        texto_secundario(ui, detalhes);
                        ui.add_space(4.0);
                    }
                    if r.tarefas_abertas > r.tarefas.len() {
                        texto_secundario(
                            ui,
                            format!(
                                "e mais {} na tela de Tarefas.",
                                r.tarefas_abertas - r.tarefas.len()
                            ),
                        );
                    }
                });
            },
            |ui| {
                bloco(ui, "ÚLTIMA ATIVIDADE", |ui| {
                    match &r.ultima_atividade {
                        Some(a) => {
                            texto_principal(ui, &a.descricao);
                            let quando = if a.origem == Origem::SessaoAtiva && r.em_sessao {
                                "agora".to_owned()
                            } else {
                                format!(
                                    "{} · {}",
                                    retomada::tempo_relativo(a.quando, instante),
                                    formatar_data(a.quando)
                                )
                            };
                            texto_secundario(ui, quando);
                        }
                        None => {
                            ui.weak("Nenhuma sessão, anotação ou commit registrado.");
                        }
                    }
                    let manual = r.projeto.ultima_atividade.trim();
                    if !manual.is_empty() {
                        ui.add_space(6.0);
                        texto_secundario(ui, "Registrada no projeto:");
                        ui.add(egui::Label::new(egui::RichText::new(manual).color(TEXTO)).wrap());
                    }
                });
                bloco(ui, "SESSÕES", |ui| {
                    let e = &r.estatisticas;
                    texto_secundario(
                        ui,
                        format!(
                            "{} sessão(ões) · total {} · últimos 7 dias {}",
                            e.sessoes,
                            formatar_duracao(e.total),
                            formatar_duracao(e.ultimos_7_dias)
                        ),
                    );
                    if r.sessoes.is_empty() {
                        ui.weak("Nenhuma sessão registrada.");
                    }
                    for s in &r.sessoes {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · {}",
                                formatar_data(s.inicio),
                                formatar_duracao(s.duracao)
                            ))
                            .color(TEXTO),
                        );
                        let atividade = s
                            .notas
                            .atividades
                            .lines()
                            .map(str::trim)
                            .find(|l| !l.is_empty());
                        if let Some(texto) = atividade {
                            texto_secundario(ui, texto);
                        }
                    }
                });
            },
        );

        // ----- Commits e anotações fixadas -----
        colunas(
            ui,
            |ui| {
                bloco(ui, "ÚLTIMOS COMMITS", |ui| {
                    if r.projeto.diretorio.trim().is_empty() {
                        ui.weak("Informe o diretório local do projeto para ler o repositório.");
                        return;
                    }
                    let carregando = self.git.carregando(id);
                    match self.git.consulta(id) {
                        Some(Ok(info)) => {
                            texto_secundario(ui, format!("Branch {}", info.cabeca.texto()));
                            if info.historico.recentes.is_empty() {
                                ui.weak("Nenhum commit no repositório.");
                            }
                            for c in info.historico.recentes.iter().take(LIMITE_COMMITS) {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(c.oid.curto())
                                            .monospace()
                                            .color(DESTAQUE),
                                    );
                                    ui.label(egui::RichText::new(&c.mensagem).color(TEXTO));
                                });
                                texto_secundario(
                                    ui,
                                    format!(
                                        "{} · {}",
                                        c.autor,
                                        retomada::tempo_relativo(c.data, instante)
                                    ),
                                );
                            }
                        }
                        Some(Err(e)) => {
                            ui.colored_label(ERRO, e.to_string());
                        }
                        None if carregando => {}
                        None => {
                            ui.weak("Repositório ainda não lido.");
                        }
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!carregando, egui::Button::new("Atualizar"))
                            .clicked()
                        {
                            acao = Some(Acao::AtualizarGit);
                        }
                        if carregando {
                            ui.spinner();
                            texto_secundario(ui, "Lendo o repositório...");
                        }
                    });
                });
            },
            |ui| {
                bloco(ui, "ANOTAÇÕES FIXADAS", |ui| {
                    if r.fixadas.is_empty() {
                        ui.weak("Nenhuma anotação fixada.");
                        texto_secundario(
                            ui,
                            "Fixe no Caderno as anotações que você quer ver aqui.",
                        );
                    }
                    for a in &r.fixadas {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(&a.titulo).strong().color(TEXTO));
                        let previa: Vec<&str> = a
                            .conteudo
                            .lines()
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .take(3)
                            .collect();
                        if !previa.is_empty() {
                            texto_secundario(ui, previa.join("\n"));
                        }
                    }
                });
            },
        );

        // ----- Como executar -----
        bloco(ui, "COMO EXECUTAR", |ui| {
            if r.execucao.is_empty() {
                ui.weak("Nenhum comando de instalação ou desenvolvimento cadastrado.");
                texto_secundario(ui, "Cadastre-os na Biblioteca de comandos, em Projetos.");
            }
            for c in &r.execucao {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&c.titulo).strong().color(TEXTO));
                    texto_secundario(ui, c.categoria.texto());
                    if !c.pasta.is_empty() {
                        texto_secundario(ui, format!("pasta: {}", c.pasta));
                    }
                });
                bloco_codigo(ui, &c.comando);
                if ui.button("Copiar").clicked() {
                    acao = Some(Acao::Copiar(vec![c.id]));
                }
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if r.execucao.len() > 1 && ui.button("Copiar todos").clicked() {
                    acao = Some(Acao::Copiar(r.execucao.iter().map(|c| c.id).collect()));
                }
                if r.outros_comandos > 0 {
                    texto_secundario(
                        ui,
                        format!(
                            "{} outro(s) comando(s) na biblioteca do projeto.",
                            r.outros_comandos
                        ),
                    );
                }
            });
            texto_secundario(
                ui,
                "Comandos apenas para copiar: o FranksDevHub não os executa.",
            );
        });

        if let Some(acao) = acao {
            self.aplicar_retomada(ui.ctx(), id, acao);
        }
    }

    fn aplicar_retomada(&mut self, ctx: &egui::Context, id: u32, acao: Acao) {
        match acao {
            Acao::Selecionar(novo) => self.retomada = Some(novo),
            Acao::Ir(pagina) => {
                self.selecionado = Some(id);
                self.confirmar_exclusao = false;
                match pagina {
                    Pagina::Tarefas => self.kanban.focar(id),
                    Pagina::Anotacoes => self.caderno.focar(id),
                    Pagina::Contexto => self.exportador.focar(id),
                    Pagina::Git => self.git.focar(id),
                    _ => {}
                }
                self.pagina = pagina;
            }
            Acao::UsarSugestao(texto) => {
                if let Some(p) = self.dados.projetos.iter_mut().find(|p| p.id == id) {
                    p.proximo_passo = texto;
                    self.alterado = true;
                    self.salvar();
                }
            }
            Acao::AtualizarGit => self.atualizar_git(ctx, id),
            Acao::Copiar(ids) => {
                let Some(p) = self.dados.projetos.iter().find(|p| p.id == id) else {
                    return;
                };
                let escolhidos: Vec<_> =
                    p.comandos.iter().filter(|c| ids.contains(&c.id)).collect();
                if !escolhidos.is_empty() {
                    ctx.copy_text(crate::comandos::texto_para_copiar(&escolhidos));
                    self.mensagem = format!("{} comando(s) copiado(s).", escolhidos.len());
                }
            }
        }
    }
}
