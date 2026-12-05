use std::io;

mod modelo;
mod armazenamento;

use modelo::Projeto;

fn main() {
    let mut dados = match armazenamento::carregar() {
        Ok(dados) => dados,
        Err(erro) => {
            println!("Erro ao carregar projetos: {}", erro);
            return;
        }
    };

    let mut alteracao_pendente = false;

    exibir_cabecalho();

    loop {
        exibir_quantidade(dados.projetos.len());
        exibir_menu();

        let Some(opcao) = ler_texto("Escolha uma opção:") else {
            break;
        };

        let alterado = match opcao.as_str() {
            "1" => {
                if cadastrar_projeto(
                    &mut dados.projetos,
                    dados.proximo_id,
                ) {
                    dados.proximo_id += 1;
                    true
                } else {
                    false
                }
            }
            "2" => {
                listar_projetos(&dados.projetos);
                false
            }
            "3" => editar_projeto(&mut dados.projetos),
            "4" => remover_projeto(&mut dados.projetos),
            "0" => break,
            _ => {
                println!("Opção inválida.");
                false
            }
        };

        if alterado {
            alteracao_pendente = true;

            match armazenamento::salvar(&dados) {
                Ok(()) => {
                    println!("Dados salvos!");
                    alteracao_pendente = false;
                }
                Err(erro) => {
                    println!("Erro ao salvar: {}", erro);
                }
            }
        }
    }

    if alteracao_pendente {
        if let Err(erro) = armazenamento::salvar(&dados) {
            println!("Atenção: alterações não salvas: {}", erro);
        }
    }

    println!("Encerrando FranksDevHub...");
}

// Cabeçalho
fn exibir_cabecalho() {
    println!("==========================");
    println!("      FRANKS DEV HUB");
    println!("==========================");
}

// Quantidade de projetos
fn exibir_quantidade(quantidade: usize) {
    println!("\nProjetos cadastrados: {}", quantidade);
}

// Menu principal
fn exibir_menu() {
    println!("\n[1] Cadastrar projeto");
    println!("[2] Listar projetos");
    println!("[3] Editar projeto");
    println!("[4] Remover projeto");
    println!("[0] Sair");
}

// Entrada de texto
fn ler_texto(mensagem: &str) -> Option<String> {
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

// Entrada de ID
fn ler_id() -> Option<u32> {
    let texto = ler_texto("Digite o ID do projeto:")?;

    match texto.parse::<u32>() {
        Ok(id) => Some(id),
        Err(_) => {
            println!("ID inválido.");
            None
        }
    }
}

// Cadastrar projeto
fn cadastrar_projeto(projetos: &mut Vec<Projeto>, id: u32) -> bool {
    let Some(nome) = ler_texto("Nome do projeto:") else {
        return false;
    };

    if nome.is_empty() {
        println!("O nome não pode ser vazio.");
        return false;
    }

    let projeto = Projeto { id, nome };

    projetos.push(projeto);

    println!("Projeto cadastrado com sucesso!");
    true
}

// Listar projetos
fn listar_projetos(projetos: &[Projeto]) {
    println!("\n--- PROJETOS ---");

    if projetos.is_empty() {
        println!("Nenhum projeto cadastrado.");
        return;
    }

    for projeto in projetos {
        println!("[{}] {}", projeto.id, projeto.nome);
    }
}

// Editar projeto
fn editar_projeto(projetos: &mut [Projeto]) -> bool {
    listar_projetos(projetos);

    let Some(id) = ler_id() else {
        return false;
    };

    if let Some(projeto) = projetos
        .iter_mut()
        .find(|p| p.id == id)
    {
        let Some(nome) = ler_texto("Novo nome:") else {
            return false;
        };

        if nome.is_empty() {
            println!("O nome não pode ser vazio.");
            return false;
        }

        projeto.nome = nome;

        println!("Projeto atualizado!");
        true
    } else {
        println!("Projeto não encontrado.");
        false
    }
}

// Remover projeto
fn remover_projeto(projetos: &mut Vec<Projeto>) -> bool {
    listar_projetos(projetos);

    let Some(id) = ler_id() else {
        return false;
    };

    if let Some(posicao) = projetos
        .iter()
        .position(|p| p.id == id)
    {
        projetos.remove(posicao);

        println!("Projeto removido!");
        true
    } else {
        println!("Projeto não encontrado.");
        false
    }
}
