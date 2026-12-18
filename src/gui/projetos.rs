use super::{DevHub, componentes::*, tema::*};
use crate::modelo::{Prioridade, Status};
use eframe::egui;

impl DevHub {
    // Gerenciamento de projetos
    pub(super) fn projetos(&mut self, ui: &mut egui::Ui) {
        titulo_pagina(
            ui,
            "Projetos",
            "Cadastre, edite e acompanhe os seus projetos.",
        );

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.novo_nome)
                    .hint_text(texto_dica("Nome do novo projeto")),
            );

            if ui.button("+ Novo projeto").clicked() {
                self.cadastrar();
            }
        });

        ui.add_space(10.0);

        ui.add(
            egui::TextEdit::singleline(&mut self.busca)
                .hint_text(texto_dica("Pesquisar projetos...")),
        );

        ui.add_space(10.0);

        let busca = self.busca.to_lowercase();

        // Lista com altura limitada: com muitos projetos, o formulário de
        // edição continua logo abaixo, sem rolar a página inteira.
        egui::ScrollArea::vertical()
            .id_salt("lista_projetos")
            .max_height(260.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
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
            });

        ui.add_space(15.0);
        ui.separator();

        #[cfg(feature = "completa")]
        if let Some(id) = self.selecionado {
            self.barra_ferramentas(ui, id);
            ui.add_space(8.0);
        }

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
            ui.colored_label(ERRO, "O nome não pode ser vazio.");
        }

        ui.add_space(10.0);

        if ui.button("Excluir projeto").clicked() {
            self.confirmar_exclusao = true;
        }

        if self.confirmar_exclusao {
            ui.colored_label(
                ERRO,
                "Confirma a exclusão do projeto, suas tarefas, sessões e anotações?",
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

        ui.add_space(20.0);
        self.biblioteca_comandos(ui, id);
    }
}
