//! Regras de `.gitignore` e `.git/info/exclude` (padrões comuns).
//!
//! Suporta: comentários, negação (`!`), diretórios (`/` no final), padrões
//! ancorados (com `/` no início ou no meio), `*`, `?`, `[...]` e `**`.
//! Não lê o arquivo global (`core.excludesFile`).

#[derive(Clone, Debug)]
struct Padrao {
    /// Pasta (relativa à raiz, com `/` no final ou vazia) onde a regra vale.
    base: String,
    padrao: Vec<u8>,
    negado: bool,
    so_diretorio: bool,
    /// Compara com o caminho relativo à base em vez de só o nome.
    ancorado: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Regras {
    padroes: Vec<Padrao>,
}

impl Regras {
    /// Adiciona as regras de um arquivo localizado na pasta `base`
    /// (relativa à raiz, ex.: `""` ou `"src/"`).
    pub fn adicionar(&mut self, base: &str, conteudo: &str) {
        for linha in conteudo.lines() {
            let linha = linha.trim_end_matches('\r');
            let linha = linha.trim_end_matches([' ', '\t']);
            if linha.is_empty() || linha.starts_with('#') {
                continue;
            }
            let (negado, mut p) = match linha.strip_prefix('!') {
                Some(r) => (true, r),
                None => (false, linha.strip_prefix('\\').unwrap_or(linha)),
            };
            let so_diretorio = p.ends_with('/');
            p = p.trim_end_matches('/');
            if p.is_empty() {
                continue;
            }
            let ancorado = p.contains('/');
            let p = p.trim_start_matches('/');
            self.padroes.push(Padrao {
                base: base.to_owned(),
                padrao: p.as_bytes().to_vec(),
                negado,
                so_diretorio,
                ancorado,
            });
        }
    }

    /// Indica se o caminho (relativo à raiz, com `/`) está ignorado.
    pub fn ignorado(&self, caminho: &str, eh_diretorio: bool) -> bool {
        let mut resultado = false;
        for p in &self.padroes {
            if p.so_diretorio && !eh_diretorio {
                continue;
            }
            let Some(relativo) = caminho.strip_prefix(p.base.as_str()) else {
                continue;
            };
            let alvo = if p.ancorado {
                relativo
            } else {
                relativo.rsplit('/').next().unwrap_or(relativo)
            };
            if corresponde(&p.padrao, alvo.as_bytes()) {
                resultado = !p.negado;
            }
        }
        resultado
    }
}

/// Correspondência de padrão no estilo do Git (`*` não atravessa `/`).
fn corresponde(padrao: &[u8], texto: &[u8]) -> bool {
    if padrao.is_empty() {
        return texto.is_empty();
    }
    // `**/` no início ou no meio: zero ou mais diretórios.
    if padrao.starts_with(b"**/") {
        let resto = &padrao[3..];
        if corresponde(resto, texto) {
            return true;
        }
        return texto
            .iter()
            .enumerate()
            .filter(|(_, c)| **c == b'/')
            .any(|(i, _)| corresponde(resto, &texto[i + 1..]));
    }
    // `/**` no final: tudo dentro da pasta.
    if padrao == b"/**" {
        return texto.first() == Some(&b'/');
    }
    if padrao == b"**" {
        return true;
    }
    match padrao[0] {
        b'*' => {
            let resto = &padrao[1..];
            for i in 0..=texto.len() {
                if corresponde(resto, &texto[i..]) {
                    return true;
                }
                if i < texto.len() && texto[i] == b'/' {
                    break;
                }
            }
            false
        }
        b'?' => !texto.is_empty() && texto[0] != b'/' && corresponde(&padrao[1..], &texto[1..]),
        b'[' => {
            let Some(fim) = padrao[1..].iter().position(|&c| c == b']').map(|i| i + 1) else {
                return !texto.is_empty()
                    && texto[0] == b'['
                    && corresponde(&padrao[1..], &texto[1..]);
            };
            let Some(&c) = texto.first() else {
                return false;
            };
            let mut classe = &padrao[1..fim];
            let negada = matches!(classe.first(), Some(b'!') | Some(b'^'));
            if negada {
                classe = &classe[1..];
            }
            let mut ok = false;
            let mut i = 0;
            while i < classe.len() {
                if i + 2 < classe.len() && classe[i + 1] == b'-' {
                    if classe[i] <= c && c <= classe[i + 2] {
                        ok = true;
                    }
                    i += 3;
                } else {
                    if classe[i] == c {
                        ok = true;
                    }
                    i += 1;
                }
            }
            ok != negada && c != b'/' && corresponde(&padrao[fim + 1..], &texto[1..])
        }
        b'\\' if padrao.len() > 1 => {
            !texto.is_empty() && texto[0] == padrao[1] && corresponde(&padrao[2..], &texto[1..])
        }
        p => !texto.is_empty() && texto[0] == p && corresponde(&padrao[1..], &texto[1..]),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn regras(conteudo: &str) -> Regras {
        let mut r = Regras::default();
        r.adicionar("", conteudo);
        r
    }

    #[test]
    fn padroes_basicos() {
        let r = regras("# comentário\n/target\n*.log\nnode_modules/\n!importante.log\n");
        assert!(r.ignorado("target", true));
        assert!(!r.ignorado("src/target", true), "ancorado na raiz");
        assert!(r.ignorado("a/b/erro.log", false));
        assert!(!r.ignorado("a/b/importante.log", false), "negação");
        assert!(r.ignorado("web/node_modules", true));
        assert!(!r.ignorado("node_modules", false), "só diretórios");
        assert!(!r.ignorado("src/main.rs", false));
    }

    #[test]
    fn asterisco_duplo_e_classes() {
        let r = regras("docs/**/*.tmp\n**/cache\nbuild/**\narq[0-9].txt\n");
        assert!(r.ignorado("docs/a.tmp", false));
        assert!(r.ignorado("docs/x/y/a.tmp", false));
        assert!(!r.ignorado("outro/a.tmp", false));
        assert!(r.ignorado("cache", true));
        assert!(r.ignorado("a/b/cache", true));
        assert!(r.ignorado("build/x/y.o", false));
        assert!(r.ignorado("arq7.txt", false));
        assert!(!r.ignorado("arqx.txt", false));
        assert!(!corresponde(b"*.rs", b"src/main.rs"), "* não atravessa /");
    }

    #[test]
    fn regras_de_subpasta() {
        let mut r = Regras::default();
        r.adicionar("", "*.bak\n");
        r.adicionar("web/", "dist\n/local.env\n");
        assert!(r.ignorado("web/dist", true));
        assert!(r.ignorado("web/a/dist", true));
        assert!(
            !r.ignorado("dist", true),
            "regra da subpasta não vale na raiz"
        );
        assert!(r.ignorado("web/local.env", false));
        assert!(!r.ignorado("web/a/local.env", false));
        assert!(r.ignorado("web/x.bak", false));
    }
}
