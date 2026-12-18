//! Cliques simulados na interface real, sem janela: cada quadro é desenhado
//! por `DevHub::desenhar` e os botões são localizados pela árvore de
//! acessibilidade. Os dados são fictícios e ficam numa pasta temporária.

use super::{DevHub, Pagina};
use eframe::egui;
use std::path::PathBuf;

const DADOS: &str = r#"{
  "versao_dados": 2,
  "projetos": [{
    "id": 1, "nome": "Projeto Fictício", "linguagem": "Rust", "descricao": "Teste",
    "status": "EmDesenvolvimento", "prioridade": "Alta", "repositorio": "",
    "diretorio": "", "ultima_atividade": "", "proximo_passo": "", "progresso": 10,
    "tarefas": [], "proximo_id_tarefa": 1,
    "comandos": [
      {"id": 1, "categoria": "Desenvolvimento", "titulo": "Rodar", "comando": "cargo run",
       "pasta": "", "observacao": ""},
      {"id": 2, "categoria": "Instalacao", "titulo": "Baixar", "comando": "cargo fetch",
       "pasta": "", "observacao": ""}
    ],
    "proximo_id_comando": 3
  }],
  "proximo_id": 2,
  "sessoes": [
    {"id": 1, "projeto_id": 1, "inicio": 1000, "fim": 4600, "duracao": 3600,
     "manual": false,
     "notas": {"atividades": "a", "dificuldades": "", "decisoes": "",
               "onde_paramos": "aqui", "proximos_passos": ""}}
  ],
  "proximo_id_sessao": 2,
  "sessao_ativa": null,
  "anotacoes": [],
  "proximo_id_anotacao": 1
}"#;

struct Janela {
    ctx: egui::Context,
    hub: DevHub,
    pasta: PathBuf,
    tamanho: egui::Vec2,
    densidade: f32,
}

impl Janela {
    fn nova(nome: &str) -> Self {
        let pasta = std::env::temp_dir().join(format!(
            "franksdevhub_interface_{}_{}",
            nome,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        crate::armazenamento::definir_pasta_dados(Some(pasta.clone()));

        let dados = serde_json::from_str(DADOS).unwrap();
        let leitura = crate::configuracoes::Leitura {
            configuracoes: Default::default(),
            corrompido_salvo_em: None,
        };
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        super::tema::aplicar(&ctx);
        Self {
            ctx,
            hub: DevHub::new(Ok(dados), leitura),
            pasta,
            tamanho: egui::vec2(1400.0, 2000.0),
            densidade: 1.0,
        }
    }

    fn quadro(&mut self, eventos: Vec<egui::Event>) -> egui::FullOutput {
        let mut entrada = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.tamanho)),
            events: eventos,
            ..Default::default()
        };
        entrada
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.densidade);
        let hub = &mut self.hub;
        self.ctx.run(entrada, |ctx| hub.desenhar(ctx))
    }

    /// Centro do botão com o texto indicado, em pontos.
    fn localizar(&mut self, rotulo: &str) -> egui::Pos2 {
        // Dois quadros para o layout assentar.
        self.quadro(Vec::new());
        let saida = self.quadro(Vec::new());
        let arvore = saida
            .platform_output
            .accesskit_update
            .expect("acessibilidade");
        let (_, no) = arvore
            .nodes
            .iter()
            .find(|(_, no)| no.label() == Some(rotulo))
            .unwrap_or_else(|| panic!("botão \"{rotulo}\" não encontrado"));
        let r = no.bounds().expect("limites do botão");
        // Os limites vêm em pontos, como os eventos do ponteiro.
        egui::pos2(((r.x0 + r.x1) / 2.0) as f32, ((r.y0 + r.y1) / 2.0) as f32)
    }

    /// Clica no botão e devolve o texto copiado, se houver.
    fn clicar(&mut self, rotulo: &str) -> Option<String> {
        let p = self.localizar(rotulo);
        let botao = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut copiado = None;
        for eventos in [
            vec![egui::Event::PointerMoved(p)],
            vec![botao(true)],
            vec![botao(false)],
            Vec::new(),
        ] {
            for c in self.quadro(eventos).platform_output.commands {
                if let egui::OutputCommand::CopyText(t) = c {
                    copiado = Some(t);
                }
            }
        }
        copiado
    }
}

impl Drop for Janela {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.pasta);
    }
}

// Um só teste: a pasta de dados é global ao processo.
#[test]
fn botoes_alinhados_a_direita_respondem() {
    // Janela alta em densidade 1 e a janela maximizada de uma tela 1920x1080
    // com escala de 132% do Windows.
    for (tamanho, densidade) in [((1400.0, 2000.0), 1.0), ((1456.0, 819.0), 1.32)] {
        let mut j = Janela::nova("botoes");
        j.tamanho = egui::vec2(tamanho.0, tamanho.1);
        j.densidade = densidade;
        verificar_botoes(&mut j);
        if tamanho.1 > 1500.0 {
            // A biblioteca fica no fim da página: só cabe na janela alta.
            verificar_biblioteca(&mut j);
        }
    }
}

fn verificar_botoes(j: &mut Janela) {
    j.hub.pagina = Pagina::Dashboard;
    j.clicar("Abrir diário >");
    assert_eq!(j.hub.pagina, Pagina::Sessoes, "Abrir diário no dashboard");

    j.hub.pagina = Pagina::Dashboard;
    j.clicar("Git local >");
    assert_eq!(j.hub.pagina, Pagina::Git, "Git local no dashboard");

    j.hub.pagina = Pagina::Contexto;
    j.clicar("Desmarcar todas");
    assert!(!j.hub.exportador_tem_opcao_marcada(), "Desmarcar todas");
    j.clicar("Marcar todas");
    assert!(j.hub.exportador_tem_opcao_marcada(), "Marcar todas");

    j.clicar("Salvar arquivo");
    assert!(
        j.hub.mensagem.starts_with("Contexto salvo em"),
        "Salvar arquivo: {}",
        j.hub.mensagem
    );
    let contexto = j.clicar("Copiar para a área de transferência");
    assert!(
        contexto.is_some_and(|t| t.contains("Comandos do projeto")),
        "Copiar contexto: {}",
        j.hub.mensagem
    );
}

/// "Copiar todos" e "Copiar selecionados" seguem a ordem da tela (por categoria).
fn verificar_biblioteca(j: &mut Janela) {
    j.hub.pagina = Pagina::Projetos;
    j.hub.selecionado = Some(1);
    let todos = j.clicar("Copiar todos").expect("Copiar todos");
    let instalacao = todos.find("cargo fetch").unwrap();
    let desenvolvimento = todos.find("cargo run").unwrap();
    assert!(instalacao < desenvolvimento, "ordem por categoria: {todos}");

    j.hub.biblioteca.selecionar_todos(&[1, 2]);
    let selecionados = j
        .clicar("Copiar selecionados (2)")
        .expect("Copiar selecionados");
    assert_eq!(selecionados, todos);
}
