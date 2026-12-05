use crate::modelo::Projeto;
use crate::terminal::*;

// Cadastrar projeto
pub fn cadastrar_projeto(projetos: &mut Vec<Projeto>, id: u32) -> bool {
    let Some(nome) = ler_texto("Nome do projeto:") else {
        return false;
    };

    if nome.is_empty() {
        println!("O nome não pode ser vazio.");
        return false;
    }

    let Some(linguagem) = ler_texto("Linguagem:") else {
        return false;
    };

    let Some(descricao) = ler_texto("Descrição:") else {
        return false;
    };

    let Some(repositorio) = ler_texto("URL do repositório:") else {
        return false;
    };

    let Some(diretorio) = ler_texto("Diretório local:") else {
        return false;
    };

    let Some(status) = ler_status() else {
        return false;
    };

    let Some(prioridade) = ler_prioridade() else {
        return false;
    };

    let projeto = Projeto {
        id,
        nome,
        linguagem,
        descricao,
        repositorio,
        diretorio,
        status,
        prioridade,
        ..Projeto::default()
    };

    projetos.push(projeto);

    println!("Projeto cadastrado!");
    true
}

// Exibir resumo
fn exibir_resumo(projeto: &Projeto) {
    println!(
        "[{}] {} | {} | {} | {}%",
        projeto.id,
        projeto.nome,
        projeto.linguagem,
        projeto.status.texto(),
        projeto.progresso
    );
}

// Listar projetos
pub fn listar_projetos(projetos: &[Projeto]) {
    println!("\n--- PROJETOS ---");

    if projetos.is_empty() {
        println!("Nenhum projeto cadastrado.");
        return;
    }

    for projeto in projetos {
        exibir_resumo(projeto);
    }
}

// Exibir detalhes
fn exibir_detalhes(projeto: &Projeto) {
    println!("\n================================");
    println!("ID: {}", projeto.id);
    println!("Nome: {}", projeto.nome);
    println!("Linguagem: {}", projeto.linguagem);
    println!("Descrição: {}", projeto.descricao);
    println!("Status: {}", projeto.status.texto());
    println!("Prioridade: {}", projeto.prioridade.texto());
    println!("Repositório: {}", projeto.repositorio);
    println!("Diretório: {}", projeto.diretorio);
    println!("Última atividade: {}", projeto.ultima_atividade);
    println!("Próximo passo: {}", projeto.proximo_passo);
    println!("Progresso: {}%", projeto.progresso);
    println!("================================");
}

// Visualizar projeto
pub fn visualizar_projeto(projetos: &[Projeto]) {
    listar_projetos(projetos);

    let Some(id) = ler_id() else {
        return;
    };

    match projetos.iter().find(|p| p.id == id) {
        Some(projeto) => exibir_detalhes(projeto),
        None => println!("Projeto não encontrado."),
    }
}

// Atualizar um campo de texto
fn atualizar_texto(campo: &mut String, mensagem: &str) -> bool {
    match ler_texto(mensagem) {
        Some(valor) => {
            *campo = valor;
            true
        }
        None => false,
    }
}

// Editar projeto
pub fn editar_projeto(projetos: &mut [Projeto]) -> bool {
    listar_projetos(projetos);

    let Some(id) = ler_id() else {
        return false;
    };

    let Some(projeto) = projetos.iter_mut().find(|p| p.id == id) else {
        println!("Projeto não encontrado.");
        return false;
    };

    exibir_detalhes(projeto);

    println!("\n--- EDITAR PROJETO ---");
    println!("[1] Nome");
    println!("[2] Linguagem");
    println!("[3] Descrição");
    println!("[4] Status");
    println!("[5] Prioridade");
    println!("[6] Repositório");
    println!("[7] Diretório");
    println!("[8] Última atividade");
    println!("[9] Próximo passo");
    println!("[10] Progresso");
    println!("[0] Voltar");

    let Some(opcao) = ler_texto("Escolha o atributo:") else {
        return false;
    };

    let alterado = match opcao.as_str() {
        "1" => match ler_texto("Novo nome:") {
            Some(nome) if !nome.is_empty() => {
                projeto.nome = nome;
                true
            }
            _ => {
                println!("Nome inválido.");
                false
            }
        },
        "2" => atualizar_texto(&mut projeto.linguagem, "Nova linguagem:"),
        "3" => atualizar_texto(&mut projeto.descricao, "Nova descrição:"),
        "4" => {
            if let Some(status) = ler_status() {
                projeto.status = status;
                true
            } else {
                false
            }
        }
        "5" => {
            if let Some(prioridade) = ler_prioridade() {
                projeto.prioridade = prioridade;
                true
            } else {
                false
            }
        }
        "6" => atualizar_texto(&mut projeto.repositorio, "Nova URL:"),
        "7" => atualizar_texto(&mut projeto.diretorio, "Novo diretório:"),
        "8" => atualizar_texto(&mut projeto.ultima_atividade, "Última atividade realizada:"),
        "9" => atualizar_texto(&mut projeto.proximo_passo, "Próximo passo:"),
        "10" => {
            if let Some(progresso) = ler_progresso() {
                projeto.progresso = progresso;
                true
            } else {
                false
            }
        }
        "0" => false,
        _ => {
            println!("Opção inválida.");
            false
        }
    };

    if alterado {
        println!("Projeto atualizado!");
    }

    alterado
}

// Remover projeto
pub fn remover_projeto(projetos: &mut Vec<Projeto>) -> bool {
    listar_projetos(projetos);

    let Some(id) = ler_id() else {
        return false;
    };

    let Some(posicao) = projetos.iter().position(|p| p.id == id) else {
        println!("Projeto não encontrado.");
        return false;
    };

    println!("Remover: {}", projetos[posicao].nome);

    let Some(confirmacao) = ler_texto("Confirmar remoção? [s/n]") else {
        return false;
    };

    if !confirmacao.eq_ignore_ascii_case("s") {
        println!("Remoção cancelada.");
        return false;
    }

    projetos.remove(posicao);

    println!("Projeto removido!");
    true
}

// Pesquisar projetos
pub fn pesquisar_projetos(projetos: &[Projeto]) {
    let Some(termo) = ler_texto("Pesquisar:") else {
        return;
    };

    let termo = termo.to_lowercase();

    let mut encontrados = 0;

    for projeto in projetos {
        if projeto.nome.to_lowercase().contains(&termo)
            || projeto.linguagem.to_lowercase().contains(&termo)
            || projeto.descricao.to_lowercase().contains(&termo)
        {
            exibir_resumo(projeto);
            encontrados += 1;
        }
    }

    println!("Projetos encontrados: {}", encontrados);
}

// Filtrar projetos por status
pub fn filtrar_projetos(projetos: &[Projeto]) {
    let Some(status) = ler_status() else {
        return;
    };

    let mut encontrados = 0;

    println!("\n--- {} ---", status.texto());

    for projeto in projetos {
        if projeto.status == status {
            exibir_resumo(projeto);
            encontrados += 1;
        }
    }

    println!("Projetos encontrados: {}", encontrados);
}
