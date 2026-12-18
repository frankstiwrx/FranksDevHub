use std::path::PathBuf;

use eframe::egui;

use super::{DevHub, Pagina, componentes::*, tema::*};
use crate::armazenamento;
use crate::backup::{self, Tipo};
use crate::configuracoes::{self, Configuracoes};
#[cfg(feature = "completa")]
use crate::ferramentas::{self, Ferramenta};
use crate::modelo::Dados;
use crate::sessoes::{agora, formatar_data, formatar_hora};
use crate::validacao;

/// Intervalo entre verificações do backup automático (segundos).
const VERIFICAR_BACKUP: i64 = 30 * 60;
const LIMITE_LISTA: usize = 15;

const PAGINAS: [(&str, &str); 6] = [
    ("dashboard", "Dashboard"),
    ("retomar", "Retomar projeto"),
    ("projetos", "Projetos"),
    ("tarefas", "Tarefas e Roadmap"),
    ("sessoes", "Diário de sessões"),
    ("anotacoes", "Caderno de anotações"),
];

const ESCALAS: [(f32, &str); 5] = [
    (0.9, "90%"),
    (1.0, "100%"),
    (1.1, "110%"),
    (1.25, "125%"),
    (1.5, "150%"),
];

/// Área mínima (em pontos) para a qual as telas foram desenhadas.
const AREA_MINIMA: egui::Vec2 = egui::vec2(850.0, 600.0);

/// Escala aplicada de fato: a escolhida pelo usuário, reduzida apenas o
/// necessário para que a janela ainda ofereça a área mínima das telas.
/// `janela` é o tamanho da janela em pontos com escala 100%.
pub(super) fn escala_efetiva(escolhida: f32, janela: egui::Vec2) -> f32 {
    let maxima = (janela.x / AREA_MINIMA.x).min(janela.y / AREA_MINIMA.y);
    escolhida.clamp(0.75, 2.0).min(maxima.max(1.0))
}

pub(super) fn pagina_inicial(chave: &str) -> Pagina {
    match chave {
        "retomar" => Pagina::Retomada,
        "projetos" => Pagina::Projetos,
        "tarefas" => Pagina::Tarefas,
        "sessoes" => Pagina::Sessoes,
        "anotacoes" => Pagina::Anotacoes,
        _ => Pagina::Dashboard,
    }
}

#[derive(Default)]
pub(super) struct TelaDados {
    confirmar: Option<Pendente>,
    erro: Option<String>,
    caminho_importacao: String,
    nova_pasta: String,
    proxima_verificacao: i64,
    escala_aplicada: f32,
    rolar: bool,
    /// Lista de backups lida do disco, renovada a cada poucos segundos.
    backups: Option<(std::time::Instant, PathBuf, Vec<backup::InfoBackup>)>,
}

enum Pendente {
    Restaurar {
        caminho: PathBuf,
        resumo: String,
    },
    Importar {
        caminho: PathBuf,
        resumo: String,
        avisos: Vec<String>,
    },
    MudarPasta {
        pasta: PathBuf,
        existente: Option<String>,
    },
}

enum Acao {
    FazerBackup,
    #[cfg(feature = "completa")]
    AbrirBackups,
    PedirRestauracao(PathBuf),
    VerificarImportacao,
    PedirMudancaPasta(PathBuf),
    Confirmar,
    Cancelar,
    Exportar,
}

fn tamanho(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

fn absoluto(caminho: PathBuf) -> PathBuf {
    std::path::absolute(&caminho).unwrap_or(caminho)
}

impl DevHub {
    fn salvar_configuracoes(&mut self, novas: Configuracoes) -> bool {
        match configuracoes::salvar(&novas) {
            Ok(()) => {
                self.configuracoes = novas;
                true
            }
            Err(e) => {
                self.mensagem = format!("Erro ao salvar as configurações: {}", e);
                false
            }
        }
    }

    /// Aplica a escala da interface quando ela muda.
    pub(super) fn aplicar_interface(&mut self, ctx: &egui::Context) {
        let escala = escala_efetiva(
            self.configuracoes.interface.escala,
            ctx.screen_rect().size() * ctx.zoom_factor(),
        );
        if (escala - self.tela_dados.escala_aplicada).abs() > 0.001 {
            ctx.set_zoom_factor(escala);
            self.tela_dados.escala_aplicada = escala;
        }
    }

    /// Cria o backup automático quando o intervalo configurado passou.
    pub(super) fn manter_backup(&mut self) {
        let instante = agora();
        if self.bloqueio.is_some() || instante < self.tela_dados.proxima_verificacao {
            return;
        }
        self.tela_dados.proxima_verificacao = instante + VERIFICAR_BACKUP;
        let prefs = self.configuracoes.backup.clone();
        if !prefs.automatico {
            return;
        }
        let pasta = armazenamento::pasta_dados();
        if !backup::precisa_automatico(&pasta, prefs.intervalo_horas, instante) {
            return;
        }
        match backup::criar(&pasta, &self.dados, Tipo::Automatico, instante) {
            Ok(_) => {
                backup::podar_automaticos(&pasta, prefs.manter);
            }
            Err(e) => self.mensagem = format!("Falha no backup automático: {}", e),
        }
    }

    /// Troca os dados em memória (restauração, importação ou nova pasta) e
    /// limpa estados de tela que apontavam para os dados antigos.
    pub(super) fn trocar_dados(&mut self, mut novos: Dados) {
        if let Some(ativa) = novos.sessao_ativa.as_mut() {
            ativa.recuperar();
        }
        self.dados = novos;
        self.selecionado = None;
        self.confirmar_exclusao = false;
        self.kanban = Default::default();
        self.diario = Default::default();
        self.caderno = Default::default();
        self.exportador = Default::default();
        self.alterado = false;
    }

    pub(super) fn secao_dados(&mut self, ui: &mut egui::Ui) {
        let mut acao = None;
        let pasta_atual = absoluto(armazenamento::pasta_dados());
        let backups = self.lista_backups(&pasta_atual);

        self.cartao_interface(ui);
        ui.add_space(12.0);

        // ----- Pasta de dados -----
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "PASTA DE DADOS");
            ui.label(format!("Pasta atual: {}", pasta_atual.display()));
            ui.weak(format!(
                "Arquivo: {}",
                pasta_atual.join(armazenamento::ARQUIVO).display()
            ));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.tela_dados.nova_pasta)
                        .hint_text(texto_dica("Nova pasta (ex.: D:\\Dados\\FranksDevHub)"))
                        .desired_width(ui.available_width() - 150.0),
                );
                let pasta = self
                    .tela_dados
                    .nova_pasta
                    .trim()
                    .trim_matches('"')
                    .to_owned();
                if ui
                    .add_enabled(!pasta.is_empty(), egui::Button::new("Usar esta pasta"))
                    .clicked()
                {
                    acao = Some(Acao::PedirMudancaPasta(PathBuf::from(pasta)));
                }
            });
            if self.configuracoes.pasta_dados().is_some()
                && ui.button("Voltar a usar a pasta do aplicativo").clicked()
            {
                acao = Some(Acao::PedirMudancaPasta(configuracoes::pasta_base()));
            }
        });

        ui.add_space(12.0);

        // ----- Backups -----
        let mut prefs = self.configuracoes.backup.clone();
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "BACKUPS");
            ui.checkbox(&mut prefs.automatico, "Fazer backup automático");
            ui.add_enabled_ui(prefs.automatico, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("A cada").color(SECUNDARIO));
                    ui.add(
                        egui::DragValue::new(&mut prefs.intervalo_horas)
                            .range(1..=168)
                            .suffix(" h"),
                    );
                    ui.label(egui::RichText::new("manter os últimos").color(SECUNDARIO));
                    ui.add(egui::DragValue::new(&mut prefs.manter).range(1..=100));
                    ui.label(egui::RichText::new("automáticos").color(SECUNDARIO));
                });
            });
            ui.weak("Backups manuais e cópias de segurança nunca são apagados automaticamente.");
            ui.horizontal(|ui| {
                if botao_primario(ui, "Fazer backup agora").clicked() {
                    acao = Some(Acao::FazerBackup);
                }
                #[cfg(feature = "completa")]
                if ui.button("Abrir pasta de backups").clicked() {
                    acao = Some(Acao::AbrirBackups);
                }
            });

            ui.add_space(6.0);
            if backups.is_empty() {
                ui.weak("Nenhum backup ainda.");
            }
            for b in backups.iter().take(LIMITE_LISTA) {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&b.nome).monospace().size(12.0));
                    ui.weak(format!(
                        "{} · {} {} · {}",
                        b.tipo.texto(),
                        formatar_data(b.modificado),
                        formatar_hora(b.modificado),
                        tamanho(b.tamanho)
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Restaurar").clicked() {
                            acao = Some(Acao::PedirRestauracao(b.caminho.clone()));
                        }
                    });
                });
            }
            if backups.len() > LIMITE_LISTA {
                ui.weak(format!(
                    "e mais {} backup(s) na pasta.",
                    backups.len() - LIMITE_LISTA
                ));
            }
        });
        if prefs != self.configuracoes.backup {
            let mut novas = self.configuracoes.clone();
            novas.backup = prefs;
            self.salvar_configuracoes(novas);
        }

        ui.add_space(12.0);

        // ----- Importar e exportar -----
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "IMPORTAR E EXPORTAR");
            if ui.button("Exportar todos os dados (JSON)").clicked() {
                acao = Some(Acao::Exportar);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.tela_dados.caminho_importacao)
                        .hint_text(texto_dica("Caminho do arquivo .json a importar"))
                        .desired_width(ui.available_width() - 150.0),
                );
                let vazio = self.tela_dados.caminho_importacao.trim().is_empty();
                if ui
                    .add_enabled(!vazio, egui::Button::new("Verificar arquivo"))
                    .clicked()
                {
                    acao = Some(Acao::VerificarImportacao);
                }
            });
            ui.weak(
                "A importação substitui todos os dados atuais. Antes disso, uma cópia de \
                 segurança dos dados atuais é criada automaticamente.",
            );
        });

        // ----- Confirmação -----
        if let Some(pendente) = &self.tela_dados.confirmar {
            ui.add_space(12.0);
            if std::mem::take(&mut self.tela_dados.rolar) {
                ui.scroll_to_cursor(Some(egui::Align::Center));
            }
            cartao(ui, |ui| {
                ui.set_width(ui.available_width());
                rotulo_secao(ui, "CONFIRMAÇÃO");
                match pendente {
                    Pendente::Restaurar { caminho, resumo } => {
                        ui.label(format!(
                            "Restaurar o backup {}?",
                            caminho.file_name().unwrap_or_default().to_string_lossy()
                        ));
                        ui.weak(format!("Conteúdo do backup: {}", resumo));
                        ui.weak(format!(
                            "Os dados atuais ({}) serão guardados antes em uma cópia de segurança.",
                            validacao::resumo(&self.dados)
                        ));
                    }
                    Pendente::Importar {
                        caminho,
                        resumo,
                        avisos,
                    } => {
                        ui.label(format!("Importar {}?", caminho.display()));
                        ui.weak(format!("Conteúdo do arquivo: {}", resumo));
                        for aviso in avisos {
                            ui.colored_label(DESTAQUE, format!("Aviso: {}", aviso));
                        }
                        ui.weak(format!(
                            "Os dados atuais ({}) serão substituídos e guardados antes em uma \
                             cópia de segurança.",
                            validacao::resumo(&self.dados)
                        ));
                    }
                    Pendente::MudarPasta { pasta, existente } => {
                        ui.label(format!("Usar a pasta {}?", pasta.display()));
                        match existente {
                            None => ui.weak(
                                "Os dados atuais serão copiados para a nova pasta. \
                                 Nada será apagado da pasta atual.",
                            ),
                            Some(resumo) => ui.colored_label(
                                DESTAQUE,
                                format!(
                                    "A pasta já contém dados ({}). Eles passarão a ser usados; \
                                     os dados atuais continuam intactos na pasta antiga.",
                                    resumo
                                ),
                            ),
                        };
                    }
                }
                ui.horizontal(|ui| {
                    if botao_primario(ui, "Confirmar").clicked() {
                        acao = Some(Acao::Confirmar);
                    }
                    if ui.button("Cancelar").clicked() {
                        acao = Some(Acao::Cancelar);
                    }
                });
            });
        }

        if let Some(erro) = &self.tela_dados.erro {
            ui.add_space(8.0);
            ui.colored_label(ERRO, erro);
        }

        if let Some(acao) = acao {
            self.executar_acao_dados(acao, &pasta_atual);
        }
    }

    fn cartao_interface(&mut self, ui: &mut egui::Ui) {
        let mut interface = self.configuracoes.interface.clone();
        cartao(ui, |ui| {
            ui.set_width(ui.available_width());
            rotulo_secao(ui, "INTERFACE");
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Tamanho da interface").color(SECUNDARIO));
                for (valor, texto) in ESCALAS {
                    if ui
                        .selectable_label((interface.escala - valor).abs() < 0.001, texto)
                        .clicked()
                    {
                        interface.escala = valor;
                    }
                }
            });
            ui.weak("Em janelas pequenas, o tamanho é reduzido automaticamente para caber.");
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Página inicial").color(SECUNDARIO));
                let atual = PAGINAS
                    .iter()
                    .find(|(k, _)| *k == interface.pagina_inicial)
                    .map_or("Dashboard", |(_, t)| *t);
                egui::ComboBox::from_id_salt("pagina_inicial")
                    .selected_text(atual)
                    .show_ui(ui, |ui| {
                        for (chave, texto) in PAGINAS {
                            ui.selectable_value(
                                &mut interface.pagina_inicial,
                                chave.to_string(),
                                texto,
                            );
                        }
                    });
            });
        });
        if interface != self.configuracoes.interface {
            let mut novas = self.configuracoes.clone();
            novas.interface = interface;
            if self.salvar_configuracoes(novas) {
                self.mensagem = "Preferências de interface salvas.".into();
            }
        }
    }

    fn lista_backups(&mut self, pasta: &std::path::Path) -> Vec<backup::InfoBackup> {
        if let Some((quando, origem, lista)) = &self.tela_dados.backups
            && origem == pasta
            && quando.elapsed() < std::time::Duration::from_secs(3)
        {
            return lista.clone();
        }
        let lista = backup::listar(pasta);
        self.tela_dados.backups = Some((
            std::time::Instant::now(),
            pasta.to_path_buf(),
            lista.clone(),
        ));
        lista
    }

    fn executar_acao_dados(&mut self, acao: Acao, pasta_atual: &std::path::Path) {
        self.tela_dados.erro = None;
        self.tela_dados.backups = None;
        let instante = agora();
        match acao {
            Acao::Cancelar => self.tela_dados.confirmar = None,
            Acao::FazerBackup => {
                self.salvar_rascunho_pendente();
                match backup::criar(pasta_atual, &self.dados, Tipo::Manual, instante) {
                    Ok(c) => self.mensagem = format!("Backup criado: {}", c.display()),
                    Err(e) => self.tela_dados.erro = Some(e),
                }
            }
            #[cfg(feature = "completa")]
            Acao::AbrirBackups => {
                let pasta = backup::pasta_backups(pasta_atual);
                if let Err(e) = std::fs::create_dir_all(&pasta) {
                    self.tela_dados.erro = Some(e.to_string());
                    return;
                }
                if let Err(e) = ferramentas::abrir(
                    Ferramenta::Explorer,
                    &pasta.display().to_string(),
                    &self.configuracoes.ferramentas,
                ) {
                    self.tela_dados.erro = Some(e);
                }
            }
            Acao::Exportar => {
                self.salvar_rascunho_pendente();
                match backup::exportar(&self.dados, instante) {
                    Ok(c) => self.mensagem = format!("Dados exportados para {}", c.display()),
                    Err(e) => self.tela_dados.erro = Some(e),
                }
            }
            Acao::PedirRestauracao(caminho) => match backup::ler(&caminho) {
                Ok(d) => {
                    self.tela_dados.confirmar = Some(Pendente::Restaurar {
                        caminho,
                        resumo: validacao::resumo(&d),
                    });
                    self.tela_dados.rolar = true;
                }
                Err(e) => self.tela_dados.erro = Some(format!("Backup inválido: {}", e)),
            },
            Acao::VerificarImportacao => {
                let caminho =
                    PathBuf::from(self.tela_dados.caminho_importacao.trim().trim_matches('"'));
                match backup::ler(&caminho) {
                    Ok(d) => {
                        self.tela_dados.confirmar = Some(Pendente::Importar {
                            caminho,
                            resumo: validacao::resumo(&d),
                            avisos: validacao::validar(&d).avisos,
                        });
                        self.tela_dados.rolar = true;
                    }
                    Err(e) => self.tela_dados.erro = Some(format!("Arquivo inválido: {}", e)),
                }
            }
            Acao::PedirMudancaPasta(pasta) => {
                let pasta = absoluto(pasta);
                if pasta == pasta_atual {
                    self.tela_dados.erro = Some("Essa já é a pasta de dados atual.".into());
                    return;
                }
                match armazenamento::verificar_pasta(&pasta) {
                    Ok(existente) => {
                        self.tela_dados.confirmar = Some(Pendente::MudarPasta {
                            pasta,
                            existente: existente.as_ref().map(validacao::resumo),
                        });
                        self.tela_dados.rolar = true;
                    }
                    Err(e) => self.tela_dados.erro = Some(e),
                }
            }
            Acao::Confirmar => {
                if let Some(pendente) = self.tela_dados.confirmar.take() {
                    self.salvar_rascunho_pendente();
                    if let Err(e) = self.confirmar_pendente(pendente, pasta_atual, instante) {
                        self.tela_dados.erro = Some(e);
                    }
                }
            }
        }
    }

    /// Grava o texto de anotação que ainda aguardava o salvamento automático.
    fn salvar_rascunho_pendente(&mut self) {
        self.salvar_rascunho_anotacao(true);
    }

    fn confirmar_pendente(
        &mut self,
        pendente: Pendente,
        pasta_atual: &std::path::Path,
        instante: i64,
    ) -> Result<(), String> {
        match pendente {
            Pendente::Restaurar { caminho, .. } => {
                let novos = backup::ler(&caminho)?;
                let copia = backup::substituir(
                    pasta_atual,
                    &self.dados,
                    &novos,
                    Tipo::AntesRestauracao,
                    instante,
                )?;
                self.trocar_dados(novos);
                self.mensagem = format!(
                    "Backup restaurado. Cópia dos dados anteriores: {}",
                    copia.display()
                );
            }
            Pendente::Importar { caminho, .. } => {
                let novos = backup::ler(&caminho)?;
                let copia = backup::substituir(
                    pasta_atual,
                    &self.dados,
                    &novos,
                    Tipo::AntesImportacao,
                    instante,
                )?;
                self.trocar_dados(novos);
                self.tela_dados.caminho_importacao.clear();
                self.mensagem = format!(
                    "Dados importados. Cópia dos dados anteriores: {}",
                    copia.display()
                );
            }
            Pendente::MudarPasta { pasta, .. } => {
                // Verifica de novo: a pasta pode ter mudado desde a confirmação.
                let existente = armazenamento::verificar_pasta(&pasta)?;
                let usando_existentes = existente.is_some();
                if !usando_existentes {
                    armazenamento::salvar_em(&pasta.join(armazenamento::ARQUIVO), &self.dados)
                        .map_err(|e| format!("Não foi possível copiar os dados: {}", e))?;
                }
                let mut novas = self.configuracoes.clone();
                novas.pasta_dados = if pasta == absoluto(configuracoes::pasta_base()) {
                    String::new()
                } else {
                    pasta.display().to_string()
                };
                if !self.salvar_configuracoes(novas) {
                    return Err("As configurações não puderam ser salvas.".into());
                }
                armazenamento::definir_pasta_dados(self.configuracoes.pasta_dados());
                if let Some(dados) = existente {
                    self.trocar_dados(dados);
                }
                self.tela_dados.nova_pasta.clear();
                self.tela_dados.proxima_verificacao = 0;
                self.mensagem = if usando_existentes {
                    format!("Usando os dados de {}", pasta.display())
                } else {
                    format!("Dados copiados para {}", pasta.display())
                };
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escala_se_ajusta_a_janela() {
        // Janela grande: vale a escala escolhida.
        assert_eq!(escala_efetiva(1.5, egui::vec2(1920.0, 1040.0)), 1.5);
        // Janela mínima: volta para 100% para caber.
        assert_eq!(escala_efetiva(1.5, egui::vec2(850.0, 600.0)), 1.0);
        // Meio-termo: reduz só o necessário.
        let e = escala_efetiva(1.5, egui::vec2(1100.0, 900.0));
        assert!((e - 1100.0 / 850.0).abs() < 0.001);
        // Escalas menores que 100% nunca são aumentadas.
        assert_eq!(escala_efetiva(0.9, egui::vec2(850.0, 600.0)), 0.9);
    }
}
