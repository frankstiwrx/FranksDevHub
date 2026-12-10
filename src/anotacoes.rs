//! Regras do caderno de anotações: cadastro, edição, busca e filtros.

use chrono::TimeZone;

use crate::armazenamento;
use crate::modelo::{Anotacao, CategoriaAnotacao, Dados, Projeto};
use crate::sessoes::{formatar_data, formatar_hora};

pub const SEM_TITULO: &str = "Sem título";

fn gerar_id(dados: &mut Dados) -> Result<u32, String> {
    let maior = dados.anotacoes.iter().map(|a| a.id).max().unwrap_or(0);
    let id = dados
        .proximo_id_anotacao
        .max(maior.saturating_add(1))
        .max(1);
    let proximo = id
        .checked_add(1)
        .ok_or_else(|| "Limite de IDs de anotação atingido.".to_string())?;
    dados.proximo_id_anotacao = proximo;
    Ok(id)
}

fn titulo_valido(titulo: &str) -> String {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        SEM_TITULO.to_owned()
    } else {
        titulo.to_owned()
    }
}

pub fn criar(
    dados: &mut Dados,
    projeto_id: u32,
    categoria: CategoriaAnotacao,
    agora: i64,
) -> Result<u32, String> {
    if !dados.projetos.iter().any(|p| p.id == projeto_id) {
        return Err("Projeto não encontrado.".into());
    }
    let id = gerar_id(dados)?;
    dados.anotacoes.push(Anotacao {
        id,
        projeto_id,
        titulo: "Nova anotação".into(),
        conteudo: String::new(),
        categoria,
        fixada: false,
        criada_em: agora,
        atualizada_em: agora,
    });
    Ok(id)
}

/// Conteúdo editável de uma anotação.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Edicao {
    pub projeto_id: u32,
    pub titulo: String,
    pub conteudo: String,
    pub categoria: CategoriaAnotacao,
}

impl Edicao {
    pub fn de(anotacao: &Anotacao) -> Self {
        Self {
            projeto_id: anotacao.projeto_id,
            titulo: anotacao.titulo.clone(),
            conteudo: anotacao.conteudo.clone(),
            categoria: anotacao.categoria,
        }
    }
}

/// Aplica a edição. Retorna `Ok(true)` quando algo mudou; nesse caso a data
/// de atualização é renovada.
pub fn atualizar(dados: &mut Dados, id: u32, edicao: &Edicao, agora: i64) -> Result<bool, String> {
    if !dados.projetos.iter().any(|p| p.id == edicao.projeto_id) {
        return Err("Projeto não encontrado.".into());
    }
    let anotacao = dados
        .anotacoes
        .iter_mut()
        .find(|a| a.id == id)
        .ok_or_else(|| "Anotação não encontrada.".to_string())?;

    let titulo = titulo_valido(&edicao.titulo);
    let mudou = anotacao.projeto_id != edicao.projeto_id
        || anotacao.titulo != titulo
        || anotacao.conteudo != edicao.conteudo
        || anotacao.categoria != edicao.categoria;

    if mudou {
        anotacao.projeto_id = edicao.projeto_id;
        anotacao.titulo = titulo;
        anotacao.conteudo = edicao.conteudo.clone();
        anotacao.categoria = edicao.categoria;
        anotacao.atualizada_em = agora.max(anotacao.criada_em);
    }
    Ok(mudou)
}

pub fn alternar_fixada(dados: &mut Dados, id: u32) -> Option<bool> {
    let anotacao = dados.anotacoes.iter_mut().find(|a| a.id == id)?;
    anotacao.fixada = !anotacao.fixada;
    Some(anotacao.fixada)
}

pub fn excluir(dados: &mut Dados, id: u32) -> bool {
    let antes = dados.anotacoes.len();
    dados.anotacoes.retain(|a| a.id != id);
    dados.anotacoes.len() != antes
}

pub fn remover_do_projeto(dados: &mut Dados, projeto_id: u32) {
    dados.anotacoes.retain(|a| a.projeto_id != projeto_id);
}

#[derive(Default, Clone, Debug)]
pub struct Filtro {
    pub projeto: Option<u32>,
    pub categoria: Option<CategoriaAnotacao>,
    pub busca: String,
}

/// Anotações que atendem ao filtro: fixadas primeiro, depois as mais
/// recentemente atualizadas.
pub fn filtrar<'a>(anotacoes: &'a [Anotacao], filtro: &Filtro) -> Vec<&'a Anotacao> {
    let busca = filtro.busca.trim().to_lowercase();
    let mut lista: Vec<&Anotacao> = anotacoes
        .iter()
        .filter(|a| filtro.projeto.is_none_or(|p| a.projeto_id == p))
        .filter(|a| filtro.categoria.is_none_or(|c| a.categoria == c))
        .filter(|a| {
            busca.is_empty()
                || a.titulo.to_lowercase().contains(&busca)
                || a.conteudo.to_lowercase().contains(&busca)
        })
        .collect();
    lista.sort_by(|a, b| {
        b.fixada
            .cmp(&a.fixada)
            .then(b.atualizada_em.cmp(&a.atualizada_em))
            .then(b.id.cmp(&a.id))
    });
    lista
}

// ----- Exportação -----

fn nome_projeto(projetos: &[Projeto], id: u32) -> &str {
    projetos
        .iter()
        .find(|p| p.id == id)
        .map_or("Projeto removido", |p| p.nome.as_str())
}

fn data_hora(timestamp: i64) -> String {
    format!("{} {}", formatar_data(timestamp), formatar_hora(timestamp))
}

/// Nome do arquivo exportado, por exemplo `anotacoes_Hub_2026-12-09_1430.md`.
pub fn nome_exportacao(origem: &str, extensao: &str, agora: i64) -> String {
    let data = chrono::Local
        .timestamp_opt(agora, 0)
        .single()
        .map(|d| d.format("%Y-%m-%d_%H%M%S").to_string())
        .unwrap_or_default();
    format!(
        "anotacoes_{}_{}.{}",
        armazenamento::nome_seguro(origem),
        data,
        extensao
    )
}

pub fn exportar_txt(lista: &[&Anotacao], projetos: &[Projeto], agora: i64) -> String {
    let linha = "=".repeat(60);
    let mut texto = format!(
        "FranksDevHub - Anotações\nExportado em {}\nTotal: {}\n{}\n",
        data_hora(agora),
        lista.len(),
        linha
    );
    for a in lista {
        texto.push('\n');
        if a.fixada {
            texto.push_str("[FIXADA] ");
        }
        texto.push_str(&a.titulo);
        texto.push('\n');
        texto.push_str(&format!(
            "Projeto: {} | Categoria: {}\nCriada em {} | Atualizada em {}\n{}\n",
            nome_projeto(projetos, a.projeto_id),
            a.categoria.texto(),
            data_hora(a.criada_em),
            data_hora(a.atualizada_em),
            "-".repeat(60)
        ));
        texto.push_str(a.conteudo.trim_end());
        texto.push_str(&format!("\n\n{}\n", linha));
    }
    texto
}

pub fn exportar_markdown(lista: &[&Anotacao], projetos: &[Projeto], agora: i64) -> String {
    let mut texto = format!(
        "# Anotações - FranksDevHub\n\n_Exportado em {} · {} anotação(ões)_\n",
        data_hora(agora),
        lista.len()
    );
    for a in lista {
        texto.push_str(&format!(
            "\n---\n\n## {}{}\n\n- **Projeto:** {}\n- **Categoria:** {}\n\
             - **Criada em:** {}\n- **Atualizada em:** {}\n\n",
            a.titulo,
            if a.fixada { " (fixada)" } else { "" },
            nome_projeto(projetos, a.projeto_id),
            a.categoria.texto(),
            data_hora(a.criada_em),
            data_hora(a.atualizada_em),
        ));
        texto.push_str(a.conteudo.trim_end());
        texto.push('\n');
    }
    texto
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::Projeto;

    fn dados() -> Dados {
        let mut dados = Dados::default();
        for (id, nome) in [(1, "Hub"), (2, "Jogo")] {
            dados.projetos.push(Projeto {
                id,
                nome: nome.into(),
                ..Default::default()
            });
        }
        dados
    }

    fn nota(id: u32, projeto_id: u32, titulo: &str, atualizada_em: i64) -> Anotacao {
        Anotacao {
            id,
            projeto_id,
            titulo: titulo.into(),
            atualizada_em,
            ..Default::default()
        }
    }

    #[test]
    fn criar_anotacao() {
        let mut d = dados();
        assert!(criar(&mut d, 9, CategoriaAnotacao::Geral, 100).is_err());
        let id = criar(&mut d, 1, CategoriaAnotacao::Bugs, 100).unwrap();
        let a = &d.anotacoes[0];
        assert_eq!(
            (a.id, a.projeto_id, a.criada_em, a.atualizada_em),
            (id, 1, 100, 100)
        );
        assert_eq!(a.categoria, CategoriaAnotacao::Bugs);
        assert!(!a.fixada);
        assert_eq!(
            criar(&mut d, 1, CategoriaAnotacao::Geral, 101).unwrap(),
            id + 1
        );
    }

    #[test]
    fn ids_unicos_com_contador_desatualizado() {
        let mut d = dados();
        d.anotacoes.push(nota(10, 1, "x", 0));
        d.proximo_id_anotacao = 2;
        assert_eq!(criar(&mut d, 1, CategoriaAnotacao::Geral, 0).unwrap(), 11);
    }

    #[test]
    fn atualizar_somente_quando_muda() {
        let mut d = dados();
        let id = criar(&mut d, 1, CategoriaAnotacao::Geral, 100).unwrap();
        let mut ed = Edicao::de(&d.anotacoes[0]);
        assert_eq!(atualizar(&mut d, id, &ed, 200), Ok(false));
        assert_eq!(d.anotacoes[0].atualizada_em, 100);

        ed.titulo = "  Comandos de build  ".into();
        ed.conteudo = "cargo build --release".into();
        ed.categoria = CategoriaAnotacao::Comandos;
        ed.projeto_id = 2;
        assert_eq!(atualizar(&mut d, id, &ed, 300), Ok(true));
        let a = &d.anotacoes[0];
        assert_eq!(a.titulo, "Comandos de build");
        assert_eq!(a.projeto_id, 2);
        assert_eq!(a.atualizada_em, 300);
        assert_eq!(a.criada_em, 100);

        ed.titulo = "   ".into();
        atualizar(&mut d, id, &ed, 400).unwrap();
        assert_eq!(d.anotacoes[0].titulo, SEM_TITULO);

        ed.projeto_id = 9;
        assert!(atualizar(&mut d, id, &ed, 500).is_err());
        assert!(atualizar(&mut d, 99, &Edicao::default(), 500).is_err());
    }

    #[test]
    fn fixar_e_excluir() {
        let mut d = dados();
        let id = criar(&mut d, 1, CategoriaAnotacao::Geral, 0).unwrap();
        assert_eq!(alternar_fixada(&mut d, id), Some(true));
        assert_eq!(alternar_fixada(&mut d, id), Some(false));
        assert_eq!(alternar_fixada(&mut d, 99), None);
        assert!(excluir(&mut d, id));
        assert!(!excluir(&mut d, id));
    }

    #[test]
    fn remover_anotacoes_do_projeto() {
        let mut d = dados();
        d.anotacoes = vec![nota(1, 1, "a", 0), nota(2, 2, "b", 0)];
        remover_do_projeto(&mut d, 1);
        assert_eq!(d.anotacoes.len(), 1);
        assert_eq!(d.anotacoes[0].projeto_id, 2);
    }

    #[test]
    fn filtros_e_ordem() {
        let mut notas = vec![
            nota(1, 1, "Ideia de layout", 10),
            nota(2, 2, "Bug no salvamento", 30),
            nota(3, 1, "Arquitetura", 20),
        ];
        notas[0].fixada = true;
        notas[2].conteudo = "Separar o SALVAMENTO em módulo".into();
        notas[1].categoria = CategoriaAnotacao::Bugs;

        let ids = |f: &Filtro| filtrar(&notas, f).iter().map(|a| a.id).collect::<Vec<_>>();

        assert_eq!(ids(&Filtro::default()), [1, 2, 3]);
        let f = Filtro {
            projeto: Some(1),
            ..Default::default()
        };
        assert_eq!(ids(&f), [1, 3]);
        let f = Filtro {
            categoria: Some(CategoriaAnotacao::Bugs),
            ..Default::default()
        };
        assert_eq!(ids(&f), [2]);
        let f = Filtro {
            busca: "salvamento".into(),
            ..Default::default()
        };
        assert_eq!(ids(&f), [2, 3]);
        let f = Filtro {
            busca: "inexistente".into(),
            ..Default::default()
        };
        assert!(ids(&f).is_empty());
    }

    #[test]
    fn exportacao_txt_e_markdown() {
        let d = dados();
        let mut a = nota(1, 1, "Comandos", 0);
        a.conteudo = "cargo test\n".into();
        a.categoria = CategoriaAnotacao::Comandos;
        a.fixada = true;
        let b = nota(2, 7, "Órfã", 0);
        let lista = vec![&a, &b];

        let txt = exportar_txt(&lista, &d.projetos, 0);
        assert!(txt.contains("Total: 2"));
        assert!(txt.contains("[FIXADA] Comandos"));
        assert!(txt.contains("Projeto: Hub | Categoria: Comandos úteis"));
        assert!(txt.contains("cargo test\n"));
        assert!(txt.contains("Projeto removido"));

        let md = exportar_markdown(&lista, &d.projetos, 0);
        assert!(md.starts_with("# Anotações"));
        assert!(md.contains("## Comandos (fixada)"));
        assert!(md.contains("- **Categoria:** Comandos úteis"));
        assert!(md.contains("- **Criada em:**"));
        assert!(md.contains("## Órfã\n"));
        assert_eq!(md.matches("\n---\n").count(), 2);
    }

    #[test]
    fn nome_do_arquivo_exportado() {
        let nome = nome_exportacao("Meu Hub: v2", "md", 0);
        assert!(nome.starts_with("anotacoes_Meu_Hub__v2_"));
        assert!(nome.ends_with(".md"));
        assert!(!nome.contains(':'));
    }

    #[test]
    fn json_de_anotacao_com_campos_ausentes() {
        let a: Anotacao = serde_json::from_str(r#"{"id": 3, "titulo": "T"}"#).unwrap();
        assert_eq!(a.categoria, CategoriaAnotacao::Geral);
        assert!(!a.fixada);
    }
}
