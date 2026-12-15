use std::io;

use crate::anotacoes;
use crate::armazenamento;
use crate::contexto::{self, Formato, Modelo, Opcoes};
#[cfg(feature = "completa")]
use crate::git;
use crate::modelo::{Dados, Prioridade, Status};
use crate::sessoes;

pub fn exibir_cabecalho() {
    println!("================================");
    println!("         FRANKS DEV HUB");
    println!(
        "         {} v{}",
        crate::modelo::EDICAO,
        env!("CARGO_PKG_VERSION")
    );
    println!("================================");
}

pub fn exibir_menu(quantidade: usize) {
    println!("\nProjetos cadastrados: {}", quantidade);

    println!("\n[1] Cadastrar projeto");
    println!("[2] Listar projetos");
    println!("[3] Visualizar projeto");
    println!("[4] Editar projeto");
    println!("[5] Remover projeto");
    println!("[6] Pesquisar projetos");
    println!("[7] Filtrar por status");
    println!("[8] Gerenciar tarefas e roadmap");
    println!("[9] Diário de sessões");
    println!("[10] Caderno de anotações");
    println!("[11] Exportar contexto para IA");
    println!("[12] Situação do Git");
    println!("[0] Sair");
}

pub fn ler_texto(mensagem: &str) -> Option<String> {
    println!("{}", mensagem);

    let mut entrada = String::new();

    match io::stdin().read_line(&mut entrada) {
        Ok(0) => None,
        Ok(_) => Some(entrada.trim().to_string()),
        Err(erro) => {
            println!("Erro de leitura: {}", erro);
            None
        }
    }
}

pub fn ler_id() -> Option<u32> {
    let texto = ler_texto("Digite o ID do projeto:")?;

    match texto.parse::<u32>() {
        Ok(id) => Some(id),
        Err(_) => {
            println!("ID inválido.");
            None
        }
    }
}

pub fn ler_status() -> Option<Status> {
    println!("\n[1] Planejado");
    println!("[2] Em desenvolvimento");
    println!("[3] Pausado");
    println!("[4] Concluído");
    println!("[5] Cancelado");

    let opcao = ler_texto("Escolha o status:")?;

    match opcao.as_str() {
        "1" => Some(Status::Planejado),
        "2" => Some(Status::EmDesenvolvimento),
        "3" => Some(Status::Pausado),
        "4" => Some(Status::Concluido),
        "5" => Some(Status::Cancelado),
        _ => {
            println!("Status inválido.");
            None
        }
    }
}

pub fn ler_prioridade() -> Option<Prioridade> {
    println!("\n[1] Baixa");
    println!("[2] Média");
    println!("[3] Alta");
    println!("[4] Urgente");

    let opcao = ler_texto("Escolha a prioridade:")?;

    match opcao.as_str() {
        "1" => Some(Prioridade::Baixa),
        "2" => Some(Prioridade::Media),
        "3" => Some(Prioridade::Alta),
        "4" => Some(Prioridade::Urgente),
        _ => {
            println!("Prioridade inválida.");
            None
        }
    }
}

pub fn ler_progresso() -> Option<u8> {
    let texto = ler_texto("Progresso de 0 a 100:")?;

    match texto.parse::<u8>() {
        Ok(valor) if valor <= 100 => Some(valor),
        _ => {
            println!("Progresso inválido.");
            None
        }
    }
}

/// Resumo somente leitura do diário de sessões.
pub fn exibir_sessoes(dados: &Dados) {
    let agora = sessoes::agora();
    let nome = |id: u32| {
        dados
            .projetos
            .iter()
            .find(|p| p.id == id)
            .map_or("Projeto removido", |p| p.nome.as_str())
    };

    println!("\n--- DIÁRIO DE SESSÕES ---");

    if let Some(ativa) = &dados.sessao_ativa {
        println!(
            "Sessão {}: {} ({})",
            if ativa.em_execucao() {
                "em andamento"
            } else {
                "pausada"
            },
            nome(ativa.projeto_id),
            sessoes::formatar_cronometro(ativa.duracao(agora))
        );
    }

    let est = sessoes::estatisticas(&dados.sessoes, None, agora);
    println!(
        "Sessões: {} | Total: {} | Últimos 7 dias: {}",
        est.sessoes,
        sessoes::formatar_duracao(est.total),
        sessoes::formatar_duracao(est.ultimos_7_dias)
    );

    let lista = sessoes::filtrar(&dados.sessoes, &sessoes::Filtro::default(), agora);
    if lista.is_empty() {
        println!("Nenhuma sessão registrada.");
        return;
    }

    println!("\nSessões recentes:");
    for s in lista.into_iter().take(10) {
        println!(
            "{} {} | {} | {}",
            sessoes::formatar_data(s.inicio),
            sessoes::formatar_hora(s.inicio),
            nome(s.projeto_id),
            sessoes::formatar_duracao(s.duracao)
        );
        if !s.notas.onde_paramos.trim().is_empty() {
            println!("   Onde paramos: {}", s.notas.onde_paramos.trim());
        }
    }
}

/// Lista as anotações (fixadas primeiro) e oferece a exportação.
pub fn exibir_anotacoes(dados: &Dados) {
    println!("\n--- CADERNO DE ANOTAÇÕES ---");

    let lista = anotacoes::filtrar(&dados.anotacoes, &anotacoes::Filtro::default());
    if lista.is_empty() {
        println!("Nenhuma anotação registrada.");
        return;
    }

    for a in &lista {
        let projeto = dados
            .projetos
            .iter()
            .find(|p| p.id == a.projeto_id)
            .map_or("Projeto removido", |p| p.nome.as_str());
        println!(
            "{}[{}] {} | {} | {}",
            if a.fixada { "* " } else { "" },
            a.id,
            a.titulo,
            projeto,
            a.categoria.texto()
        );
    }

    println!("\n[1] Exportar em Markdown");
    println!("[2] Exportar em TXT");
    println!("[0] Voltar");

    let agora = sessoes::agora();
    let (conteudo, extensao) = match ler_texto("Escolha uma opção:").as_deref() {
        Some("1") => (
            anotacoes::exportar_markdown(&lista, &dados.projetos, agora),
            "md",
        ),
        Some("2") => (
            anotacoes::exportar_txt(&lista, &dados.projetos, agora),
            "txt",
        ),
        _ => return,
    };

    let nome = anotacoes::nome_exportacao("todas", extensao, agora);
    match armazenamento::salvar_exportacao(&nome, &conteudo) {
        Ok(caminho) => println!("Exportado para {}", caminho.display()),
        Err(erro) => println!("Erro ao exportar: {}", erro),
    }
}

/// Gera o contexto completo de um projeto e grava em `exportacoes`.
pub fn exportar_contexto(dados: &Dados) {
    if dados.projetos.is_empty() {
        println!("Nenhum projeto cadastrado.");
        return;
    }

    println!("\n--- EXPORTAR CONTEXTO PARA IA ---");
    for p in &dados.projetos {
        println!("[{}] {}", p.id, p.nome);
    }
    let Some(id) = ler_id() else {
        return;
    };

    for (i, m) in Modelo::TODOS.iter().enumerate() {
        println!("[{}] {}", i + 1, m.texto());
    }
    let Some(modelo) = ler_texto("Modelo:")
        .and_then(|t| t.parse::<usize>().ok())
        .and_then(|n| Modelo::TODOS.get(n.wrapping_sub(1)).copied())
    else {
        println!("Modelo inválido.");
        return;
    };

    for (i, f) in Formato::TODOS.iter().enumerate() {
        println!("[{}] {}", i + 1, f.texto());
    }
    let Some(formato) = ler_texto("Formato:")
        .and_then(|t| t.parse::<usize>().ok())
        .and_then(|n| Formato::TODOS.get(n.wrapping_sub(1)).copied())
    else {
        println!("Formato inválido.");
        return;
    };

    let agora = sessoes::agora();
    let Some(gerado) = contexto::montar(dados, id, &Opcoes::default(), modelo, agora) else {
        println!("Projeto não encontrado.");
        return;
    };
    let texto = contexto::renderizar(&gerado, formato);
    let origem = format!("{}_{}", gerado.projeto, modelo.chave());
    let nome = armazenamento::nome_arquivo("contexto", &origem, formato.extensao(), agora);

    match armazenamento::salvar_exportacao(&nome, &texto) {
        Ok(caminho) => println!("Contexto salvo em {}", caminho.display()),
        Err(erro) => println!("Erro ao salvar o contexto: {}", erro),
    }
    if gerado.linhas_omitidas > 0 {
        println!(
            "Atenção: {} linha(s) com possível credencial foram omitidas.",
            gerado.linhas_omitidas
        );
    }
}

/// Mostra branch, alterações pendentes e commits recentes (somente leitura).
/// Edição completa: consulta pelo programa `git`.
#[cfg(feature = "completa")]
pub fn exibir_git(dados: &Dados) {
    let projetos: Vec<_> = dados
        .projetos
        .iter()
        .filter(|p| !p.diretorio.trim().is_empty())
        .collect();
    if projetos.is_empty() {
        println!("Nenhum projeto com diretório local informado.");
        return;
    }

    println!("\n--- SITUAÇÃO DO GIT ---");
    for p in projetos {
        println!("\n{} ({})", p.nome, p.diretorio.trim());
        match git::consultar(&p.diretorio, sessoes::agora()) {
            Err(erro) => println!("   {}", erro),
            Ok(info) => {
                println!(
                    "   Branch: {} | Alterações pendentes: {}",
                    info.ramo.nome,
                    info.alteracoes.len()
                );
                if let Some(c) = info.commits.first() {
                    println!(
                        "   Último commit: {} {} - {}",
                        c.hash,
                        sessoes::formatar_data(c.data),
                        c.mensagem
                    );
                }
                if let Some(url) = info.url_navegador() {
                    println!("   Remoto: {}", url);
                }
            }
        }
    }
}

/// Edição Core: consulta pelo leitor Git local (sem programas externos).
#[cfg(not(feature = "completa"))]
pub fn exibir_git(dados: &Dados) {
    let projetos: Vec<_> = dados
        .projetos
        .iter()
        .filter(|p| !p.diretorio.trim().is_empty())
        .collect();
    if projetos.is_empty() {
        println!("Nenhum projeto com diretório local informado.");
        return;
    }

    println!("\n--- SITUAÇÃO DO GIT (leitura local) ---");
    for p in projetos {
        println!("\n{} ({})", p.nome, p.diretorio.trim());
        match crate::git_local::consultar(&p.diretorio, sessoes::agora()) {
            Err(erro) => println!("   {}", erro),
            Ok(info) => {
                let alteracoes = match &info.alteracoes {
                    Ok(a) => a.total().to_string(),
                    Err(e) => format!("indisponíveis ({})", e),
                };
                println!(
                    "   Branch: {} | Alterações pendentes: {}",
                    info.cabeca.texto(),
                    alteracoes
                );
                if let Some(c) = info.ultimo_commit() {
                    println!(
                        "   Último commit: {} {} - {}",
                        c.oid.curto(),
                        sessoes::formatar_data(c.data),
                        c.mensagem
                    );
                }
                let h = &info.historico;
                if h.contagens_completas {
                    println!(
                        "   Commits: hoje {} | 7 dias {} | 30 dias {}",
                        h.hoje, h.semana, h.mes
                    );
                }
            }
        }
    }
}
