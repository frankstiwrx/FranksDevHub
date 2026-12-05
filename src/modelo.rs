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
