//! Preferências do aplicativo, guardadas em `configuracoes.json`, separadas
//! dos dados dos projetos.

use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::armazenamento::gravar_atomico;

const ARQUIVO: &str = "configuracoes.json";

/// Caminhos personalizados dos executáveis. Vazio = detectar automaticamente.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CaminhosFerramentas {
    pub vscode: String,
    pub powershell: String,
    pub claude: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PreferenciasBackup {
    pub automatico: bool,
    pub intervalo_horas: u32,
    /// Quantidade de backups automáticos mantidos (os manuais nunca são apagados).
    pub manter: usize,
}

impl Default for PreferenciasBackup {
    fn default() -> Self {
        Self {
            automatico: true,
            intervalo_horas: 24,
            manter: 10,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct PreferenciasInterface {
    /// Fator de escala da interface (1.0 = 100%).
    pub escala: f32,
    /// Página aberta ao iniciar: dashboard, projetos, tarefas, sessoes ou anotacoes.
    pub pagina_inicial: String,
}

impl Default for PreferenciasInterface {
    fn default() -> Self {
        Self {
            escala: 1.0,
            pagina_inicial: "dashboard".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Configuracoes {
    pub ferramentas: CaminhosFerramentas,
    /// Pasta dos dados. Vazio = pasta do aplicativo.
    pub pasta_dados: String,
    pub backup: PreferenciasBackup,
    pub interface: PreferenciasInterface,
}

impl Configuracoes {
    /// Pasta de dados configurada, se houver.
    pub fn pasta_dados(&self) -> Option<PathBuf> {
        let pasta = self.pasta_dados.trim().trim_matches('"');
        (!pasta.is_empty()).then(|| PathBuf::from(pasta))
    }
}

/// Resultado da leitura: as configurações e, se o arquivo estava corrompido,
/// o caminho da cópia preservada.
pub struct Leitura {
    pub configuracoes: Configuracoes,
    pub corrompido_salvo_em: Option<PathBuf>,
}

static PASTA_BASE: OnceLock<PathBuf> = OnceLock::new();

/// Pasta do aplicativo: onde ficam `configuracoes.json` e, se nenhuma outra
/// pasta for configurada, os dados. Calculada uma vez por execução.
pub fn pasta_base() -> PathBuf {
    PASTA_BASE
        .get_or_init(|| {
            let atual = std::env::current_dir().ok();
            let exe = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf));
            let appdata =
                std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("FranksDevHub"));
            escolher_pasta_base(atual.as_deref(), exe.as_deref(), appdata.as_deref())
        })
        .clone()
}

fn tem_dados(pasta: &Path) -> bool {
    pasta.join(ARQUIVO).is_file() || pasta.join(crate::armazenamento::ARQUIVO).is_file()
}

fn gravavel(pasta: &Path) -> bool {
    let teste = pasta.join(".franksdevhub_teste_escrita");
    let ok = fs::write(&teste, b"").is_ok();
    let _ = fs::remove_file(&teste);
    ok
}

/// Regras, em ordem:
/// 1. a pasta atual, se já contém dados do FranksDevHub (compatibilidade com
///    o uso anterior e com `cargo run` na pasta do código);
/// 2. a pasta do executável, se já contém dados ou permite gravação (modo
///    portátil, inclusive ao abrir por duplo clique ou atalho);
/// 3. `%APPDATA%\FranksDevHub`, quando a pasta do executável é protegida.
pub fn escolher_pasta_base(
    atual: Option<&Path>,
    exe: Option<&Path>,
    appdata: Option<&Path>,
) -> PathBuf {
    if let Some(atual) = atual.filter(|p| tem_dados(p)) {
        return atual.to_path_buf();
    }
    if let Some(exe) = exe.filter(|p| tem_dados(p) || gravavel(p)) {
        return exe.to_path_buf();
    }
    if let Some(appdata) = appdata.filter(|p| fs::create_dir_all(p).is_ok() && gravavel(p)) {
        return appdata.to_path_buf();
    }
    atual
        .or(exe)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn carregar() -> Leitura {
    carregar_de(&pasta_base().join(ARQUIVO), crate::sessoes::agora())
}

pub fn salvar(configuracoes: &Configuracoes) -> Result<(), Box<dyn Error>> {
    salvar_em(&pasta_base().join(ARQUIVO), configuracoes)
}

/// Um arquivo corrompido nunca é sobrescrito: ele é renomeado para
/// `configuracoes.json.corrompido-<instante>` e os valores padrão são usados.
pub fn carregar_de(caminho: &Path, agora: i64) -> Leitura {
    let padrao = |corrompido| Leitura {
        configuracoes: Configuracoes::default(),
        corrompido_salvo_em: corrompido,
    };
    let conteudo = match fs::read_to_string(caminho) {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return padrao(None),
        Err(_) => return padrao(preservar(caminho, agora)),
    };
    match serde_json::from_str(&conteudo) {
        Ok(configuracoes) => Leitura {
            configuracoes,
            corrompido_salvo_em: None,
        },
        Err(_) => padrao(preservar(caminho, agora)),
    }
}

fn preservar(caminho: &Path, agora: i64) -> Option<PathBuf> {
    let mut destino = caminho.as_os_str().to_owned();
    destino.push(format!(".corrompido-{}", agora));
    let destino = PathBuf::from(destino);
    fs::rename(caminho, &destino).ok().map(|_| destino)
}

pub fn salvar_em(caminho: &Path, configuracoes: &Configuracoes) -> Result<(), Box<dyn Error>> {
    let json = serde_json::to_string_pretty(configuracoes)?;
    gravar_atomico(caminho, json.as_bytes())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "franksdevhub_config_{}_{}",
            nome,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn arquivo_inexistente_usa_padrao() {
        let p = pasta("inexistente");
        let l = carregar_de(&p.join(ARQUIVO), 0);
        assert_eq!(l.configuracoes, Configuracoes::default());
        assert!(l.corrompido_salvo_em.is_none());
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn salva_e_recarrega() {
        let p = pasta("ida_volta");
        let caminho = p.join(ARQUIVO);
        let mut c = Configuracoes::default();
        c.ferramentas.vscode = "D:/VSCode/Code.exe".into();
        salvar_em(&caminho, &c).unwrap();
        assert_eq!(carregar_de(&caminho, 0).configuracoes, c);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn campos_ausentes_recebem_padrao() {
        let p = pasta("parcial");
        let caminho = p.join(ARQUIVO);
        fs::write(&caminho, r#"{"ferramentas": {"claude": "C:/c.exe"}}"#).unwrap();
        let c = carregar_de(&caminho, 0).configuracoes;
        assert_eq!(c.ferramentas.claude, "C:/c.exe");
        assert_eq!(c.ferramentas.vscode, "");
        assert!(c.backup.automatico);
        assert_eq!(c.backup.intervalo_horas, 24);
        assert_eq!(c.interface.escala, 1.0);
        assert_eq!(c.pasta_dados(), None);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn escolhe_pasta_base() {
        let p = pasta("base");
        let atual = p.join("atual");
        let exe = p.join("exe");
        let appdata = p.join("appdata");
        fs::create_dir_all(&atual).unwrap();
        fs::create_dir_all(&exe).unwrap();

        // Sem dados em lugar nenhum: pasta do executável (modo portátil).
        assert_eq!(
            escolher_pasta_base(Some(&atual), Some(&exe), Some(&appdata)),
            exe
        );

        // Pasta atual com dados tem prioridade (uso anterior / cargo run).
        fs::write(atual.join("projetos.json"), "{}").unwrap();
        assert_eq!(
            escolher_pasta_base(Some(&atual), Some(&exe), Some(&appdata)),
            atual
        );

        // Executável em pasta inexistente/sem permissão: usa o APPDATA.
        let protegida = p.join("nao_existe");
        assert_eq!(
            escolher_pasta_base(Some(&exe), Some(&protegida), Some(&appdata)),
            appdata
        );
        assert!(appdata.is_dir());
        assert!(!appdata.join(".franksdevhub_teste_escrita").exists());
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn arquivo_corrompido_e_preservado() {
        let p = pasta("corrompido");
        let caminho = p.join(ARQUIVO);
        fs::write(&caminho, "{ quebrado").unwrap();
        let l = carregar_de(&caminho, 123);
        assert_eq!(l.configuracoes, Configuracoes::default());
        let copia = l.corrompido_salvo_em.unwrap();
        assert!(copia.to_string_lossy().ends_with(".corrompido-123"));
        assert_eq!(fs::read_to_string(copia).unwrap(), "{ quebrado");
        assert!(!caminho.exists());
        fs::remove_dir_all(p).unwrap();
    }
}
