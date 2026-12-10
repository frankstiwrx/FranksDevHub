//! Detecção conservadora de credenciais em textos exportados.
//! Na dúvida, a linha é omitida: é melhor perder uma linha do contexto do que
//! entregar uma senha ou um token a um serviço externo.

/// Palavras que, seguidas de `:` ou `=`, indicam atribuição de um segredo.
const PALAVRAS: [&str; 16] = [
    "senha",
    "password",
    "passwd",
    "pwd",
    "token",
    "secret",
    "segredo",
    "api_key",
    "apikey",
    "api-key",
    "chave de api",
    "chave da api",
    "private_key",
    "credencial",
    "credential",
    "authorization",
];

/// Prefixos conhecidos de tokens e chaves.
const PREFIXOS: [&str; 14] = [
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "sk-",
    "sk_live_",
    "rk_live_",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "AIza",
];

fn atribuicao(linha_minuscula: &str) -> bool {
    PALAVRAS.iter().any(|palavra| {
        linha_minuscula.match_indices(palavra).any(|(pos, _)| {
            let resto = linha_minuscula[pos + palavra.len()..].trim_start();
            // Aceita "TOKEN=", "senha:" e também "GITHUB_TOKEN_X=".
            let resto = resto.trim_start_matches(|c: char| {
                c.is_alphanumeric() || c == '_' || c == '"' || c == '\''
            });
            let resto = resto.trim_start();
            resto.starts_with('=') || resto.starts_with(':')
        })
    })
}

fn palavra_sensivel(palavra: &str) -> bool {
    let palavra = palavra.trim_matches(|c: char| "\"'`,;()[]{}<>".contains(c));
    if PREFIXOS
        .iter()
        .any(|p| palavra.starts_with(p) && palavra.len() >= p.len() + 12)
    {
        return true;
    }
    if palavra.starts_with("Bearer") || palavra.contains("-----BEGIN") {
        return true;
    }
    // Endereço com usuário e senha: esquema://usuario:senha@host
    remover_credenciais_url(palavra).1
}

/// Indica se a linha parece conter uma credencial.
pub fn linha_sensivel(linha: &str) -> bool {
    let minuscula = linha.to_lowercase();
    if minuscula.contains("bearer ") || minuscula.contains("private key-----") {
        return true;
    }
    atribuicao(&minuscula) || linha.split_whitespace().any(palavra_sensivel)
}

/// Remove `usuario:senha@` de um endereço. Retorna o endereço limpo e se
/// algo foi removido.
pub fn remover_credenciais_url(url: &str) -> (String, bool) {
    let Some(inicio) = url.find("://") else {
        return (url.to_owned(), false);
    };
    let resto = &url[inicio + 3..];
    let fim_host = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let Some(arroba) = resto[..fim_host].rfind('@') else {
        return (url.to_owned(), false);
    };
    let limpa = format!("{}{}", &url[..inicio + 3], &resto[arroba + 1..]);
    (limpa, true)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn detecta_atribuicoes() {
        for linha in [
            "senha: 123456",
            "Password = hunter2",
            "GITHUB_TOKEN=abc",
            "export API_KEY=xyz",
            "DATABASE_PASSWORD=segredo",
            "\"client_secret\": \"valor\"",
            "Authorization: Bearer abc.def",
            "chave de api: 999",
        ] {
            assert!(linha_sensivel(linha), "{linha}");
        }
    }

    #[test]
    fn detecta_tokens_conhecidos() {
        for linha in [
            "use ghp_1234567890abcdefghij no CI",
            "chave sk-proj-abcdefghijklmnop",
            "AKIAIOSFODNN7EXAMPLE",
            "postgres://admin:s3nh4@localhost/db",
            "-----BEGIN RSA PRIVATE KEY-----",
        ] {
            assert!(linha_sensivel(linha), "{linha}");
        }
    }

    #[test]
    fn preserva_texto_comum() {
        for linha in [
            "O token expira em uma hora",
            "Implementar tela de senha",
            "cargo build --release",
            "https://github.com/exemplo/hub",
            "sk-1",
            "Usar o crate secrecy no futuro",
        ] {
            assert!(!linha_sensivel(linha), "{linha}");
        }
    }

    #[test]
    fn limpa_urls() {
        assert_eq!(
            remover_credenciais_url("https://user:ghp_x@github.com/a/b.git"),
            ("https://github.com/a/b.git".to_string(), true)
        );
        assert_eq!(
            remover_credenciais_url("https://github.com/a/b"),
            ("https://github.com/a/b".to_string(), false)
        );
        assert_eq!(
            remover_credenciais_url("git@github.com:a/b.git"),
            ("git@github.com:a/b.git".to_string(), false)
        );
        // Um @ depois do host não é credencial.
        assert!(!remover_credenciais_url("https://site.com/@usuario").1);
    }
}
