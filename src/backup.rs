//! Backups, restauração, importação e exportação dos dados.
//!
//! Regra central: os dados atuais nunca são substituídos sem antes ganharem
//! uma cópia de segurança, e nenhum arquivo é aceito sem validação.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::TimeZone;

use crate::armazenamento::{self, ARQUIVO, gravar_atomico};
use crate::modelo::Dados;

pub const PASTA: &str = "backups";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo {
    Manual,
    Automatico,
    AntesRestauracao,
    AntesImportacao,
    Conflito,
    AntesMigracao,
}

impl Tipo {
    const TODOS: [Self; 6] = [
        Self::Manual,
        Self::Automatico,
        Self::AntesRestauracao,
        Self::AntesImportacao,
        Self::Conflito,
        Self::AntesMigracao,
    ];

    fn prefixo(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Automatico => "auto",
            Self::AntesRestauracao => "antes_restauracao",
            Self::AntesImportacao => "antes_importacao",
            Self::Conflito => "conflito",
            Self::AntesMigracao => "antes_migracao",
        }
    }

    pub fn texto(&self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Automatico => "Automático",
            Self::AntesRestauracao => "Antes de restaurar",
            Self::AntesImportacao => "Antes de importar",
            Self::Conflito => "Conflito de gravação",
            Self::AntesMigracao => "Antes da migração",
        }
    }

    fn de_nome(nome: &str) -> Option<Self> {
        Self::TODOS
            .into_iter()
            .find(|t| nome.starts_with(&format!("{}_", t.prefixo())))
    }
}

#[derive(Clone, Debug)]
pub struct InfoBackup {
    pub caminho: PathBuf,
    pub nome: String,
    pub tipo: Tipo,
    pub modificado: i64,
    pub tamanho: u64,
}

pub fn pasta_backups(pasta_dados: &Path) -> PathBuf {
    pasta_dados.join(PASTA)
}

fn carimbo(agora: i64) -> String {
    chrono::Local
        .timestamp_opt(agora, 0)
        .single()
        .map(|d| d.format("%Y-%m-%d_%H%M%S").to_string())
        .unwrap_or_else(|| agora.to_string())
}

fn novo_caminho(pasta_dados: &Path, tipo: Tipo, agora: i64) -> Result<PathBuf, String> {
    let pasta = pasta_backups(pasta_dados);
    fs::create_dir_all(&pasta)
        .map_err(|e| format!("Não foi possível criar a pasta de backups: {}", e))?;
    let base = format!("{}_{}", tipo.prefixo(), carimbo(agora));
    let mut caminho = pasta.join(format!("{}.json", base));
    let mut n = 2;
    while caminho.exists() {
        caminho = pasta.join(format!("{}_{}.json", base, n));
        n += 1;
    }
    Ok(caminho)
}

/// Copia um arquivo como está (mesmo inválido) para a pasta de backups.
pub fn copiar_arquivo(
    pasta_dados: &Path,
    origem: &Path,
    tipo: Tipo,
    agora: i64,
) -> Result<PathBuf, String> {
    let destino = novo_caminho(pasta_dados, tipo, agora)?;
    fs::copy(origem, &destino).map_err(|e| format!("Não foi possível copiar o arquivo: {}", e))?;
    Ok(destino)
}

/// Grava uma cópia dos dados na pasta de backups e devolve o caminho.
pub fn criar(pasta_dados: &Path, dados: &Dados, tipo: Tipo, agora: i64) -> Result<PathBuf, String> {
    let caminho = novo_caminho(pasta_dados, tipo, agora)?;
    let json = serde_json::to_string_pretty(dados).map_err(|e| e.to_string())?;
    gravar_atomico(&caminho, json.as_bytes())
        .map_err(|e| format!("Não foi possível gravar o backup: {}", e))?;
    Ok(caminho)
}

/// Backups existentes, do mais recente para o mais antigo.
pub fn listar(pasta_dados: &Path) -> Vec<InfoBackup> {
    let Ok(entradas) = fs::read_dir(pasta_backups(pasta_dados)) else {
        return Vec::new();
    };
    let mut lista: Vec<InfoBackup> = entradas
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().into_owned();
            if !nome.ends_with(".json") {
                return None;
            }
            let tipo = Tipo::de_nome(&nome)?;
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let modificado = meta
                .modified()
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs() as i64);
            Some(InfoBackup {
                caminho: e.path(),
                nome,
                tipo,
                modificado,
                tamanho: meta.len(),
            })
        })
        .collect();
    lista.sort_by(|a, b| b.modificado.cmp(&a.modificado).then(b.nome.cmp(&a.nome)));
    lista
}

/// Remove os backups automáticos mais antigos além da quantidade `manter`.
/// Backups manuais e de segurança nunca são removidos.
pub fn podar_automaticos(pasta_dados: &Path, manter: usize) -> usize {
    listar(pasta_dados)
        .into_iter()
        .filter(|b| b.tipo == Tipo::Automatico)
        .skip(manter.max(1))
        .filter(|b| fs::remove_file(&b.caminho).is_ok())
        .count()
}

/// Indica se já passou o intervalo desde o último backup automático.
pub fn precisa_automatico(pasta_dados: &Path, intervalo_horas: u32, agora: i64) -> bool {
    match listar(pasta_dados)
        .into_iter()
        .find(|b| b.tipo == Tipo::Automatico)
    {
        None => true,
        Some(ultimo) => agora - ultimo.modificado >= i64::from(intervalo_horas) * 3600,
    }
}

/// Lê e valida um arquivo de dados (backup ou importação).
pub fn ler(caminho: &Path) -> Result<Dados, String> {
    let conteudo = fs::read_to_string(caminho)
        .map_err(|e| format!("Não foi possível ler {}: {}", caminho.display(), e))?;
    armazenamento::interpretar(&conteudo).map_err(|e| e.to_string())
}

/// Substitui os dados atuais pelos novos, guardando antes uma cópia de
/// segurança dos atuais. Devolve o caminho dessa cópia.
pub fn substituir(
    pasta_dados: &Path,
    atuais: &Dados,
    novos: &Dados,
    tipo: Tipo,
    agora: i64,
) -> Result<PathBuf, String> {
    let copia = criar(pasta_dados, atuais, tipo, agora)?;
    armazenamento::salvar_em(&pasta_dados.join(ARQUIVO), novos)
        .map_err(|e| format!("Não foi possível gravar os dados: {}", e))?;
    Ok(copia)
}

/// Exporta todos os dados em JSON para a pasta de exportações.
pub fn exportar(dados: &Dados, agora: i64) -> Result<PathBuf, String> {
    let json = serde_json::to_string_pretty(dados).map_err(|e| e.to_string())?;
    let nome = armazenamento::nome_arquivo("dados", "franksdevhub", "json", agora);
    armazenamento::salvar_exportacao(&nome, &json).map_err(|e| e.to_string())
}

/// Renomeia um arquivo de dados que não pôde ser lido, para que ele nunca
/// seja sobrescrito. Devolve o novo caminho.
pub fn preservar_arquivo_invalido(caminho: &Path, agora: i64) -> Result<PathBuf, String> {
    let mut destino = caminho.as_os_str().to_owned();
    destino.push(format!(".corrompido-{}", carimbo(agora)));
    let destino = PathBuf::from(destino);
    fs::rename(caminho, &destino)
        .map_err(|e| format!("Não foi possível preservar o arquivo: {}", e))?;
    Ok(destino)
}

/// Formato declarado em um JSON de dados (`versao_dados`; ausente = 0).
/// `None` se o conteúdo não for um objeto JSON.
pub fn versao_do_conteudo(conteudo: &str) -> Option<u32> {
    let valor: serde_json::Value = serde_json::from_str(conteudo).ok()?;
    let objeto = valor.as_object()?;
    Some(
        objeto
            .get("versao_dados")
            .and_then(|v| v.as_u64())
            .map_or(0, |v| v.min(u64::from(u32::MAX)) as u32),
    )
}

/// Antes de um arquivo de formato antigo ser lido (e depois regravado no
/// formato atual), guarda uma cópia exata dele em `backups/`. Não faz nada
/// se o arquivo não existe, já está no formato atual ou já tem uma cópia
/// idêntica. Devolve o caminho da cópia criada.
pub fn preservar_antes_da_migracao(
    pasta_dados: &Path,
    caminho: &Path,
    agora: i64,
) -> Result<Option<PathBuf>, String> {
    let bytes = match fs::read(caminho) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Não foi possível ler {}: {}", caminho.display(), e)),
    };
    let conteudo = String::from_utf8_lossy(&bytes);
    // Conteúdo inválido fica para a validação normal (modo de recuperação).
    let Some(versao) = versao_do_conteudo(&conteudo) else {
        return Ok(None);
    };
    if versao >= crate::modelo::VERSAO_DADOS {
        return Ok(None);
    }
    let ja_existe = listar(pasta_dados)
        .iter()
        .filter(|b| b.tipo == Tipo::AntesMigracao && b.tamanho == bytes.len() as u64)
        .any(|b| fs::read(&b.caminho).is_ok_and(|c| c == bytes));
    if ja_existe {
        return Ok(None);
    }
    copiar_arquivo(pasta_dados, caminho, Tipo::AntesMigracao, agora)
        .map(Some)
        .map_err(|e| {
            format!(
                "Backup anterior à migração do formato {} falhou: {}",
                versao, e
            )
        })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::Projeto;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "franksdevhub_backup_{}_{}",
            nome,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn dados(nome: &str) -> Dados {
        let mut d = Dados::default();
        d.projetos.push(Projeto {
            id: 1,
            nome: nome.into(),
            ..Default::default()
        });
        d
    }

    #[test]
    fn cria_e_lista_backups() {
        let p = pasta("criar");
        assert!(listar(&p).is_empty());
        let a = criar(&p, &dados("A"), Tipo::Manual, 1_000).unwrap();
        let b = criar(&p, &dados("B"), Tipo::Manual, 1_000).unwrap();
        assert_ne!(a, b, "nomes iguais no mesmo segundo ganham sufixo");
        criar(&p, &dados("C"), Tipo::Automatico, 2_000).unwrap();
        fs::write(pasta_backups(&p).join("outro.json"), "{}").unwrap();
        fs::write(pasta_backups(&p).join("manual_x.txt"), "").unwrap();

        let lista = listar(&p);
        assert_eq!(lista.len(), 3);
        assert_eq!(lista.iter().filter(|b| b.tipo == Tipo::Manual).count(), 2);
        assert!(lista.iter().all(|b| b.tamanho > 0));
        assert_eq!(ler(&a).unwrap().projetos[0].nome, "A");
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn poda_somente_automaticos() {
        let p = pasta("podar");
        for i in 0..5 {
            criar(&p, &dados("auto"), Tipo::Automatico, 10_000 + i * 60).unwrap();
        }
        criar(&p, &dados("manual"), Tipo::Manual, 1).unwrap();
        criar(&p, &dados("seg"), Tipo::AntesRestauracao, 2).unwrap();

        assert_eq!(podar_automaticos(&p, 2), 3);
        let lista = listar(&p);
        let autos: Vec<_> = lista
            .iter()
            .filter(|b| b.tipo == Tipo::Automatico)
            .collect();
        assert_eq!(autos.len(), 2);
        // Ficam os mais recentes (maior carimbo no nome).
        assert!(
            autos
                .iter()
                .all(|b| b.nome.contains(&carimbo(10_180)) || b.nome.contains(&carimbo(10_240)))
        );
        assert_eq!(lista.len(), 4);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn intervalo_do_backup_automatico() {
        let p = pasta("intervalo");
        let agora = crate::sessoes::agora();
        assert!(precisa_automatico(&p, 24, agora));
        criar(&p, &dados("a"), Tipo::Automatico, agora).unwrap();
        assert!(!precisa_automatico(&p, 24, agora));
        assert!(precisa_automatico(&p, 24, agora + 25 * 3600));
        assert!(precisa_automatico(&p, 0, agora));
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn substituir_preserva_copia_dos_atuais() {
        let p = pasta("substituir");
        armazenamento::salvar_em(&p.join(ARQUIVO), &dados("Atual")).unwrap();

        let copia = substituir(
            &p,
            &dados("Atual"),
            &dados("Novo"),
            Tipo::AntesRestauracao,
            5,
        )
        .unwrap();
        assert!(
            copia
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("antes_restauracao_")
        );
        assert_eq!(ler(&copia).unwrap().projetos[0].nome, "Atual");
        assert_eq!(
            armazenamento::carregar_de(&p.join(ARQUIVO))
                .unwrap()
                .projetos[0]
                .nome,
            "Novo"
        );
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn rejeita_arquivos_invalidos() {
        let p = pasta("invalido");
        let ruim = p.join("ruim.json");
        fs::write(&ruim, "{ nao e json").unwrap();
        assert!(ler(&ruim).is_err());
        let repetido = p.join("repetido.json");
        fs::write(
            &repetido,
            r#"{"projetos": [{"id": 1}, {"id": 1}], "proximo_id": 2}"#,
        )
        .unwrap();
        assert!(ler(&repetido).unwrap_err().contains("repetidos"));
        assert!(ler(&p.join("nao_existe.json")).is_err());
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn copia_arquivo_sem_interpretar() {
        let p = pasta("copiar");
        let origem = p.join("qualquer.json");
        fs::write(&origem, "conteudo bruto").unwrap();
        let destino = copiar_arquivo(&p, &origem, Tipo::Conflito, 7).unwrap();
        assert!(
            destino
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("conflito_")
        );
        assert_eq!(fs::read_to_string(destino).unwrap(), "conteudo bruto");
        assert_eq!(listar(&p)[0].tipo, Tipo::Conflito);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn preserva_arquivo_invalido() {
        let p = pasta("preservar");
        let arquivo = p.join(ARQUIVO);
        fs::write(&arquivo, "quebrado").unwrap();
        let destino = preservar_arquivo_invalido(&arquivo, 0).unwrap();
        assert!(!arquivo.exists());
        assert_eq!(fs::read_to_string(destino).unwrap(), "quebrado");
        fs::remove_dir_all(p).unwrap();
    }
}

/// Migração do formato 1 (v0.14–v0.15) para o 2 (v0.16) com arquivos fictícios.
#[cfg(test)]
mod testes_migracao {
    use super::*;
    use crate::armazenamento::{carregar_de, salvar_em_sem_conferir};
    use serde_json::Value;

    /// Arquivo no formato 1 exatamente como a v0.15 o gravaria.
    const FORMATO_1: &str = r#"{
  "versao_dados": 1,
  "projetos": [
    {
      "id": 1, "nome": "Projeto Fictício", "linguagem": "Rust",
      "descricao": "Descrição com acentuação: ção, ã, é.",
      "status": "EmDesenvolvimento", "prioridade": "Alta",
      "repositorio": "https://exemplo.invalid/repo.git",
      "diretorio": "C:\\exemplo\\projeto", "ultima_atividade": "Tela X",
      "proximo_passo": "Revisar Y", "progresso": 40,
      "tarefas": [
        {"id": 1, "titulo": "Modelo", "descricao": "d", "etapa": "v1",
         "prioridade": "Urgente", "status": "Concluida"},
        {"id": 3, "titulo": "Tela", "descricao": "", "etapa": "v2",
         "prioridade": "Baixa", "status": "Bloqueada"}
      ],
      "proximo_id_tarefa": 4
    },
    {
      "id": 2, "nome": "Outro", "linguagem": "", "descricao": "",
      "status": "Pausado", "prioridade": "Media", "repositorio": "",
      "diretorio": "", "ultima_atividade": "", "proximo_passo": "",
      "progresso": 0, "tarefas": [], "proximo_id_tarefa": 1
    }
  ],
  "proximo_id": 3,
  "sessoes": [
    {"id": 1, "projeto_id": 1, "inicio": 1000, "fim": 4600, "duracao": 3000,
     "manual": false,
     "notas": {"atividades": "a", "dificuldades": "b", "decisoes": "c",
               "onde_paramos": "Parei no teste Z", "proximos_passos": "Fazer W"}}
  ],
  "proximo_id_sessao": 2,
  "sessao_ativa": {
    "projeto_id": 2, "inicio": 5000, "acumulado": 120,
    "em_execucao_desde": null, "ultimo_registro": 5120, "interrompida": false,
    "notas": {"atividades": "", "dificuldades": "", "decisoes": "",
              "onde_paramos": "pausado", "proximos_passos": ""}
  },
  "anotacoes": [
    {"id": 7, "projeto_id": 1, "titulo": "Fixada", "conteudo": "linha 1\nlinha 2",
     "categoria": "Arquitetura", "fixada": true, "criada_em": 10,
     "atualizada_em": 20}
  ],
  "proximo_id_anotacao": 8
}"#;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "franksdevhub_migracao_{}_{}",
            nome,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    /// Remove o que o formato 2 acrescenta, para comparar com o formato 1.
    fn sem_campos_novos(mut v: Value) -> Value {
        let objeto = v.as_object_mut().unwrap();
        objeto.remove("versao_dados");
        for p in objeto["projetos"].as_array_mut().unwrap() {
            let p = p.as_object_mut().unwrap();
            assert_eq!(p.remove("comandos"), Some(Value::Array(vec![])));
            assert!(p.remove("proximo_id_comando").is_some());
        }
        v
    }

    #[test]
    fn formato_1_e_preservado_integralmente() {
        let p = pasta("integral");
        let arquivo = p.join(ARQUIVO);
        fs::write(&arquivo, FORMATO_1).unwrap();

        let dados = carregar_de(&arquivo).unwrap();
        assert_eq!(dados.versao_dados, crate::modelo::VERSAO_DADOS);
        assert_eq!(
            crate::validacao::resumo(&dados),
            "2 projeto(s), 2 tarefa(s), 1 sessão(ões), 1 anotação(ões)"
        );
        assert!(dados.projetos.iter().all(|p| p.comandos.is_empty()));
        assert_eq!(dados.projetos[0].proximo_id_comando, 1);

        // Grava no formato 2 e compara campo a campo com o original.
        let migrado = p.join("migrado.json");
        salvar_em_sem_conferir(&migrado, &dados).unwrap();
        let novo: Value = serde_json::from_str(&fs::read_to_string(&migrado).unwrap()).unwrap();
        assert_eq!(novo["versao_dados"], 2);
        let mut original: Value = serde_json::from_str(FORMATO_1).unwrap();
        original.as_object_mut().unwrap().remove("versao_dados");
        assert_eq!(sem_campos_novos(novo), original);

        // E o arquivo migrado volta a ser lido sem perdas.
        let relido = carregar_de(&migrado).unwrap();
        assert_eq!(relido.sessoes[0].notas.onde_paramos, "Parei no teste Z");
        assert_eq!(relido.sessao_ativa.unwrap().acumulado, 120);
        assert!(relido.anotacoes[0].fixada);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn copia_exata_antes_de_migrar_e_sem_repeticao() {
        let p = pasta("copia");
        let arquivo = p.join(ARQUIVO);
        fs::write(&arquivo, FORMATO_1).unwrap();

        let copia = preservar_antes_da_migracao(&p, &arquivo, 1_000)
            .unwrap()
            .unwrap();
        assert_eq!(fs::read(&copia).unwrap(), FORMATO_1.as_bytes());
        assert!(
            copia
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("antes_migracao_")
        );
        assert_eq!(listar(&p)[0].tipo, Tipo::AntesMigracao);
        // Abrir de novo sem gravar não cria outra cópia igual.
        assert!(
            preservar_antes_da_migracao(&p, &arquivo, 2_000)
                .unwrap()
                .is_none()
        );
        assert_eq!(listar(&p).len(), 1);
        // A cópia continua restaurável (lida e promovida ao formato atual).
        assert_eq!(ler(&copia).unwrap().projetos.len(), 2);
        // O original não foi tocado.
        assert_eq!(fs::read_to_string(&arquivo).unwrap(), FORMATO_1);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn formato_0_sem_marca_tambem_e_preservado() {
        let p = pasta("formato0");
        let arquivo = p.join(ARQUIVO);
        let antigo = r#"{"projetos": [{"id": 1, "nome": "Muito antigo"}], "proximo_id": 2}"#;
        fs::write(&arquivo, antigo).unwrap();
        assert!(
            preservar_antes_da_migracao(&p, &arquivo, 1_000)
                .unwrap()
                .is_some()
        );
        let dados = carregar_de(&arquivo).unwrap();
        assert_eq!(dados.projetos[0].nome, "Muito antigo");
        assert_eq!(dados.versao_dados, crate::modelo::VERSAO_DADOS);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn formato_atual_inexistente_ou_invalido_nao_gera_copia() {
        let p = pasta("sem_copia");
        let arquivo = p.join(ARQUIVO);
        assert!(
            preservar_antes_da_migracao(&p, &arquivo, 1)
                .unwrap()
                .is_none()
        );
        fs::write(
            &arquivo,
            r#"{"versao_dados": 2, "projetos": [], "proximo_id": 1}"#,
        )
        .unwrap();
        assert!(
            preservar_antes_da_migracao(&p, &arquivo, 1)
                .unwrap()
                .is_none()
        );
        fs::write(&arquivo, "{ quebrado").unwrap();
        assert!(
            preservar_antes_da_migracao(&p, &arquivo, 1)
                .unwrap()
                .is_none()
        );
        assert!(listar(&p).is_empty());
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn formato_2_com_comandos_ida_e_volta() {
        let p = pasta("ida_volta");
        let arquivo = p.join(ARQUIVO);
        fs::write(&arquivo, FORMATO_1).unwrap();
        let mut dados = carregar_de(&arquivo).unwrap();
        let r = crate::comandos::Rascunho {
            titulo: "Rodar".into(),
            comando: "cargo run".into(),
            pasta: "app\\web".into(),
            ..Default::default()
        };
        crate::comandos::adicionar(&mut dados.projetos[0], &r).unwrap();
        salvar_em_sem_conferir(&arquivo, &dados).unwrap();
        let relido = carregar_de(&arquivo).unwrap();
        assert_eq!(relido.projetos[0].comandos.len(), 1);
        assert_eq!(relido.projetos[0].comandos[0].pasta, "app/web");
        assert_eq!(relido.projetos[0].proximo_id_comando, 2);
        assert_eq!(relido.projetos[0].tarefas.len(), 2);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn formato_futuro_e_recusado_sem_gravar() {
        let p = pasta("futuro");
        let arquivo = p.join(ARQUIVO);
        let futuro = r#"{"versao_dados": 3, "projetos": [], "proximo_id": 1}"#;
        fs::write(&arquivo, futuro).unwrap();
        assert!(
            preservar_antes_da_migracao(&p, &arquivo, 1)
                .unwrap()
                .is_none()
        );
        assert!(carregar_de(&arquivo).is_err());
        assert_eq!(fs::read_to_string(&arquivo).unwrap(), futuro);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn comandos_com_ids_repetidos_sao_recusados() {
        let mut v: Value = serde_json::from_str(FORMATO_1).unwrap();
        v["versao_dados"] = 2.into();
        v["projetos"][0]["comandos"] = serde_json::json!([
            {"id": 1, "titulo": "a", "comando": "a"},
            {"id": 1, "titulo": "b", "comando": "b"}
        ]);
        let erro = armazenamento::interpretar(&v.to_string()).unwrap_err();
        assert!(erro.to_string().contains("IDs de comando repetidos"));
    }
}
