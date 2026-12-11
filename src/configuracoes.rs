//! Preferências do aplicativo, guardadas em `configuracoes.json`, separadas
//! dos dados dos projetos.

use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

pub fn carregar() -> Leitura {
    carregar_de(Path::new(ARQUIVO), crate::sessoes::agora())
}

pub fn salvar(configuracoes: &Configuracoes) -> Result<(), Box<dyn Error>> {
    salvar_em(Path::new(ARQUIVO), configuracoes)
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
