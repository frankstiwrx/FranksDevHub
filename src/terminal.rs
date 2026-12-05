use std::io;

use crate::modelo::{Prioridade, Status};

pub fn exibir_cabecalho() {
    println!("================================");
    println!("         FRANKS DEV HUB");
    println!("             v0.5.0");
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
