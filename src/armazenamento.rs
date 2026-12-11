use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::modelo::Dados;
use crate::validacao;

const ARQUIVO: &str = "projetos.json";
const PASTA_EXPORTACOES: &str = "exportacoes";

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
        Ok(conteudo) => interpretar(&conteudo),
        Err(erro) if erro.kind() == io::ErrorKind::NotFound => Ok(Dados::default()),
        Err(erro) => Err(erro.into()),
    }
}

/// Converte o JSON em dados válidos: verifica o formato e a integridade e
/// corrige contadores atrasados.
pub fn interpretar(conteudo: &str) -> Result<Dados, Box<dyn Error>> {
    let mut dados: Dados = serde_json::from_str(conteudo)
        .map_err(|e| format!("Arquivo de dados inválido ou corrompido: {}", e))?;
    let relatorio = validacao::validar(&dados);
    if !relatorio.valido() {
        return Err(relatorio.erros.join(" ").into());
    }
    validacao::normalizar(&mut dados);
    Ok(dados)
}

/// Grava em um arquivo temporário e só então substitui o original, para que
/// uma falha no meio da escrita nunca deixe o arquivo pela metade.
pub fn gravar_atomico(caminho: &Path, conteudo: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut temporario = caminho.as_os_str().to_owned();
    temporario.push(".tmp");
    let temporario = PathBuf::from(temporario);

    {
        let mut arquivo = fs::File::create(&temporario)?;
        arquivo.write_all(conteudo)?;
        arquivo.sync_all()?;
    }

    fs::rename(&temporario, caminho)?;
    Ok(())
}

pub fn salvar_em(caminho: &Path, dados: &Dados) -> Result<(), Box<dyn Error>> {
    let json = serde_json::to_string_pretty(dados)?;
    gravar_atomico(caminho, json.as_bytes())
}

/// Grava um arquivo exportado na pasta `exportacoes` e devolve o caminho.
pub fn salvar_exportacao(nome: &str, conteudo: &str) -> Result<PathBuf, Box<dyn Error>> {
    salvar_exportacao_em(Path::new(PASTA_EXPORTACOES), nome, conteudo)
}

/// Nome de arquivo exportado, por exemplo `contexto_Hub_2026-12-09_143000.md`.
pub fn nome_arquivo(prefixo: &str, origem: &str, extensao: &str, agora: i64) -> String {
    use chrono::TimeZone;
    let data = chrono::Local
        .timestamp_opt(agora, 0)
        .single()
        .map(|d| d.format("%Y-%m-%d_%H%M%S").to_string())
        .unwrap_or_default();
    format!("{}_{}_{}.{}", prefixo, nome_seguro(origem), data, extensao)
}

/// Remove do nome caracteres que o Windows não aceita em arquivos.
pub fn nome_seguro(nome: &str) -> String {
    let limpo: String = nome
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c if c.is_whitespace() => '_',
            c => c,
        })
        .collect();
    let limpo = limpo.trim_matches(|c| c == '.' || c == '_');
    if limpo.is_empty() {
        "exportacao".to_owned()
    } else {
        limpo.chars().take(80).collect()
    }
}

pub fn salvar_exportacao_em(
    pasta: &Path,
    nome: &str,
    conteudo: &str,
) -> Result<PathBuf, Box<dyn Error>> {
    fs::create_dir_all(pasta)?;
    let caminho = pasta.join(nome);
    gravar_atomico(&caminho, conteudo.as_bytes())?;
    Ok(std::path::absolute(&caminho).unwrap_or(caminho))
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
        // Arquivo antigo é promovido ao formato atual.
        assert_eq!(dados.versao_dados, crate::modelo::VERSAO_DADOS);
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

    #[test]
    fn formato_mais_novo_nao_e_carregado() {
        let pasta = pasta_temporaria("formato_novo");
        let caminho = pasta.join("projetos.json");
        let conteudo = r#"{"versao_dados": 999, "projetos": [], "proximo_id": 1}"#;
        fs::write(&caminho, conteudo).unwrap();
        let erro = carregar_de(&caminho).err().unwrap().to_string();
        assert!(erro.contains("versão mais nova"));
        assert_eq!(fs::read_to_string(&caminho).unwrap(), conteudo);
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn ids_repetidos_nao_sao_carregados() {
        let erro = interpretar(
            r#"{"projetos": [{"id": 1, "nome": "a"}, {"id": 1, "nome": "b"}], "proximo_id": 2}"#,
        )
        .err()
        .unwrap()
        .to_string();
        assert!(erro.contains("repetidos"));
    }

    #[test]
    fn nomes_de_arquivo_seguros() {
        assert_eq!(nome_seguro("anotacoes Hub: v1/2?"), "anotacoes_Hub__v1_2");
        assert_eq!(nome_seguro("  ...  "), "exportacao");
        assert_eq!(nome_seguro("Diário"), "Diário");
    }

    #[test]
    fn exportacao_grava_arquivo() {
        let pasta = pasta_temporaria("exportacao");
        let destino = pasta.join("exportacoes");
        let caminho = salvar_exportacao_em(&destino, "notas.md", "# Título\n").unwrap();
        assert_eq!(fs::read_to_string(&caminho).unwrap(), "# Título\n");
        assert!(!destino.join("notas.md.tmp").exists());
        fs::remove_dir_all(pasta).unwrap();
    }
}
