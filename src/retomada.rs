//! Central de Retomada: reúne, sem armazenar nada novo, o que é preciso para
//! voltar a um projeto (onde paramos, próximo passo, tarefas, sessões,
//! anotações fixadas, comandos e últimos commits).
//!
//! Tudo aqui é derivado de `Dados` e calculado sob demanda: não há campos
//! duplicados no arquivo de dados.

use crate::modelo::{
    Anotacao, CategoriaComando, Comando, Dados, Prioridade, Projeto, Sessao, StatusTarefa, Tarefa,
};
use crate::sessoes::{self, Estatisticas};

pub const LIMITE_TAREFAS: usize = 5;
pub const LIMITE_SESSOES: usize = 3;
pub const LIMITE_FIXADAS: usize = 6;

/// Último commit conhecido (vindo do cache do Git local, se houver).
#[derive(Clone, Debug, PartialEq)]
pub struct CommitResumo {
    pub data: i64,
    pub mensagem: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Origem {
    SessaoAtiva,
    Sessao,
    Anotacao,
    Commit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Atividade {
    pub quando: i64,
    pub origem: Origem,
    pub descricao: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nota {
    pub texto: String,
    /// Data da sessão de onde veio; `None` = sessão em andamento.
    pub quando: Option<i64>,
}

#[derive(Debug)]
pub struct Resumo<'a> {
    pub projeto: &'a Projeto,
    pub ultima_atividade: Option<Atividade>,
    pub onde_paramos: Option<Nota>,
    /// Próximo passo registrado em outra fonte (sessão) e diferente do
    /// próximo passo do projeto, que é a fonte principal.
    pub sugestao_proximo: Option<Nota>,
    pub tarefas: Vec<&'a Tarefa>,
    pub tarefas_abertas: usize,
    pub sessoes: Vec<&'a Sessao>,
    pub estatisticas: Estatisticas,
    pub em_sessao: bool,
    pub fixadas: Vec<&'a Anotacao>,
    /// Comandos de instalação e desenvolvimento ("como executar").
    pub execucao: Vec<&'a Comando>,
    pub outros_comandos: usize,
}

fn ordem_status(s: &StatusTarefa) -> u8 {
    match s {
        StatusTarefa::EmAndamento => 0,
        StatusTarefa::Bloqueada => 1,
        StatusTarefa::Pendente => 2,
        StatusTarefa::Concluida => 3,
    }
}

fn peso_prioridade(p: &Prioridade) -> u8 {
    match p {
        Prioridade::Urgente => 0,
        Prioridade::Alta => 1,
        Prioridade::Media => 2,
        Prioridade::Baixa => 3,
    }
}

/// Tarefas não concluídas: em andamento, bloqueadas e pendentes, e dentro de
/// cada grupo da maior para a menor prioridade.
pub fn tarefas_prioritarias(projeto: &Projeto) -> Vec<&Tarefa> {
    let mut abertas: Vec<&Tarefa> = projeto
        .tarefas
        .iter()
        .filter(|t| t.status != StatusTarefa::Concluida)
        .collect();
    abertas.sort_by_key(|t| {
        (
            ordem_status(&t.status),
            peso_prioridade(&t.prioridade),
            t.id,
        )
    });
    abertas
}

fn resumir(texto: &str, limite: usize) -> String {
    let linha = texto
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if linha.chars().count() <= limite {
        linha.to_owned()
    } else {
        let corte: String = linha.chars().take(limite.saturating_sub(1)).collect();
        format!("{}…", corte.trim_end())
    }
}

pub fn montar<'a>(
    dados: &'a Dados,
    projeto_id: u32,
    commit: Option<&CommitResumo>,
    agora: i64,
) -> Option<Resumo<'a>> {
    let projeto = dados.projetos.iter().find(|p| p.id == projeto_id)?;

    let mut sessoes_projeto: Vec<&Sessao> = dados
        .sessoes
        .iter()
        .filter(|s| s.projeto_id == projeto_id)
        .collect();
    sessoes_projeto.sort_by(|a, b| b.inicio.cmp(&a.inicio).then(b.id.cmp(&a.id)));
    let ativa = dados
        .sessao_ativa
        .as_ref()
        .filter(|a| a.projeto_id == projeto_id);

    let mut notas: Vec<&Anotacao> = dados
        .anotacoes
        .iter()
        .filter(|a| a.projeto_id == projeto_id)
        .collect();
    notas.sort_by(|a, b| b.atualizada_em.cmp(&a.atualizada_em).then(b.id.cmp(&a.id)));

    // Última atividade: o registro mais recente entre as fontes disponíveis.
    let mut candidatas = Vec::new();
    if let Some(a) = ativa {
        let (quando, texto) = if a.em_execucao() {
            (agora, "Sessão de desenvolvimento em andamento")
        } else {
            (a.ultimo_registro, "Sessão de desenvolvimento pausada")
        };
        candidatas.push(Atividade {
            quando,
            origem: Origem::SessaoAtiva,
            descricao: texto.into(),
        });
    }
    if let Some(s) = sessoes_projeto.iter().max_by_key(|s| s.fim) {
        candidatas.push(Atividade {
            quando: s.fim,
            origem: Origem::Sessao,
            descricao: format!("Sessão de {}", sessoes::formatar_duracao(s.duracao)),
        });
    }
    if let Some(n) = notas.first() {
        candidatas.push(Atividade {
            quando: n.atualizada_em,
            origem: Origem::Anotacao,
            descricao: format!("Anotação \"{}\"", resumir(&n.titulo, 60)),
        });
    }
    if let Some(c) = commit {
        candidatas.push(Atividade {
            quando: c.data,
            origem: Origem::Commit,
            descricao: format!("Commit: {}", resumir(&c.mensagem, 70)),
        });
    }
    let ultima_atividade = candidatas.into_iter().max_by_key(|a| a.quando);

    // Onde paramos: sessão em andamento primeiro, depois a mais recente com o
    // campo preenchido.
    let nota_de = |campo: fn(&crate::modelo::NotasSessao) -> &String| -> Option<Nota> {
        if let Some(a) = ativa {
            let texto = campo(&a.notas).trim();
            if !texto.is_empty() {
                return Some(Nota {
                    texto: texto.to_owned(),
                    quando: None,
                });
            }
        }
        sessoes_projeto.iter().find_map(|s| {
            let texto = campo(&s.notas).trim();
            (!texto.is_empty()).then(|| Nota {
                texto: texto.to_owned(),
                quando: Some(s.inicio),
            })
        })
    };
    let onde_paramos = nota_de(|n| &n.onde_paramos);
    let sugestao_proximo =
        nota_de(|n| &n.proximos_passos).filter(|n| n.texto != projeto.proximo_passo.trim());

    let abertas = tarefas_prioritarias(projeto);
    let tarefas_abertas = abertas.len();

    let execucao: Vec<&Comando> = crate::comandos::por_categoria(&projeto.comandos)
        .into_iter()
        .filter(|(cat, _)| {
            matches!(
                cat,
                CategoriaComando::Instalacao | CategoriaComando::Desenvolvimento
            )
        })
        .flat_map(|(_, lista)| lista)
        .collect();

    Some(Resumo {
        projeto,
        ultima_atividade,
        onde_paramos,
        sugestao_proximo,
        tarefas: abertas.into_iter().take(LIMITE_TAREFAS).collect(),
        tarefas_abertas,
        sessoes: sessoes_projeto
            .iter()
            .copied()
            .take(LIMITE_SESSOES)
            .collect(),
        estatisticas: sessoes::estatisticas(&dados.sessoes, Some(projeto_id), agora),
        em_sessao: ativa.is_some(),
        fixadas: notas
            .iter()
            .copied()
            .filter(|a| a.fixada)
            .take(LIMITE_FIXADAS)
            .collect(),
        outros_comandos: projeto.comandos.len() - execucao.len(),
        execucao,
    })
}

/// "agora há pouco", "há 3 h", "ontem", "há 5 dias"...
pub fn tempo_relativo(quando: i64, agora: i64) -> String {
    let segundos = agora - quando;
    if segundos < 0 {
        return sessoes::formatar_data(quando);
    }
    let minutos = segundos / 60;
    let horas = minutos / 60;
    // Arredondado: dias com horário de verão têm 23 ou 25 horas.
    let dias = (sessoes::inicio_do_dia(agora) - sessoes::inicio_do_dia(quando) + 43_200) / 86_400;
    match () {
        _ if minutos < 2 => "agora há pouco".into(),
        _ if minutos < 60 => format!("há {} min", minutos),
        _ if dias == 0 => format!("há {} h", horas),
        _ if dias == 1 => "ontem".into(),
        _ if dias < 30 => format!("há {} dias", dias),
        _ => sessoes::formatar_data(quando),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{NotasSessao, SessaoAtiva};

    fn tarefa(id: u32, status: StatusTarefa, prioridade: Prioridade) -> Tarefa {
        Tarefa {
            id,
            titulo: format!("T{}", id),
            descricao: String::new(),
            etapa: String::new(),
            prioridade,
            status,
        }
    }

    fn sessao(id: u32, projeto_id: u32, inicio: i64, onde: &str, proximos: &str) -> Sessao {
        Sessao {
            id,
            projeto_id,
            inicio,
            fim: inicio + 600,
            duracao: 600,
            manual: false,
            notas: NotasSessao {
                onde_paramos: onde.into(),
                proximos_passos: proximos.into(),
                ..Default::default()
            },
        }
    }

    fn dados() -> Dados {
        let mut d = Dados::default();
        d.projetos.push(Projeto {
            id: 1,
            nome: "Hub".into(),
            proximo_passo: "Revisar tela".into(),
            tarefas: vec![
                tarefa(1, StatusTarefa::Pendente, Prioridade::Urgente),
                tarefa(2, StatusTarefa::Concluida, Prioridade::Urgente),
                tarefa(3, StatusTarefa::EmAndamento, Prioridade::Baixa),
                tarefa(4, StatusTarefa::Pendente, Prioridade::Baixa),
                tarefa(5, StatusTarefa::Bloqueada, Prioridade::Media),
                tarefa(6, StatusTarefa::Pendente, Prioridade::Alta),
                tarefa(7, StatusTarefa::Pendente, Prioridade::Media),
            ],
            ..Default::default()
        });
        d.projetos.push(Projeto {
            id: 2,
            nome: "Outro".into(),
            ..Default::default()
        });
        d.sessoes = vec![
            sessao(1, 1, 1_000, "Antigo", "Passo antigo"),
            sessao(2, 1, 5_000, "", "Revisar tela"),
            sessao(3, 1, 3_000, "Parei no filtro", ""),
            sessao(4, 2, 9_000, "Outro projeto", "x"),
        ];
        d.anotacoes = vec![
            Anotacao {
                id: 1,
                projeto_id: 1,
                titulo: "Fixada antiga".into(),
                fixada: true,
                atualizada_em: 100,
                ..Default::default()
            },
            Anotacao {
                id: 2,
                projeto_id: 1,
                titulo: "Solta".into(),
                atualizada_em: 7_000,
                ..Default::default()
            },
            Anotacao {
                id: 3,
                projeto_id: 2,
                titulo: "De outro".into(),
                fixada: true,
                atualizada_em: 9_999,
                ..Default::default()
            },
        ];
        d
    }

    #[test]
    fn projeto_inexistente() {
        assert!(montar(&dados(), 99, None, 10_000).is_none());
    }

    #[test]
    fn tarefas_por_status_e_prioridade() {
        let d = dados();
        let r = montar(&d, 1, None, 10_000).unwrap();
        let ids: Vec<u32> = r.tarefas.iter().map(|t| t.id).collect();
        assert_eq!(ids, [3, 5, 1, 6, 7]);
        assert_eq!(r.tarefas_abertas, 6);
    }

    #[test]
    fn onde_paramos_vem_da_sessao_mais_recente_preenchida() {
        let d = dados();
        let r = montar(&d, 1, None, 10_000).unwrap();
        assert_eq!(
            r.onde_paramos,
            Some(Nota {
                texto: "Parei no filtro".into(),
                quando: Some(3_000)
            })
        );
        // O próximo passo da sessão mais recente é igual ao do projeto:
        // nada a sugerir, para não duplicar.
        assert_eq!(r.sugestao_proximo, None);
    }

    #[test]
    fn sessao_ativa_tem_precedencia() {
        let mut d = dados();
        d.sessao_ativa = Some(SessaoAtiva {
            projeto_id: 1,
            inicio: 9_000,
            ultimo_registro: 9_500,
            notas: NotasSessao {
                onde_paramos: "No meio do teste".into(),
                proximos_passos: "Terminar teste".into(),
                ..Default::default()
            },
            ..Default::default()
        });
        let r = montar(&d, 1, None, 10_000).unwrap();
        assert!(r.em_sessao);
        assert_eq!(r.onde_paramos.unwrap().quando, None);
        assert_eq!(r.sugestao_proximo.unwrap().texto, "Terminar teste");
        let a = r.ultima_atividade.unwrap();
        assert_eq!(a.origem, Origem::SessaoAtiva);
        assert_eq!(a.quando, 9_500);
    }

    #[test]
    fn ultima_atividade_e_a_mais_recente_entre_as_fontes() {
        let d = dados();
        let r = montar(&d, 1, None, 10_000).unwrap();
        assert_eq!(
            r.ultima_atividade.as_ref().unwrap().origem,
            Origem::Anotacao
        );
        assert_eq!(r.ultima_atividade.unwrap().quando, 7_000);

        let commit = CommitResumo {
            data: 8_000,
            mensagem: "correção do filtro\n\ncorpo".into(),
        };
        let r = montar(&d, 1, Some(&commit), 10_000).unwrap();
        let a = r.ultima_atividade.unwrap();
        assert_eq!(a.origem, Origem::Commit);
        assert_eq!(a.descricao, "Commit: correção do filtro");
    }

    #[test]
    fn sessoes_fixadas_e_comandos_do_projeto() {
        let mut d = dados();
        for (cat, t) in [
            (CategoriaComando::Testes, "testes"),
            (CategoriaComando::Desenvolvimento, "rodar"),
            (CategoriaComando::Instalacao, "instalar"),
        ] {
            let r = crate::comandos::Rascunho {
                categoria: cat,
                titulo: t.into(),
                comando: t.into(),
                ..Default::default()
            };
            crate::comandos::adicionar(&mut d.projetos[0], &r).unwrap();
        }
        let r = montar(&d, 1, None, 10_000).unwrap();
        let ids: Vec<u32> = r.sessoes.iter().map(|s| s.id).collect();
        assert_eq!(ids, [2, 3, 1]);
        assert_eq!(r.estatisticas.sessoes, 3);
        let fixadas: Vec<u32> = r.fixadas.iter().map(|a| a.id).collect();
        assert_eq!(fixadas, [1]);
        let execucao: Vec<&str> = r.execucao.iter().map(|c| c.titulo.as_str()).collect();
        assert_eq!(execucao, ["instalar", "rodar"]);
        assert_eq!(r.outros_comandos, 1);
    }

    #[test]
    fn projeto_vazio_nao_quebra() {
        let d = dados();
        let r = montar(&d, 2, None, 10_000).unwrap();
        assert!(r.tarefas.is_empty());
        assert_eq!(r.onde_paramos.unwrap().texto, "Outro projeto");
        assert_eq!(r.sugestao_proximo.unwrap().texto, "x");
        assert!(r.execucao.is_empty());
    }

    #[test]
    fn resumir_corta_na_primeira_linha() {
        assert_eq!(resumir("\n  Título  \nresto", 60), "Título");
        assert_eq!(resumir("abcdefghij", 5), "abcd…");
    }

    #[test]
    fn tempo_relativo_legivel() {
        let agora = sessoes::inicio_do_dia(1_800_000_000) + 15 * 3600;
        assert_eq!(tempo_relativo(agora - 30, agora), "agora há pouco");
        assert_eq!(tempo_relativo(agora - 600, agora), "há 10 min");
        assert_eq!(tempo_relativo(agora - 3 * 3600, agora), "há 3 h");
        assert_eq!(tempo_relativo(agora - 24 * 3600, agora), "ontem");
        assert_eq!(tempo_relativo(agora - 5 * 86_400, agora), "há 5 dias");
        assert_eq!(
            tempo_relativo(agora - 60 * 86_400, agora),
            sessoes::formatar_data(agora - 60 * 86_400)
        );
    }
}
