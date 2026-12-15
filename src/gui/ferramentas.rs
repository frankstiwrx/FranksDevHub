use eframe::egui;

use super::DevHub;
use crate::ferramentas::{self, Ferramenta};
use crate::git;
use crate::sistema;

impl DevHub {
    /// Botões de atalho para abrir o projeto nas ferramentas instaladas.
    pub(super) fn barra_ferramentas(&mut self, ui: &mut egui::Ui, projeto_id: u32) {
        let Some(projeto) = self.dados.projetos.iter().find(|p| p.id == projeto_id) else {
            return;
        };
        let diretorio = projeto.diretorio.trim().to_owned();
        let url = self
            .git
            .info(projeto_id)
            .and_then(|i| i.remoto.as_deref().and_then(git::url_navegador))
            .or_else(|| git::url_navegador(&projeto.repositorio));

        let mut abrir = None;
        let mut navegador = None;

        ui.horizontal_wrapped(|ui| {
            for (ferramenta, caminho) in &self.ferramentas_disponiveis {
                let habilitado = caminho.is_some() && !diretorio.is_empty();
                let resposta = ui.add_enabled(habilitado, egui::Button::new(ferramenta.texto()));
                let resposta = match caminho {
                    None => resposta.on_disabled_hover_text(format!(
                        "{} não encontrado. Informe o caminho em Configurações.",
                        ferramenta.texto()
                    )),
                    Some(_) if diretorio.is_empty() => {
                        resposta.on_disabled_hover_text("Informe o diretório local do projeto.")
                    }
                    Some(c) => resposta.on_hover_text(c.display().to_string()),
                };
                if resposta.clicked() {
                    abrir = Some(*ferramenta);
                }
            }
            let resposta = ui.add_enabled(url.is_some(), egui::Button::new("Navegador"));
            let resposta = match &url {
                Some(u) => resposta.on_hover_text(u),
                None => {
                    resposta.on_disabled_hover_text("Nenhum endereço de repositório informado.")
                }
            };
            if resposta.clicked() {
                navegador = url.clone();
            }
        });

        if let Some(ferramenta) = abrir {
            self.mensagem =
                match ferramentas::abrir(ferramenta, &diretorio, &self.configuracoes.ferramentas) {
                    Ok(()) => format!("Abrindo {} em {}", ferramenta.texto(), diretorio),
                    Err(erro) => erro,
                };
        }
        if let Some(url) = navegador {
            self.mensagem = match sistema::abrir_url(&url) {
                Ok(()) => format!("Abrindo {}", url),
                Err(erro) => erro,
            };
        }
    }

    pub(super) fn detectar_ferramentas(&mut self) {
        self.ferramentas_disponiveis = ferramentas::detectar(&self.configuracoes.ferramentas);
    }

    pub(super) fn caminho_ferramenta(&self, ferramenta: Ferramenta) -> Option<String> {
        self.ferramentas_disponiveis
            .iter()
            .find(|(f, _)| *f == ferramenta)
            .and_then(|(_, c)| c.as_ref())
            .map(|c| c.display().to_string())
    }
}
