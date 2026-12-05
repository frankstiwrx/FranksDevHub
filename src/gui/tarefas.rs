use super::DevHub;
use super::tema::DESTAQUE;
use crate::modelo::StatusTarefa;
use eframe::egui;

impl DevHub {
    // Visualização de tarefas
    pub(super) fn tarefas(&mut self, ui: &mut egui::Ui) {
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
