use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Projeto {
    pub id: u32,
    pub nome: String,
}

#[derive(Serialize, Deserialize)]
pub struct Dados {
    pub projetos: Vec<Projeto>,
    pub proximo_id: u32,
}