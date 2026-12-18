mod anotacoes;
mod comandos;
mod componentes;
mod configuracoes;
mod conflito;
mod contexto;
mod dados;
mod dashboard;
#[cfg(feature = "completa")]
mod ferramentas;
mod git;
mod menu_lateral;
mod projetos;
mod recuperacao;
mod retomada;
mod sessoes;
mod tarefas;
mod tema;
#[cfg(test)]
mod testes_interface;

use eframe::egui;

use crate::armazenamento;
use crate::modelo::{Dados, Projeto};

use tema::*;

#[derive(PartialEq, Debug)]
enum Pagina {
    Dashboard,
    Retomada,
    Projetos,
    Tarefas,
    Sessoes,
    Anotacoes,
    Contexto,
    Git,
    Configuracoes,
    Recuperacao,
}

pub struct DevHub {
    dados: Dados,
    pagina: Pagina,
    selecionado: Option<u32>,
    /// Projeto aberto na Central de Retomada.
    retomada: Option<u32>,
    busca: String,
    novo_nome: String,
    mensagem: String,
    alterado: bool,
    confirmar_exclusao: bool,
    kanban: tarefas::Kanban,
    diario: sessoes::Diario,
    caderno: anotacoes::Caderno,
    exportador: contexto::Exportador,
    biblioteca: comandos::Biblioteca,
    git: git::PainelGit,
    configuracoes: crate::configuracoes::Configuracoes,
    #[cfg(feature = "completa")]
    ferramentas_disponiveis: Vec<(crate::ferramentas::Ferramenta, Option<std::path::PathBuf>)>,
    #[cfg(feature = "completa")]
    tela_config: configuracoes::TelaConfiguracoes,
    /// Motivo pelo qual os dados não puderam ser abertos. Enquanto houver um
    /// bloqueio, nada é gravado.
    bloqueio: Option<String>,
    recuperacao: recuperacao::Recuperacao,
    tela_dados: dados::TelaDados,
    /// O arquivo foi alterado fora desta janela; gravações ficam suspensas
    /// até o usuário escolher qual versão manter.
    conflito: bool,
}

pub fn configurar_tema(ctx: &egui::Context) {
    tema::aplicar(ctx);
}

impl DevHub {
    pub fn new(
        carregamento: Result<Dados, String>,
        leitura: crate::configuracoes::Leitura,
    ) -> Self {
        let (mut dados, bloqueio) = match carregamento {
            Ok(dados) => (dados, None),
            Err(erro) => (Dados::default(), Some(erro)),
        };

        // Sessão que estava em execução quando o aplicativo foi encerrado.
        let recuperada = bloqueio.is_none()
            && dados
                .sessao_ativa
                .as_mut()
                .is_some_and(|ativa| ativa.recuperar());

        let mut hub = Self {
            dados,
            pagina: Pagina::Dashboard,
            selecionado: None,
            retomada: None,
            busca: String::new(),
            novo_nome: String::new(),
            mensagem: String::new(),
            alterado: false,
            confirmar_exclusao: false,
            kanban: tarefas::Kanban::default(),
            diario: sessoes::Diario::default(),
            caderno: anotacoes::Caderno::default(),
            exportador: contexto::Exportador::default(),
            biblioteca: comandos::Biblioteca::default(),
            git: git::PainelGit::default(),
            configuracoes: leitura.configuracoes,
            #[cfg(feature = "completa")]
            ferramentas_disponiveis: Vec::new(),
            #[cfg(feature = "completa")]
            tela_config: configuracoes::TelaConfiguracoes::default(),
            bloqueio,
            recuperacao: recuperacao::Recuperacao::default(),
            tela_dados: dados::TelaDados::default(),
            conflito: false,
        };
        #[cfg(feature = "completa")]
        hub.detectar_ferramentas();

        if let Some(copia) = leitura.corrompido_salvo_em {
            hub.mensagem = format!(
                "Arquivo de configurações inválido. Uma cópia foi preservada em {}",
                copia.display()
            );
        }

        if hub.bloqueio.is_some() {
            hub.pagina = Pagina::Recuperacao;
            return hub;
        }

        hub.pagina = dados::pagina_inicial(&hub.configuracoes.interface.pagina_inicial);
        hub.manter_backup();

        if recuperada {
            hub.salvar();
            hub.mensagem = "Sessão interrompida recuperada e pausada no último registro.".into();
            hub.pagina = Pagina::Sessoes;
        }

        hub
    }

    fn salvar(&mut self) {
        if self.bloqueio.is_some() {
            self.mensagem = "Modo de recuperação: nada foi gravado.".into();
            return;
        }
        if self.conflito {
            self.alterado = true;
            self.mensagem = "Resolva o conflito de gravação antes de salvar.".into();
            return;
        }
        match armazenamento::salvar(&self.dados) {
            Ok(()) => {
                self.mensagem = "Dados salvos!".to_string();
                self.alterado = false;
            }
            Err(erro) => {
                self.registrar_erro_gravacao(erro.as_ref());
            }
        }
    }

    fn cadastrar(&mut self) {
        let nome = self.novo_nome.trim().to_string();

        if nome.is_empty() {
            self.mensagem = "Informe o nome do projeto.".into();
            return;
        }

        let id = self.dados.proximo_id;

        let Some(proximo_id) = id.checked_add(1) else {
            self.mensagem = "Limite de IDs atingido.".into();
            return;
        };

        let projeto = Projeto {
            id,
            nome,
            ..Projeto::default()
        };

        self.dados.projetos.push(projeto);
        self.dados.proximo_id = proximo_id;

        self.novo_nome.clear();
        self.selecionado = Some(id);
        self.confirmar_exclusao = false;
        self.alterado = true;

        self.salvar();
    }

    fn remover(&mut self) {
        if let Some(id) = self.selecionado {
            self.dados.projetos.retain(|p| p.id != id);
            crate::sessoes::remover_do_projeto(&mut self.dados, id);
            crate::anotacoes::remover_do_projeto(&mut self.dados, id);
            self.selecionado = None;
            self.confirmar_exclusao = false;
            self.alterado = true;

            self.salvar();
        }
    }
}

impl eframe::App for DevHub {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.desenhar(ctx);
    }
}

impl DevHub {
    /// Desenha um quadro da interface. Separado de `update` para que os
    /// testes possam desenhar a janela sem o eframe.
    fn desenhar(&mut self, ctx: &egui::Context) {
        self.aplicar_interface(ctx);
        let bloqueado = self.bloqueio.is_some();

        // Fechar a janela com um conflito pendente não pode perder os dados.
        if self.conflito && !bloqueado && ctx.input(|i| i.viewport().close_requested()) {
            let _ = crate::backup::criar(
                &armazenamento::pasta_dados(),
                &self.dados,
                crate::backup::Tipo::Conflito,
                crate::sessoes::agora(),
            );
        }
        if !bloqueado {
            self.manter_backup();
            self.manter_sessao(ctx);
            self.manter_anotacoes(ctx);
            self.manter_git(ctx);
            self.menu_lateral(ctx);
        }

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.mensagem);

                if self.alterado {
                    ui.colored_label(DESTAQUE, "Alterações não salvas");
                } else {
                    ui.weak("Sem alterações pendentes");
                }
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(FUNDO).inner_margin(24))
            .show(ctx, |ui| {
                if self.bloqueio.is_some() {
                    egui::ScrollArea::vertical().show(ui, |ui| self.tela_recuperacao(ui));
                    return;
                }
                self.aviso_conflito(ui);
                // Cada página guarda a própria posição de rolagem.
                egui::ScrollArea::vertical()
                    .id_salt(format!("pagina_{:?}", self.pagina))
                    .show(ui, |ui| match self.pagina {
                        Pagina::Dashboard => self.dashboard(ui),
                        Pagina::Retomada => self.tela_retomada(ui),
                        Pagina::Projetos => self.projetos(ui),
                        Pagina::Tarefas => self.tarefas(ui),
                        Pagina::Sessoes => self.sessoes(ui),
                        Pagina::Anotacoes => self.anotacoes(ui),
                        Pagina::Contexto => self.exportar_contexto(ui),
                        Pagina::Git => self.repositorios(ui),
                        Pagina::Configuracoes => self.configuracoes(ui),
                        Pagina::Recuperacao => self.tela_recuperacao(ui),
                    });
            });
    }
}
