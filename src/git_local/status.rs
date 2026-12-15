//! Alterações pendentes: HEAD × índice (preparadas), índice × pasta de
//! trabalho (não preparadas), arquivos novos e conflitos.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::ignorar::Regras;
use super::indice::{self, Entrada, MODO_SUBMODULO};
use super::objetos::Tipo;
use super::sha1::hash_objeto;
use super::{ErroGit, Oid, Repositorio};

/// Máximo de arquivos e pastas visitados ao procurar arquivos novos.
pub const LIMITE_ARQUIVOS: usize = 50_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoAlteracao {
    Modificado,
    Adicionado,
    Removido,
    Novo,
    Conflito,
}

impl TipoAlteracao {
    pub fn texto(&self) -> &'static str {
        match self {
            Self::Modificado => "Modificado",
            Self::Adicionado => "Adicionado",
            Self::Removido => "Removido",
            Self::Novo => "Novo",
            Self::Conflito => "Conflito",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alteracao {
    pub caminho: String,
    pub tipo: TipoAlteracao,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alteracoes {
    /// Já adicionadas ao índice (`git add`), ainda sem commit.
    pub preparadas: Vec<Alteracao>,
    /// Alteradas na pasta de trabalho e não adicionadas.
    pub nao_preparadas: Vec<Alteracao>,
    /// Arquivos que o Git ainda não acompanha (e não estão ignorados).
    pub novos: Vec<String>,
    pub conflitos: Vec<String>,
    /// A busca por arquivos novos parou no limite de arquivos visitados.
    pub limite_atingido: bool,
    /// Data de modificação mais recente entre os arquivos alterados ou novos.
    pub ultima_modificacao: Option<i64>,
}

impl Alteracoes {
    pub fn total(&self) -> usize {
        self.preparadas.len() + self.nao_preparadas.len() + self.novos.len() + self.conflitos.len()
    }

    pub fn limpo(&self) -> bool {
        self.total() == 0
    }
}

fn caminho_em(raiz: &Path, relativo: &str) -> PathBuf {
    let mut p = raiz.to_path_buf();
    for parte in relativo.split('/') {
        p.push(parte);
    }
    p
}

fn mtime(meta: &std::fs::Metadata) -> Option<i64> {
    meta.modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
}

/// Lê recursivamente a árvore do commit: caminho -> (hash, modo).
fn arvore(
    repo: &mut Repositorio,
    oid: &Oid,
    prefixo: &str,
    saida: &mut BTreeMap<String, (Oid, u32)>,
) -> Result<(), ErroGit> {
    let (tipo, dados) = repo
        .objetos
        .ler(oid)?
        .ok_or_else(|| ErroGit::Corrompido(format!("árvore {} não encontrada", oid.curto())))?;
    if tipo != Tipo::Arvore {
        return Err(ErroGit::Corrompido("objeto de árvore inválido".into()));
    }
    let mut p = 0;
    while p < dados.len() {
        let espaco = dados[p..]
            .iter()
            .position(|&c| c == b' ')
            .ok_or_else(|| ErroGit::Corrompido("entrada de árvore inválida".into()))?;
        let modo = u32::from_str_radix(&String::from_utf8_lossy(&dados[p..p + espaco]), 8)
            .map_err(|_| ErroGit::Corrompido("modo de árvore inválido".into()))?;
        p += espaco + 1;
        let nulo = dados[p..]
            .iter()
            .position(|&c| c == 0)
            .ok_or_else(|| ErroGit::Corrompido("entrada de árvore inválida".into()))?;
        let nome = String::from_utf8_lossy(&dados[p..p + nulo]).into_owned();
        p += nulo + 1;
        let bytes = dados
            .get(p..p + 20)
            .ok_or_else(|| ErroGit::Corrompido("entrada de árvore truncada".into()))?;
        let filho = Oid::de_bytes(bytes);
        p += 20;
        let caminho = format!("{}{}", prefixo, nome);
        if modo == 0o040_000 {
            arvore(repo, &filho, &format!("{}/", caminho), saida)?;
        } else {
            saida.insert(caminho, (filho, modo));
        }
    }
    Ok(())
}

fn arvore_do_commit(
    repo: &mut Repositorio,
    commit: &Oid,
) -> Result<BTreeMap<String, (Oid, u32)>, ErroGit> {
    let (_, dados) = repo
        .objetos
        .ler(commit)?
        .ok_or_else(|| ErroGit::Corrompido("commit do HEAD não encontrado".into()))?;
    let texto = String::from_utf8_lossy(&dados);
    let raiz = texto
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("tree "))
        .and_then(Oid::de_hex)
        .ok_or_else(|| ErroGit::Corrompido("commit sem árvore".into()))?;
    let mut saida = BTreeMap::new();
    arvore(repo, &raiz, "", &mut saida)?;
    Ok(saida)
}

/// O arquivo da pasta de trabalho difere do conteúdo registrado no índice?
fn alterado_no_disco(caminho: &Path, meta: &std::fs::Metadata, e: &Entrada) -> bool {
    // Mesmos tamanho e data do índice: o Git considera o arquivo inalterado.
    if meta.len() as u32 == e.tamanho && mtime(meta) == Some(i64::from(e.mtime_s)) {
        return false;
    }
    let Ok(conteudo) = std::fs::read(caminho) else {
        return true;
    };
    if Oid(hash_objeto("blob", &conteudo)) == e.oid {
        return false;
    }
    // Conversão de fim de linha (core.autocrlf): CRLF no disco, LF no Git.
    if conteudo.windows(2).any(|w| w == b"\r\n") {
        let normalizado: Vec<u8> = conteudo
            .iter()
            .enumerate()
            .filter(|(i, c)| !(**c == b'\r' && conteudo.get(i + 1) == Some(&b'\n')))
            .map(|(_, c)| *c)
            .collect();
        if Oid(hash_objeto("blob", &normalizado)) == e.oid {
            return false;
        }
    }
    true
}

pub fn alteracoes(repo: &mut Repositorio, head: Option<Oid>) -> Result<Alteracoes, ErroGit> {
    let entradas = indice::ler(&repo.git_dir.join("index"))?.unwrap_or_default();
    let mut r = Alteracoes::default();
    let mut ultima: Option<i64> = None;

    // Conflitos e entradas normais.
    let mut normais: BTreeMap<&str, &Entrada> = BTreeMap::new();
    let mut conflitos: HashSet<&str> = HashSet::new();
    for e in &entradas {
        if e.estagio == 0 {
            normais.insert(e.caminho.as_str(), e);
        } else {
            conflitos.insert(e.caminho.as_str());
        }
    }
    r.conflitos = conflitos.iter().map(|c| c.to_string()).collect();
    r.conflitos.sort();

    // 1. Preparadas: HEAD × índice.
    let arvore_head = match head {
        Some(oid) => arvore_do_commit(repo, &oid)?,
        None => BTreeMap::new(),
    };
    for (caminho, e) in &normais {
        if e.intencao {
            continue;
        }
        match arvore_head.get(*caminho) {
            None => r.preparadas.push(Alteracao {
                caminho: caminho.to_string(),
                tipo: TipoAlteracao::Adicionado,
            }),
            Some((oid, modo)) if *oid != e.oid || *modo != e.modo => r.preparadas.push(Alteracao {
                caminho: caminho.to_string(),
                tipo: TipoAlteracao::Modificado,
            }),
            _ => {}
        }
    }
    for caminho in arvore_head.keys() {
        if !normais.contains_key(caminho.as_str()) && !conflitos.contains(caminho.as_str()) {
            r.preparadas.push(Alteracao {
                caminho: caminho.clone(),
                tipo: TipoAlteracao::Removido,
            });
        }
    }

    // 2. Não preparadas: índice × pasta de trabalho.
    for (caminho, e) in &normais {
        if e.pular_worktree || e.modo == MODO_SUBMODULO {
            continue;
        }
        let completo = caminho_em(&repo.raiz, caminho);
        match std::fs::symlink_metadata(&completo) {
            Err(_) => r.nao_preparadas.push(Alteracao {
                caminho: caminho.to_string(),
                tipo: TipoAlteracao::Removido,
            }),
            Ok(meta) if meta.is_dir() => r.nao_preparadas.push(Alteracao {
                caminho: caminho.to_string(),
                tipo: TipoAlteracao::Modificado,
            }),
            Ok(meta) => {
                if e.intencao || alterado_no_disco(&completo, &meta, e) {
                    ultima = ultima.max(mtime(&meta));
                    r.nao_preparadas.push(Alteracao {
                        caminho: caminho.to_string(),
                        tipo: TipoAlteracao::Modificado,
                    });
                }
            }
        }
    }

    // 3. Arquivos novos (fora do índice e não ignorados).
    let acompanhados: HashSet<&str> = entradas.iter().map(|e| e.caminho.as_str()).collect();
    let mut regras = Regras::default();
    if let Ok(exclude) = std::fs::read_to_string(repo.comum.join("info").join("exclude")) {
        regras.adicionar("", &exclude);
    }
    let mut visitados = 0usize;
    let mut pilha: Vec<(PathBuf, String, Regras)> =
        vec![(repo.raiz.clone(), String::new(), regras)];
    while let Some((pasta, relativo, mut regras)) = pilha.pop() {
        if let Ok(gitignore) = std::fs::read_to_string(pasta.join(".gitignore")) {
            regras.adicionar(&relativo, &gitignore);
        }
        let Ok(leitura) = std::fs::read_dir(&pasta) else {
            continue;
        };
        let mut itens: Vec<_> = leitura.filter_map(|e| e.ok()).collect();
        itens.sort_by_key(|e| e.file_name());
        for item in itens {
            visitados += 1;
            if visitados > LIMITE_ARQUIVOS {
                r.limite_atingido = true;
                break;
            }
            let nome = item.file_name().to_string_lossy().into_owned();
            if relativo.is_empty() && nome == ".git" {
                continue;
            }
            let caminho_rel = format!("{}{}", relativo, nome);
            let Ok(tipo) = item.file_type() else {
                continue;
            };
            if tipo.is_dir() {
                if nome == ".git" || regras.ignorado(&caminho_rel, true) {
                    continue; // pasta ignorada ou repositório aninhado
                }
                if acompanhados.contains(caminho_rel.as_str()) {
                    continue; // submódulo
                }
                pilha.push((item.path(), format!("{}/", caminho_rel), regras.clone()));
            } else if !acompanhados.contains(caminho_rel.as_str())
                && !regras.ignorado(&caminho_rel, false)
            {
                if let Ok(meta) = item.metadata() {
                    ultima = ultima.max(mtime(&meta));
                }
                r.novos.push(caminho_rel);
            }
        }
        if r.limite_atingido {
            break;
        }
    }

    r.preparadas.sort_by(|a, b| a.caminho.cmp(&b.caminho));
    r.nao_preparadas.sort_by(|a, b| a.caminho.cmp(&b.caminho));
    r.novos.sort();
    r.ultima_modificacao = ultima;
    Ok(r)
}
