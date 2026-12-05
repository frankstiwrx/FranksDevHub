use std::fs;
use std::io;
use std::error::Error;

use crate::modelo::Dados;

const ARQUIVO: &str = "projetos.json";
const TEMPORARIO: &str = "projetos.json.tmp";

pub fn carregar() -> Result<Dados, Box<dyn Error>> {
    match fs::read_to_string(ARQUIVO) {
        Ok(conteudo) => {
            let dados = serde_json::from_str(&conteudo)?;
            Ok(dados)
        }
        Err(erro) if erro.kind() == io::ErrorKind::NotFound => {
            Ok(Dados {
                projetos: Vec::new(),
                proximo_id: 1,
            })
        }
        Err(erro) => Err(erro.into()),
    }
}

pub fn salvar(dados: &Dados) -> Result<(), Box<dyn Error>> {
    let json = serde_json::to_string_pretty(dados)?;

    fs::write(TEMPORARIO, json)?;
    fs::rename(TEMPORARIO, ARQUIVO)?;

    Ok(())
}