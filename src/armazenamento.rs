use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::modelo::Dados;

const ARQUIVO: &str = "projetos.json";

pub fn carregar() -> Result<Dados, Box<dyn Error>> {
    carregar_de(Path::new(ARQUIVO))
}

pub fn salvar(dados: &Dados) -> Result<(), Box<dyn Error>> {
    salvar_em(Path::new(ARQUIVO), dados)
}

/// Lê os dados do arquivo. Um arquivo inexistente gera dados vazios;
/// qualquer outra falha é devolvida para que o arquivo não seja sobrescrito.
pub fn carregar_de(caminho: &Path) -> Result<Dados, Box<dyn Error>> {
    match fs::read_to_string(caminho) {
        Ok(conteudo) => {
            let dados = serde_json::from_str(&conteudo)?;
            Ok(dados)
        }
        Err(erro) if erro.kind() == io::ErrorKind::NotFound => Ok(Dados::default()),
        Err(erro) => Err(erro.into()),
    }
}

/// Grava em um arquivo temporário e só então substitui o original.
pub fn salvar_em(caminho: &Path, dados: &Dados) -> Result<(), Box<dyn Error>> {
    let json = serde_json::to_string_pretty(dados)?;

    let mut temporario = caminho.as_os_str().to_owned();
    temporario.push(".tmp");
    let temporario = Path::new(&temporario);

    {
        let mut arquivo = fs::File::create(temporario)?;
        arquivo.write_all(json.as_bytes())?;
        arquivo.sync_all()?;
    }

    fs::rename(temporario, caminho)?;

    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{NotasSessao, Sessao};
    use std::path::PathBuf;

    fn pasta_temporaria(nome: &str) -> PathBuf {
        let pasta = std::env::temp_dir().join(format!(
            "franksdevhub_teste_{}_{}",
            nome,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&pasta);
        fs::create_dir_all(&pasta).unwrap();
        pasta
    }

    #[test]
    fn arquivo_inexistente_gera_dados_vazios() {
        let pasta = pasta_temporaria("inexistente");
        let dados = carregar_de(&pasta.join("projetos.json")).unwrap();
        assert!(dados.projetos.is_empty());
        assert_eq!(dados.proximo_id, 1);
        assert_eq!(dados.proximo_id_sessao, 1);
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn carrega_json_de_versao_anterior() {
        let pasta = pasta_temporaria("legado");
        let caminho = pasta.join("projetos.json");
        let legado = r#"{
          "projetos": [{
            "id": 1, "nome": "Antigo", "linguagem": "Rust", "descricao": "",
            "status": "EmDesenvolvimento", "prioridade": "Alta",
            "repositorio": "", "diretorio": "", "ultima_atividade": "x",
            "proximo_passo": "y", "progresso": 40,
            "tarefas": [{"id": 1, "titulo": "T", "descricao": "", "etapa": "",
                         "prioridade": "Media", "status": "Bloqueada"}],
            "proximo_id_tarefa": 2
          }],
          "proximo_id": 2
        }"#;
        fs::write(&caminho, legado).unwrap();

        let dados = carregar_de(&caminho).unwrap();
        assert_eq!(dados.projetos.len(), 1);
        assert_eq!(dados.projetos[0].tarefas.len(), 1);
        assert!(dados.sessoes.is_empty());
        assert!(dados.sessao_ativa.is_none());
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn salva_e_recarrega_sessoes() {
        let pasta = pasta_temporaria("ida_volta");
        let caminho = pasta.join("projetos.json");
        let mut dados = Dados::default();
        dados.sessoes.push(Sessao {
            id: 1,
            projeto_id: 3,
            inicio: 1_000,
            fim: 4_600,
            duracao: 3_000,
            manual: true,
            notas: NotasSessao {
                onde_paramos: "Tela de sessões".into(),
                ..Default::default()
            },
        });
        dados.proximo_id_sessao = 2;

        salvar_em(&caminho, &dados).unwrap();
        let lidos = carregar_de(&caminho).unwrap();
        assert_eq!(lidos.sessoes.len(), 1);
        assert_eq!(lidos.sessoes[0].duracao, 3_000);
        assert_eq!(lidos.sessoes[0].notas.onde_paramos, "Tela de sessões");
        assert_eq!(lidos.proximo_id_sessao, 2);
        assert!(!pasta.join("projetos.json.tmp").exists());
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn json_corrompido_gera_erro_sem_sobrescrever() {
        let pasta = pasta_temporaria("corrompido");
        let caminho = pasta.join("projetos.json");
        fs::write(&caminho, "{ corrompido").unwrap();

        assert!(carregar_de(&caminho).is_err());
        assert_eq!(fs::read_to_string(&caminho).unwrap(), "{ corrompido");
        fs::remove_dir_all(pasta).unwrap();
    }
}
