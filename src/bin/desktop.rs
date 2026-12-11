#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

#[path = "../modelo.rs"]
mod modelo;

#[path = "../armazenamento.rs"]
mod armazenamento;

#[path = "../anotacoes.rs"]
mod anotacoes;

#[path = "../seguranca.rs"]
mod seguranca;

#[path = "../sessoes.rs"]
mod sessoes;

#[path = "../backup.rs"]
mod backup;

#[path = "../configuracoes.rs"]
mod configuracoes;

#[path = "../contexto.rs"]
mod contexto;

#[path = "../ferramentas.rs"]
mod ferramentas;

#[path = "../git.rs"]
mod git;

#[path = "../sistema.rs"]
mod sistema;

#[path = "../validacao.rs"]
mod validacao;

#[path = "../gui/mod.rs"]
mod gui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let leitura = configuracoes::carregar();
    if let Some(pasta) = leitura.configuracoes.pasta_dados() {
        armazenamento::definir_pasta_dados(Some(pasta));
    }
    let dados = match armazenamento::carregar() {
        Ok(dados) => dados,
        Err(erro) => {
            eprintln!("Erro ao carregar projetos: {}", erro);
            return Ok(());
        }
    };

    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([850.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "FranksDevHub",
        opcoes,
        Box::new(move |cc| {
            gui::configurar_tema(&cc.egui_ctx);

            Ok(Box::new(gui::DevHub::new(dados, leitura)))
        }),
    )
}
