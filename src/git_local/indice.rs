//! Leitura do índice do Git (`.git/index`), versões 2, 3 e 4.

use std::path::Path;

use super::sha1::Sha1;
use super::{ErroGit, Oid};

#[derive(Clone, Debug, PartialEq)]
pub struct Entrada {
    /// Caminho relativo com `/` como separador.
    pub caminho: String,
    pub oid: Oid,
    pub modo: u32,
    /// Tamanho do arquivo (32 bits menos significativos, como no Git).
    pub tamanho: u32,
    pub mtime_s: u32,
    /// 0 = normal; 1 a 3 = lados de um conflito.
    pub estagio: u8,
    /// Arquivo fora da cópia de trabalho (`skip-worktree`).
    pub pular_worktree: bool,
    /// Adicionado com `git add -N` (ainda sem conteúdo no índice).
    pub intencao: bool,
}

pub const MODO_SUBMODULO: u32 = 0o160_000;
const MODO_DIRETORIO: u32 = 0o040_000;

fn corrompido(m: &str) -> ErroGit {
    ErroGit::Corrompido(format!("índice: {}", m))
}

fn u32_em(dados: &[u8], p: usize) -> Result<u32, ErroGit> {
    dados
        .get(p..p + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| corrompido("arquivo truncado"))
}

fn u16_em(dados: &[u8], p: usize) -> Result<u16, ErroGit> {
    dados
        .get(p..p + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or_else(|| corrompido("arquivo truncado"))
}

/// Lê o índice. `Ok(None)` se o repositório ainda não tem índice.
pub fn ler(caminho: &Path) -> Result<Option<Vec<Entrada>>, ErroGit> {
    let dados = match std::fs::read(caminho) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ErroGit::io(e)),
    };
    interpretar(&dados).map(Some)
}

pub fn interpretar(dados: &[u8]) -> Result<Vec<Entrada>, ErroGit> {
    if dados.len() < 12 + 20 || &dados[..4] != b"DIRC" {
        return Err(corrompido("assinatura inválida"));
    }
    let corpo = &dados[..dados.len() - 20];
    let mut h = Sha1::default();
    h.atualizar(corpo);
    if h.finalizar() != dados[dados.len() - 20..] {
        return Err(corrompido("soma de verificação não confere"));
    }

    let versao = u32_em(dados, 4)?;
    if !(2..=4).contains(&versao) {
        return Err(ErroGit::NaoSuportado(format!("índice versão {}", versao)));
    }
    let total = u32_em(dados, 8)? as usize;
    let mut entradas = Vec::with_capacity(total);
    let mut p = 12;
    let mut anterior = String::new();

    for _ in 0..total {
        let inicio = p;
        let mtime_s = u32_em(corpo, p + 8)?;
        let modo = u32_em(corpo, p + 24)?;
        let tamanho = u32_em(corpo, p + 36)?;
        let oid_bytes = corpo
            .get(p + 40..p + 60)
            .ok_or_else(|| corrompido("entrada truncada"))?;
        let oid = Oid::de_bytes(oid_bytes);
        let flags = u16_em(corpo, p + 60)?;
        p += 62;
        let estagio = ((flags >> 12) & 0x3) as u8;
        let mut pular_worktree = false;
        let mut intencao = false;
        if flags & 0x4000 != 0 {
            if versao < 3 {
                return Err(corrompido("flags estendidas em índice versão 2"));
            }
            let extra = u16_em(corpo, p)?;
            pular_worktree = extra & 0x4000 != 0;
            intencao = extra & 0x2000 != 0;
            p += 2;
        }

        let caminho = if versao == 4 {
            // Compressão de prefixo: remove N bytes do caminho anterior.
            let mut b = *corpo.get(p).ok_or_else(|| corrompido("entrada truncada"))?;
            p += 1;
            let mut remover = usize::from(b & 0x7f);
            while b & 0x80 != 0 {
                b = *corpo.get(p).ok_or_else(|| corrompido("entrada truncada"))?;
                p += 1;
                remover = ((remover + 1) << 7) | usize::from(b & 0x7f);
            }
            let fim = corpo[p..]
                .iter()
                .position(|&c| c == 0)
                .ok_or_else(|| corrompido("caminho sem terminador"))?;
            let sufixo = String::from_utf8_lossy(&corpo[p..p + fim]);
            p += fim + 1;
            let base = anterior
                .len()
                .checked_sub(remover)
                .ok_or_else(|| corrompido("compressão de caminho inválida"))?;
            format!("{}{}", &anterior[..base], sufixo)
        } else {
            let fim = corpo[p..]
                .iter()
                .position(|&c| c == 0)
                .ok_or_else(|| corrompido("caminho sem terminador"))?;
            let caminho = String::from_utf8_lossy(&corpo[p..p + fim]).into_owned();
            // Entradas ocupam múltiplos de 8 bytes, com ao menos um zero final.
            let tamanho_entrada = (p + fim - inicio + 8) & !7;
            p = inicio + tamanho_entrada;
            caminho
        };

        if modo == MODO_DIRETORIO {
            return Err(ErroGit::NaoSuportado(
                "índice esparso (sparse index)".into(),
            ));
        }
        anterior = caminho.clone();
        entradas.push(Entrada {
            caminho,
            oid,
            modo,
            tamanho,
            mtime_s,
            estagio,
            pular_worktree,
            intencao,
        });
    }

    // Extensões: algumas mudam o significado das entradas.
    while p + 8 <= corpo.len() {
        let assinatura = &corpo[p..p + 4];
        let tamanho = u32_em(corpo, p + 4)? as usize;
        match assinatura {
            b"link" => {
                return Err(ErroGit::NaoSuportado(
                    "índice dividido (split index)".into(),
                ));
            }
            b"sdir" => {
                return Err(ErroGit::NaoSuportado(
                    "índice esparso (sparse index)".into(),
                ));
            }
            _ => {}
        }
        p += 8 + tamanho;
    }

    Ok(entradas)
}
