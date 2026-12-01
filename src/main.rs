use std::io;

fn main() {

    exibir_cabecalho();
    let nome = "FranksDevHub";
    println!("Hello, {}!", nome);

    let mut quantidade = 0;

    println!("Valor original: {}",quantidade)
}

//cabeçalho

fn exibir_cabecalho() {
    println!("==========================");
    println!("      FRANKS DEV HUB");
    println!("==========================");
}

fn exibir_quantidade(quantidade: i32) {
    println!("Projetos cadastrados: {}", quantidade);
}

//cadastrar projeto

fn cadastrar_projeto(quantidade: i32 , n: i32) -> i32 { 

if(n>0)
{
    quantidade + n

}else{
    
    println!("Quantidade inválida.");
    quantidade
}
}

//remover projeto

fn remover_projeto(quantidade: i32, n: i32) -> i32 {
    if(n>0 && n<=quantidade){
        
        quantidade - n
    }else if(n<0){
        
        println!("Quantidade de itens inválida. razão: valor negativo.");
        quantidade
    }else if(n>quantidade){
        
        println!("Quantidade de itens inválida. razão: valor maior que a quantidade cadastrada.");
        quantidade
        
    }else {
        println!("Quantidade inválida.");
        quantidade
    }   
}

// função soma

fn somar(a:i32,b:i32) -> i32 {
    a + b
}

