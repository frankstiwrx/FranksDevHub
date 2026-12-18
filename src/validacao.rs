//! Validação e normalização dos dados lidos de arquivos (inicialização,
//! backups e importações).

use std::collections::HashSet;

use crate::modelo::{Dados, VERSAO_DADOS};

#[derive(Default, Debug, PartialEq)]
pub struct Relatorio {
    /// Problemas que impedem o uso dos dados.
    pub erros: Vec<String>,
    /// Inconsistências toleráveis (são mostradas, mas não bloqueiam).
    pub avisos: Vec<String>,
}

impl Relatorio {
    pub fn valido(&self) -> bool {
        self.erros.is_empty()
    }
}

fn duplicados<I: IntoIterator<Item = u32>>(ids: I) -> Vec<u32> {
    let mut vistos = HashSet::new();
    let mut repetidos: Vec<u32> = ids.into_iter().filter(|id| !vistos.insert(*id)).collect();
    repetidos.sort_unstable();
    repetidos.dedup();
    repetidos
}

pub fn validar(dados: &Dados) -> Relatorio {
    let mut r = Relatorio::default();

    if dados.versao_dados > VERSAO_DADOS {
        r.erros.push(format!(
            "Os dados foram criados por uma versão mais nova do FranksDevHub \
             (formato {}, esta versão lê até o formato {}). Atualize o aplicativo.",
            dados.versao_dados, VERSAO_DADOS
        ));
    }

    let repetidos = duplicados(dados.projetos.iter().map(|p| p.id));
    if !repetidos.is_empty() {
        r.erros
            .push(format!("IDs de projeto repetidos: {:?}", repetidos));
    }
    for p in &dados.projetos {
        let repetidos = duplicados(p.tarefas.iter().map(|t| t.id));
        if !repetidos.is_empty() {
            r.erros.push(format!(
                "IDs de tarefa repetidos no projeto '{}': {:?}",
                p.nome, repetidos
            ));
        }
        let repetidos = duplicados(p.comandos.iter().map(|c| c.id));
        if !repetidos.is_empty() {
            r.erros.push(format!(
                "IDs de comando repetidos no projeto '{}': {:?}",
                p.nome, repetidos
            ));
        }
    }
    let repetidos = duplicados(dados.sessoes.iter().map(|s| s.id));
    if !repetidos.is_empty() {
        r.erros
            .push(format!("IDs de sessão repetidos: {:?}", repetidos));
    }
    let repetidos = duplicados(dados.anotacoes.iter().map(|a| a.id));
    if !repetidos.is_empty() {
        r.erros
            .push(format!("IDs de anotação repetidos: {:?}", repetidos));
    }

    let projetos: HashSet<u32> = dados.projetos.iter().map(|p| p.id).collect();
    let sessoes_orfas = dados
        .sessoes
        .iter()
        .filter(|s| !projetos.contains(&s.projeto_id))
        .count();
    if sessoes_orfas > 0 {
        r.avisos.push(format!(
            "{} sessão(ões) de projetos que não existem mais.",
            sessoes_orfas
        ));
    }
    let notas_orfas = dados
        .anotacoes
        .iter()
        .filter(|a| !projetos.contains(&a.projeto_id))
        .count();
    if notas_orfas > 0 {
        r.avisos.push(format!(
            "{} anotação(ões) de projetos que não existem mais.",
            notas_orfas
        ));
    }
    if dados
        .sessao_ativa
        .as_ref()
        .is_some_and(|a| !projetos.contains(&a.projeto_id))
    {
        r.avisos
            .push("A sessão em andamento pertence a um projeto que não existe mais.".into());
    }
    r
}

/// Corrige contadores de ID atrasados e marca o formato atual. Não remove nada.
pub fn normalizar(dados: &mut Dados) {
    let proximo =
        |atual: u32, maior: Option<u32>| atual.max(maior.map_or(1, |m| m.saturating_add(1))).max(1);
    dados.proximo_id = proximo(dados.proximo_id, dados.projetos.iter().map(|p| p.id).max());
    dados.proximo_id_sessao = proximo(
        dados.proximo_id_sessao,
        dados.sessoes.iter().map(|s| s.id).max(),
    );
    dados.proximo_id_anotacao = proximo(
        dados.proximo_id_anotacao,
        dados.anotacoes.iter().map(|a| a.id).max(),
    );
    for p in &mut dados.projetos {
        p.proximo_id_tarefa = proximo(p.proximo_id_tarefa, p.tarefas.iter().map(|t| t.id).max());
        p.proximo_id_comando =
            proximo(p.proximo_id_comando, p.comandos.iter().map(|c| c.id).max());
    }
    if dados.versao_dados < VERSAO_DADOS {
        dados.versao_dados = VERSAO_DADOS;
    }
}

/// Resumo curto do conteúdo, para confirmações.
pub fn resumo(dados: &Dados) -> String {
    let tarefas: usize = dados.projetos.iter().map(|p| p.tarefas.len()).sum();
    let comandos: usize = dados.projetos.iter().map(|p| p.comandos.len()).sum();
    let mut texto = format!(
        "{} projeto(s), {} tarefa(s), {} sessão(ões), {} anotação(ões)",
        dados.projetos.len(),
        tarefas,
        dados.sessoes.len(),
        dados.anotacoes.len()
    );
    if comandos > 0 {
        texto.push_str(&format!(", {} comando(s)", comandos));
    }
    texto
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{Anotacao, Prioridade, Projeto, Sessao, StatusTarefa, Tarefa};

    fn projeto(id: u32) -> Projeto {
        Projeto {
            id,
            nome: format!("P{}", id),
            ..Default::default()
        }
    }

    fn tarefa(id: u32) -> Tarefa {
        Tarefa {
            id,
            titulo: "t".into(),
            descricao: String::new(),
            etapa: String::new(),
            prioridade: Prioridade::Media,
            status: StatusTarefa::Pendente,
        }
    }

    #[test]
    fn dados_validos() {
        let mut d = Dados::default();
        d.projetos.push(projeto(1));
        let r = validar(&d);
        assert!(r.valido());
        assert!(r.avisos.is_empty());
    }

    #[test]
    fn detecta_ids_repetidos() {
        let mut d = Dados {
            projetos: vec![projeto(1), projeto(1)],
            ..Default::default()
        };
        d.projetos[0].tarefas = vec![tarefa(2), tarefa(2)];
        d.sessoes = vec![
            Sessao {
                id: 5,
                projeto_id: 1,
                ..Default::default()
            },
            Sessao {
                id: 5,
                projeto_id: 1,
                ..Default::default()
            },
        ];
        let r = validar(&d);
        assert_eq!(r.erros.len(), 3);
        assert!(!r.valido());
    }

    #[test]
    fn versao_mais_nova_e_erro() {
        let d = Dados {
            versao_dados: VERSAO_DADOS + 1,
            ..Default::default()
        };
        assert!(validar(&d).erros[0].contains("versão mais nova"));
    }

    #[test]
    fn orfaos_sao_avisos() {
        let mut d = Dados::default();
        d.anotacoes.push(Anotacao {
            id: 1,
            projeto_id: 9,
            ..Default::default()
        });
        let r = validar(&d);
        assert!(r.valido());
        assert_eq!(r.avisos.len(), 1);
    }

    #[test]
    fn normaliza_contadores_e_versao() {
        let mut d = Dados {
            versao_dados: 0,
            proximo_id: 1,
            ..Default::default()
        };
        d.projetos = vec![projeto(4)];
        d.projetos[0].tarefas = vec![tarefa(7)];
        d.projetos[0].proximo_id_tarefa = 0;
        d.sessoes.push(Sessao {
            id: 3,
            ..Default::default()
        });
        d.proximo_id_sessao = 0;
        d.proximo_id_anotacao = 0;
        normalizar(&mut d);
        assert_eq!(d.proximo_id, 5);
        assert_eq!(d.projetos[0].proximo_id_tarefa, 8);
        assert_eq!(d.proximo_id_sessao, 4);
        assert_eq!(d.proximo_id_anotacao, 1);
        assert_eq!(d.versao_dados, VERSAO_DADOS);
    }

    #[test]
    fn resumo_de_conteudo() {
        let mut d = Dados::default();
        d.projetos.push(projeto(1));
        d.projetos[0].tarefas.push(tarefa(1));
        assert_eq!(
            resumo(&d),
            "1 projeto(s), 1 tarefa(s), 0 sessão(ões), 0 anotação(ões)"
        );
    }
}
