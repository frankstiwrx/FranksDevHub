//! SHA-1 (FIPS 180-4), usado apenas para identificar conteúdo como o Git faz.
//! Não é usado para segurança.

pub struct Sha1 {
    estado: [u32; 5],
    bloco: [u8; 64],
    usados: usize,
    total: u64,
}

impl Default for Sha1 {
    fn default() -> Self {
        Self {
            estado: [
                0x6745_2301,
                0xEFCD_AB89,
                0x98BA_DCFE,
                0x1032_5476,
                0xC3D2_E1F0,
            ],
            bloco: [0; 64],
            usados: 0,
            total: 0,
        }
    }
}

impl Sha1 {
    pub fn atualizar(&mut self, mut dados: &[u8]) {
        self.total += dados.len() as u64;
        while !dados.is_empty() {
            let n = (64 - self.usados).min(dados.len());
            self.bloco[self.usados..self.usados + n].copy_from_slice(&dados[..n]);
            self.usados += n;
            dados = &dados[n..];
            if self.usados == 64 {
                let bloco = self.bloco;
                self.processar(&bloco);
                self.usados = 0;
            }
        }
    }

    pub fn finalizar(mut self) -> [u8; 20] {
        let bits = self.total.wrapping_mul(8);
        self.atualizar(&[0x80]);
        while self.usados != 56 {
            self.atualizar(&[0]);
        }
        self.atualizar(&bits.to_be_bytes());
        let mut saida = [0u8; 20];
        for (i, palavra) in self.estado.iter().enumerate() {
            saida[i * 4..i * 4 + 4].copy_from_slice(&palavra.to_be_bytes());
        }
        saida
    }

    fn processar(&mut self, bloco: &[u8; 64]) {
        let mut w = [0u32; 80];
        for (i, palavra) in w.iter_mut().take(16).enumerate() {
            *palavra = u32::from_be_bytes([
                bloco[i * 4],
                bloco[i * 4 + 1],
                bloco[i * 4 + 2],
                bloco[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = self.estado;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (s, v) in self.estado.iter_mut().zip([a, b, c, d, e]) {
            *s = s.wrapping_add(v);
        }
    }
}

/// Hash de um objeto Git: `"<tipo> <tamanho>\0" + conteúdo`.
pub fn hash_objeto(tipo: &str, conteudo: &[u8]) -> [u8; 20] {
    let mut h = Sha1::default();
    h.atualizar(format!("{} {}\0", tipo, conteudo.len()).as_bytes());
    h.atualizar(conteudo);
    h.finalizar()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{:02x}", x)).collect()
    }

    #[test]
    fn vetores_oficiais() {
        let calc = |s: &[u8]| {
            let mut h = Sha1::default();
            h.atualizar(s);
            hex(&h.finalizar())
        };
        assert_eq!(calc(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(calc(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            calc(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
        assert_eq!(
            calc(&vec![b'a'; 1_000_000]),
            "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
        );
    }

    #[test]
    fn atualizacao_em_partes() {
        let mut h = Sha1::default();
        for parte in b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".chunks(7) {
            h.atualizar(parte);
        }
        assert_eq!(
            hex(&h.finalizar()),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    #[test]
    fn hash_de_blob_igual_ao_git() {
        // `echo -n "ola" | git hash-object --stdin`
        assert_eq!(
            hex(&hash_objeto("blob", b"")),
            "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
        );
        assert_eq!(
            hex(&hash_objeto("blob", b"hello world\n")),
            "3b18e512dba79e4c8300dd08aeb37f8e728b8dad"
        );
    }
}
