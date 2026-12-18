#[allow(dead_code)]
mod anotacoes;
#[allow(dead_code)]
mod armazenamento;
#[allow(dead_code)]
mod backup;
#[allow(dead_code)] // biblioteca usada pela interface gráfica
mod comandos;
#[allow(dead_code)]
mod configuracoes;
mod contexto;
#[cfg(feature = "completa")]
#[allow(dead_code)]
mod ferramentas;
#[cfg(feature = "completa")]
#[allow(dead_code)]
mod git;
#[allow(dead_code)]
mod git_local;
mod modelo;
mod projetos;
#[allow(dead_code)]
mod seguranca;
#[allow(dead_code)]
mod sessoes;
#[cfg(feature = "completa")]
#[allow(dead_code)]
mod sistema;
mod tarefas;
mod terminal;
#[allow(dead_code)]
mod validacao;

use projetos::*;
use terminal::*;

fn main() {
    let leitura = configuracoes::carregar();
    if let Some(copia) = &leitura.corrompido_salvo_em {
        println!(
            "Configurações inválidas; cópia preservada em {}",
            copia.display()
        );
    }
    if let Some(pasta) = leitura.configuracoes.pasta_dados() {
        if !pasta.is_dir() {
            println!(
                "A pasta de dados configurada não foi encontrada: {}",
                pasta.display()
            );
            return;
        }
        armazenamento::definir_pasta_dados(Some(pasta));
    }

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
        exibir_menu(dados.projetos.len());

        let Some(opcao) = ler_texto("Escolha uma opção:") else {
            break;
        };

        let alterado = match opcao.as_str() {
            "1" => {
                if cadastrar_projeto(&mut dados.projetos, dados.proximo_id) {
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
            "3" => {
                visualizar_projeto(&dados.projetos);
                false
            }
            "4" => editar_projeto(&mut dados.projetos),
            "5" => {
                let removido = remover_projeto(&mut dados.projetos);
                if removido {
                    sessoes::remover_orfas(&mut dados);
                }
                removido
            }
            "6" => {
                pesquisar_projetos(&dados.projetos);
                false
            }
            "7" => {
                filtrar_projetos(&dados.projetos);
                false
            }

            "8" => tarefas::gerenciar_tarefas(&mut dados.projetos),
            "9" => {
                exibir_sessoes(&dados);
                false
            }
            "10" => {
                exibir_anotacoes(&dados);
                false
            }
            "11" => {
                exportar_contexto(&dados);
                false
            }
            "12" => {
                exibir_git(&dados);
                false
            }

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

    if alteracao_pendente && let Err(erro) = armazenamento::salvar(&dados) {
        println!("Atenção: alterações não salvas: {}", erro);
        // Guarda uma cópia para que nada se perca.
        match backup::criar(
            &armazenamento::pasta_dados(),
            &dados,
            backup::Tipo::Conflito,
            sessoes::agora(),
        ) {
            Ok(copia) => println!(
                "Uma cópia das suas alterações foi salva em {}",
                copia.display()
            ),
            Err(e) => println!("Não foi possível salvar uma cópia: {}", e),
        }
    }

    println!("Encerrando FranksDevHub...");
}
