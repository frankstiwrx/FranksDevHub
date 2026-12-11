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
}

impl Tipo {
    const TODOS: [Self; 5] = [
        Self::Manual,
        Self::Automatico,
        Self::AntesRestauracao,
        Self::AntesImportacao,
        Self::Conflito,
    ];

    fn prefixo(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Automatico => "auto",
            Self::AntesRestauracao => "antes_restauracao",
            Self::AntesImportacao => "antes_importacao",
            Self::Conflito => "conflito",
        }
    }

    pub fn texto(&self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Automatico => "Automático",
            Self::AntesRestauracao => "Antes de restaurar",
            Self::AntesImportacao => "Antes de importar",
            Self::Conflito => "Conflito de gravação",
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
