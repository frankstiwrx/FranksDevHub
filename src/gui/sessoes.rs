use std::time::Duration;

use eframe::egui;

use super::{DevHub, componentes::*, tema::*};
use crate::armazenamento;
use crate::modelo::{NotasSessao, Projeto, Sessao};
use crate::sessoes::{self, Filtro, Periodo};

/// Intervalo mínimo entre salvamentos automáticos do rascunho de anotações.
const INTERVALO_RASCUNHO: i64 = 3;

#[derive(Default)]
pub(super) struct Diario {
    projeto: Option<u32>,
    finalizacao: Option<Finalizacao>,
    formulario: Option<FormSessao>,
    excluir: Option<u32>,
    descartar: bool,
    filtro: Filtro,
    rascunho_alterado: bool,
    ultimo_salvamento: i64,
    rolar_formulario: bool,
    /// Quantidade de sessões exibidas no histórico.
    limite: usize,
}

/// Sessões exibidas por vez no histórico (desenhar milhares por quadro
/// deixaria a interface lenta).
const PAGINA_HISTORICO: usize = 50;

struct Finalizacao {
    atualizar_atividade: bool,
    atualizar_passo: bool,
}

struct FormSessao {
    id: Option<u32>,
    projeto: Option<u32>,
    data: String,
    hora: String,
    duracao: String,
    notas: NotasSessao,
    erro: Option<String>,
}

impl FormSessao {
    fn novo(projeto: Option<u32>, agora: i64) -> Self {
        Self {
            id: None,
            projeto,
            data: sessoes::formatar_data(agora),
            hora: sessoes::formatar_hora(agora - 3600),
            duracao: "1:00".into(),
            notas: NotasSessao::default(),
            erro: None,
        }
    }

    fn de(sessao: &Sessao) -> Self {
        Self {
            id: Some(sessao.id),
            projeto: Some(sessao.projeto_id),
            data: sessoes::formatar_data(sessao.inicio),
            hora: sessoes::formatar_hora(sessao.inicio),
            duracao: sessoes::duracao_para_texto(sessao.duracao),
            notas: sessao.notas.clone(),
            erro: None,
        }
    }
}

enum Acao {
    Iniciar(u32),
    Pausar,
    Retomar,
    AbrirFinalizacao,
    Finalizar,
    Descartar,
}

fn nome_projeto(projetos: &[Projeto], id: u32) -> &str {
    projetos
        .iter()
        .find(|p| p.id == id)
        .map_or("Projeto removido", |p| p.nome.as_str())
}

fn escolher_projeto(
    ui: &mut egui::Ui,
    id: &str,
    projetos: &[Projeto],
    valor: &mut Option<u32>,
    todos: bool,
) {
    let texto = match valor {
        Some(p) => nome_projeto(projetos, *p),
        None if todos => "Todos os projetos",
        None => "Selecione",
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(texto)
        .width(200.0)
        .show_ui(ui, |ui| {
            if todos {
                ui.selectable_value(valor, None, "Todos os projetos");
            }
            for p in projetos {
                ui.selectable_value(valor, Some(p.id), &p.nome);
            }
        });
}

fn campos(ui: &mut egui::Ui, lista: &mut [(&str, &str, &mut String)]) -> bool {
    let mut mudou = false;
    for (rotulo, dica, texto) in lista.iter_mut() {
        ui.label(egui::RichText::new(*rotulo).color(SECUNDARIO));
        mudou |= ui
            .add(
                egui::TextEdit::multiline(*texto)
                    .hint_text(texto_dica(dica))
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            )
            .changed();
    }
    mudou
}

fn editar_notas(ui: &mut egui::Ui, notas: &mut NotasSessao) -> bool {
    let NotasSessao {
        atividades,
        dificuldades,
        decisoes,
        onde_paramos,
        proximos_passos,
    } = notas;
    let mut esquerda = [
        (
            "Atividades realizadas",
            "O que foi feito nesta sessão",
            atividades,
        ),
        ("Dificuldades e bugs", "Problemas encontrados", dificuldades),
        ("Decisões tomadas", "Escolhas técnicas e motivos", decisoes),
    ];
    let mut direita = [
        (
            "Onde paramos",
            "Estado exato em que o trabalho ficou",
            onde_paramos,
        ),
        (
            "Próximos passos",
            "O que fazer na próxima sessão",
            proximos_passos,
        ),
    ];
    let mut mudou = false;
    if ui.available_width() > 720.0 {
        ui.columns(2, |colunas| {
            mudou |= campos(&mut colunas[0], &mut esquerda);
            mudou |= campos(&mut colunas[1], &mut direita);
        });
    } else {
        mudou |= campos(ui, &mut esquerda);
        mudou |= campos(ui, &mut direita);
    }
    mudou
}

fn exibir_notas(ui: &mut egui::Ui, notas: &NotasSessao) {
    for (rotulo, texto) in [
        ("Atividades realizadas", &notas.atividades),
        ("Dificuldades e bugs", &notas.dificuldades),
        ("Decisões tomadas", &notas.decisoes),
        ("Onde paramos", &notas.onde_paramos),
        ("Próximos passos", &notas.proximos_passos),
    ] {
        if texto.trim().is_empty() {
            continue;
        }
        ui.add_space(2.0);
        ui.label(egui::RichText::new(rotulo).size(12.0).color(SECUNDARIO));
        ui.label(texto.trim());
    }
}

/// Texto usado para atualizar a "última atividade" do projeto.
fn texto_ultima_atividade(notas: &NotasSessao) -> &str {
    if notas.atividades.trim().is_empty() {
        notas.onde_paramos.trim()
    } else {
        notas.atividades.trim()
    }
}

impl DevHub {
    /// Grava os dados sem alterar a mensagem da barra de status em caso de sucesso.
    pub(super) fn salvar_silencioso(&mut self) {
        if self.bloqueio.is_some() || self.conflito {
            self.alterado = true;
            return;
        }
        match armazenamento::salvar(&self.dados) {
            Ok(()) => {
                self.alterado = false;
                self.diario.rascunho_alterado = false;
            }
            Err(erro) => {
                self.registrar_erro_gravacao(erro.as_ref());
            }
        }
        self.diario.ultimo_salvamento = sessoes::agora();
    }

    /// Registro periódico da sessão ativa e salvamento ao fechar a janela.
    pub(super) fn manter_sessao(&mut self, ctx: &egui::Context) {
        let agora = sessoes::agora();
        let fechando = ctx.input(|i| i.viewport().close_requested());
        let rascunho = self.diario.rascunho_alterado
            && agora - self.diario.ultimo_salvamento >= INTERVALO_RASCUNHO;

        let Some(ativa) = self.dados.sessao_ativa.as_mut() else {
            return;
        };

        if fechando {
            ativa.pausar(agora);
            self.salvar_silencioso();
            return;
        }

        if ativa.precisa_registrar(agora) || rascunho {
            if ativa.em_execucao() {
                ativa.registrar(agora);
            }
            self.salvar_silencioso();
        }

        ctx.request_repaint_after(Duration::from_secs(1));
    }

    pub(super) fn sessoes(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Diário de desenvolvimento",
            "Registre suas sessões e saiba sempre onde parou.",
        );

        if self.dados.projetos.is_empty() {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Nenhum projeto cadastrado.");
                ui.weak("Cadastre um projeto para registrar sessões.");
            });
            return;
        }

        let agora = sessoes::agora();

        self.sessao_atual(ui, agora);
        ui.add_space(12.0);

        if self.diario.formulario.is_some() {
            self.formulario_sessao(ui);
            ui.add_space(12.0);
        }

        self.filtros_sessoes(ui);
        ui.add_space(8.0);
        self.estatisticas_sessoes(ui, agora);
        ui.add_space(16.0);
        self.historico_sessoes(ui, agora);
    }

    fn sessao_atual(&mut self, ui: &mut egui::Ui, agora: i64) {
        let mut acao = None;
        let mut manual = false;
        let mut notas_mudaram = false;

        let projetos = &self.dados.projetos;
        let diario = &mut self.diario;

        if !diario
            .projeto
            .is_some_and(|id| projetos.iter().any(|p| p.id == id))
        {
            diario.projeto = projetos.first().map(|p| p.id);
        }

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());

            let Some(ativa) = self.dados.sessao_ativa.as_mut() else {
                rotulo_secao(ui, "NOVA SESSÃO");
                ui.horizontal_wrapped(|ui| {
                    escolher_projeto(ui, "sessao_projeto", projetos, &mut diario.projeto, false);
                    if let Some(id) = diario.projeto
                        && botao_primario(ui, "Iniciar sessão").clicked()
                    {
                        acao = Some(Acao::Iniciar(id));
                    }
                    if ui.button("Registrar sessão manual").clicked() {
                        manual = true;
                    }
                });
                return;
            };

            let rodando = ativa.em_execucao();

            ui.horizontal(|ui| {
                rotulo_secao(ui, "SESSÃO ATUAL");
                let (texto, cor) = if rodando {
                    ("Em andamento", SUCESSO)
                } else {
                    ("Pausada", DESTAQUE)
                };
                ui.label(egui::RichText::new(texto).size(12.0).strong().color(cor));
            });

            ui.label(
                egui::RichText::new(nome_projeto(projetos, ativa.projeto_id))
                    .size(20.0)
                    .strong()
                    .color(TEXTO),
            );

            ui.label(
                egui::RichText::new(sessoes::formatar_cronometro(ativa.duracao(agora)))
                    .size(44.0)
                    .monospace()
                    .strong()
                    .color(if rodando { DESTAQUE } else { SECUNDARIO }),
            );

            ui.weak(format!(
                "Iniciada em {} às {}",
                sessoes::formatar_data(ativa.inicio),
                sessoes::formatar_hora(ativa.inicio)
            ));

            if ativa.interrompida {
                ui.colored_label(
                    DESTAQUE,
                    format!(
                        "Sessão recuperada após um encerramento inesperado. \
                         O tempo foi contado até {}. Retome ou finalize.",
                        sessoes::formatar_hora(ativa.ultimo_registro)
                    ),
                );
            }

            ui.add_space(4.0);

            if let Some(fin) = diario.finalizacao.as_mut() {
                ui.separator();
                rotulo_secao(ui, "FINALIZAR SESSÃO");

                let atividade = texto_ultima_atividade(&ativa.notas);
                let passo = ativa.notas.proximos_passos.trim();

                ui.add_enabled_ui(!atividade.is_empty(), |ui| {
                    ui.checkbox(
                        &mut fin.atualizar_atividade,
                        "Atualizar a última atividade do projeto",
                    );
                });
                ui.add_enabled_ui(!passo.is_empty(), |ui| {
                    ui.checkbox(
                        &mut fin.atualizar_passo,
                        "Atualizar o próximo passo do projeto",
                    );
                });
                if atividade.is_empty() && passo.is_empty() {
                    ui.weak(
                        "Preencha as atividades ou os próximos passos \
                         para atualizar o projeto.",
                    );
                }

                ui.horizontal(|ui| {
                    if botao_primario(ui, "Salvar sessão").clicked() {
                        acao = Some(Acao::Finalizar);
                    }
                    if ui.button("Voltar").clicked() {
                        diario.finalizacao = None;
                    }
                });
            } else if diario.descartar {
                ui.colored_label(
                    ERRO,
                    "Descartar a sessão atual? O tempo e as anotações não serão salvos.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Confirmar descarte").clicked() {
                        acao = Some(Acao::Descartar);
                    }
                    if ui.button("Cancelar").clicked() {
                        diario.descartar = false;
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if rodando {
                        if ui.button("Pausar").clicked() {
                            acao = Some(Acao::Pausar);
                        }
                    } else if ui.button("Retomar").clicked() {
                        acao = Some(Acao::Retomar);
                    }
                    if botao_primario(ui, "Finalizar sessão").clicked() {
                        acao = Some(Acao::AbrirFinalizacao);
                    }
                    if ui.button("Descartar").clicked() {
                        diario.descartar = true;
                    }
                });
            }

            ui.add_space(8.0);
            ui.separator();
            ui.horizontal(|ui| {
                rotulo_secao(ui, "ANOTAÇÕES DA SESSÃO");
                ui.weak("salvas automaticamente");
            });
            notas_mudaram = editar_notas(ui, &mut ativa.notas);
        });

        if notas_mudaram {
            self.diario.rascunho_alterado = true;
        }

        if manual {
            self.diario.formulario = Some(FormSessao::novo(self.diario.projeto, agora));
            self.diario.rolar_formulario = true;
        }

        match acao {
            Some(Acao::Iniciar(id)) => match sessoes::iniciar(&mut self.dados, id, agora) {
                Ok(()) => {
                    self.salvar_silencioso();
                    self.mensagem = "Sessão iniciada.".into();
                }
                Err(erro) => self.mensagem = erro,
            },
            Some(Acao::Pausar) => {
                if let Some(a) = self.dados.sessao_ativa.as_mut() {
                    a.pausar(agora);
                }
                self.salvar_silencioso();
                self.mensagem = "Sessão pausada.".into();
            }
            Some(Acao::Retomar) => {
                if let Some(a) = self.dados.sessao_ativa.as_mut() {
                    a.retomar(agora);
                }
                self.salvar_silencioso();
                self.mensagem = "Sessão retomada.".into();
            }
            Some(Acao::AbrirFinalizacao) => {
                if let Some(a) = self.dados.sessao_ativa.as_ref() {
                    self.diario.finalizacao = Some(Finalizacao {
                        atualizar_atividade: !texto_ultima_atividade(&a.notas).is_empty(),
                        atualizar_passo: !a.notas.proximos_passos.trim().is_empty(),
                    });
                }
            }
            Some(Acao::Finalizar) => self.finalizar_sessao(agora),
            Some(Acao::Descartar) => {
                self.dados.sessao_ativa = None;
                self.diario.descartar = false;
                self.salvar_silencioso();
                self.mensagem = "Sessão descartada.".into();
            }
            None => {}
        }
    }

    fn finalizar_sessao(&mut self, agora: i64) {
        let fin = self.diario.finalizacao.take();
        let Some(ativa) = self.dados.sessao_ativa.as_ref() else {
            return;
        };
        let projeto_id = ativa.projeto_id;
        let atividade = texto_ultima_atividade(&ativa.notas).to_owned();
        let passo = ativa.notas.proximos_passos.trim().to_owned();

        let id = match sessoes::finalizar(&mut self.dados, agora) {
            Ok(id) => id,
            Err(erro) => {
                self.mensagem = erro;
                return;
            }
        };

        if let Some(fin) = fin
            && let Some(projeto) = self.dados.projetos.iter_mut().find(|p| p.id == projeto_id)
        {
            if fin.atualizar_atividade && !atividade.is_empty() {
                projeto.ultima_atividade = atividade;
            }
            if fin.atualizar_passo && !passo.is_empty() {
                projeto.proximo_passo = passo;
            }
        }

        self.diario.descartar = false;
        self.salvar_silencioso();

        let duracao = self
            .dados
            .sessoes
            .iter()
            .find(|s| s.id == id)
            .map_or(0, |s| s.duracao);
        if !self.alterado {
            self.mensagem = format!("Sessão registrada: {}.", sessoes::formatar_duracao(duracao));
        }
    }

    fn formulario_sessao(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.diario.formulario.take() else {
            return;
        };
        let mut salvar = false;
        let mut cancelar = false;

        if std::mem::take(&mut self.diario.rolar_formulario) {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }

        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading(if form.id.is_some() {
                "Editar sessão"
            } else {
                "Registrar sessão manual"
            });

            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Projeto").color(SECUNDARIO));
                    escolher_projeto(
                        ui,
                        "form_sessao_projeto",
                        &self.dados.projetos,
                        &mut form.projeto,
                        false,
                    );
                });
                for (rotulo, dica, texto) in [
                    ("Data", "dd/mm/aaaa", &mut form.data),
                    ("Início", "hh:mm", &mut form.hora),
                    ("Duração", "h:mm", &mut form.duracao),
                ] {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(rotulo).color(SECUNDARIO));
                        ui.add(
                            egui::TextEdit::singleline(texto)
                                .hint_text(texto_dica(dica))
                                .desired_width(110.0),
                        );
                    });
                }
            });
            ui.weak("A duração considera apenas o tempo efetivo, sem pausas.");

            editar_notas(ui, &mut form.notas);

            if let Some(erro) = &form.erro {
                ui.colored_label(ERRO, erro);
            }

            ui.horizontal(|ui| {
                salvar = botao_primario(ui, "Salvar sessão").clicked();
                cancelar = ui.button("Cancelar").clicked();
            });
        });

        if cancelar {
            return;
        }
        if !salvar {
            self.diario.formulario = Some(form);
            return;
        }

        let resultado = (|| {
            let projeto = form.projeto.ok_or("Selecione o projeto.")?;
            let inicio = sessoes::ler_data_hora(&form.data, &form.hora)?;
            let duracao = sessoes::ler_duracao(&form.duracao)?;
            let notas = form.notas.clone();
            match form.id {
                Some(id) => sessoes::editar(&mut self.dados, id, projeto, inicio, duracao, notas),
                None => sessoes::registrar_manual(&mut self.dados, projeto, inicio, duracao, notas)
                    .map(|_| ()),
            }
        })();

        match resultado {
            Ok(()) => {
                self.salvar();
                if !self.alterado {
                    self.mensagem = if form.id.is_some() {
                        "Sessão atualizada.".into()
                    } else {
                        "Sessão registrada.".into()
                    };
                }
            }
            Err(erro) => {
                form.erro = Some(erro);
                self.diario.formulario = Some(form);
            }
        }
    }

    fn filtros_sessoes(&mut self, ui: &mut egui::Ui) {
        let filtro = &mut self.diario.filtro;
        ui.horizontal_wrapped(|ui| {
            ui.heading("Histórico");
            ui.add_space(12.0);
            escolher_projeto(
                ui,
                "filtro_sessao_projeto",
                &self.dados.projetos,
                &mut filtro.projeto,
                true,
            );
            egui::ComboBox::from_id_salt("filtro_sessao_periodo")
                .selected_text(filtro.periodo.texto())
                .show_ui(ui, |ui| {
                    for p in [
                        Periodo::Todos,
                        Periodo::Ultimos7Dias,
                        Periodo::Ultimos30Dias,
                    ] {
                        ui.selectable_value(&mut filtro.periodo, p, p.texto());
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut filtro.busca)
                    .hint_text(texto_dica("Pesquisar nas anotações..."))
                    .desired_width(220.0),
            );
        });
    }

    fn estatisticas_sessoes(&mut self, ui: &mut egui::Ui, agora: i64) {
        let projeto = self.diario.filtro.projeto;
        let est = sessoes::estatisticas(&self.dados.sessoes, projeto, agora);

        let largura = ((ui.available_width() - 36.0) / 4.0 - 36.0).max(100.0);
        ui.horizontal_wrapped(|ui| {
            indicador_texto(ui, "Hoje", &sessoes::formatar_duracao(est.hoje), largura);
            indicador_texto(
                ui,
                "Últimos 7 dias",
                &sessoes::formatar_duracao(est.ultimos_7_dias),
                largura,
            );
            indicador_texto(
                ui,
                "Últimos 30 dias",
                &sessoes::formatar_duracao(est.ultimos_30_dias),
                largura,
            );
            indicador(ui, "Sessões", est.sessoes, largura);
        });
        ui.weak(format!(
            "Total registrado: {} · média por sessão: {}. As horas vêm somente das \
             sessões registradas.",
            sessoes::formatar_duracao(est.total),
            sessoes::formatar_duracao(est.media)
        ));

        let por_dia = sessoes::horas_por_dia(&self.dados.sessoes, projeto, agora, 14);
        if por_dia.iter().any(|v| *v > 0) {
            ui.add_space(4.0);
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                rotulo_secao(ui, "HORAS POR DIA (ÚLTIMOS 14 DIAS)");
                grafico_barras(ui, &por_dia.iter().map(|v| *v as f32).collect::<Vec<_>>());
            });
        }

        if projeto.is_some() {
            return;
        }
        let por_projeto = sessoes::horas_por_projeto(&self.dados.sessoes);
        if por_projeto.len() < 2 {
            return;
        }
        let maior = por_projeto[0].1.max(1) as f32;

        ui.add_space(8.0);
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "HORAS POR PROJETO");
            for (id, total) in por_projeto.iter().take(8) {
                barra(
                    ui,
                    nome_projeto(&self.dados.projetos, *id),
                    &sessoes::formatar_duracao(*total),
                    *total as f32 / maior * 100.0,
                );
            }
        });
    }

    fn historico_sessoes(&mut self, ui: &mut egui::Ui, agora: i64) {
        let lista = sessoes::filtrar(&self.dados.sessoes, &self.diario.filtro, agora);

        if lista.is_empty() {
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label("Nenhuma sessão encontrada.");
                ui.weak("Inicie uma sessão ou registre uma manualmente.");
            });
            return;
        }

        let mut editar = None;
        let mut excluir = None;
        let mut confirmar = None;
        let mut cancelar = false;

        let total = lista.len();
        let limite = self.diario.limite.max(PAGINA_HISTORICO);
        let mut mostrar_mais = false;

        for sessao in lista.into_iter().take(limite) {
            ui.push_id(("sessao", sessao.id), |ui| {
                cartao(ui, |ui| {
                    ui.set_width(ui.available_width());

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(sessoes::formatar_data(sessao.inicio))
                                .size(16.0)
                                .strong()
                                .color(TEXTO),
                        );
                        ui.weak(format!(
                            "{} – {}",
                            sessoes::formatar_hora(sessao.inicio),
                            sessoes::formatar_hora(sessao.fim)
                        ));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Excluir").clicked() {
                                excluir = Some(sessao.id);
                            }
                            if ui.button("Editar").clicked() {
                                editar = Some(sessao.id);
                            }
                            ui.label(
                                egui::RichText::new(sessoes::formatar_duracao(sessao.duracao))
                                    .size(16.0)
                                    .strong()
                                    .color(DESTAQUE),
                            );
                        });
                    });

                    let mut origem =
                        nome_projeto(&self.dados.projetos, sessao.projeto_id).to_owned();
                    if sessao.manual {
                        origem.push_str("  ·  Registro manual");
                    }
                    ui.label(egui::RichText::new(origem).color(SECUNDARIO));

                    exibir_notas(ui, &sessao.notas);

                    if self.diario.excluir == Some(sessao.id) {
                        ui.add_space(4.0);
                        ui.colored_label(
                            ERRO,
                            "Excluir esta sessão? Esta ação não pode ser desfeita.",
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Confirmar exclusão").clicked() {
                                confirmar = Some(sessao.id);
                            }
                            if ui.button("Cancelar").clicked() {
                                cancelar = true;
                            }
                        });
                    }
                });
            });
            ui.add_space(4.0);
        }

        if total > limite {
            ui.horizontal(|ui| {
                ui.weak(format!("Mostrando {} de {} sessões.", limite, total));
                mostrar_mais = ui.button("Mostrar mais").clicked();
            });
        }
        if mostrar_mais {
            self.diario.limite = limite + PAGINA_HISTORICO;
        }

        if let Some(id) = editar
            && let Some(s) = self.dados.sessoes.iter().find(|s| s.id == id)
        {
            self.diario.formulario = Some(FormSessao::de(s));
            self.diario.excluir = None;
            self.diario.rolar_formulario = true;
        }
        if excluir.is_some() {
            self.diario.excluir = excluir;
        }
        if cancelar {
            self.diario.excluir = None;
        }
        if let Some(id) = confirmar {
            self.diario.excluir = None;
            if self
                .diario
                .formulario
                .as_ref()
                .is_some_and(|f| f.id == Some(id))
            {
                self.diario.formulario = None;
            }
            if sessoes::excluir(&mut self.dados, id) {
                self.salvar();
                if !self.alterado {
                    self.mensagem = "Sessão excluída.".into();
                }
            }
        }
    }
}
