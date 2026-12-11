mod anotacoes;
mod componentes;
mod configuracoes;
mod contexto;
mod dashboard;
mod ferramentas;
mod git;
mod menu_lateral;
mod projetos;
mod sessoes;
mod tarefas;
mod tema;

use eframe::egui;

use crate::armazenamento;
use crate::modelo::{Dados, Projeto};

use tema::*;

#[derive(PartialEq)]
enum Pagina {
    Dashboard,
    Projetos,
    Tarefas,
    Sessoes,
    Anotacoes,
    Contexto,
    Git,
    Configuracoes,
}

pub struct DevHub {
    dados: Dados,
    pagina: Pagina,
    selecionado: Option<u32>,
    busca: String,
    novo_nome: String,
    mensagem: String,
    alterado: bool,
    confirmar_exclusao: bool,
    kanban: tarefas::Kanban,
    diario: sessoes::Diario,
    caderno: anotacoes::Caderno,
    exportador: contexto::Exportador,
    git: git::PainelGit,
    configuracoes: crate::configuracoes::Configuracoes,
    ferramentas_disponiveis: Vec<(crate::ferramentas::Ferramenta, Option<std::path::PathBuf>)>,
    tela_config: configuracoes::TelaConfiguracoes,
}

pub fn configurar_tema(ctx: &egui::Context) {
    tema::aplicar(ctx);
}

impl DevHub {
    pub fn new(mut dados: Dados) -> Self {
        // Sessão que estava em execução quando o aplicativo foi encerrado.
        let recuperada = dados
            .sessao_ativa
            .as_mut()
            .is_some_and(|ativa| ativa.recuperar());

        let leitura = crate::configuracoes::carregar();

        let mut hub = Self {
            dados,
            pagina: Pagina::Dashboard,
            selecionado: None,
            busca: String::new(),
            novo_nome: String::new(),
            mensagem: String::new(),
            alterado: false,
            confirmar_exclusao: false,
            kanban: tarefas::Kanban::default(),
            diario: sessoes::Diario::default(),
            caderno: anotacoes::Caderno::default(),
            exportador: contexto::Exportador::default(),
            git: git::PainelGit::default(),
            configuracoes: leitura.configuracoes,
            ferramentas_disponiveis: Vec::new(),
            tela_config: configuracoes::TelaConfiguracoes::default(),
        };
        hub.detectar_ferramentas();

        if let Some(copia) = leitura.corrompido_salvo_em {
            hub.mensagem = format!(
                "Arquivo de configurações inválido. Uma cópia foi preservada em {}",
                copia.display()
            );
        }

        if recuperada {
            hub.salvar();
            hub.mensagem = "Sessão interrompida recuperada e pausada no último registro.".into();
            hub.pagina = Pagina::Sessoes;
        }

        hub
    }

    fn salvar(&mut self) {
        match armazenamento::salvar(&self.dados) {
            Ok(()) => {
                self.mensagem = "Dados salvos!".to_string();
                self.alterado = false;
            }
            Err(erro) => {
                self.mensagem = format!("Erro ao salvar: {}", erro);
                self.alterado = true;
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
        self.manter_sessao(ctx);
        self.manter_anotacoes(ctx);
        self.manter_git(ctx);
        self.menu_lateral(ctx);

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
                egui::ScrollArea::vertical().show(ui, |ui| match self.pagina {
                    Pagina::Dashboard => self.dashboard(ui),
                    Pagina::Projetos => self.projetos(ui),
                    Pagina::Tarefas => self.tarefas(ui),
                    Pagina::Sessoes => self.sessoes(ui),
                    Pagina::Anotacoes => self.anotacoes(ui),
                    Pagina::Contexto => self.exportar_contexto(ui),
                    Pagina::Git => self.repositorios(ui),
                    Pagina::Configuracoes => self.configuracoes(ui),
                });
            });
    }
}
