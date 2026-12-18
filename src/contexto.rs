//! Geração do contexto de um projeto para agentes de IA (TXT, Markdown e JSON).

use serde::Serialize;

use crate::anotacoes;
use crate::modelo::{CategoriaAnotacao, Dados, Projeto, StatusTarefa, Tarefa};
use crate::sessoes::{formatar_cronometro, formatar_data, formatar_duracao, formatar_hora};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Modelo {
    ChatGpt,
    #[default]
    ClaudeCode,
    Codex,
    Generico,
}

impl Modelo {
    pub const TODOS: [Self; 4] = [Self::ChatGpt, Self::ClaudeCode, Self::Codex, Self::Generico];

    pub fn texto(&self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Generico => "Agente genérico",
        }
    }

    pub fn chave(&self) -> &'static str {
        match self {
            Self::ChatGpt => "chatgpt",
            Self::ClaudeCode => "claude_code",
            Self::Codex => "codex",
            Self::Generico => "generico",
        }
    }

    fn introducao(&self, nome: &str) -> String {
        match self {
            Self::ChatGpt => format!(
                "Você vai me ajudar no desenvolvimento do projeto {}. A seguir está o \
                 contexto atual, exportado do meu gerenciador de projetos.",
                nome
            ),
            Self::ClaudeCode => format!(
                "Contexto para retomar o desenvolvimento do projeto {} com o Claude Code.",
                nome
            ),
            Self::Codex => format!(
                "Contexto de trabalho para o Codex continuar a implementação do projeto {}.",
                nome
            ),
            Self::Generico => format!(
                "Contexto atual do projeto {}, para retomada do desenvolvimento.",
                nome
            ),
        }
    }

    fn instrucoes(&self) -> &'static [&'static str] {
        match self {
            Self::ChatGpt => &[
                "Use este contexto como base para a conversa sobre o projeto.",
                "Se precisar de código ou arquivos que não estão aqui, peça antes de supor.",
                "Sugira próximos passos concretos e justifique as decisões técnicas.",
                "Responda em português brasileiro.",
            ],
            Self::ClaudeCode => &[
                "Leia o repositório no diretório indicado antes de alterar arquivos.",
                "Confirme o estado atual com git status e o histórico recente de commits.",
                "Continue a partir de \"Onde paramos\" e dos próximos passos.",
                "Trabalhe em etapas pequenas: compile e rode os testes antes de cada commit.",
                "Não exponha credenciais e não faça push sem autorização.",
            ],
            Self::Codex => &[
                "Implemente as tarefas pendentes começando pelas que estão em andamento.",
                "Siga a arquitetura e as convenções já existentes no código.",
                "Inclua ou atualize testes para cada alteração.",
                "Ao final, descreva o que foi alterado e o que ficou pendente.",
            ],
            Self::Generico => &[
                "Use este contexto para entender o estado atual do projeto.",
                "Priorize os próximos passos e as tarefas pendentes.",
                "Peça esclarecimentos quando alguma informação estiver faltando.",
            ],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Formato {
    Txt,
    #[default]
    Markdown,
    Json,
}

impl Formato {
    pub const TODOS: [Self; 3] = [Self::Markdown, Self::Txt, Self::Json];

    pub fn texto(&self) -> &'static str {
        match self {
            Self::Txt => "TXT",
            Self::Markdown => "Markdown",
            Self::Json => "JSON",
        }
    }

    pub fn extensao(&self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Markdown => "md",
            Self::Json => "json",
        }
    }
}

/// Informações que entram no contexto.
#[derive(Clone, Debug)]
pub struct Opcoes {
    pub descricao: bool,
    pub tecnologias: bool,
    pub repositorio: bool,
    pub comandos: bool,
    pub status: bool,
    pub roadmap: bool,
    pub pendentes: bool,
    pub concluidas: bool,
    pub sessoes: bool,
    pub anotacoes: bool,
    pub bugs: bool,
    pub ultima_atividade: bool,
    pub onde_paramos: bool,
    pub proximos_passos: bool,
    pub limite_sessoes: usize,
}

impl Default for Opcoes {
    fn default() -> Self {
        Self {
            descricao: true,
            tecnologias: true,
            repositorio: true,
            comandos: true,
            status: true,
            roadmap: true,
            pendentes: true,
            concluidas: true,
            sessoes: true,
            anotacoes: true,
            bugs: true,
            ultima_atividade: true,
            onde_paramos: true,
            proximos_passos: true,
            limite_sessoes: 5,
        }
    }
}

impl Opcoes {
    /// Rótulos e valores para a interface.
    #[allow(dead_code)] // usada pela interface gráfica
    pub fn itens_mut(&mut self) -> [(&'static str, &mut bool); 14] {
        [
            ("Descrição do projeto", &mut self.descricao),
            ("Tecnologias", &mut self.tecnologias),
            ("Repositório", &mut self.repositorio),
            ("Comandos do projeto", &mut self.comandos),
            ("Status atual", &mut self.status),
            ("Roadmap", &mut self.roadmap),
            ("Tarefas pendentes", &mut self.pendentes),
            ("Tarefas concluídas", &mut self.concluidas),
            ("Sessões recentes", &mut self.sessoes),
            ("Anotações", &mut self.anotacoes),
            ("Bugs conhecidos", &mut self.bugs),
            ("Última atividade", &mut self.ultima_atividade),
            ("Onde paramos", &mut self.onde_paramos),
            ("Próximos passos", &mut self.proximos_passos),
        ]
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Bloco {
    pub titulo: String,
    pub texto: String,
    /// Observação exibida após o texto (usada pelos comandos).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub nota: String,
}

#[derive(Serialize, Debug)]
pub struct Secao {
    pub chave: &'static str,
    pub titulo: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub texto: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub itens: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocos: Vec<Bloco>,
}

impl Secao {
    fn nova(chave: &'static str, titulo: &'static str) -> Self {
        Self {
            chave,
            titulo,
            texto: String::new(),
            itens: Vec::new(),
            blocos: Vec::new(),
        }
    }

    fn vazia(&self) -> bool {
        self.texto.trim().is_empty() && self.itens.is_empty() && self.blocos.is_empty()
    }
}

#[derive(Serialize, Debug)]
pub struct Contexto {
    pub projeto: String,
    pub modelo: &'static str,
    pub gerado_em: String,
    pub introducao: String,
    pub secoes: Vec<Secao>,
    pub instrucoes: Vec<&'static str>,
    /// Linhas omitidas por parecerem conter credenciais.
    pub linhas_omitidas: usize,
}

/// Acumula o texto exportado e omite possíveis credenciais.
#[derive(Default)]
struct Protecao {
    omitidas: usize,
}

impl Protecao {
    fn limpar(&mut self, texto: &str) -> String {
        texto
            .trim()
            .lines()
            .map(|linha| {
                if crate::seguranca::linha_sensivel(linha) {
                    self.omitidas += 1;
                    "[linha omitida: possível credencial]"
                } else {
                    linha
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn url(&mut self, url: &str) -> String {
        let (limpa, removida) = crate::seguranca::remover_credenciais_url(url.trim());
        if removida {
            self.omitidas += 1;
        }
        limpa
    }
}

fn ordem_status(status: &StatusTarefa) -> u8 {
    match status {
        StatusTarefa::EmAndamento => 0,
        StatusTarefa::Bloqueada => 1,
        StatusTarefa::Pendente => 2,
        StatusTarefa::Concluida => 3,
    }
}

fn etapa(tarefa: &Tarefa) -> &str {
    if tarefa.etapa.trim().is_empty() {
        "Sem etapa"
    } else {
        tarefa.etapa.trim()
    }
}

fn secao_roadmap(projeto: &Projeto, p: &mut Protecao) -> Secao {
    let mut secao = Secao::nova("roadmap", "Roadmap");
    let mut etapas: Vec<&str> = Vec::new();
    for t in &projeto.tarefas {
        if !etapas.contains(&etapa(t)) {
            etapas.push(etapa(t));
        }
    }
    for e in etapas {
        let tarefas: Vec<&Tarefa> = projeto.tarefas.iter().filter(|t| etapa(t) == e).collect();
        let contar = |s: StatusTarefa| tarefas.iter().filter(|t| t.status == s).count();
        let mut linha = format!(
            "{}: {} de {} concluídas",
            e,
            contar(StatusTarefa::Concluida),
            tarefas.len()
        );
        let andamento = contar(StatusTarefa::EmAndamento);
        let bloqueadas = contar(StatusTarefa::Bloqueada);
        if andamento > 0 {
            linha.push_str(&format!(", {} em andamento", andamento));
        }
        if bloqueadas > 0 {
            linha.push_str(&format!(", {} bloqueada(s)", bloqueadas));
        }
        secao.itens.push(p.limpar(&linha));
    }
    secao
}

fn descrever_tarefa(t: &Tarefa, com_status: bool, p: &mut Protecao) -> String {
    let mut linha = String::new();
    if com_status {
        linha.push_str(&format!("[{}] ", t.status.texto()));
    }
    linha.push_str(&format!(
        "{} (etapa: {}, prioridade: {})",
        t.titulo.trim(),
        etapa(t),
        t.prioridade.texto()
    ));
    let descricao = t.descricao.trim();
    if !descricao.is_empty() {
        linha.push_str(" - ");
        linha.push_str(&descricao.replace('\n', " "));
    }
    p.limpar(&linha)
}

/// Monta o contexto do projeto. Retorna `None` se o projeto não existir.
pub fn montar(
    dados: &Dados,
    projeto_id: u32,
    opcoes: &Opcoes,
    modelo: Modelo,
    agora: i64,
) -> Option<Contexto> {
    let projeto = dados.projetos.iter().find(|p| p.id == projeto_id)?;
    let mut p = Protecao::default();
    let mut secoes = Vec::new();

    let mut sessoes: Vec<_> = dados
        .sessoes
        .iter()
        .filter(|s| s.projeto_id == projeto_id)
        .collect();
    sessoes.sort_by(|a, b| b.inicio.cmp(&a.inicio).then(b.id.cmp(&a.id)));
    let recentes = &sessoes[..sessoes.len().min(opcoes.limite_sessoes.max(1))];
    let ativa = dados
        .sessao_ativa
        .as_ref()
        .filter(|a| a.projeto_id == projeto_id);

    if opcoes.descricao {
        let mut s = Secao::nova("descricao", "Descrição");
        s.texto = p.limpar(&projeto.descricao);
        secoes.push(s);
    }

    if opcoes.tecnologias {
        let mut s = Secao::nova("tecnologias", "Tecnologias");
        s.texto = p.limpar(&projeto.linguagem);
        secoes.push(s);
    }

    if opcoes.repositorio {
        let mut s = Secao::nova("repositorio", "Repositório");
        if !projeto.repositorio.trim().is_empty() {
            s.itens
                .push(format!("Endereço: {}", p.url(&projeto.repositorio)));
        }
        if !projeto.diretorio.trim().is_empty() {
            s.itens
                .push(format!("Diretório local: {}", p.limpar(&projeto.diretorio)));
        }
        secoes.push(s);
    }

    if opcoes.comandos {
        let mut s = Secao::nova("comandos", "Comandos do projeto");
        if !projeto.comandos.is_empty() {
            s.texto = "Documentação: pastas relativas ao diretório do projeto. \
                       Confira cada comando antes de executar."
                .into();
        }
        for (categoria, lista) in crate::comandos::por_categoria(&projeto.comandos) {
            for c in lista {
                let mut titulo = format!("{} · {}", categoria.texto(), c.titulo.trim());
                if !c.pasta.is_empty() {
                    titulo.push_str(&format!(" (pasta: {})", c.pasta));
                }
                s.blocos.push(Bloco {
                    titulo: p.limpar(&titulo),
                    texto: p.limpar(&c.comando),
                    nota: p.limpar(&c.observacao),
                });
            }
        }
        secoes.push(s);
    }

    if opcoes.status {
        let mut s = Secao::nova("status", "Status atual");
        s.itens = vec![
            format!("Status: {}", projeto.status.texto()),
            format!("Prioridade: {}", projeto.prioridade.texto()),
            format!("Progresso informado: {}%", projeto.progresso),
            format!(
                "Tarefas concluídas: {} de {}",
                projeto.tarefas_concluidas(),
                projeto.tarefas.len()
            ),
        ];
        if let Some(a) = ativa {
            s.itens.push(format!(
                "Sessão de desenvolvimento {} ({})",
                if a.em_execucao() {
                    "em andamento"
                } else {
                    "pausada"
                },
                formatar_cronometro(a.duracao(agora))
            ));
        }
        secoes.push(s);
    }

    if opcoes.roadmap {
        secoes.push(secao_roadmap(projeto, &mut p));
    }

    if opcoes.pendentes {
        let mut s = Secao::nova("tarefas_pendentes", "Tarefas pendentes");
        let mut tarefas: Vec<&Tarefa> = projeto
            .tarefas
            .iter()
            .filter(|t| t.status != StatusTarefa::Concluida)
            .collect();
        tarefas.sort_by_key(|t| ordem_status(&t.status));
        s.itens = tarefas
            .into_iter()
            .map(|t| descrever_tarefa(t, true, &mut p))
            .collect();
        secoes.push(s);
    }

    if opcoes.concluidas {
        let mut s = Secao::nova("tarefas_concluidas", "Tarefas concluídas");
        s.itens = projeto
            .tarefas
            .iter()
            .filter(|t| t.status == StatusTarefa::Concluida)
            .map(|t| descrever_tarefa(t, false, &mut p))
            .collect();
        secoes.push(s);
    }

    if opcoes.sessoes {
        let mut s = Secao::nova("sessoes_recentes", "Sessões recentes");
        for sessao in recentes {
            let mut partes = vec![format!(
                "{} às {} ({})",
                formatar_data(sessao.inicio),
                formatar_hora(sessao.inicio),
                formatar_duracao(sessao.duracao)
            )];
            for (rotulo, texto) in [
                ("Atividades", &sessao.notas.atividades),
                ("Decisões", &sessao.notas.decisoes),
                ("Dificuldades", &sessao.notas.dificuldades),
            ] {
                let texto = texto.trim();
                if !texto.is_empty() {
                    partes.push(format!("{}: {}", rotulo, texto.replace('\n', " ")));
                }
            }
            s.itens.push(p.limpar(&partes.join(" | ")));
        }
        secoes.push(s);
    }

    let filtro = anotacoes::Filtro {
        projeto: Some(projeto_id),
        ..Default::default()
    };
    let notas = anotacoes::filtrar(&dados.anotacoes, &filtro);

    if opcoes.anotacoes {
        let mut s = Secao::nova("anotacoes", "Anotações");
        for a in notas
            .iter()
            .filter(|a| a.categoria != CategoriaAnotacao::Bugs)
        {
            s.blocos.push(Bloco {
                titulo: p.limpar(&format!("{} ({})", a.titulo, a.categoria.texto())),
                texto: p.limpar(&a.conteudo),
                nota: String::new(),
            });
        }
        secoes.push(s);
    }

    if opcoes.bugs {
        let mut s = Secao::nova("bugs", "Bugs conhecidos");
        for a in notas
            .iter()
            .filter(|a| a.categoria == CategoriaAnotacao::Bugs)
        {
            s.blocos.push(Bloco {
                titulo: p.limpar(&a.titulo),
                texto: p.limpar(&a.conteudo),
                nota: String::new(),
            });
        }
        for sessao in recentes {
            let texto = sessao.notas.dificuldades.trim();
            if !texto.is_empty() {
                s.itens.push(p.limpar(&format!(
                    "{}: {}",
                    formatar_data(sessao.inicio),
                    texto.replace('\n', " ")
                )));
            }
        }
        secoes.push(s);
    }

    if opcoes.ultima_atividade {
        let mut s = Secao::nova("ultima_atividade", "Última atividade");
        s.texto = p.limpar(&projeto.ultima_atividade);
        secoes.push(s);
    }

    if opcoes.onde_paramos {
        let mut s = Secao::nova("onde_paramos", "Onde paramos");
        let atual = ativa.map(|a| a.notas.onde_paramos.trim()).unwrap_or("");
        let texto = if atual.is_empty() {
            recentes
                .iter()
                .map(|s| s.notas.onde_paramos.trim())
                .find(|t| !t.is_empty())
                .unwrap_or("")
        } else {
            atual
        };
        s.texto = p.limpar(texto);
        secoes.push(s);
    }

    if opcoes.proximos_passos {
        let mut s = Secao::nova("proximos_passos", "Próximos passos");
        let mut passos: Vec<String> = Vec::new();
        let candidatos = [
            projeto.proximo_passo.trim(),
            ativa.map(|a| a.notas.proximos_passos.trim()).unwrap_or(""),
            recentes
                .first()
                .map(|s| s.notas.proximos_passos.trim())
                .unwrap_or(""),
        ];
        for c in candidatos {
            if !c.is_empty() && !passos.iter().any(|x| x == c) {
                passos.push(c.to_owned());
            }
        }
        s.itens = passos.iter().map(|t| p.limpar(t)).collect();
        secoes.push(s);
    }

    secoes.retain(|s| !s.vazia());

    Some(Contexto {
        projeto: p.limpar(&projeto.nome),
        modelo: modelo.texto(),
        gerado_em: format!("{} {}", formatar_data(agora), formatar_hora(agora)),
        introducao: modelo.introducao(&projeto.nome),
        secoes,
        instrucoes: modelo.instrucoes().to_vec(),
        linhas_omitidas: p.omitidas,
    })
}

const AVISO_OMITIDAS: &str =
    "linha(s) foram omitidas por parecerem conter credenciais (senhas, tokens ou chaves).";

pub fn renderizar(contexto: &Contexto, formato: Formato) -> String {
    match formato {
        Formato::Markdown => markdown(contexto),
        Formato::Txt => txt(contexto),
        Formato::Json => serde_json::to_string_pretty(contexto).unwrap_or_default() + "\n",
    }
}

fn markdown(c: &Contexto) -> String {
    let mut t = format!(
        "# Contexto do projeto: {}\n\n_Gerado pelo FranksDevHub em {} · Modelo: {}_\n\n{}\n",
        c.projeto, c.gerado_em, c.modelo, c.introducao
    );
    for s in &c.secoes {
        t.push_str(&format!("\n## {}\n", s.titulo));
        if !s.texto.is_empty() {
            t.push('\n');
            t.push_str(&s.texto);
            t.push('\n');
        }
        if !s.itens.is_empty() {
            t.push('\n');
        }
        for item in &s.itens {
            t.push_str(&format!("- {}\n", item.replace('\n', "\n  ")));
        }
        for b in &s.blocos {
            t.push_str(&format!("\n### {}\n\n", b.titulo));
            if !b.texto.is_empty() {
                if s.chave == "comandos" {
                    t.push_str(&format!("```\n{}\n```\n", b.texto));
                } else {
                    t.push_str(&b.texto);
                    t.push('\n');
                }
            }
            if !b.nota.is_empty() {
                t.push_str(&format!("\n{}\n", b.nota));
            }
        }
    }
    t.push_str("\n## Instruções para o agente\n\n");
    for i in &c.instrucoes {
        t.push_str(&format!("- {}\n", i));
    }
    if c.linhas_omitidas > 0 {
        t.push_str(&format!("\n> {} {}\n", c.linhas_omitidas, AVISO_OMITIDAS));
    }
    t
}

fn txt(c: &Contexto) -> String {
    let titulo = |texto: &str| format!("{}\n{}\n", texto.to_uppercase(), "=".repeat(60));
    let mut t = format!(
        "CONTEXTO DO PROJETO: {}\nGerado pelo FranksDevHub em {} | Modelo: {}\n\n{}\n",
        c.projeto, c.gerado_em, c.modelo, c.introducao
    );
    for s in &c.secoes {
        t.push('\n');
        t.push_str(&titulo(s.titulo));
        if !s.texto.is_empty() {
            t.push_str(&s.texto);
            t.push('\n');
        }
        for item in &s.itens {
            t.push_str(&format!("* {}\n", item.replace('\n', "\n  ")));
        }
        for b in &s.blocos {
            t.push_str(&format!("\n{}\n{}\n", b.titulo, "-".repeat(40)));
            if !b.texto.is_empty() {
                t.push_str(&b.texto);
                t.push('\n');
            }
            if !b.nota.is_empty() {
                t.push_str(&format!("Obs.: {}\n", b.nota));
            }
        }
    }
    t.push('\n');
    t.push_str(&titulo("Instruções para o agente"));
    for i in &c.instrucoes {
        t.push_str(&format!("* {}\n", i));
    }
    if c.linhas_omitidas > 0 {
        t.push_str(&format!(
            "\nAtenção: {} {}\n",
            c.linhas_omitidas, AVISO_OMITIDAS
        ));
    }
    t
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{Anotacao, NotasSessao, Prioridade, Sessao, Status};

    fn tarefa(id: u32, titulo: &str, etapa: &str, status: StatusTarefa) -> Tarefa {
        Tarefa {
            id,
            titulo: titulo.into(),
            descricao: String::new(),
            etapa: etapa.into(),
            prioridade: Prioridade::Alta,
            status,
        }
    }

    fn dados() -> Dados {
        let mut d = Dados::default();
        d.projetos.push(Projeto {
            id: 1,
            nome: "Hub".into(),
            linguagem: "Rust, egui".into(),
            descricao: "Gerenciador de projetos.".into(),
            status: Status::EmDesenvolvimento,
            repositorio: "https://github.com/exemplo/hub".into(),
            diretorio: "C:/dev/hub".into(),
            ultima_atividade: "Tela de sessões".into(),
            proximo_passo: "Exportar contexto".into(),
            progresso: 60,
            tarefas: vec![
                tarefa(1, "Modelo", "v0.9", StatusTarefa::Concluida),
                tarefa(2, "Tela", "v0.9", StatusTarefa::EmAndamento),
                tarefa(3, "Backup", "v1.0", StatusTarefa::Pendente),
                tarefa(4, "Git", "", StatusTarefa::Bloqueada),
            ],
            ..Default::default()
        });
        d.projetos.push(Projeto {
            id: 2,
            nome: "Outro".into(),
            ..Default::default()
        });
        for (id, inicio, onde) in [(1, 1_000, "Antigo"), (2, 5_000, "Filtro de sessões")] {
            d.sessoes.push(Sessao {
                id,
                projeto_id: 1,
                inicio,
                fim: inicio + 600,
                duracao: 600,
                manual: false,
                notas: NotasSessao {
                    atividades: format!("Atividade {}", id),
                    dificuldades: if id == 2 {
                        "Fuso horário".into()
                    } else {
                        String::new()
                    },
                    onde_paramos: onde.into(),
                    proximos_passos: "Testar exportação".into(),
                    ..Default::default()
                },
            });
        }
        d.sessoes.push(Sessao {
            id: 3,
            projeto_id: 2,
            inicio: 9_000,
            ..Default::default()
        });
        d.anotacoes.push(Anotacao {
            id: 1,
            projeto_id: 1,
            titulo: "Comandos".into(),
            conteudo: "cargo test".into(),
            categoria: CategoriaAnotacao::Comandos,
            ..Default::default()
        });
        d.anotacoes.push(Anotacao {
            id: 2,
            projeto_id: 1,
            titulo: "Arquivo tmp".into(),
            conteudo: "Sobra .tmp ao falhar".into(),
            categoria: CategoriaAnotacao::Bugs,
            ..Default::default()
        });
        d.anotacoes.push(Anotacao {
            id: 3,
            projeto_id: 2,
            titulo: "De outro projeto".into(),
            ..Default::default()
        });
        d
    }

    fn secao<'a>(c: &'a Contexto, chave: &str) -> Option<&'a Secao> {
        c.secoes.iter().find(|s| s.chave == chave)
    }

    #[test]
    fn projeto_inexistente() {
        assert!(montar(&dados(), 99, &Opcoes::default(), Modelo::Generico, 0).is_none());
    }

    #[test]
    fn secoes_completas() {
        let c = montar(&dados(), 1, &Opcoes::default(), Modelo::ClaudeCode, 10_000).unwrap();
        assert_eq!(c.projeto, "Hub");
        assert_eq!(c.linhas_omitidas, 0);

        let pendentes = &secao(&c, "tarefas_pendentes").unwrap().itens;
        assert_eq!(pendentes.len(), 3);
        assert!(pendentes[0].starts_with("[Em andamento] Tela"));
        assert!(pendentes[1].starts_with("[Bloqueada] Git (etapa: Sem etapa"));

        assert_eq!(secao(&c, "tarefas_concluidas").unwrap().itens.len(), 1);
        let roadmap = &secao(&c, "roadmap").unwrap().itens;
        assert!(roadmap.contains(&"v0.9: 1 de 2 concluídas, 1 em andamento".to_string()));

        let sessoes = &secao(&c, "sessoes_recentes").unwrap().itens;
        assert_eq!(sessoes.len(), 2);
        assert!(sessoes[0].contains("Atividade 2"));

        let notas = &secao(&c, "anotacoes").unwrap().blocos;
        assert_eq!(notas.len(), 1);
        assert_eq!(notas[0].titulo, "Comandos (Comandos úteis)");

        let bugs = secao(&c, "bugs").unwrap();
        assert_eq!(bugs.blocos[0].titulo, "Arquivo tmp");
        assert!(bugs.itens[0].contains("Fuso horário"));

        assert_eq!(
            secao(&c, "onde_paramos").unwrap().texto,
            "Filtro de sessões"
        );
        assert_eq!(
            secao(&c, "proximos_passos").unwrap().itens,
            ["Exportar contexto", "Testar exportação"]
        );
    }

    #[test]
    fn opcoes_desmarcadas_e_secoes_vazias_saem() {
        let mut opcoes = Opcoes::default();
        for (_, marcado) in opcoes.itens_mut() {
            *marcado = false;
        }
        opcoes.descricao = true;
        let c = montar(&dados(), 1, &opcoes, Modelo::Generico, 0).unwrap();
        let chaves: Vec<_> = c.secoes.iter().map(|s| s.chave).collect();
        assert_eq!(chaves, ["descricao"]);

        // Projeto quase vazio: seções sem conteúdo não aparecem.
        let c = montar(&dados(), 2, &Opcoes::default(), Modelo::Generico, 0).unwrap();
        let chaves: Vec<_> = c.secoes.iter().map(|s| s.chave).collect();
        assert_eq!(chaves, ["status", "sessoes_recentes", "anotacoes"]);
    }

    #[test]
    fn credenciais_sao_omitidas() {
        let mut d = dados();
        d.projetos[0].repositorio = "https://eu:ghp_abcdefghijklmnop1234@github.com/x/hub".into();
        d.anotacoes[0].conteudo =
            "cargo test\nGITHUB_TOKEN=ghp_abcdefghijklmnop1234\ncargo run".into();

        let c = montar(&d, 1, &Opcoes::default(), Modelo::ClaudeCode, 0).unwrap();
        assert_eq!(c.linhas_omitidas, 2);

        let md = renderizar(&c, Formato::Markdown);
        assert!(!md.contains("ghp_"));
        assert!(md.contains("Endereço: https://github.com/x/hub"));
        assert!(md.contains("cargo test\n[linha omitida: possível credencial]\ncargo run"));
        assert!(md.contains("> 2 linha(s) foram omitidas"));
    }

    #[test]
    fn limite_de_sessoes() {
        let opcoes = Opcoes {
            limite_sessoes: 1,
            ..Default::default()
        };
        let c = montar(&dados(), 1, &opcoes, Modelo::Codex, 0).unwrap();
        assert_eq!(secao(&c, "sessoes_recentes").unwrap().itens.len(), 1);
    }

    #[test]
    fn modelos_diferentes() {
        let d = dados();
        let textos: Vec<String> = Modelo::TODOS
            .iter()
            .map(|m| {
                renderizar(
                    &montar(&d, 1, &Opcoes::default(), *m, 0).unwrap(),
                    Formato::Txt,
                )
            })
            .collect();
        for (i, a) in textos.iter().enumerate() {
            for b in &textos[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert!(textos[1].contains("git status"));
    }

    #[test]
    fn formatos() {
        let c = montar(&dados(), 1, &Opcoes::default(), Modelo::ClaudeCode, 0).unwrap();

        let md = renderizar(&c, Formato::Markdown);
        assert!(md.starts_with("# Contexto do projeto: Hub"));
        assert!(md.contains("\n## Tarefas pendentes\n\n- [Em andamento] Tela"));
        assert!(md.contains("\n### Comandos (Comandos úteis)\n\ncargo test\n"));
        assert!(md.contains("## Instruções para o agente"));

        let txt = renderizar(&c, Formato::Txt);
        assert!(txt.starts_with("CONTEXTO DO PROJETO: Hub"));
        assert!(txt.contains("TAREFAS PENDENTES\n===="));

        let json: serde_json::Value = serde_json::from_str(&renderizar(&c, Formato::Json)).unwrap();
        assert_eq!(json["projeto"], "Hub");
        assert_eq!(json["modelo"], "Claude Code");
        assert!(json["secoes"].as_array().unwrap().len() > 5);
        assert!(json["secoes"][0].get("blocos").is_none());
    }

    fn com_comandos() -> Dados {
        let mut d = dados();
        for (cat, titulo, cmd, pasta, obs) in [
            (
                crate::modelo::CategoriaComando::Testes,
                "Testes",
                "cargo test",
                "",
                "",
            ),
            (
                crate::modelo::CategoriaComando::Instalacao,
                "Dependências",
                "npm install",
                "web",
                "Requer Node 20",
            ),
        ] {
            let r = crate::comandos::Rascunho {
                categoria: cat,
                titulo: titulo.into(),
                comando: cmd.into(),
                pasta: pasta.into(),
                observacao: obs.into(),
            };
            crate::comandos::adicionar(&mut d.projetos[0], &r).unwrap();
        }
        d
    }

    #[test]
    fn comandos_entram_no_contexto_por_categoria() {
        let c = montar(
            &com_comandos(),
            1,
            &Opcoes::default(),
            Modelo::ClaudeCode,
            0,
        )
        .unwrap();
        let s = secao(&c, "comandos").unwrap();
        let titulos: Vec<_> = s.blocos.iter().map(|b| b.titulo.as_str()).collect();
        assert_eq!(
            titulos,
            ["Instalação · Dependências (pasta: web)", "Testes · Testes"]
        );
        assert_eq!(s.blocos[0].nota, "Requer Node 20");

        let md = renderizar(&c, Formato::Markdown);
        assert!(md.contains("## Comandos do projeto"));
        assert!(md.contains("### Instalação · Dependências (pasta: web)\n\n```\nnpm install\n```\n\nRequer Node 20\n"));
        let txt = renderizar(&c, Formato::Txt);
        assert!(txt.contains("npm install\nObs.: Requer Node 20\n"));
        let json: serde_json::Value = serde_json::from_str(&renderizar(&c, Formato::Json)).unwrap();
        let comandos = json["secoes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["chave"] == "comandos")
            .unwrap();
        assert_eq!(comandos["blocos"][1]["texto"], "cargo test");
        assert!(comandos["blocos"][1].get("nota").is_none());

        let opcoes = Opcoes {
            comandos: false,
            ..Default::default()
        };
        let c = montar(&com_comandos(), 1, &opcoes, Modelo::ClaudeCode, 0).unwrap();
        assert!(secao(&c, "comandos").is_none());
    }

    #[test]
    fn credenciais_em_comandos_antigos_sao_omitidas() {
        // Um comando gravado por fora da validação (ex.: arquivo editado à mão).
        let mut d = dados();
        d.projetos[0].comandos.push(crate::modelo::Comando {
            id: 1,
            titulo: "Publicar".into(),
            comando: "npm publish\nNPM_TOKEN=abc123".into(),
            ..Default::default()
        });
        let c = montar(&d, 1, &Opcoes::default(), Modelo::Generico, 0).unwrap();
        let bloco = &secao(&c, "comandos").unwrap().blocos[0];
        assert_eq!(
            bloco.texto,
            "npm publish\n[linha omitida: possível credencial]"
        );
        assert!(c.linhas_omitidas >= 1);
    }
}
