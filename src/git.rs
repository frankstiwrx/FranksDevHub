//! Leitura do estado de repositórios Git locais.
//!
//! Somente comandos de leitura são executados, sempre com argumentos fixos
//! (nada vem de anotações ou arquivos do projeto). `GIT_OPTIONAL_LOCKS=0`
//! impede que o `git status` grave no índice e `core.fsmonitor=false` impede
//! que a configuração do repositório execute programas externos.

use std::path::Path;
use std::process::Command;

use crate::seguranca::remover_credenciais_url;

const LIMITE_COMMITS: usize = 10;
const SEPARADOR: char = '\u{1f}';

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alteracao {
    pub codigo: String,
    pub caminho: String,
}

impl Alteracao {
    pub fn descricao(&self) -> &'static str {
        let c = self.codigo.as_str();
        if c == "??" {
            "Novo"
        } else if c.contains('U') || c == "AA" || c == "DD" {
            "Conflito"
        } else if c.contains('R') {
            "Renomeado"
        } else if c.contains('D') {
            "Removido"
        } else if c.contains('A') {
            "Adicionado"
        } else {
            "Modificado"
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub hash: String,
    pub data: i64,
    pub autor: String,
    pub mensagem: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ramo {
    pub nome: String,
    pub upstream: Option<String>,
    pub a_frente: u32,
    pub atras: u32,
}

#[derive(Clone, Debug, Default)]
pub struct InfoRepositorio {
    pub ramo: Ramo,
    pub alteracoes: Vec<Alteracao>,
    pub commits: Vec<Commit>,
    pub remoto: Option<String>,
    pub atualizado_em: i64,
}

impl InfoRepositorio {
    /// Endereço do repositório para abrir no navegador.
    #[cfg_attr(not(feature = "completa"), allow(dead_code))] // usada pela edição completa
    pub fn url_navegador(&self) -> Option<String> {
        self.remoto.as_deref().and_then(url_navegador)
    }
}

/// Resultado de uma consulta: informações ou uma mensagem de erro amigável.
pub type Consulta = Result<InfoRepositorio, String>;

fn git(diretorio: &Path, argumentos: &[&str]) -> Result<String, String> {
    let mut comando = Command::new("git");
    comando
        .arg("-C")
        .arg(diretorio)
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"])
        .args(argumentos)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C");

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        comando.creation_flags(CREATE_NO_WINDOW);
    }

    let saida = comando.output().map_err(|erro| {
        if erro.kind() == std::io::ErrorKind::NotFound {
            "Git não encontrado. Instale o Git e reinicie o aplicativo.".to_string()
        } else {
            format!("Falha ao executar o Git: {}", erro)
        }
    })?;

    if saida.status.success() {
        Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&saida.stderr).trim().to_owned())
    }
}

/// Consulta branch, alterações, commits recentes e remoto do diretório.
pub fn consultar(diretorio: &str, agora: i64) -> Consulta {
    let diretorio = diretorio.trim();
    if diretorio.is_empty() {
        return Err("Diretório local não informado no projeto.".into());
    }
    let caminho = Path::new(diretorio);
    if !caminho.is_dir() {
        return Err(format!("Diretório não encontrado: {}", diretorio));
    }

    match git(caminho, &["rev-parse", "--is-inside-work-tree"]) {
        Ok(saida) if saida.trim() == "true" => {}
        Ok(_) => return Err("O diretório não é uma cópia de trabalho do Git.".into()),
        Err(erro) if erro.starts_with("Git não encontrado") => return Err(erro),
        Err(_) => return Err("O diretório não é um repositório Git.".into()),
    }

    let status = git(
        caminho,
        &["status", "--porcelain=v1", "-b", "--untracked-files=all"],
    )?;
    let (ramo, alteracoes) = interpretar_status(&status);

    // Um repositório sem commits faz o log falhar: isso não é um erro.
    let formato = format!("--format=%h{0}%ct{0}%an{0}%s", SEPARADOR);
    let limite = format!("-n{}", LIMITE_COMMITS);
    let commits = git(caminho, &["log", &limite, &formato])
        .map(|s| interpretar_log(&s))
        .unwrap_or_default();

    let remoto = git(caminho, &["remote", "get-url", "origin"])
        .ok()
        .or_else(|| {
            let nomes = git(caminho, &["remote"]).ok()?;
            let primeiro = nomes.lines().next()?.trim().to_owned();
            git(caminho, &["remote", "get-url", &primeiro]).ok()
        })
        .map(|url| remover_credenciais_url(url.trim()).0)
        .filter(|url| !url.is_empty());

    Ok(InfoRepositorio {
        ramo,
        alteracoes,
        commits,
        remoto,
        atualizado_em: agora,
    })
}

fn interpretar_ramo(linha: &str) -> Ramo {
    let linha = linha.trim_start_matches("## ").trim();
    let (nomes, contagem) = match linha.split_once(" [") {
        Some((n, c)) => (n, c.trim_end_matches(']')),
        None => (linha, ""),
    };

    let mut ramo = Ramo::default();
    if let Some(nome) = nomes.strip_prefix("No commits yet on ") {
        ramo.nome = nome.to_owned();
    } else if nomes.starts_with("HEAD (no branch)") {
        ramo.nome = "HEAD desanexado".into();
    } else {
        match nomes.split_once("...") {
            Some((nome, upstream)) => {
                ramo.nome = nome.to_owned();
                ramo.upstream = Some(upstream.to_owned());
            }
            None => ramo.nome = nomes.to_owned(),
        }
    }

    for parte in contagem.split(", ") {
        if let Some(n) = parte.strip_prefix("ahead ") {
            ramo.a_frente = n.parse().unwrap_or(0);
        } else if let Some(n) = parte.strip_prefix("behind ") {
            ramo.atras = n.parse().unwrap_or(0);
        }
    }
    ramo
}

/// Interpreta a saída de `git status --porcelain=v1 -b`.
pub fn interpretar_status(saida: &str) -> (Ramo, Vec<Alteracao>) {
    let mut ramo = Ramo::default();
    let mut alteracoes = Vec::new();
    for linha in saida.lines() {
        if linha.starts_with("## ") {
            ramo = interpretar_ramo(linha);
        } else if linha.len() > 3 {
            let codigo = linha[..2].trim().to_owned();
            let mut caminho = linha[3..].to_owned();
            if let Some((_, novo)) = caminho.split_once(" -> ") {
                caminho = novo.to_owned();
            }
            alteracoes.push(Alteracao {
                codigo,
                caminho: caminho.trim_matches('"').to_owned(),
            });
        }
    }
    (ramo, alteracoes)
}

/// Interpreta a saída de `git log` com campos separados por `\x1f`.
pub fn interpretar_log(saida: &str) -> Vec<Commit> {
    saida
        .lines()
        .filter_map(|linha| {
            let mut campos = linha.splitn(4, SEPARADOR);
            Some(Commit {
                hash: campos.next()?.to_owned(),
                data: campos.next()?.parse().ok()?,
                autor: campos.next()?.to_owned(),
                mensagem: campos.next().unwrap_or("").to_owned(),
            })
        })
        .collect()
}

/// Converte um endereço remoto (HTTPS ou SSH) em endereço web.
#[cfg_attr(not(feature = "completa"), allow(dead_code))] // usada pela edição completa
pub fn url_navegador(remoto: &str) -> Option<String> {
    let remoto = remover_credenciais_url(remoto.trim()).0;
    let sem_git = |s: &str| s.trim_end_matches('/').trim_end_matches(".git").to_owned();

    if remoto.starts_with("https://") || remoto.starts_with("http://") {
        return Some(sem_git(&remoto));
    }
    if let Some(resto) = remoto.strip_prefix("ssh://") {
        let resto = resto.split_once('@').map_or(resto, |(_, r)| r);
        let (host, caminho) = resto.split_once('/')?;
        let host = host.split(':').next()?;
        return Some(format!("https://{}/{}", host, sem_git(caminho)));
    }
    // Formato scp: git@github.com:usuario/projeto.git
    let (antes, caminho) = remoto.split_once(':')?;
    if antes.contains('/') || caminho.starts_with('/') || caminho.is_empty() {
        return None;
    }
    let host = antes.split_once('@').map_or(antes, |(_, h)| h);
    Some(format!("https://{}/{}", host, sem_git(caminho)))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn interpreta_status_com_upstream() {
        let saida = "## main...origin/main [ahead 2, behind 1]\n M src/main.rs\n?? novo arquivo.txt\nR  velho.rs -> novo.rs\nA  lib.rs\n D apagado.rs\nUU conflito.rs\n";
        let (ramo, alt) = interpretar_status(saida);
        assert_eq!(
            ramo,
            Ramo {
                nome: "main".into(),
                upstream: Some("origin/main".into()),
                a_frente: 2,
                atras: 1,
            }
        );
        assert_eq!(alt.len(), 6);
        assert_eq!(alt[0].caminho, "src/main.rs");
        assert_eq!(alt[0].descricao(), "Modificado");
        assert_eq!(alt[1].caminho, "novo arquivo.txt");
        assert_eq!(alt[1].descricao(), "Novo");
        assert_eq!(alt[2].caminho, "novo.rs");
        assert_eq!(alt[2].descricao(), "Renomeado");
        assert_eq!(alt[3].descricao(), "Adicionado");
        assert_eq!(alt[4].descricao(), "Removido");
        assert_eq!(alt[5].descricao(), "Conflito");
    }

    #[test]
    fn interpreta_ramos_especiais() {
        assert_eq!(interpretar_status("## dev\n").0.nome, "dev");
        assert_eq!(interpretar_status("## dev\n").0.upstream, None);
        assert_eq!(
            interpretar_status("## No commits yet on main\n").0.nome,
            "main"
        );
        assert_eq!(
            interpretar_status("## HEAD (no branch)\n").0.nome,
            "HEAD desanexado"
        );
        let (ramo, _) = interpretar_status("## main...origin/main [behind 3]\n");
        assert_eq!((ramo.a_frente, ramo.atras), (0, 3));
    }

    #[test]
    fn interpreta_log() {
        let saida = "abc1234\u{1f}1700000000\u{1f}Frank\u{1f}adição do menu\nlinha inválida\ndef5678\u{1f}1700000100\u{1f}Frank\u{1f}msg com \u{1f} separador\n";
        let commits = interpretar_log(saida);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].hash, "abc1234");
        assert_eq!(commits[0].data, 1_700_000_000);
        assert_eq!(commits[0].mensagem, "adição do menu");
        assert_eq!(commits[1].mensagem, "msg com \u{1f} separador");
    }

    #[test]
    fn converte_remotos_em_urls() {
        let casos = [
            (
                "https://github.com/eu/hub.git",
                Some("https://github.com/eu/hub"),
            ),
            (
                "https://github.com/eu/hub",
                Some("https://github.com/eu/hub"),
            ),
            (
                "https://eu:token@github.com/eu/hub.git",
                Some("https://github.com/eu/hub"),
            ),
            (
                "git@github.com:eu/hub.git",
                Some("https://github.com/eu/hub"),
            ),
            (
                "ssh://git@gitlab.com:22/eu/hub.git",
                Some("https://gitlab.com/eu/hub"),
            ),
            ("C:/repos/hub", None),
            ("/srv/git/hub.git", None),
        ];
        for (remoto, esperado) in casos {
            assert_eq!(url_navegador(remoto).as_deref(), esperado, "{remoto}");
        }
    }

    #[test]
    fn diretorio_invalido() {
        assert!(consultar("", 0).unwrap_err().contains("não informado"));
        assert!(
            consultar("Z:/nao/existe/franksdevhub", 0)
                .unwrap_err()
                .contains("não encontrado")
        );
    }

    /// Cria um repositório temporário real. Ignorado se o Git não existir.
    #[test]
    fn consulta_repositorio_real() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let pasta = std::env::temp_dir().join(format!("franksdevhub_git_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let executar = |args: &[&str]| {
            let ok = Command::new("git")
                .arg("-C")
                .arg(&pasta)
                .args(args)
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "git {:?}", args);
        };

        // Fora de um repositório.
        assert!(
            consultar(pasta.to_str().unwrap(), 0)
                .unwrap_err()
                .contains("não é um repositório")
        );

        executar(&["init", "-q", "-b", "principal"]);
        let vazio = consultar(pasta.to_str().unwrap(), 0).unwrap();
        assert_eq!(vazio.ramo.nome, "principal");
        assert!(vazio.commits.is_empty());

        std::fs::write(pasta.join("a.txt"), "1").unwrap();
        executar(&["add", "a.txt"]);
        executar(&[
            "-c",
            "user.name=Teste",
            "-c",
            "user.email=teste@exemplo.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            "primeiro commit",
        ]);
        std::fs::write(pasta.join("b.txt"), "2").unwrap();
        executar(&[
            "remote",
            "add",
            "origin",
            "git@github.com:exemplo/teste.git",
        ]);

        let info = consultar(pasta.to_str().unwrap(), 42).unwrap();
        assert_eq!(info.ramo.nome, "principal");
        assert_eq!(info.commits.len(), 1);
        assert_eq!(info.commits[0].mensagem, "primeiro commit");
        assert_eq!(info.commits[0].autor, "Teste");
        assert_eq!(info.alteracoes.len(), 1);
        assert_eq!(info.alteracoes[0].caminho, "b.txt");
        assert_eq!(
            info.url_navegador().as_deref(),
            Some("https://github.com/exemplo/teste")
        );
        assert_eq!(info.atualizado_em, 42);
        // A consulta não pode deixar o índice travado.
        assert!(!pasta.join(".git").join("index.lock").exists());

        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
