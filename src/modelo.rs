use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Projeto {
    pub id: u32,
    pub nome: String,
    pub linguagem: String,
    pub descricao: String,
    pub status: Status,
    pub prioridade: Prioridade,
    pub repositorio: String,
    pub diretorio: String,
    pub ultima_atividade: String,
    pub proximo_passo: String,
    pub progresso: u8,
    pub tarefas: Vec<Tarefa>,
    pub proximo_id_tarefa: u32,
    /// Biblioteca de comandos (formato 2). Apenas documentação: nunca executados.
    pub comandos: Vec<Comando>,
    pub proximo_id_comando: u32,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum CategoriaComando {
    Instalacao,
    #[default]
    Desenvolvimento,
    Compilacao,
    Testes,
    Outros,
}

impl CategoriaComando {
    pub const TODAS: [Self; 5] = [
        Self::Instalacao,
        Self::Desenvolvimento,
        Self::Compilacao,
        Self::Testes,
        Self::Outros,
    ];

    pub fn texto(&self) -> &'static str {
        match self {
            Self::Instalacao => "Instalação",
            Self::Desenvolvimento => "Desenvolvimento",
            Self::Compilacao => "Compilação",
            Self::Testes => "Testes",
            Self::Outros => "Outros",
        }
    }
}

/// Comando registrado como documentação copiável.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Comando {
    pub id: u32,
    pub categoria: CategoriaComando,
    pub titulo: String,
    /// Uma ou mais linhas, como seriam digitadas no terminal.
    pub comando: String,
    /// Pasta relativa ao diretório do projeto, com `/`; vazia = raiz.
    pub pasta: String,
    pub observacao: String,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Debug)]
pub enum Status {
    #[default]
    Planejado,
    EmDesenvolvimento,
    Pausado,
    Concluido,
    Cancelado,
}

impl Status {
    pub fn texto(&self) -> &str {
        match self {
            Self::Planejado => "Planejado",
            Self::EmDesenvolvimento => "Em desenvolvimento",
            Self::Pausado => "Pausado",
            Self::Concluido => "Concluído",
            Self::Cancelado => "Cancelado",
        }
    }
}

#[derive(Serialize, Deserialize, Default, Debug)]
pub enum Prioridade {
    Baixa,
    #[default]
    Media,
    Alta,
    Urgente,
}

impl Prioridade {
    pub fn texto(&self) -> &str {
        match self {
            Self::Baixa => "Baixa",
            Self::Media => "Média",
            Self::Alta => "Alta",
            Self::Urgente => "Urgente",
        }
    }
}

/// Nome da edição compilada.
pub const EDICAO: &str = if cfg!(feature = "completa") {
    "Completa"
} else {
    "Core"
};

/// Versão do formato do arquivo de dados. Aumente ao mudar a estrutura de
/// forma que versões antigas do aplicativo não consigam preservar.
///
/// - 1: v0.14, marca de versão, sessões e anotações.
/// - 2: v0.16, biblioteca de comandos por projeto.
pub const VERSAO_DADOS: u32 = 2;

#[derive(Serialize, Deserialize, Debug)]
pub struct Dados {
    /// Ausente em arquivos anteriores à v0.14 (lido como 0).
    #[serde(default)]
    pub versao_dados: u32,
    pub projetos: Vec<Projeto>,
    pub proximo_id: u32,
    #[serde(default)]
    pub sessoes: Vec<Sessao>,
    #[serde(default)]
    pub proximo_id_sessao: u32,
    #[serde(default)]
    pub sessao_ativa: Option<SessaoAtiva>,
    #[serde(default)]
    pub anotacoes: Vec<Anotacao>,
    #[serde(default)]
    pub proximo_id_anotacao: u32,
}

impl Default for Dados {
    fn default() -> Self {
        Self {
            versao_dados: VERSAO_DADOS,
            projetos: Vec::new(),
            proximo_id: 1,
            sessoes: Vec::new(),
            proximo_id_sessao: 1,
            sessao_ativa: None,
            anotacoes: Vec::new(),
            proximo_id_anotacao: 1,
        }
    }
}

/// Anotações registradas durante ou ao final de uma sessão.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct NotasSessao {
    pub atividades: String,
    pub dificuldades: String,
    pub decisoes: String,
    pub onde_paramos: String,
    pub proximos_passos: String,
}

/// Sessão de desenvolvimento finalizada. Horários em segundos Unix (UTC).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Sessao {
    pub id: u32,
    pub projeto_id: u32,
    pub inicio: i64,
    pub fim: i64,
    /// Tempo efetivo em segundos, sem os períodos pausados.
    pub duracao: u64,
    pub manual: bool,
    pub notas: NotasSessao,
}

/// Sessão com cronômetro em andamento ou pausada.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct SessaoAtiva {
    pub projeto_id: u32,
    pub inicio: i64,
    /// Segundos acumulados nos trechos já encerrados.
    pub acumulado: u64,
    /// Início do trecho atual; `None` quando pausada.
    pub em_execucao_desde: Option<i64>,
    /// Último momento confirmado em que o cronômetro estava ativo.
    pub ultimo_registro: i64,
    /// Indica que a sessão foi recuperada após um encerramento inesperado.
    pub interrompida: bool,
    pub notas: NotasSessao,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Tarefa {
    pub id: u32,
    pub titulo: String,
    pub descricao: String,
    pub etapa: String,
    pub prioridade: Prioridade,
    pub status: StatusTarefa,
}

#[derive(Serialize, Deserialize, Default, PartialEq, Debug)]
pub enum StatusTarefa {
    #[default]
    Pendente,
    EmAndamento,
    Bloqueada,
    Concluida,
}

impl StatusTarefa {
    pub fn texto(&self) -> &str {
        match self {
            Self::Pendente => "Pendente",
            Self::EmAndamento => "Em andamento",
            Self::Bloqueada => "Bloqueada",
            Self::Concluida => "Concluída",
        }
    }
}

impl Projeto {
    pub fn tarefas_concluidas(&self) -> usize {
        self.tarefas
            .iter()
            .filter(|t| t.status == StatusTarefa::Concluida)
            .count()
    }

    pub fn progresso_tarefas(&self) -> f64 {
        if self.tarefas.is_empty() {
            return 0.0;
        }

        self.tarefas_concluidas() as f64 / self.tarefas.len() as f64 * 100.0
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Debug)]
pub enum CategoriaAnotacao {
    Ideias,
    #[default]
    Geral,
    Arquitetura,
    Bugs,
    Comandos,
    Documentacao,
    InstrucoesIa,
    ProximosPassos,
}

impl CategoriaAnotacao {
    #[allow(dead_code)] // usada pela interface gráfica
    pub const TODAS: [Self; 8] = [
        Self::Ideias,
        Self::Geral,
        Self::Arquitetura,
        Self::Bugs,
        Self::Comandos,
        Self::Documentacao,
        Self::InstrucoesIa,
        Self::ProximosPassos,
    ];

    pub fn texto(&self) -> &'static str {
        match self {
            Self::Ideias => "Ideias",
            Self::Geral => "Anotações gerais",
            Self::Arquitetura => "Arquitetura",
            Self::Bugs => "Bugs",
            Self::Comandos => "Comandos úteis",
            Self::Documentacao => "Documentação",
            Self::InstrucoesIa => "Instruções para IA",
            Self::ProximosPassos => "Próximos passos",
        }
    }
}

/// Anotação livre de um projeto. Datas em segundos Unix (UTC).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Anotacao {
    pub id: u32,
    pub projeto_id: u32,
    pub titulo: String,
    pub conteudo: String,
    pub categoria: CategoriaAnotacao,
    pub fixada: bool,
    pub criada_em: i64,
    pub atualizada_em: i64,
}
