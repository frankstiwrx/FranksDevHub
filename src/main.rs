fn main() {
    exibir_cabecalho();

    let mut quantidade = 0;

    quantidade = cadastrar_projeto(quantidade, 5);
    quantidade = remover_projeto(quantidade, 2);

    exibir_quantidade(quantidade);
}

// Exibir cabeçalho
fn exibir_cabecalho() {
    println!("==========================");
    println!("      FRANKS DEV HUB");
    println!("==========================");
}

// Exibir quantidade de projetos
fn exibir_quantidade(quantidade: i32) {
    println!("Projetos cadastrados: {}", quantidade);
}

// Cadastrar projetos
fn cadastrar_projeto(quantidade: i32, n: i32) -> i32 {
    if n > 0 {
        quantidade + n
    } else {
        println!("Quantidade inválida.");
        quantidade
    }
}

// Remover projetos
fn remover_projeto(quantidade: i32, n: i32) -> i32 {
    if n > 0 && n <= quantidade {
        quantidade - n
    } else if n < 0 {
        println!("Quantidade inválida. Razão: valor negativo.");
        quantidade
    } else if n > quantidade {
        println!("Quantidade inválida. Razão: valor maior que a quantidade cadastrada.");
        quantidade
    } else {
        println!("Quantidade inválida. Razão: valor igual a zero.");
        quantidade
    }
}
