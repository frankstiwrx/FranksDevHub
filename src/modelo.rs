use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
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
}

#[derive(Serialize, Deserialize, Default, PartialEq)]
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

#[derive(Serialize, Deserialize, Default)]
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

#[derive(Serialize, Deserialize)]
pub struct Dados {
    pub projetos: Vec<Projeto>,
    pub proximo_id: u32,
}
#[derive(Serialize, Deserialize)]
pub struct Tarefa {
    pub id: u32,
    pub titulo: String,
    pub descricao: String,
    pub etapa: String,
    pub prioridade: Prioridade,
    pub status: StatusTarefa,
}

#[derive(Serialize, Deserialize, Default, PartialEq)]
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
