//! Leitor Git local, somente leitura, da edição Core.
//!
//! Lê diretamente os arquivos da pasta `.git`: não executa programas, não usa
//! a rede e não altera nada no repositório. Formatos que o leitor não
//! entende geram `ErroGit::NaoSuportado` em vez de números incorretos.

mod ignorar;
mod indice;
mod objetos;
pub mod sha1;
mod status;

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone};

#[allow(unused_imports)] // usados pela interface
pub use status::{Alteracao, Alteracoes, TipoAlteracao};

use objetos::{Objetos, Tipo};

/// Commits mais recentes mantidos na lista exibida.
pub const LIMITE_LISTA: usize = 50;
/// Máximo de commits lidos por consulta (protege repositórios enormes).
pub const LIMITE_HISTORICO: usize = 20_000;
/// Janela, em dias, das contagens por dia.
pub const DIAS_GRAFICO: usize = 30;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Oid(pub [u8; 20]);

impl Oid {
    fn de_bytes(b: &[u8]) -> Self {
        let mut o = [0u8; 20];
        o.copy_from_slice(&b[..20]);
        Oid(o)
    }

    pub fn de_hex(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.len() != 40 {
            return None;
        }
        let mut o = [0u8; 20];
        for (i, b) in o.iter_mut().enumerate() {
            *b = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
        }
        Some(Oid(o))
    }

    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{:02x}", b)).collect()
    }

    pub fn curto(&self) -> String {
        self.hex()[..7].to_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ErroGit {
    /// A pasta não é um repositório Git.
    NaoEncontrado(String),
    /// O repositório usa um recurso que este leitor não interpreta.
    NaoSuportado(String),
    /// Dados inconsistentes ou danificados.
    Corrompido(String),
    /// Falha de leitura do sistema de arquivos.
    Io(String),
}

impl ErroGit {
    fn io(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl fmt::Display for ErroGit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NaoEncontrado(m) => write!(f, "{}", m),
            Self::NaoSuportado(m) => write!(
                f,
                "Recurso do Git não suportado pela edição Core: {}. Nenhuma estatística \
                 foi calculada para não exibir números incorretos.",
                m
            ),
            Self::Corrompido(m) => write!(f, "Repositório inconsistente ou danificado: {}", m),
            Self::Io(m) => write!(f, "Falha ao ler o repositório: {}", m),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cabeca {
    /// Branch com commits.
    Ramo(String),
    /// Branch criada, mas ainda sem nenhum commit.
    SemCommits(String),
    /// HEAD destacado apontando diretamente para um commit.
    Destacado(Oid),
}

impl Cabeca {
    pub fn texto(&self) -> String {
        match self {
            Self::Ramo(r) => r.clone(),
            Self::SemCommits(r) => format!("{} (sem commits)", r),
            Self::Destacado(o) => format!("HEAD destacado em {}", o.curto()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub oid: Oid,
    pub autor: String,
    pub email: String,
    /// Data de autoria (segundos Unix).
    pub data: i64,
    /// Data do commit (segundos Unix), usada para ordenar a leitura.
    pub data_commit: i64,
    pub mensagem: String,
    pub pais: Vec<Oid>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Historico {
    /// Commits mais recentes, do mais novo para o mais antigo.
    pub recentes: Vec<Commit>,
    pub hoje: usize,
    pub semana: usize,
    pub mes: usize,
    /// Commits por dia nos últimos `DIAS_GRAFICO` dias (índice 0 = hoje).
    pub por_dia: Vec<usize>,
    /// Total de commits alcançáveis, se a leitura chegou ao fim.
    pub total: Option<usize>,
    /// Histórico incompleto por ser um clone raso (`.git/shallow`).
    pub raso: bool,
    /// `false` quando o limite de leitura foi atingido antes de cobrir os
    /// últimos `DIAS_GRAFICO` dias: as contagens por período ficariam erradas
    /// e não devem ser exibidas como exatas.
    pub contagens_completas: bool,
}

#[derive(Clone, Debug)]
pub struct InfoLocal {
    pub cabeca: Cabeca,
    pub historico: Historico,
    /// Alterações pendentes. Pode falhar separadamente (ex.: índice em formato
    /// não suportado) sem invalidar o histórico.
    pub alteracoes: Result<Alteracoes, ErroGit>,
    /// Operação em andamento (merge, rebase...), se houver.
    pub operacao: Option<String>,
    /// Data da última atividade: último commit ou arquivo alterado mais recente.
    pub ultima_atividade: Option<i64>,
    /// Endereço do remoto `origin`, sem usuário e senha.
    pub remoto: Option<String>,
    pub atualizado_em: i64,
}

impl InfoLocal {
    pub fn ultimo_commit(&self) -> Option<&Commit> {
        self.historico.recentes.first()
    }
}

pub struct Repositorio {
    /// Pasta `.git` desta cópia de trabalho.
    git_dir: PathBuf,
    /// Pasta comum (difere de `git_dir` em worktrees adicionais).
    comum: PathBuf,
    /// Raiz da cópia de trabalho.
    raiz: PathBuf,
    objetos: Objetos,
}

fn ler_texto(caminho: &Path) -> Option<String> {
    std::fs::read_to_string(caminho).ok()
}

/// Lê um valor simples do `config` do Git (`[secao] chave = valor`).
fn valor_config(config: &str, secao: &str, chave: &str) -> Option<String> {
    let mut atual = String::new();
    for linha in config.lines() {
        let linha = linha.trim();
        if linha.starts_with('#') || linha.starts_with(';') || linha.is_empty() {
            continue;
        }
        if let Some(resto) = linha.strip_prefix('[') {
            atual = resto
                .trim_end_matches(']')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_lowercase();
            continue;
        }
        if atual == secao
            && let Some((k, v)) = linha.split_once('=')
            && k.trim().eq_ignore_ascii_case(chave)
        {
            return Some(v.trim().trim_matches('"').to_owned());
        }
    }
    None
}

impl Repositorio {
    /// Abre o repositório cuja cópia de trabalho está em `pasta`.
    pub fn abrir(pasta: &Path) -> Result<Self, ErroGit> {
        if !pasta.is_dir() {
            return Err(ErroGit::NaoEncontrado(format!(
                "Diretório não encontrado: {}",
                pasta.display()
            )));
        }
        let ponto_git = pasta.join(".git");
        let git_dir = if ponto_git.is_dir() {
            ponto_git
        } else if ponto_git.is_file() {
            // Worktree adicional ou submódulo: arquivo "gitdir: <caminho>".
            let conteudo = ler_texto(&ponto_git).unwrap_or_default();
            let alvo = conteudo
                .trim()
                .strip_prefix("gitdir:")
                .map(str::trim)
                .ok_or_else(|| ErroGit::Corrompido("arquivo .git inválido".into()))?;
            let alvo = PathBuf::from(alvo);
            if alvo.is_absolute() {
                alvo
            } else {
                pasta.join(alvo)
            }
        } else {
            return Err(ErroGit::NaoEncontrado(
                "O diretório não é um repositório Git (pasta .git não encontrada).".into(),
            ));
        };

        if !git_dir.join("HEAD").is_file() {
            return Err(ErroGit::NaoEncontrado(
                "A pasta .git não contém um repositório válido (HEAD ausente).".into(),
            ));
        }

        let comum = match ler_texto(&git_dir.join("commondir")) {
            Some(c) => {
                let c = PathBuf::from(c.trim());
                if c.is_absolute() { c } else { git_dir.join(c) }
            }
            None => git_dir.clone(),
        };

        // Recursos que este leitor não interpreta.
        let config = ler_texto(&comum.join("config")).unwrap_or_default();
        if let Some(formato) = valor_config(&config, "extensions", "objectformat")
            && !formato.eq_ignore_ascii_case("sha1")
        {
            return Err(ErroGit::NaoSuportado(format!(
                "repositório no formato {}",
                formato
            )));
        }
        if valor_config(&config, "extensions", "refstorage")
            .is_some_and(|v| !v.eq_ignore_ascii_case("files"))
            || comum.join("reftable").is_dir()
        {
            return Err(ErroGit::NaoSuportado(
                "referências no formato reftable".into(),
            ));
        }
        if comum
            .join("objects")
            .join("info")
            .join("alternates")
            .is_file()
        {
            return Err(ErroGit::NaoSuportado(
                "objetos compartilhados com outro repositório (alternates)".into(),
            ));
        }

        let objetos = Objetos::abrir(&comum.join("objects"))?;
        Ok(Self {
            git_dir,
            comum,
            raiz: pasta.to_path_buf(),
            objetos,
        })
    }

    /// Resolve uma referência (`refs/heads/main`) para um hash.
    fn resolver_ref(&self, nome: &str, profundidade: usize) -> Result<Option<Oid>, ErroGit> {
        if profundidade > 8 {
            return Err(ErroGit::Corrompido(
                "referências simbólicas em ciclo".into(),
            ));
        }
        let por_worktree = nome == "HEAD" || !nome.starts_with("refs/");
        let base = if por_worktree {
            &self.git_dir
        } else {
            &self.comum
        };
        if let Some(conteudo) = ler_texto(&base.join(nome)) {
            let conteudo = conteudo.trim();
            if let Some(alvo) = conteudo.strip_prefix("ref:") {
                return self.resolver_ref(alvo.trim(), profundidade + 1);
            }
            return Oid::de_hex(conteudo)
                .map(Some)
                .ok_or_else(|| ErroGit::Corrompido(format!("referência inválida: {}", nome)));
        }
        if let Some(compactadas) = ler_texto(&self.comum.join("packed-refs")) {
            for linha in compactadas.lines() {
                if linha.starts_with('#') || linha.starts_with('^') {
                    continue;
                }
                if let Some((hex, ref_nome)) = linha.split_once(' ')
                    && ref_nome.trim() == nome
                {
                    return Oid::de_hex(hex).map(Some).ok_or_else(|| {
                        ErroGit::Corrompido("packed-refs com hash inválido".into())
                    });
                }
            }
        }
        Ok(None)
    }

    /// Estado do HEAD e o commit para onde ele aponta.
    pub fn cabeca(&self) -> Result<(Cabeca, Option<Oid>), ErroGit> {
        let head = ler_texto(&self.git_dir.join("HEAD"))
            .ok_or_else(|| ErroGit::Corrompido("HEAD ilegível".into()))?;
        let head = head.trim();
        if let Some(alvo) = head.strip_prefix("ref:") {
            let alvo = alvo.trim();
            let nome = alvo.strip_prefix("refs/heads/").unwrap_or(alvo).to_owned();
            return Ok(match self.resolver_ref(alvo, 0)? {
                Some(oid) => (Cabeca::Ramo(nome), Some(oid)),
                None => (Cabeca::SemCommits(nome), None),
            });
        }
        let oid = Oid::de_hex(head).ok_or_else(|| ErroGit::Corrompido("HEAD inválido".into()))?;
        Ok((Cabeca::Destacado(oid), Some(oid)))
    }

    pub fn ler_commit(&mut self, oid: &Oid) -> Result<Commit, ErroGit> {
        let (tipo, dados) = self
            .objetos
            .ler(oid)?
            .ok_or_else(|| ErroGit::Corrompido(format!("commit {} não encontrado", oid.curto())))?;
        if tipo != Tipo::Commit {
            return Err(ErroGit::Corrompido(format!(
                "{} não é um commit",
                oid.curto()
            )));
        }
        interpretar_commit(*oid, &dados)
    }

    /// Lê o histórico a partir de `inicio`, em ordem de data (mais novo primeiro).
    pub fn historico(&mut self, inicio: Oid, agora: i64) -> Result<Historico, ErroGit> {
        let raso = self.comum.join("shallow").is_file();
        let hoje = inicio_do_dia(agora);
        let limite_mes = hoje - i64::from((DIAS_GRAFICO - 1) as u32) * 86_400;

        let mut h = Historico {
            por_dia: vec![0; DIAS_GRAFICO],
            raso,
            ..Default::default()
        };
        // Fila ordenada pela data do commit; os commits já lidos ficam em
        // `pendentes` para não serem descompactados duas vezes.
        let mut fila: BinaryHeap<(i64, Oid)> = BinaryHeap::new();
        let mut pendentes: HashMap<Oid, Commit> = HashMap::new();
        let mut vistos: HashSet<Oid> = HashSet::new();
        let primeiro = self.ler_commit(&inicio)?;
        vistos.insert(inicio);
        fila.push((primeiro.data_commit, inicio));
        pendentes.insert(inicio, primeiro);
        let mut lidos = 0usize;
        let mut completo = true;
        let mut ultima_data_lida = i64::MAX;

        while let Some((_, oid)) = fila.pop() {
            if lidos >= LIMITE_HISTORICO {
                completo = false;
                break;
            }
            let Some(commit) = pendentes.remove(&oid) else {
                continue;
            };
            lidos += 1;
            ultima_data_lida = commit.data_commit;

            if commit.data >= limite_mes {
                let dia = ((hoje - inicio_do_dia(commit.data)) / 86_400).max(0) as usize;
                if dia < DIAS_GRAFICO {
                    h.por_dia[dia] += 1;
                }
            }
            if h.recentes.len() < LIMITE_LISTA {
                h.recentes.push(commit.clone());
            }

            for pai in &commit.pais {
                if vistos.insert(*pai) {
                    if !self.objetos.existe(pai) {
                        if raso {
                            continue; // limite do clone raso
                        }
                        return Err(ErroGit::Corrompido(format!(
                            "commit pai {} não encontrado",
                            pai.curto()
                        )));
                    }
                    let p = self.ler_commit(pai)?;
                    fila.push((p.data_commit, *pai));
                    pendentes.insert(*pai, p);
                }
            }
        }

        h.hoje = h.por_dia[0];
        h.semana = h.por_dia.iter().take(7).sum();
        h.mes = h.por_dia.iter().sum();
        h.total = completo.then_some(lidos);
        // Os commits que ficaram sem ler têm data de commit (e, portanto, de
        // autoria) anterior à última lida: se ela já é anterior à janela, as
        // contagens estão completas mesmo sem ler tudo.
        h.contagens_completas = completo || ultima_data_lida < limite_mes;
        // A leitura por data pode trazer um commit antigo antes de um mais novo
        // (relógios diferentes); a lista exibida é ordenada pela data de autoria.
        h.recentes
            .sort_by(|a, b| b.data.cmp(&a.data).then(b.data_commit.cmp(&a.data_commit)));
        Ok(h)
    }

    /// Endereço do remoto `origin` lido do `config` (somente texto; nenhuma
    /// conexão é feita). Usuário e senha embutidos são removidos.
    pub fn remoto(&self) -> Option<String> {
        let config = ler_texto(&self.comum.join("config"))?;
        let mut na_secao = false;
        for linha in config.lines() {
            let linha = linha.trim();
            if linha.starts_with('[') {
                let secao: String = linha.chars().filter(|c| !c.is_whitespace()).collect();
                na_secao = secao.eq_ignore_ascii_case("[remote\"origin\"]");
            } else if na_secao
                && let Some((k, v)) = linha.split_once('=')
                && k.trim().eq_ignore_ascii_case("url")
            {
                let url = crate::seguranca::remover_credenciais_url(v.trim()).0;
                return (!url.is_empty()).then_some(url);
            }
        }
        None
    }

    /// Operação em andamento indicada pelos arquivos de controle do Git.
    pub fn operacao(&self) -> Option<String> {
        let g = &self.git_dir;
        if g.join("rebase-merge").is_dir() || g.join("rebase-apply").is_dir() {
            Some("Rebase em andamento".into())
        } else if g.join("MERGE_HEAD").is_file() {
            Some("Merge em andamento".into())
        } else if g.join("CHERRY_PICK_HEAD").is_file() {
            Some("Cherry-pick em andamento".into())
        } else if g.join("REVERT_HEAD").is_file() {
            Some("Revert em andamento".into())
        } else if g.join("BISECT_LOG").is_file() {
            Some("Bisect em andamento".into())
        } else {
            None
        }
    }
}

fn inicio_do_dia(timestamp: i64) -> i64 {
    Local
        .timestamp_opt(timestamp, 0)
        .single()
        .and_then(|d| d.date_naive().and_hms_opt(0, 0, 0))
        .and_then(|d| Local.from_local_datetime(&d).earliest())
        .map(|d| d.timestamp())
        .unwrap_or(timestamp - timestamp.rem_euclid(86_400))
}

/// Separa "Nome <email> 1700000000 -0300".
fn interpretar_pessoa(valor: &str) -> (String, String, i64) {
    let (antes, depois) = match (valor.find('<'), valor.rfind('>')) {
        (Some(a), Some(b)) if b > a => (&valor[..a], (&valor[a + 1..b], &valor[b + 1..])),
        _ => (valor, ("", "")),
    };
    let data = depois
        .1
        .split_whitespace()
        .next()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (antes.trim().to_owned(), depois.0.to_owned(), data)
}

fn interpretar_commit(oid: Oid, dados: &[u8]) -> Result<Commit, ErroGit> {
    let texto = String::from_utf8_lossy(dados);
    let (cabecalho, mensagem) = texto.split_once("\n\n").unwrap_or((&texto, ""));
    let mut commit = Commit {
        oid,
        autor: String::new(),
        email: String::new(),
        data: 0,
        data_commit: 0,
        mensagem: mensagem.lines().next().unwrap_or("").trim().to_owned(),
        pais: Vec::new(),
    };
    let mut tem_arvore = false;
    for linha in cabecalho.lines() {
        if linha.starts_with(' ') {
            continue; // continuação de um cabeçalho de várias linhas (ex.: gpgsig)
        }
        let (chave, valor) = linha.split_once(' ').unwrap_or((linha, ""));
        match chave {
            "tree" => tem_arvore = true,
            "parent" => commit.pais.push(
                Oid::de_hex(valor).ok_or_else(|| ErroGit::Corrompido("pai inválido".into()))?,
            ),
            "author" => {
                let (nome, email, data) = interpretar_pessoa(valor);
                commit.autor = nome;
                commit.email = email;
                commit.data = data;
            }
            "committer" => commit.data_commit = interpretar_pessoa(valor).2,
            _ => {}
        }
    }
    if !tem_arvore {
        return Err(ErroGit::Corrompido(format!(
            "commit {} sem árvore",
            oid.curto()
        )));
    }
    if commit.data_commit == 0 {
        commit.data_commit = commit.data;
    }
    Ok(commit)
}

/// Consulta completa usada pela interface e pelo terminal.
pub fn consultar(diretorio: &str, agora: i64) -> Result<InfoLocal, ErroGit> {
    let diretorio = diretorio.trim();
    if diretorio.is_empty() {
        return Err(ErroGit::NaoEncontrado(
            "Diretório local não informado no projeto.".into(),
        ));
    }
    let mut repo = Repositorio::abrir(Path::new(diretorio))?;
    let (cabeca, inicio) = repo.cabeca()?;
    let historico = match inicio {
        Some(oid) => repo.historico(oid, agora)?,
        None => Historico {
            por_dia: vec![0; DIAS_GRAFICO],
            total: Some(0),
            contagens_completas: true,
            ..Default::default()
        },
    };
    let alteracoes = status::alteracoes(&mut repo, inicio);
    let mais_recente_arquivo = alteracoes.as_ref().ok().and_then(|a| a.ultima_modificacao);
    let ultima_atividade = [
        historico.recentes.first().map(|c| c.data),
        mais_recente_arquivo,
    ]
    .into_iter()
    .flatten()
    .max();
    Ok(InfoLocal {
        cabeca,
        historico,
        alteracoes,
        operacao: repo.operacao(),
        remoto: repo.remoto(),
        ultima_atividade,
        atualizado_em: agora,
    })
}

#[cfg(test)]
mod testes;
