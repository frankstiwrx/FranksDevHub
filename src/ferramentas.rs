//! Atalhos para ferramentas de desenvolvimento (Explorer, VS Code, CMD,
//! PowerShell e Claude Code).
//!
//! Regras de segurança:
//! - nenhum texto de anotações ou arquivos de projeto vira comando;
//! - o diretório é passado como argumento ou diretório de trabalho, nunca
//!   montado dentro de uma linha de comando;
//! - os terminais abrem vazios, sem executar nada além do próprio terminal.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::configuracoes::CaminhosFerramentas;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ferramenta {
    Explorer,
    VsCode,
    Cmd,
    PowerShell,
    ClaudeCode,
}

impl Ferramenta {
    pub const TODAS: [Self; 5] = [
        Self::Explorer,
        Self::VsCode,
        Self::Cmd,
        Self::PowerShell,
        Self::ClaudeCode,
    ];

    pub fn texto(&self) -> &'static str {
        match self {
            Self::Explorer => "Abrir pasta",
            Self::VsCode => "VS Code",
            Self::Cmd => "CMD",
            Self::PowerShell => "PowerShell",
            Self::ClaudeCode => "Claude Code",
        }
    }
}

/// Procura um arquivo nas pastas de uma variável no formato do PATH.
pub fn buscar_no_path(caminhos: &str, nomes: &[&str]) -> Option<PathBuf> {
    std::env::split_paths(caminhos)
        .flat_map(|pasta| nomes.iter().map(move |nome| pasta.join(nome)))
        .find(|c| c.is_file())
}

fn variavel(nome: &str) -> Option<PathBuf> {
    std::env::var_os(nome).map(PathBuf::from)
}

fn existente(caminho: PathBuf) -> Option<PathBuf> {
    caminho.is_file().then_some(caminho)
}

/// Caminho configurado pelo usuário, se apontar para um arquivo válido.
fn personalizado(caminho: &str) -> Option<PathBuf> {
    let caminho = caminho.trim().trim_matches('"');
    (!caminho.is_empty())
        .then(|| PathBuf::from(caminho))
        .and_then(existente)
}

/// Localiza o executável da ferramenta. `path` é o conteúdo da variável PATH.
pub fn localizar(
    ferramenta: Ferramenta,
    config: &CaminhosFerramentas,
    path: &str,
) -> Option<PathBuf> {
    let sistema = variavel("SystemRoot").unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    match ferramenta {
        Ferramenta::Explorer => existente(sistema.join("explorer.exe")),
        Ferramenta::Cmd => variavel("ComSpec")
            .and_then(existente)
            .or_else(|| existente(sistema.join("System32").join("cmd.exe"))),
        Ferramenta::VsCode => personalizado(&config.vscode)
            .or_else(|| buscar_no_path(path, &["Code.exe"]))
            .or_else(|| {
                // O PATH do VS Code aponta para `bin\code.cmd`; o executável
                // fica na pasta acima.
                let cmd = buscar_no_path(path, &["code.cmd"])?;
                existente(cmd.parent()?.parent()?.join("Code.exe"))
            })
            .or_else(|| {
                existente(
                    variavel("LOCALAPPDATA")?
                        .join("Programs")
                        .join("Microsoft VS Code")
                        .join("Code.exe"),
                )
            })
            .or_else(|| {
                existente(
                    variavel("ProgramFiles")?
                        .join("Microsoft VS Code")
                        .join("Code.exe"),
                )
            }),
        Ferramenta::PowerShell => personalizado(&config.powershell)
            .or_else(|| buscar_no_path(path, &["pwsh.exe", "powershell.exe"]))
            .or_else(|| {
                existente(
                    sistema
                        .join("System32")
                        .join("WindowsPowerShell")
                        .join("v1.0")
                        .join("powershell.exe"),
                )
            }),
        Ferramenta::ClaudeCode => personalizado(&config.claude)
            .or_else(|| buscar_no_path(path, &["claude.exe"]))
            .or_else(|| {
                existente(
                    variavel("USERPROFILE")?
                        .join(".local")
                        .join("bin")
                        .join("claude.exe"),
                )
            })
            .or_else(|| buscar_no_path(path, &["claude.cmd"])),
    }
}

/// Localiza todas as ferramentas com o PATH atual.
pub fn detectar(config: &CaminhosFerramentas) -> Vec<(Ferramenta, Option<PathBuf>)> {
    let path = std::env::var("PATH").unwrap_or_default();
    Ferramenta::TODAS
        .iter()
        .map(|f| (*f, localizar(*f, config, &path)))
        .collect()
}

/// Caracteres que o CMD interpretaria se aparecessem em um caminho.
pub fn caminho_seguro_para_cmd(caminho: &str) -> bool {
    !caminho.chars().any(|c| "&|<>^%\"!\r\n".contains(c))
}

pub fn validar_diretorio(diretorio: &str) -> Result<PathBuf, String> {
    let diretorio = diretorio.trim();
    if diretorio.is_empty() {
        return Err("Informe o diretório local do projeto.".into());
    }
    let caminho = PathBuf::from(diretorio);
    if !caminho.is_dir() {
        return Err(format!("Diretório não encontrado: {}", diretorio));
    }
    Ok(caminho)
}

/// O CMD intermediário (que só executa o `start`) não mostra janela.
#[cfg(windows)]
fn sem_janela(comando: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    comando.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn sem_janela(_comando: &mut Command) {}

/// Monta o comando sem executá-lo (permite testar a montagem).
pub fn montar_comando(
    ferramenta: Ferramenta,
    executavel: &Path,
    diretorio: &Path,
    cmd: Option<&Path>,
) -> Result<Command, String> {
    match ferramenta {
        Ferramenta::Explorer | Ferramenta::VsCode => {
            let mut comando = Command::new(executavel);
            comando.arg(diretorio);
            Ok(comando)
        }
        Ferramenta::Cmd | Ferramenta::PowerShell | Ferramenta::ClaudeCode => {
            // Programas de terminal precisam de uma janela de console própria.
            // O `start` do CMD cria essa janela sem herdar a entrada e a saída
            // do FranksDevHub (o que faria o terminal fechar na hora). A linha
            // de comando é fixa: o diretório vai como diretório de trabalho e
            // nunca aparece no texto interpretado pelo CMD.
            let texto = executavel.to_string_lossy();
            if !caminho_seguro_para_cmd(&texto) {
                return Err(format!(
                    "O caminho de {} contém caracteres não permitidos.",
                    ferramenta.texto()
                ));
            }
            let cmd = cmd.ok_or("Prompt de comando (cmd.exe) não encontrado.")?;
            let mut comando = Command::new(cmd);
            comando
                .args(["/C", "start", ""])
                .arg(executavel)
                .current_dir(diretorio);
            if ferramenta == Ferramenta::PowerShell {
                comando.arg("-NoExit");
            }
            sem_janela(&mut comando);
            Ok(comando)
        }
    }
}

/// Abre a ferramenta no diretório do projeto.
pub fn abrir(
    ferramenta: Ferramenta,
    diretorio: &str,
    config: &CaminhosFerramentas,
) -> Result<(), String> {
    let diretorio = validar_diretorio(diretorio)?;
    let path = std::env::var("PATH").unwrap_or_default();
    let executavel = localizar(ferramenta, config, &path).ok_or_else(|| {
        format!(
            "{} não encontrado. Informe o caminho em Configurações.",
            ferramenta.texto()
        )
    })?;
    let cmd = localizar(Ferramenta::Cmd, config, &path);
    montar_comando(ferramenta, &executavel, &diretorio, cmd.as_deref())?
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Não foi possível abrir {}: {}", ferramenta.texto(), e))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::fs;

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "franksdevhub_ferramentas_{}_{}",
            nome,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn busca_no_path() {
        let p = pasta("path");
        let a = p.join("a");
        let b = p.join("b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(b.join("ferramenta.exe"), "").unwrap();
        let path = std::env::join_paths([&a, &b]).unwrap();
        let path = path.to_str().unwrap();
        assert_eq!(
            buscar_no_path(path, &["ferramenta.exe"]),
            Some(b.join("ferramenta.exe"))
        );
        assert_eq!(buscar_no_path(path, &["outra.exe"]), None);
        assert_eq!(buscar_no_path("", &["ferramenta.exe"]), None);
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn caminho_personalizado_tem_prioridade() {
        let p = pasta("personalizado");
        let exe = p.join("MeuCode.exe");
        fs::write(&exe, "").unwrap();
        let config = CaminhosFerramentas {
            vscode: format!("\"{}\"", exe.display()),
            ..Default::default()
        };
        assert_eq!(
            localizar(Ferramenta::VsCode, &config, ""),
            Some(exe.clone())
        );

        // Caminho inexistente é ignorado em favor da detecção automática.
        let config = CaminhosFerramentas {
            claude: p.join("nao_existe.exe").display().to_string(),
            ..Default::default()
        };
        let claude = localizar(Ferramenta::ClaudeCode, &config, "");
        assert_ne!(claude, Some(p.join("nao_existe.exe")));
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn vscode_a_partir_do_code_cmd() {
        let p = pasta("vscode");
        let bin = p.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("code.cmd"), "").unwrap();
        fs::write(p.join("Code.exe"), "").unwrap();
        let path = bin.display().to_string();
        assert_eq!(
            localizar(Ferramenta::VsCode, &CaminhosFerramentas::default(), &path),
            Some(p.join("Code.exe"))
        );
        fs::remove_dir_all(p).unwrap();
    }

    #[test]
    fn valida_diretorio() {
        assert!(validar_diretorio("  ").is_err());
        assert!(validar_diretorio("Z:/nao/existe/franksdevhub").is_err());
        assert!(validar_diretorio(&std::env::temp_dir().display().to_string()).is_ok());
    }

    #[test]
    fn caminhos_perigosos_para_cmd() {
        assert!(caminho_seguro_para_cmd(
            "C:\\Users\\eu\\AppData\\Roaming\\npm\\claude.cmd"
        ));
        assert!(!caminho_seguro_para_cmd("C:\\a&calc\\claude.cmd"));
        assert!(!caminho_seguro_para_cmd("C:\\%PATH%\\claude.cmd"));
        assert!(!caminho_seguro_para_cmd("C:\\a\"b\\claude.cmd"));
    }

    #[test]
    fn monta_comandos_sem_interpretar_o_diretorio() {
        let dir = std::env::temp_dir();
        let c = montar_comando(Ferramenta::VsCode, Path::new("Code.exe"), &dir, None).unwrap();
        let args: Vec<_> = c.get_args().collect();
        assert_eq!(args, [dir.as_os_str()]);

        let cmd = Some(Path::new("cmd.exe"));
        let args = |c: &Command| {
            c.get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };

        let c = montar_comando(Ferramenta::PowerShell, Path::new("pwsh.exe"), &dir, cmd).unwrap();
        assert_eq!(c.get_program(), "cmd.exe");
        assert_eq!(args(&c), ["/C", "start", "", "pwsh.exe", "-NoExit"]);
        assert_eq!(c.get_current_dir(), Some(dir.as_path()));

        let c = montar_comando(Ferramenta::Cmd, Path::new("C:\\W\\cmd.exe"), &dir, cmd).unwrap();
        assert_eq!(args(&c), ["/C", "start", "", "C:\\W\\cmd.exe"]);

        for exe in ["C:\\npm\\claude.cmd", "C:\\bin\\claude.exe"] {
            let c = montar_comando(Ferramenta::ClaudeCode, Path::new(exe), &dir, cmd).unwrap();
            assert_eq!(args(&c), ["/C", "start", "", exe]);
            // O diretório nunca entra no texto interpretado pelo CMD.
            assert!(!args(&c).iter().any(|a| a.contains(&*dir.to_string_lossy())));
        }

        assert!(
            montar_comando(
                Ferramenta::ClaudeCode,
                Path::new("C:\\a&b\\claude.cmd"),
                &dir,
                cmd
            )
            .is_err()
        );
        assert!(montar_comando(Ferramenta::Cmd, Path::new("cmd.exe"), &dir, None).is_err());
    }
}
