mod tema;
mod componentes;
mod dashboard;
mod menu_lateral;
mod projetos;
mod tarefas;

use eframe::egui;

use crate::armazenamento;
use crate::modelo::{Dados, Projeto};

use tema::*;

#[derive(PartialEq)]
enum Pagina {
    Dashboard,
    Projetos,
    Tarefas,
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
}

pub fn configurar_tema(ctx: &egui::Context) {
    tema::aplicar(ctx);
}

impl DevHub {
    pub fn new(dados: Dados) -> Self {
        Self {
            dados,
            pagina: Pagina::Dashboard,
            selecionado: None,
            busca: String::new(),
            novo_nome: String::new(),
            mensagem: String::new(),
            alterado: false,
            confirmar_exclusao: false,
            kanban: tarefas::Kanban::default(),
        }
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
            self.selecionado = None;
            self.confirmar_exclusao = false;
            self.alterado = true;

            self.salvar();
        }
    }

}

impl eframe::App for DevHub {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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
                egui::ScrollArea::vertical().show(ui, |ui| {
                    match self.pagina {
                        Pagina::Dashboard => self.dashboard(ui),
                        Pagina::Projetos => self.projetos(ui),
                        Pagina::Tarefas => self.tarefas(ui),
                    }
                });
            });
    }
}
