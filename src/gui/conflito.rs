use eframe::egui;

use super::{DevHub, componentes::*, tema::*};
use crate::armazenamento;
use crate::backup::{self, Tipo};
use crate::sessoes::agora;

impl DevHub {
    /// Trata um erro de gravação. Devolve `true` se era um conflito.
    pub(super) fn registrar_erro_gravacao(
        &mut self,
        erro: &(dyn std::error::Error + 'static),
    ) -> bool {
        self.alterado = true;
        if armazenamento::eh_conflito(erro) {
            self.conflito = true;
            self.mensagem =
                "Gravação bloqueada: o arquivo de dados foi alterado fora desta janela.".into();
            true
        } else {
            self.mensagem = format!("Erro ao salvar: {}", erro);
            false
        }
    }

    /// Aviso exibido enquanto houver um conflito de gravação.
    pub(super) fn aviso_conflito(&mut self, ui: &mut egui::Ui) {
        if !self.conflito {
            return;
        }
        let mut recarregar = false;
        let mut manter = false;

        egui::Frame::new()
            .fill(CARTAO)
            .stroke(egui::Stroke::new(1.0_f32, ERRO))
            .corner_radius(12)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                rotulo_secao(ui, "CONFLITO DE GRAVAÇÃO");
                ui.colored_label(
                    ERRO,
                    "O arquivo de dados foi alterado por outro programa (por exemplo, o \
                     terminal ou outra janela do FranksDevHub). Nada foi gravado.",
                );
                ui.label("Escolha qual versão manter. A outra versão será guardada em backups.");
                ui.horizontal_wrapped(|ui| {
                    recarregar = botao_primario(ui, "Recarregar os dados do arquivo").clicked();
                    manter = ui.button("Manter os dados desta janela").clicked();
                });
            });
        ui.add_space(12.0);

        if recarregar {
            self.resolver_conflito_recarregando();
        } else if manter {
            self.resolver_conflito_mantendo();
        }
    }

    /// Guarda os dados desta janela em backup e passa a usar os do arquivo.
    fn resolver_conflito_recarregando(&mut self) {
        let pasta = armazenamento::pasta_dados();
        let copia = match backup::criar(&pasta, &self.dados, Tipo::Conflito, agora()) {
            Ok(c) => c,
            Err(e) => {
                self.mensagem = e;
                return;
            }
        };
        match armazenamento::carregar() {
            Ok(dados) => {
                self.trocar_dados(dados);
                self.conflito = false;
                self.mensagem = format!(
                    "Dados recarregados. A versão desta janela foi guardada em {}",
                    copia.display()
                );
            }
            Err(e) => {
                self.mensagem = format!(
                    "Não foi possível recarregar o arquivo ({}). A versão desta janela foi \
                     guardada em {}",
                    e,
                    copia.display()
                );
            }
        }
    }

    /// Guarda a versão do arquivo em backup e grava a versão desta janela.
    fn resolver_conflito_mantendo(&mut self) {
        let pasta = armazenamento::pasta_dados();
        let caminho = armazenamento::caminho_dados();
        let copia = if caminho.exists() {
            match backup::copiar_arquivo(&pasta, &caminho, Tipo::Conflito, agora()) {
                Ok(c) => Some(c),
                Err(e) => {
                    self.mensagem = e;
                    return;
                }
            }
        } else {
            None
        };
        match armazenamento::salvar_em_sem_conferir(&caminho, &self.dados) {
            Ok(()) => {
                self.conflito = false;
                self.alterado = false;
                self.mensagem = match copia {
                    Some(c) => format!(
                        "Dados desta janela gravados. A versão do arquivo foi guardada em {}",
                        c.display()
                    ),
                    None => "Dados desta janela gravados.".into(),
                };
            }
            Err(e) => self.mensagem = format!("Erro ao salvar: {}", e),
        }
    }
}
