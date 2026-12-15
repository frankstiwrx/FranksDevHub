//! Leitura de objetos Git: objetos soltos (`objects/xx/...`) e arquivos de
//! pack (`objects/pack/*.idx` + `*.pack`), incluindo deltas.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::ZlibDecoder;

use super::{ErroGit, Oid};

/// Tamanho máximo aceito para um objeto (proteção contra arquivos corrompidos).
const LIMITE_OBJETO: u64 = 512 * 1024 * 1024;
/// Profundidade máxima de cadeias de delta.
const LIMITE_DELTA: usize = 128;
/// Objetos-base mantidos em cache para acelerar cadeias de delta.
const LIMITE_CACHE: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    Commit,
    Arvore,
    Blob,
    Tag,
}

impl Tipo {
    fn de_nome(nome: &[u8]) -> Option<Self> {
        match nome {
            b"commit" => Some(Self::Commit),
            b"tree" => Some(Self::Arvore),
            b"blob" => Some(Self::Blob),
            b"tag" => Some(Self::Tag),
            _ => None,
        }
    }

    fn de_codigo(codigo: u8) -> Option<Self> {
        match codigo {
            1 => Some(Self::Commit),
            2 => Some(Self::Arvore),
            3 => Some(Self::Blob),
            4 => Some(Self::Tag),
            _ => None,
        }
    }
}

fn corrompido(msg: impl Into<String>) -> ErroGit {
    ErroGit::Corrompido(msg.into())
}

/// Índice de um pack carregado em memória.
struct Pack {
    caminho_pack: PathBuf,
    fanout: [u32; 256],
    oids: Vec<Oid>,
    deslocamentos: Vec<u64>,
}

impl Pack {
    fn carregar(idx: &Path) -> Result<Self, ErroGit> {
        let dados = std::fs::read(idx).map_err(ErroGit::io)?;
        let ler_u32 = |p: usize| -> Result<u32, ErroGit> {
            dados
                .get(p..p + 4)
                .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or_else(|| corrompido("índice de pack truncado"))
        };
        let mut fanout = [0u32; 256];
        let total;
        let mut oids = Vec::new();
        let mut deslocamentos = Vec::new();

        if dados.starts_with(b"\xfftOc") {
            if ler_u32(4)? != 2 {
                return Err(ErroGit::NaoSuportado(
                    "versão de índice de pack desconhecida".into(),
                ));
            }
            for (i, f) in fanout.iter_mut().enumerate() {
                *f = ler_u32(8 + i * 4)?;
            }
            total = fanout[255] as usize;
            let base_oids = 8 + 256 * 4;
            let base_offsets = base_oids + total * 20 + total * 4;
            let base_grandes = base_offsets + total * 4;
            for i in 0..total {
                let p = base_oids + i * 20;
                let bytes = dados
                    .get(p..p + 20)
                    .ok_or_else(|| corrompido("índice de pack truncado"))?;
                oids.push(Oid::de_bytes(bytes));
            }
            for i in 0..total {
                let v = ler_u32(base_offsets + i * 4)?;
                if v & 0x8000_0000 != 0 {
                    let j = (v & 0x7fff_ffff) as usize;
                    let p = base_grandes + j * 8;
                    let b = dados
                        .get(p..p + 8)
                        .ok_or_else(|| corrompido("índice de pack truncado"))?;
                    deslocamentos.push(u64::from_be_bytes(b.try_into().unwrap_or_default()));
                } else {
                    deslocamentos.push(u64::from(v));
                }
            }
        } else {
            // Versão 1: fanout seguido de (deslocamento, oid).
            for (i, f) in fanout.iter_mut().enumerate() {
                *f = ler_u32(i * 4)?;
            }
            total = fanout[255] as usize;
            for i in 0..total {
                let p = 256 * 4 + i * 24;
                deslocamentos.push(u64::from(ler_u32(p)?));
                let bytes = dados
                    .get(p + 4..p + 24)
                    .ok_or_else(|| corrompido("índice de pack truncado"))?;
                oids.push(Oid::de_bytes(bytes));
            }
        }

        Ok(Self {
            caminho_pack: idx.with_extension("pack"),
            fanout,
            oids,
            deslocamentos,
        })
    }

    fn procurar(&self, oid: &Oid) -> Option<u64> {
        let primeiro = oid.0[0] as usize;
        let inicio = if primeiro == 0 {
            0
        } else {
            self.fanout[primeiro - 1] as usize
        };
        let fim = self.fanout[primeiro] as usize;
        let faixa = self.oids.get(inicio..fim)?;
        faixa
            .binary_search(oid)
            .ok()
            .map(|i| self.deslocamentos[inicio + i])
    }
}

/// Acesso aos objetos de um repositório.
pub struct Objetos {
    pasta: PathBuf,
    packs: Vec<Pack>,
    cache: HashMap<(usize, u64), (Tipo, Vec<u8>)>,
}

impl Objetos {
    pub fn abrir(pasta_objects: &Path) -> Result<Self, ErroGit> {
        let mut packs = Vec::new();
        if let Ok(entradas) = std::fs::read_dir(pasta_objects.join("pack")) {
            let mut idx: Vec<PathBuf> = entradas
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "idx"))
                .collect();
            idx.sort();
            for caminho in idx {
                packs.push(Pack::carregar(&caminho)?);
            }
        }
        Ok(Self {
            pasta: pasta_objects.to_path_buf(),
            packs,
            cache: HashMap::new(),
        })
    }

    /// Lê um objeto. `Ok(None)` quando ele não existe no repositório.
    pub fn ler(&mut self, oid: &Oid) -> Result<Option<(Tipo, Vec<u8>)>, ErroGit> {
        let hex = oid.hex();
        let solto = self.pasta.join(&hex[..2]).join(&hex[2..]);
        if solto.is_file() {
            return ler_solto(&solto).map(Some);
        }
        for i in 0..self.packs.len() {
            if let Some(deslocamento) = self.packs[i].procurar(oid) {
                return self.ler_do_pack(i, deslocamento, 0).map(Some);
            }
        }
        Ok(None)
    }

    pub fn existe(&self, oid: &Oid) -> bool {
        let hex = oid.hex();
        self.pasta.join(&hex[..2]).join(&hex[2..]).is_file()
            || self.packs.iter().any(|p| p.procurar(oid).is_some())
    }

    fn ler_do_pack(
        &mut self,
        pack: usize,
        deslocamento: u64,
        profundidade: usize,
    ) -> Result<(Tipo, Vec<u8>), ErroGit> {
        if profundidade > LIMITE_DELTA {
            return Err(corrompido("cadeia de deltas longa demais"));
        }
        if let Some(obj) = self.cache.get(&(pack, deslocamento)) {
            return Ok(obj.clone());
        }

        let arquivo = File::open(&self.packs[pack].caminho_pack).map_err(ErroGit::io)?;
        let mut leitor = BufReader::new(arquivo);
        leitor
            .seek(SeekFrom::Start(deslocamento))
            .map_err(ErroGit::io)?;

        let mut byte = ler_byte(&mut leitor)?;
        let codigo = (byte >> 4) & 0x07;
        let mut tamanho = u64::from(byte & 0x0f);
        let mut desloc_bits = 4;
        while byte & 0x80 != 0 {
            byte = ler_byte(&mut leitor)?;
            tamanho |= u64::from(byte & 0x7f) << desloc_bits;
            desloc_bits += 7;
            if desloc_bits > 63 {
                return Err(corrompido("cabeçalho de objeto inválido"));
            }
        }

        let resultado = match codigo {
            1..=4 => {
                let tipo = Tipo::de_codigo(codigo).ok_or_else(|| corrompido("tipo inválido"))?;
                (tipo, inflar(&mut leitor, tamanho)?)
            }
            6 => {
                // OFS_DELTA: base anterior no mesmo pack.
                let mut c = ler_byte(&mut leitor)?;
                let mut recuo = u64::from(c & 0x7f);
                while c & 0x80 != 0 {
                    c = ler_byte(&mut leitor)?;
                    recuo = ((recuo + 1) << 7) | u64::from(c & 0x7f);
                }
                let base_pos = deslocamento
                    .checked_sub(recuo)
                    .ok_or_else(|| corrompido("delta aponta para fora do pack"))?;
                let delta = inflar(&mut leitor, tamanho)?;
                let (tipo, base) = self.ler_do_pack(pack, base_pos, profundidade + 1)?;
                (tipo, aplicar_delta(&base, &delta)?)
            }
            7 => {
                // REF_DELTA: base identificada pelo hash.
                let mut bytes = [0u8; 20];
                leitor.read_exact(&mut bytes).map_err(ErroGit::io)?;
                let base_oid = Oid(bytes);
                let delta = inflar(&mut leitor, tamanho)?;
                let (tipo, base) = match self
                    .packs
                    .iter()
                    .position(|p| p.procurar(&base_oid).is_some())
                {
                    Some(i) => {
                        let pos = self.packs[i].procurar(&base_oid).unwrap_or_default();
                        self.ler_do_pack(i, pos, profundidade + 1)?
                    }
                    None => self
                        .ler(&base_oid)?
                        .ok_or_else(|| corrompido("base de delta não encontrada"))?,
                };
                (tipo, aplicar_delta(&base, &delta)?)
            }
            _ => return Err(corrompido("tipo de objeto desconhecido no pack")),
        };

        if self.cache.len() >= LIMITE_CACHE {
            self.cache.clear();
        }
        self.cache.insert((pack, deslocamento), resultado.clone());
        Ok(resultado)
    }
}

fn ler_byte(leitor: &mut impl Read) -> Result<u8, ErroGit> {
    let mut b = [0u8; 1];
    leitor.read_exact(&mut b).map_err(ErroGit::io)?;
    Ok(b[0])
}

fn inflar(leitor: &mut impl Read, tamanho: u64) -> Result<Vec<u8>, ErroGit> {
    if tamanho > LIMITE_OBJETO {
        return Err(corrompido("objeto grande demais"));
    }
    let mut saida = Vec::with_capacity(tamanho as usize);
    ZlibDecoder::new(leitor)
        .take(tamanho)
        .read_to_end(&mut saida)
        .map_err(|e| corrompido(format!("falha ao descompactar: {}", e)))?;
    if saida.len() as u64 != tamanho {
        return Err(corrompido("objeto com tamanho inesperado"));
    }
    Ok(saida)
}

fn ler_solto(caminho: &Path) -> Result<(Tipo, Vec<u8>), ErroGit> {
    let arquivo = File::open(caminho).map_err(ErroGit::io)?;
    let mut dados = Vec::new();
    ZlibDecoder::new(arquivo)
        .take(LIMITE_OBJETO + 64)
        .read_to_end(&mut dados)
        .map_err(|e| corrompido(format!("objeto solto inválido: {}", e)))?;
    let nulo = dados
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| corrompido("cabeçalho de objeto ausente"))?;
    let cabecalho = &dados[..nulo];
    let espaco = cabecalho
        .iter()
        .position(|&b| b == b' ')
        .ok_or_else(|| corrompido("cabeçalho de objeto inválido"))?;
    let tipo = Tipo::de_nome(&cabecalho[..espaco])
        .ok_or_else(|| corrompido("tipo de objeto desconhecido"))?;
    let tamanho: usize = std::str::from_utf8(&cabecalho[espaco + 1..])
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| corrompido("tamanho de objeto inválido"))?;
    let conteudo = dados.split_off(nulo + 1);
    if conteudo.len() != tamanho {
        return Err(corrompido("objeto solto com tamanho inesperado"));
    }
    Ok((tipo, conteudo))
}

fn ler_varint(dados: &[u8], pos: &mut usize) -> Result<u64, ErroGit> {
    let mut valor = 0u64;
    let mut bits = 0;
    loop {
        let b = *dados
            .get(*pos)
            .ok_or_else(|| corrompido("delta truncado"))?;
        *pos += 1;
        valor |= u64::from(b & 0x7f) << bits;
        bits += 7;
        if b & 0x80 == 0 {
            return Ok(valor);
        }
        if bits > 63 {
            return Err(corrompido("delta inválido"));
        }
    }
}

/// Aplica um delta do Git sobre o objeto-base.
pub fn aplicar_delta(base: &[u8], delta: &[u8]) -> Result<Vec<u8>, ErroGit> {
    let mut pos = 0;
    let tam_base = ler_varint(delta, &mut pos)?;
    let tam_final = ler_varint(delta, &mut pos)?;
    if tam_base != base.len() as u64 {
        return Err(corrompido("delta não corresponde à base"));
    }
    if tam_final > LIMITE_OBJETO {
        return Err(corrompido("objeto grande demais"));
    }
    let mut saida = Vec::with_capacity(tam_final as usize);
    while pos < delta.len() {
        let cmd = delta[pos];
        pos += 1;
        if cmd & 0x80 != 0 {
            let mut deslocamento = 0usize;
            let mut tamanho = 0usize;
            for i in 0..4 {
                if cmd & (1 << i) != 0 {
                    let b = *delta.get(pos).ok_or_else(|| corrompido("delta truncado"))?;
                    deslocamento |= (b as usize) << (8 * i);
                    pos += 1;
                }
            }
            for i in 0..3 {
                if cmd & (0x10 << i) != 0 {
                    let b = *delta.get(pos).ok_or_else(|| corrompido("delta truncado"))?;
                    tamanho |= (b as usize) << (8 * i);
                    pos += 1;
                }
            }
            if tamanho == 0 {
                tamanho = 0x10000;
            }
            let trecho = base
                .get(deslocamento..deslocamento + tamanho)
                .ok_or_else(|| corrompido("delta copia além da base"))?;
            saida.extend_from_slice(trecho);
        } else if cmd != 0 {
            let n = cmd as usize;
            let trecho = delta
                .get(pos..pos + n)
                .ok_or_else(|| corrompido("delta truncado"))?;
            saida.extend_from_slice(trecho);
            pos += n;
        } else {
            return Err(corrompido("instrução de delta inválida"));
        }
    }
    if saida.len() as u64 != tam_final {
        return Err(corrompido("delta gerou tamanho inesperado"));
    }
    Ok(saida)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn aplica_delta_de_copia_e_insercao() {
        let base = b"ola mundo, ola git";
        // tamanho base 18, final 21; copia 0..10, insere "!!!", copia 10..18
        let delta = [
            18, 21, // tamanhos
            0x90, 10, // copia: deslocamento 0, tamanho 10
            3, b'!', b'!', b'!', // insere 3 bytes
            0x91, 10, 8, // copia: deslocamento 10, tamanho 8
        ];
        assert_eq!(
            aplicar_delta(base, &delta).unwrap(),
            b"ola mundo,!!! ola git".to_vec()
        );
    }

    #[test]
    fn recusa_deltas_invalidos() {
        let base = b"abc";
        assert!(aplicar_delta(base, &[4, 1, 1, b'x']).is_err()); // base errada
        assert!(aplicar_delta(base, &[3, 5, 0x90, 9]).is_err()); // copia além
        assert!(aplicar_delta(base, &[3, 1, 0]).is_err()); // instrução 0
    }
}
