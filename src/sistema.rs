//! Integração com o sistema operacional: abrir endereços e programas.
//! Nenhum comando passa por um interpretador de comandos (cmd/PowerShell):
//! os argumentos vão direto ao programa, sem risco de injeção.

use std::process::Command;

/// Aceita apenas endereços web simples (http/https, sem espaços ou aspas).
pub fn url_valida(url: &str) -> bool {
    let url = url.trim();
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() > "https://".len()
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "\"'<>^`|".contains(c))
}

/// Abre o endereço no navegador padrão.
pub fn abrir_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    if !url_valida(url) {
        return Err(format!(
            "Endereço inválido para abrir no navegador: {}",
            url
        ));
    }

    #[cfg(windows)]
    let resultado = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(not(windows))]
    let resultado = Command::new("xdg-open").arg(url).spawn();

    resultado
        .map(|_| ())
        .map_err(|erro| format!("Não foi possível abrir o navegador: {}", erro))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn valida_enderecos() {
        assert!(url_valida("https://github.com/eu/hub"));
        assert!(url_valida(" http://localhost:8080/a?b=1 "));
        assert!(!url_valida("https://"));
        assert!(!url_valida("file:///C:/Windows/system32/calc.exe"));
        assert!(!url_valida("C:\\Windows\\notepad.exe"));
        assert!(!url_valida("https://a.com/\" & calc"));
        assert!(!url_valida("https://a.com/x y"));
        assert!(!url_valida("javascript:alert(1)"));
    }

    #[test]
    fn recusa_endereco_invalido_sem_executar() {
        assert!(abrir_url("ftp://exemplo.com").is_err());
    }
}
