#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

#[path = "../modelo.rs"]
mod modelo;

#[path = "../armazenamento.rs"]
mod armazenamento;

use eframe::egui;
use modelo::{Dados, Prioridade, Projeto, Status, StatusTarefa};

const DESTAQUE: egui::Color32 = egui::Color32::from_rgb(227, 154, 96);

#[derive(PartialEq)]
enum Pagina {
    Dashboard,
    Projetos,
    Tarefas,
}

struct DevHub {
    dados: Dados,
    pagina: Pagina,
    selecionado: Option<u32>,
    busca: String,
    novo_nome: String,
    mensagem: String,
    alterado: bool,
    confirmar_exclusao: bool,
}

impl DevHub {
    fn new(dados: Dados) -> Self {
        Self {
            dados,
            pagina: Pagina::Dashboard,
            selecionado: None,
            busca: String::new(),
            novo_nome: String::new(),
            mensagem: String::new(),
            alterado: false,
            confirmar_exclusao: false,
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

    // Menu lateral
    fn menu_lateral(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("menu_lateral")
            .resizable(false)
            .default_width(210.0)
            .show(ctx, |ui| {
                ui.add_space(20.0);

                ui.heading(
                    egui::RichText::new("FRANKS")
                        .color(DESTAQUE)
                        .size(26.0)
                        .strong(),
                );

                ui.heading("DEV HUB");
                ui.weak("Developer Workspace");

                ui.add_space(20.0);
                ui.separator();
                ui.add_space(15.0);

                ui.weak("WORKSPACE");
                ui.add_space(10.0);

                ui.selectable_value(&mut self.pagina, Pagina::Dashboard, "Dashboard");

                ui.add_space(8.0);

                ui.selectable_value(&mut self.pagina, Pagina::Projetos, "Projetos");

                ui.add_space(8.0);

                ui.selectable_value(&mut self.pagina, Pagina::Tarefas, "Tarefas e Roadmap");

                ui.add_space(20.0);
                ui.separator();

                ui.weak("EM BREVE");
                ui.add_enabled(false, egui::Button::new("Sessões"));
                ui.add_enabled(false, egui::Button::new("GitHub"));
                ui.add_enabled(false, egui::Button::new("Exportar contexto"));

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.weak("FranksDevHub v0.6.0");
                    ui.weak("Powered by Rust");
                });
            });
    }

    // Cartão de indicadores
    fn indicador(ui: &mut egui::Ui, titulo: &str, valor: usize) {
        ui.group(|ui| {
            ui.set_min_width(130.0);
            ui.label(titulo);

            ui.label(
                egui::RichText::new(valor.to_string())
                    .size(32.0)
                    .strong()
                    .color(DESTAQUE),
            );
        });
    }

    // Dashboard
    fn dashboard(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Dashboard").size(30.0).strong());

        ui.weak("Seu ambiente de desenvolvimento.");
        ui.add_space(20.0);

        let total = self.dados.projetos.len();

        let ativos = self
            .dados
            .projetos
            .iter()
            .filter(|p| p.status == Status::EmDesenvolvimento)
            .count();

        let tarefas: usize = self.dados.projetos.iter().map(|p| p.tarefas.len()).sum();

        let concluidas: usize = self
            .dados
            .projetos
            .iter()
            .map(|p| p.tarefas_concluidas())
            .sum();

        ui.horizontal_wrapped(|ui| {
            Self::indicador(ui, "Projetos", total);
            Self::indicador(ui, "Ativos", ativos);
            Self::indicador(ui, "Tarefas", tarefas);
            Self::indicador(ui, "Concluídas", concluidas);
        });

        ui.add_space(25.0);
        ui.heading("Meus projetos");
        ui.add_space(10.0);

        if self.dados.projetos.is_empty() {
            ui.weak("Nenhum projeto cadastrado.");
        }

        let mut abrir = None;

        for projeto in &self.dados.projetos {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.heading(&projeto.nome);

                    if ui.button("Abrir").clicked() {
                        abrir = Some(projeto.id);
                    }
                });

                ui.weak(format!(
                    "{} | {} | Prioridade: {}",
                    projeto.linguagem,
                    projeto.status.texto(),
                    projeto.prioridade.texto(),
                ));

                ui.add(
                    egui::ProgressBar::new(projeto.progresso as f32 / 100.0)
                        .fill(DESTAQUE)
                        .show_percentage(),
                );
            });

            ui.add_space(8.0);
        }

        if let Some(id) = abrir {
            self.selecionado = Some(id);
            self.confirmar_exclusao = false;
            self.pagina = Pagina::Projetos;
        }
    }

    // Gerenciamento de projetos
    fn projetos(&mut self, ui: &mut egui::Ui) {
        ui.heading("Gerenciamento de projetos");
        ui.add_space(15.0);

        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.novo_nome);

            if ui.button("+ Novo projeto").clicked() {
                self.cadastrar();
            }
        });

        ui.add_space(10.0);

        ui.add(egui::TextEdit::singleline(&mut self.busca).hint_text("Pesquisar projetos..."));

        ui.add_space(10.0);

        let busca = self.busca.to_lowercase();

        for projeto in &self.dados.projetos {
            if !projeto.nome.to_lowercase().contains(&busca)
                && !projeto.linguagem.to_lowercase().contains(&busca)
            {
                continue;
            }

            if ui
                .selectable_label(
                    self.selecionado == Some(projeto.id),
                    format!("[{}] {}", projeto.id, projeto.nome),
                )
                .clicked()
            {
                self.selecionado = Some(projeto.id);
                self.confirmar_exclusao = false;
            }
        }

        ui.add_space(15.0);
        ui.separator();

        self.detalhes(ui);
    }

    // Formulário de edição
    fn detalhes(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selecionado else {
            ui.weak("Selecione um projeto para editar.");
            return;
        };

        let Some(projeto) = self.dados.projetos.iter_mut().find(|p| p.id == id) else {
            return;
        };

        ui.heading(&projeto.nome);
        ui.add_space(10.0);

        let mut mudou = false;

        ui.label("Nome");
        mudou |= ui.text_edit_singleline(&mut projeto.nome).changed();

        ui.label("Linguagem");
        mudou |= ui.text_edit_singleline(&mut projeto.linguagem).changed();

        ui.label("Descrição");
        mudou |= ui.text_edit_multiline(&mut projeto.descricao).changed();

        ui.label("Status");

        egui::ComboBox::from_id_salt("status_projeto")
            .selected_text(projeto.status.texto())
            .show_ui(ui, |ui| {
                for status in [
                    Status::Planejado,
                    Status::EmDesenvolvimento,
                    Status::Pausado,
                    Status::Concluido,
                    Status::Cancelado,
                ] {
                    let texto = status.texto().to_string();

                    mudou |= ui
                        .selectable_value(&mut projeto.status, status, texto)
                        .changed();
                }
            });

        ui.label("Prioridade");

        egui::ComboBox::from_id_salt("prioridade_projeto")
            .selected_text(projeto.prioridade.texto())
            .show_ui(ui, |ui| {
                for prioridade in [
                    Prioridade::Baixa,
                    Prioridade::Media,
                    Prioridade::Alta,
                    Prioridade::Urgente,
                ] {
                    let texto = prioridade.texto().to_string();

                    if ui
                        .selectable_label(projeto.prioridade.texto() == texto.as_str(), &texto)
                        .clicked()
                    {
                        projeto.prioridade = prioridade;
                        mudou = true;
                    }
                }
            });

        ui.label("Repositório");
        mudou |= ui.text_edit_singleline(&mut projeto.repositorio).changed();

        ui.label("Diretório local");
        mudou |= ui.text_edit_singleline(&mut projeto.diretorio).changed();

        ui.label("Última atividade");
        mudou |= ui
            .text_edit_multiline(&mut projeto.ultima_atividade)
            .changed();

        ui.label("Próximo passo");
        mudou |= ui.text_edit_multiline(&mut projeto.proximo_passo).changed();

        mudou |= ui
            .add(egui::Slider::new(&mut projeto.progresso, 0..=100).text("Progresso %"))
            .changed();

        let nome_valido = !projeto.nome.trim().is_empty();

        self.alterado |= mudou;

        ui.add_space(15.0);

        if ui
            .add_enabled(nome_valido, egui::Button::new("Salvar alterações"))
            .clicked()
        {
            self.salvar();
        }

        if !nome_valido {
            ui.colored_label(egui::Color32::LIGHT_RED, "O nome não pode ser vazio.");
        }

        ui.add_space(10.0);

        if ui.button("Excluir projeto").clicked() {
            self.confirmar_exclusao = true;
        }

        if self.confirmar_exclusao {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                "Confirma a exclusão do projeto e suas tarefas?",
            );

            ui.horizontal(|ui| {
                if ui.button("Confirmar exclusão").clicked() {
                    self.remover();
                }

                if ui.button("Cancelar").clicked() {
                    self.confirmar_exclusao = false;
                }
            });
        }
    }

    // Visualização de tarefas
    fn tarefas(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tarefas e Roadmap");
        ui.add_space(15.0);

        for projeto in &self.dados.projetos {
            ui.collapsing(&projeto.nome, |ui| {
                ui.label(format!(
                    "{} de {} tarefas concluídas",
                    projeto.tarefas_concluidas(),
                    projeto.tarefas.len(),
                ));

                ui.add(
                    egui::ProgressBar::new((projeto.progresso_tarefas() / 100.0) as f32)
                        .fill(DESTAQUE)
                        .show_percentage(),
                );

                if projeto.tarefas.is_empty() {
                    ui.weak("Nenhuma tarefa cadastrada.");
                }

                for tarefa in &projeto.tarefas {
                    ui.separator();

                    let cor = match tarefa.status {
                        StatusTarefa::Concluida => egui::Color32::LIGHT_GREEN,
                        StatusTarefa::Bloqueada => egui::Color32::LIGHT_RED,
                        StatusTarefa::EmAndamento => DESTAQUE,
                        StatusTarefa::Pendente => egui::Color32::GRAY,
                    };

                    ui.label(egui::RichText::new(&tarefa.titulo).strong());

                    ui.colored_label(cor, tarefa.status.texto());
                    ui.label(&tarefa.descricao);
                    ui.weak(format!("Etapa: {}", tarefa.etapa));
                    ui.weak(format!("Prioridade: {}", tarefa.prioridade.texto(),));
                }
            });

            ui.add_space(10.0);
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

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(15.0);

                match self.pagina {
                    Pagina::Dashboard => self.dashboard(ui),
                    Pagina::Projetos => self.projetos(ui),
                    Pagina::Tarefas => self.tarefas(ui),
                }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let dados = match armazenamento::carregar() {
        Ok(dados) => dados,
        Err(erro) => {
            eprintln!("Erro ao carregar projetos: {}", erro);
            return Ok(());
        }
    };

    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 750.0])
            .with_min_inner_size([800.0, 550.0]),
        ..Default::default()
    };

    eframe::run_native(
        "FranksDevHub",
        opcoes,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);

            let mut visual = egui::Visuals::dark();

            visual.panel_fill = egui::Color32::from_rgb(17, 21, 29);

            visual.window_fill = egui::Color32::from_rgb(23, 28, 38);

            visual.override_text_color = Some(egui::Color32::from_rgb(229, 231, 235));

            visual.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(160, 170, 187);

            visual.widgets.inactive.bg_fill = egui::Color32::from_rgb(32, 38, 49);

            visual.widgets.hovered.bg_fill = egui::Color32::from_rgb(48, 56, 71);

            visual.selection.bg_fill = egui::Color32::from_rgb(55, 65, 81);

            visual.extreme_bg_color = egui::Color32::from_rgb(28, 34, 45);

            cc.egui_ctx.set_visuals(visual);

            cc.egui_ctx.style_mut(|style| {
                style.spacing.item_spacing = egui::vec2(10.0, 10.0);

                style.spacing.button_padding = egui::vec2(12.0, 8.0);
            });

            Ok(Box::new(DevHub::new(dados)))
        }),
    )
}
