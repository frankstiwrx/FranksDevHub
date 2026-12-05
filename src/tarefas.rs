use crate::modelo::{Projeto, StatusTarefa, Tarefa};
use crate::projetos::listar_projetos;
use crate::terminal::*;

// Menu de gerenciamento
pub fn gerenciar_tarefas(projetos: &mut [Projeto]) -> bool {
    if projetos.is_empty() {
        println!("Nenhum projeto cadastrado.");
        return false;
    }

    listar_projetos(projetos);

    let Some(id) = ler_id() else {
        return false;
    };

    let Some(projeto) = projetos.iter_mut().find(|p| p.id == id) else {
        println!("Projeto não encontrado.");
        return false;
    };

    println!("\n--- TAREFAS: {} ---", projeto.nome);
    println!(
        "Concluídas: {}/{}",
        projeto.tarefas_concluidas(),
        projeto.tarefas.len()
    );

    println!("Progresso: {:.1}%", projeto.progresso_tarefas());

    println!("\n[1] Cadastrar tarefa");
    println!("[2] Listar tarefas");
    println!("[3] Editar tarefa");
    println!("[4] Alterar status");
    println!("[5] Remover tarefa");
    println!("[6] Visualizar roadmap");
    println!("[0] Voltar");

    let Some(opcao) = ler_texto("Escolha uma opção:") else {
        return false;
    };

    match opcao.as_str() {
        "1" => cadastrar_tarefa(projeto),
        "2" => {
            listar_tarefas(projeto);
            false
        }
        "3" => editar_tarefa(projeto),
        "4" => alterar_status(projeto),
        "5" => remover_tarefa(projeto),
        "6" => {
            visualizar_roadmap(projeto);
            false
        }
        "0" => false,
        _ => {
            println!("Opção inválida.");
            false
        }
    }
}

// Cadastrar tarefa
fn cadastrar_tarefa(projeto: &mut Projeto) -> bool {
    let Some(titulo) = ler_texto("Título da tarefa:") else {
        return false;
    };

    if titulo.is_empty() {
        println!("Título inválido.");
        return false;
    }

    let Some(descricao) = ler_texto("Descrição:") else {
        return false;
    };

    let Some(etapa) = ler_texto("Etapa do roadmap:") else {
        return false;
    };

    let Some(prioridade) = ler_prioridade() else {
        return false;
    };

    let id = projeto.proximo_id_tarefa.max(1);

    let Some(proximo_id) = id.checked_add(1) else {
        println!("Limite de identificadores atingido.");
        return false;
    };

    let tarefa = Tarefa {
        id,
        titulo,
        descricao,
        etapa,
        prioridade,
        status: StatusTarefa::Pendente,
    };

    projeto.tarefas.push(tarefa);
    projeto.proximo_id_tarefa = proximo_id;

    println!("Tarefa cadastrada!");
    true
}

// Exibir tarefa
fn exibir_tarefa(tarefa: &Tarefa) {
    println!("\n[{}] {}", tarefa.id, tarefa.titulo);
    println!("Descrição: {}", tarefa.descricao);
    println!("Etapa: {}", tarefa.etapa);
    println!("Prioridade: {}", tarefa.prioridade.texto());
    println!("Status: {}", tarefa.status.texto());
}

// Listar tarefas
fn listar_tarefas(projeto: &Projeto) {
    println!("\n--- TAREFAS ---");

    if projeto.tarefas.is_empty() {
        println!("Nenhuma tarefa cadastrada.");
        return;
    }

    for tarefa in &projeto.tarefas {
        exibir_tarefa(tarefa);
    }
}

// Ler identificador
fn ler_id_tarefa() -> Option<u32> {
    let texto = ler_texto("Digite o ID da tarefa:")?;

    match texto.parse::<u32>() {
        Ok(id) => Some(id),
        Err(_) => {
            println!("ID inválido.");
            None
        }
    }
}

// Editar tarefa
fn editar_tarefa(projeto: &mut Projeto) -> bool {
    listar_tarefas(projeto);

    let Some(id) = ler_id_tarefa() else {
        return false;
    };

    let Some(tarefa) = projeto.tarefas.iter_mut().find(|t| t.id == id) else {
        println!("Tarefa não encontrada.");
        return false;
    };

    let Some(titulo) = ler_texto("Novo título:") else {
        return false;
    };

    if titulo.is_empty() {
        println!("Título inválido.");
        return false;
    }

    let Some(descricao) = ler_texto("Nova descrição:") else {
        return false;
    };

    let Some(etapa) = ler_texto("Nova etapa:") else {
        return false;
    };

    let Some(prioridade) = ler_prioridade() else {
        return false;
    };

    tarefa.titulo = titulo;
    tarefa.descricao = descricao;
    tarefa.etapa = etapa;
    tarefa.prioridade = prioridade;

    println!("Tarefa atualizada!");
    true
}

// Alterar status
fn alterar_status(projeto: &mut Projeto) -> bool {
    listar_tarefas(projeto);

    let Some(id) = ler_id_tarefa() else {
        return false;
    };

    let Some(tarefa) = projeto.tarefas.iter_mut().find(|t| t.id == id) else {
        println!("Tarefa não encontrada.");
        return false;
    };

    println!("\n[1] Pendente");
    println!("[2] Em andamento");
    println!("[3] Bloqueada");
    println!("[4] Concluída");

    let Some(opcao) = ler_texto("Novo status:") else {
        return false;
    };

    tarefa.status = match opcao.as_str() {
        "1" => StatusTarefa::Pendente,
        "2" => StatusTarefa::EmAndamento,
        "3" => StatusTarefa::Bloqueada,
        "4" => StatusTarefa::Concluida,
        _ => {
            println!("Status inválido.");
            return false;
        }
    };

    println!("Status atualizado!");
    true
}

// Remover tarefa
fn remover_tarefa(projeto: &mut Projeto) -> bool {
    listar_tarefas(projeto);

    let Some(id) = ler_id_tarefa() else {
        return false;
    };

    let Some(posicao) = projeto.tarefas.iter().position(|t| t.id == id) else {
        println!("Tarefa não encontrada.");
        return false;
    };

    println!("Remover: {}", projeto.tarefas[posicao].titulo);

    let Some(confirmacao) = ler_texto("Confirmar? [s/n]") else {
        return false;
    };

    if !confirmacao.eq_ignore_ascii_case("s") {
        println!("Remoção cancelada.");
        return false;
    }

    projeto.tarefas.remove(posicao);

    println!("Tarefa removida!");
    true
}

// Visualizar roadmap
fn visualizar_roadmap(projeto: &Projeto) {
    println!("\n--- ROADMAP: {} ---", projeto.nome);

    if projeto.tarefas.is_empty() {
        println!("Roadmap vazio.");
        return;
    }

    let mut etapas: Vec<&str> = Vec::new();

    for tarefa in &projeto.tarefas {
        let etapa = tarefa.etapa.as_str();

        if !etapas.contains(&etapa) {
            etapas.push(etapa);
        }
    }

    for etapa in etapas {
        let nome_etapa = if etapa.is_empty() { "Sem etapa" } else { etapa };

        println!("\n=== {} ===", nome_etapa);

        for tarefa in &projeto.tarefas {
            if tarefa.etapa == etapa {
                let marcador = match tarefa.status {
                    StatusTarefa::Pendente => "[ ]",
                    StatusTarefa::EmAndamento => "[>]",
                    StatusTarefa::Bloqueada => "[!]",
                    StatusTarefa::Concluida => "[X]",
                };

                println!("{} {}", marcador, tarefa.titulo);
            }
        }
    }

    println!(
        "\nProgresso geral das tarefas: {:.1}%",
        projeto.progresso_tarefas()
    );
}
