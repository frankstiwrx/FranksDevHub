#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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

#[path = "../comandos.rs"]
mod comandos;

#[path = "../configuracoes.rs"]
mod configuracoes;

#[path = "../contexto.rs"]
mod contexto;

#[path = "../desempenho.rs"]
mod desempenho;

#[cfg(feature = "completa")]
#[path = "../ferramentas.rs"]
mod ferramentas;

// Git por linha de comando: na interface completa, só `url_navegador` é
// usado; o restante atende o terminal da edição completa.
#[cfg(feature = "completa")]
#[allow(dead_code)]
#[path = "../git.rs"]
mod git;

#[path = "../git_local/mod.rs"]
mod git_local;

#[cfg(feature = "completa")]
#[path = "../sistema.rs"]
mod sistema;

#[path = "../retomada.rs"]
mod retomada;

#[path = "../validacao.rs"]
mod validacao;

#[path = "../gui/mod.rs"]
mod gui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let leitura = configuracoes::carregar();

    // Uma falha de leitura abre o modo de recuperação, sem gravar nada.
    let carregamento = match leitura.configuracoes.pasta_dados() {
        Some(pasta) if !pasta.is_dir() => {
            armazenamento::definir_pasta_dados(Some(pasta.clone()));
            Err(format!(
                "A pasta de dados configurada não foi encontrada: {}",
                pasta.display()
            ))
        }
        pasta => {
            armazenamento::definir_pasta_dados(pasta);
            armazenamento::carregar().map_err(|e| e.to_string())
        }
    };

    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([850.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        &format!("FranksDevHub {}", modelo::EDICAO),
        opcoes,
        Box::new(move |cc| {
            gui::configurar_tema(&cc.egui_ctx);

            Ok(Box::new(gui::DevHub::new(carregamento, leitura)))
        }),
    )
}
