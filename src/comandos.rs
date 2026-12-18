//! Biblioteca de comandos de cada projeto.
//!
//! Os comandos são **documentação copiável**: este módulo só valida, organiza
//! e formata texto. Nenhuma função aqui (nem na interface) executa comandos.

use crate::modelo::{CategoriaComando, Comando, Projeto};
use crate::seguranca;

/// Campos editáveis de um comando.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Rascunho {
    pub categoria: CategoriaComando,
    pub titulo: String,
    pub comando: String,
    pub pasta: String,
    pub observacao: String,
}

impl Rascunho {
    pub fn de(comando: &Comando) -> Self {
        Self {
            categoria: comando.categoria,
            titulo: comando.titulo.clone(),
            comando: comando.comando.clone(),
            pasta: comando.pasta.clone(),
            observacao: comando.observacao.clone(),
        }
    }
}

/// Padroniza a pasta relativa: separador `/`, sem `./` inicial nem barras
/// sobrando. O mesmo texto funciona no notebook e no desktop.
pub fn normalizar_pasta(pasta: &str) -> String {
    let unificada = pasta.trim().replace('\\', "/");
    let partes: Vec<&str> = unificada
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    partes.join("/")
}

fn pasta_absoluta(pasta: &str) -> bool {
    let p = pasta.trim();
    let bytes = p.as_bytes();
    p.starts_with('/')
        || p.starts_with('\\')
        || p.starts_with('~')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || p.contains('%')
        || p.starts_with('$')
}

/// Confere um rascunho antes de gravar. Recusa campos obrigatórios vazios,
/// pastas absolutas e qualquer linha que pareça conter credenciais.
pub fn validar(r: &Rascunho) -> Result<(), String> {
    if r.titulo.trim().is_empty() {
        return Err("Informe um título para o comando.".into());
    }
    if r.comando.trim().is_empty() {
        return Err("Informe o comando.".into());
    }
    if pasta_absoluta(&r.pasta) {
        return Err(
            "Use uma pasta relativa ao diretório do projeto (ex.: frontend ou src/app), \
             para que o comando sirva em qualquer computador."
                .into(),
        );
    }
    let campos = [
        ("título", &r.titulo),
        ("comando", &r.comando),
        ("pasta", &r.pasta),
        ("observação", &r.observacao),
    ];
    for (nome, texto) in campos {
        if texto.lines().any(seguranca::linha_sensivel) {
            return Err(format!(
                "O campo {} parece conter uma senha, token ou chave. Credenciais não \
                 são armazenadas: use uma variável de ambiente ou um gerenciador de senhas.",
                nome
            ));
        }
    }
    Ok(())
}

fn aplicar(comando: &mut Comando, r: &Rascunho) {
    comando.categoria = r.categoria;
    comando.titulo = r.titulo.trim().to_owned();
    comando.comando = r
        .comando
        .trim_end()
        .trim_start_matches(['\r', '\n'])
        .to_owned();
    comando.pasta = normalizar_pasta(&r.pasta);
    comando.observacao = r.observacao.trim().to_owned();
}

/// Adiciona um comando validado e devolve o novo ID.
pub fn adicionar(projeto: &mut Projeto, r: &Rascunho) -> Result<u32, String> {
    validar(r)?;
    let id = projeto
        .proximo_id_comando
        .max(projeto.comandos.iter().map(|c| c.id + 1).max().unwrap_or(1))
        .max(1);
    let proximo = id
        .checked_add(1)
        .ok_or("Limite de IDs de comando atingido.")?;
    let mut comando = Comando {
        id,
        ..Default::default()
    };
    aplicar(&mut comando, r);
    projeto.comandos.push(comando);
    projeto.proximo_id_comando = proximo;
    Ok(id)
}

pub fn atualizar(projeto: &mut Projeto, id: u32, r: &Rascunho) -> Result<(), String> {
    validar(r)?;
    let comando = projeto
        .comandos
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or("Comando não encontrado.")?;
    aplicar(comando, r);
    Ok(())
}

pub fn remover(projeto: &mut Projeto, id: u32) -> bool {
    let antes = projeto.comandos.len();
    projeto.comandos.retain(|c| c.id != id);
    projeto.comandos.len() != antes
}

/// Troca a posição do comando com o anterior (`acima`) ou o seguinte da
/// mesma categoria. Devolve se algo mudou.
pub fn mover(projeto: &mut Projeto, id: u32, acima: bool) -> bool {
    let Some(pos) = projeto.comandos.iter().position(|c| c.id == id) else {
        return false;
    };
    let categoria = projeto.comandos[pos].categoria;
    let mesma = |c: &Comando| c.categoria == categoria;
    let vizinho = if acima {
        projeto.comandos[..pos].iter().rposition(mesma)
    } else {
        projeto.comandos[pos + 1..]
            .iter()
            .position(mesma)
            .map(|i| pos + 1 + i)
    };
    match vizinho {
        Some(outro) => {
            projeto.comandos.swap(pos, outro);
            true
        }
        None => false,
    }
}

/// Comandos agrupados na ordem das categorias, preservando a ordem interna.
/// Categorias vazias são omitidas.
pub fn por_categoria(comandos: &[Comando]) -> Vec<(CategoriaComando, Vec<&Comando>)> {
    CategoriaComando::TODAS
        .into_iter()
        .filter_map(|cat| {
            let lista: Vec<&Comando> = comandos.iter().filter(|c| c.categoria == cat).collect();
            (!lista.is_empty()).then_some((cat, lista))
        })
        .collect()
}

/// Caminho para exibição: diretório do projeto + pasta relativa, com o
/// separador do diretório do projeto.
pub fn pasta_exibida(diretorio_projeto: &str, pasta: &str) -> String {
    let base = diretorio_projeto.trim().trim_end_matches(['/', '\\']);
    let pasta = normalizar_pasta(pasta);
    match (base.is_empty(), pasta.is_empty()) {
        (_, true) => base.to_owned(),
        (true, false) => pasta,
        (false, false) => {
            let separador = if base.contains('\\') { "\\" } else { "/" };
            format!("{}{}{}", base, separador, pasta.replace('/', separador))
        }
    }
}

/// Texto para a área de transferência. Um comando sozinho é copiado como
/// está; vários viram um bloco com o título e a pasta em comentários `#`.
pub fn texto_para_copiar(comandos: &[&Comando]) -> String {
    if let [unico] = comandos {
        return unico.comando.clone();
    }
    let mut blocos = Vec::new();
    for c in comandos {
        let mut bloco = format!("# {}", c.titulo);
        if !c.pasta.is_empty() {
            bloco.push_str(&format!(" (pasta: {})", c.pasta));
        }
        bloco.push('\n');
        bloco.push_str(&c.comando);
        blocos.push(bloco);
    }
    blocos.join("\n\n")
}

#[cfg(test)]
mod testes {
    use super::*;

    fn rascunho(titulo: &str, comando: &str) -> Rascunho {
        Rascunho {
            titulo: titulo.into(),
            comando: comando.into(),
            ..Default::default()
        }
    }

    #[test]
    fn normaliza_pastas_relativas() {
        assert_eq!(normalizar_pasta(" .\\frontend\\app\\ "), "frontend/app");
        assert_eq!(normalizar_pasta("./src//bin/"), "src/bin");
        assert_eq!(normalizar_pasta("."), "");
        assert_eq!(normalizar_pasta(""), "");
        assert_eq!(normalizar_pasta("../compartilhado"), "../compartilhado");
    }

    #[test]
    fn recusa_pastas_absolutas() {
        for pasta in [
            "C:\\dev\\hub",
            "d:/x",
            "/home/u",
            "\\\\servidor\\x",
            "~/x",
            "%USERPROFILE%\\x",
            "$HOME/x",
        ] {
            let mut r = rascunho("t", "cargo run");
            r.pasta = pasta.into();
            assert!(validar(&r).is_err(), "{}", pasta);
        }
    }

    #[test]
    fn exige_titulo_e_comando() {
        assert!(validar(&rascunho(" ", "cargo run")).is_err());
        assert!(validar(&rascunho("Rodar", "  \n")).is_err());
        assert!(validar(&rascunho("Rodar", "cargo run")).is_ok());
    }

    #[test]
    fn recusa_credenciais_em_qualquer_campo() {
        assert!(validar(&rascunho("Publicar", "npm publish\nNPM_TOKEN=abc123")).is_err());
        assert!(validar(&rascunho("Clonar", "git clone https://u:senha@host/r.git")).is_err());
        assert!(validar(&rascunho("Chave", "echo ghp_0123456789abcdefghij")).is_err());
        let mut r = rascunho("Banco", "psql");
        r.observacao = "password: 1234".into();
        assert!(validar(&r).is_err());
        // Mencionar a variável sem valor é permitido.
        assert!(validar(&rascunho("Token", "echo $env:GITHUB_TOKEN")).is_ok());
        assert!(validar(&rascunho("Testes", "cargo test --release")).is_ok());
    }

    #[test]
    fn adiciona_atualiza_remove() {
        let mut p = Projeto::default();
        let mut r = rascunho("  Rodar ", "cargo run\n");
        r.pasta = ".\\app".into();
        let id = adicionar(&mut p, &r).unwrap();
        assert_eq!(id, 1);
        assert_eq!(p.proximo_id_comando, 2);
        assert_eq!(p.comandos[0].titulo, "Rodar");
        assert_eq!(p.comandos[0].comando, "cargo run");
        assert_eq!(p.comandos[0].pasta, "app");

        let mut r2 = Rascunho::de(&p.comandos[0]);
        r2.categoria = CategoriaComando::Testes;
        r2.comando = "cargo test".into();
        atualizar(&mut p, id, &r2).unwrap();
        assert_eq!(p.comandos[0].categoria, CategoriaComando::Testes);
        assert!(atualizar(&mut p, 99, &r2).is_err());

        let id2 = adicionar(&mut p, &rascunho("B", "b")).unwrap();
        assert_eq!(id2, 2);
        assert!(remover(&mut p, id));
        assert!(!remover(&mut p, id));
        // IDs nunca são reutilizados.
        assert_eq!(adicionar(&mut p, &rascunho("C", "c")).unwrap(), 3);
    }

    #[test]
    fn rascunho_invalido_nao_altera_o_projeto() {
        let mut p = Projeto::default();
        assert!(adicionar(&mut p, &rascunho("x", "TOKEN=abc")).is_err());
        assert!(p.comandos.is_empty());
        assert_eq!(p.proximo_id_comando, 0);
    }

    #[test]
    fn move_dentro_da_categoria() {
        let mut p = Projeto::default();
        let mut teste = rascunho("T", "t");
        teste.categoria = CategoriaComando::Testes;
        let a = adicionar(&mut p, &rascunho("A", "a")).unwrap();
        adicionar(&mut p, &teste).unwrap();
        let b = adicionar(&mut p, &rascunho("B", "b")).unwrap();
        assert!(mover(&mut p, b, true));
        let ordem: Vec<&str> = p.comandos.iter().map(|c| c.titulo.as_str()).collect();
        assert_eq!(ordem, ["B", "T", "A"]);
        assert!(!mover(&mut p, b, true));
        assert!(mover(&mut p, b, false));
        assert_eq!(p.comandos[0].titulo, "A");
        assert!(!mover(&mut p, a, true));
    }

    #[test]
    fn agrupa_por_categoria_na_ordem() {
        let mut p = Projeto::default();
        let mut inst = rascunho("I", "i");
        inst.categoria = CategoriaComando::Instalacao;
        adicionar(&mut p, &rascunho("D", "d")).unwrap();
        adicionar(&mut p, &inst).unwrap();
        let grupos = por_categoria(&p.comandos);
        assert_eq!(grupos.len(), 2);
        assert_eq!(grupos[0].0, CategoriaComando::Instalacao);
        assert_eq!(grupos[1].0, CategoriaComando::Desenvolvimento);
    }

    #[test]
    fn caminho_exibido_usa_o_separador_do_projeto() {
        assert_eq!(
            pasta_exibida("C:\\dev\\hub\\", "front/app"),
            "C:\\dev\\hub\\front\\app"
        );
        assert_eq!(pasta_exibida("/home/u/hub", "front"), "/home/u/hub/front");
        assert_eq!(pasta_exibida("C:\\dev\\hub", ""), "C:\\dev\\hub");
        assert_eq!(pasta_exibida("", "front"), "front");
    }

    #[test]
    fn texto_para_copiar_um_ou_varios() {
        let mut p = Projeto::default();
        let mut r = rascunho("Front", "npm run dev");
        r.pasta = "web".into();
        adicionar(&mut p, &rascunho("Rodar", "cargo run")).unwrap();
        adicionar(&mut p, &r).unwrap();
        let um = texto_para_copiar(&[&p.comandos[0]]);
        assert_eq!(um, "cargo run");
        let todos: Vec<&Comando> = p.comandos.iter().collect();
        assert_eq!(
            texto_para_copiar(&todos),
            "# Rodar\ncargo run\n\n# Front (pasta: web)\nnpm run dev"
        );
    }
}
