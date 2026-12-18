use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::SystemTime;

use crate::modelo::Dados;
use crate::validacao;

pub const ARQUIVO: &str = "projetos.json";
const PASTA_EXPORTACOES: &str = "exportacoes";

/// Pasta onde ficam os dados. `None` = pasta do aplicativo.
static PASTA_DADOS: RwLock<Option<PathBuf>> = RwLock::new(None);

pub fn definir_pasta_dados(pasta: Option<PathBuf>) {
    if let Ok(mut atual) = PASTA_DADOS.write() {
        *atual = pasta;
    }
}

pub fn pasta_dados() -> PathBuf {
    PASTA_DADOS
        .read()
        .ok()
        .and_then(|p| p.clone())
        .unwrap_or_else(crate::configuracoes::pasta_base)
}

pub fn caminho_dados() -> PathBuf {
    pasta_dados().join(ARQUIVO)
}

pub fn pasta_exportacoes() -> PathBuf {
    pasta_dados().join(PASTA_EXPORTACOES)
}

/// Carrega os dados da pasta atual. Um arquivo de formato antigo ganha antes
/// uma cópia exata em `backups/` (ele será regravado no formato atual na
/// próxima gravação); se a cópia falhar, nada é carregado nem gravado.
pub fn carregar() -> Result<Dados, Box<dyn Error>> {
    let caminho = caminho_dados();
    crate::backup::preservar_antes_da_migracao(
        &pasta_dados(),
        &caminho,
        crate::sessoes::agora(),
    )?;
    carregar_de(&caminho)
}

pub fn salvar(dados: &Dados) -> Result<(), Box<dyn Error>> {
    salvar_em(&caminho_dados(), dados)
}

/// Verifica uma pasta candidata a nova pasta de dados. Retorna `Ok(None)` se
/// ela ainda não tem dados, `Ok(Some(..))` com os dados válidos que ela já
/// contém, ou um erro se a pasta não existir ou os dados forem inválidos.
pub fn verificar_pasta(pasta: &Path) -> Result<Option<Dados>, String> {
    if !pasta.is_dir() {
        return Err(format!("Pasta não encontrada: {}", pasta.display()));
    }
    let arquivo = pasta.join(ARQUIVO);
    if !arquivo.exists() {
        return Ok(None);
    }
    carregar_de(&arquivo)
        .map(Some)
        .map_err(|e| format!("A pasta já contém dados inválidos: {}", e))
}

// ----- Proteção contra sobrescrita -----
//
// Ao ler ou gravar um arquivo de dados, guardamos a data de modificação e o
// tamanho. Antes de gravar de novo, conferimos: se outro programa (ou outra
// janela do FranksDevHub, ou o terminal) alterou o arquivo nesse meio tempo,
// a gravação é recusada com `Conflito` em vez de apagar as alterações dele.

#[derive(Clone, Copy, PartialEq, Debug)]
struct Marca {
    modificado: Option<SystemTime>,
    tamanho: u64,
}

/// Estado conhecido de cada arquivo (`None` = o arquivo não existia).
static MARCAS: Mutex<Option<HashMap<PathBuf, Option<Marca>>>> = Mutex::new(None);

/// O arquivo de dados foi alterado fora desta instância desde a última leitura.
#[derive(Debug)]
pub struct Conflito;

impl fmt::Display for Conflito {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "O arquivo de dados foi alterado por outro programa ou outra janela do \
             FranksDevHub desde a última leitura. Nada foi gravado para não perder \
             essas alterações.",
        )
    }
}

impl Error for Conflito {}

pub fn eh_conflito(erro: &(dyn Error + 'static)) -> bool {
    erro.downcast_ref::<Conflito>().is_some()
}

fn chave(caminho: &Path) -> PathBuf {
    std::path::absolute(caminho).unwrap_or_else(|_| caminho.to_path_buf())
}

fn marca_atual(caminho: &Path) -> Option<Marca> {
    let meta = fs::metadata(caminho).ok()?;
    Some(Marca {
        modificado: meta.modified().ok(),
        tamanho: meta.len(),
    })
}

/// Registra o estado atual do arquivo como o estado conhecido.
pub fn registrar_estado_de(caminho: &Path) {
    if let Ok(mut marcas) = MARCAS.lock() {
        marcas
            .get_or_insert_with(HashMap::new)
            .insert(chave(caminho), marca_atual(caminho));
    }
}

fn conferir(caminho: &Path) -> Result<(), Conflito> {
    let Ok(marcas) = MARCAS.lock() else {
        return Ok(());
    };
    match marcas.as_ref().and_then(|m| m.get(&chave(caminho))) {
        Some(conhecida) if *conhecida != marca_atual(caminho) => Err(Conflito),
        _ => Ok(()),
    }
}

/// Lê os dados do arquivo. Um arquivo inexistente gera dados vazios;
/// qualquer outra falha é devolvida para que o arquivo não seja sobrescrito.
pub fn carregar_de(caminho: &Path) -> Result<Dados, Box<dyn Error>> {
    let dados = match fs::read_to_string(caminho) {
        Ok(conteudo) => interpretar(&conteudo)?,
        Err(erro) if erro.kind() == io::ErrorKind::NotFound => Dados::default(),
        Err(erro) => return Err(erro.into()),
    };
    registrar_estado_de(caminho);
    Ok(dados)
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

/// Grava os dados, recusando com `Conflito` se o arquivo foi alterado fora
/// desta instância desde a última leitura ou gravação.
pub fn salvar_em(caminho: &Path, dados: &Dados) -> Result<(), Box<dyn Error>> {
    conferir(caminho)?;
    salvar_em_sem_conferir(caminho, dados)
}

/// Grava sem conferir conflitos. Use somente depois que o usuário decidiu
/// manter a versão desta janela e a versão do disco já foi preservada.
pub fn salvar_em_sem_conferir(caminho: &Path, dados: &Dados) -> Result<(), Box<dyn Error>> {
    let json = serde_json::to_string_pretty(dados)?;
    gravar_atomico(caminho, json.as_bytes())?;
    registrar_estado_de(caminho);
    Ok(())
}

/// Grava um arquivo na pasta `exportacoes` (dentro da pasta de dados).
pub fn salvar_exportacao(nome: &str, conteudo: &str) -> Result<PathBuf, Box<dyn Error>> {
    salvar_exportacao_em(&pasta_exportacoes(), nome, conteudo)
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
    fn detecta_alteracao_externa_antes_de_gravar() {
        let pasta = pasta_temporaria("conflito");
        let caminho = pasta.join(ARQUIVO);
        let mut dados = Dados::default();
        salvar_em(&caminho, &dados).unwrap();

        // Gravações seguidas da mesma instância não geram conflito.
        dados.proximo_id = 5;
        salvar_em(&caminho, &dados).unwrap();
        carregar_de(&caminho).unwrap();
        salvar_em(&caminho, &dados).unwrap();

        // Outro programa altera o arquivo (tamanho diferente).
        let externo = r#"{"projetos": [{"id": 1, "nome": "Do terminal"}], "proximo_id": 2}"#;
        fs::write(&caminho, externo).unwrap();
        let erro = salvar_em(&caminho, &dados).err().unwrap();
        assert!(eh_conflito(erro.as_ref()));
        assert_eq!(fs::read_to_string(&caminho).unwrap(), externo);

        // Após decidir manter a versão desta janela, a gravação é permitida.
        salvar_em_sem_conferir(&caminho, &dados).unwrap();
        salvar_em(&caminho, &dados).unwrap();

        // Recarregar também resolve: o novo estado passa a ser o conhecido.
        fs::write(&caminho, externo).unwrap();
        assert!(salvar_em(&caminho, &dados).is_err());
        let lidos = carregar_de(&caminho).unwrap();
        assert_eq!(lidos.projetos[0].nome, "Do terminal");
        salvar_em(&caminho, &lidos).unwrap();
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn arquivo_removido_externamente_e_conflito() {
        let pasta = pasta_temporaria("conflito_removido");
        let caminho = pasta.join(ARQUIVO);
        salvar_em(&caminho, &Dados::default()).unwrap();
        fs::remove_file(&caminho).unwrap();
        assert!(salvar_em(&caminho, &Dados::default()).is_err());
        fs::remove_dir_all(pasta).unwrap();
    }

    #[test]
    fn verifica_nova_pasta_de_dados() {
        let pasta = pasta_temporaria("nova_pasta");
        assert!(verificar_pasta(&pasta.join("nao_existe")).is_err());
        assert!(verificar_pasta(&pasta).unwrap().is_none());

        let mut dados = Dados::default();
        dados.projetos.push(crate::modelo::Projeto {
            id: 1,
            nome: "Existente".into(),
            ..Default::default()
        });
        salvar_em(&pasta.join(ARQUIVO), &dados).unwrap();
        let lidos = verificar_pasta(&pasta).unwrap().unwrap();
        assert_eq!(lidos.projetos[0].nome, "Existente");

        fs::write(pasta.join(ARQUIVO), "invalido").unwrap();
        assert!(verificar_pasta(&pasta).unwrap_err().contains("inválidos"));
        fs::remove_dir_all(pasta).unwrap();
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
