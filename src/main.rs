use std::io;

fn main() {

    exibir_cabecalho();
    let nome = "FranksDevHub";
    println!("Hello, {}!", nome);

    let mut quantidade = 0;
   
   quantidade = cadastrar_projeto(quantidade);

    exibir_quantidade(50);
    exibir_quantidade(100);
    exibir_quantidade(200);

    println!("Valor original: {}",quantidade)
}

fn exibir_cabecalho() {
    println!("==========================");
    println!("      FRANKS DEV HUB");
    println!("==========================");
}

fn exibir_quantidade(quantidade: i32) {
    println!("Projetos cadastrados: {}", quantidade);
}

fn cadastrar_projeto(quantidade: i32) -> i32 {
    quantidade + 1
}

fn remover_projeto(quantidade: i32) -> i32 {
    if(quantidade>0) {
        quantidade - 1
    } else {
        println!("Não é possível remover projetos, quantidade já é zero.");
        quantidade
    }
}