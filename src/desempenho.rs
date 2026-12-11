//! Teste de desempenho com um volume grande de dados sintéticos.
//! Garante que as operações executadas pela interface continuam rápidas.

#[cfg(test)]
mod testes {
    use std::time::{Duration, Instant};

    use crate::modelo::{
        Anotacao, CategoriaAnotacao, Dados, NotasSessao, Prioridade, Projeto, Sessao, StatusTarefa,
        Tarefa,
    };
    use crate::{anotacoes, armazenamento, contexto, sessoes};

    fn volume_grande() -> Dados {
        let mut d = Dados::default();
        for p in 1..=300u32 {
            let tarefas = (1..=30u32)
                .map(|t| Tarefa {
                    id: t,
                    titulo: format!("Tarefa {} do projeto {}", t, p),
                    descricao: "Descrição da tarefa com algum texto.".into(),
                    etapa: format!("v0.{}", t % 5),
                    prioridade: Prioridade::Media,
                    status: match t % 4 {
                        0 => StatusTarefa::Concluida,
                        1 => StatusTarefa::Pendente,
                        2 => StatusTarefa::EmAndamento,
                        _ => StatusTarefa::Bloqueada,
                    },
                })
                .collect();
            d.projetos.push(Projeto {
                id: p,
                nome: format!("Projeto {}", p),
                linguagem: "Rust".into(),
                descricao: "Projeto sintético para teste de desempenho.".into(),
                tarefas,
                proximo_id_tarefa: 31,
                ..Default::default()
            });
        }
        for s in 1..=5_000u32 {
            d.sessoes.push(Sessao {
                id: s,
                projeto_id: s % 300 + 1,
                inicio: i64::from(s) * 3_600,
                fim: i64::from(s) * 3_600 + 1_800,
                duracao: 1_800,
                manual: s % 2 == 0,
                notas: NotasSessao {
                    atividades: format!("Atividade da sessão {}", s),
                    dificuldades: "Algum problema encontrado".into(),
                    decisoes: "Uma decisão técnica".into(),
                    onde_paramos: "Ponto de parada".into(),
                    proximos_passos: "Próximo passo".into(),
                },
            });
        }
        for a in 1..=2_000u32 {
            d.anotacoes.push(Anotacao {
                id: a,
                projeto_id: a % 300 + 1,
                titulo: format!("Anotação {}", a),
                conteudo: "Linha de conteúdo da anotação.\n".repeat(40),
                categoria: CategoriaAnotacao::TODAS[(a % 8) as usize],
                fixada: a % 50 == 0,
                criada_em: i64::from(a),
                atualizada_em: i64::from(a) * 10,
            });
        }
        d.proximo_id = 301;
        d.proximo_id_sessao = 5_001;
        d.proximo_id_anotacao = 2_001;
        d
    }

    fn medir<T>(nome: &str, limite: Duration, f: impl FnOnce() -> T) -> T {
        let inicio = Instant::now();
        let r = f();
        let tempo = inicio.elapsed();
        println!("{:<40} {:>8.1} ms", nome, tempo.as_secs_f64() * 1000.0);
        assert!(tempo < limite, "{} levou {:?}", nome, tempo);
        r
    }

    #[test]
    fn operacoes_com_volume_grande() {
        let dados = volume_grande();
        let pasta =
            std::env::temp_dir().join(format!("franksdevhub_desempenho_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("projetos.json");

        // Limites folgados: o teste roda também no perfil de depuração.
        let lento = Duration::from_secs(3);
        let quadro = Duration::from_millis(250);

        medir("salvar (gravação atômica)", lento, || {
            armazenamento::salvar_em(&caminho, &dados).unwrap()
        });
        let tamanho = std::fs::metadata(&caminho).unwrap().len();
        println!("tamanho do arquivo: {:.1} MB", tamanho as f64 / 1_048_576.0);
        let lidos = medir("carregar e validar", lento, || {
            armazenamento::carregar_de(&caminho).unwrap()
        });
        assert_eq!(lidos.sessoes.len(), 5_000);

        let agora = 5_000 * 3_600;
        medir("filtrar sessões (por quadro)", quadro, || {
            sessoes::filtrar(&dados.sessoes, &sessoes::Filtro::default(), agora).len()
        });
        medir("estatísticas de sessões (por quadro)", quadro, || {
            sessoes::estatisticas(&dados.sessoes, None, agora)
        });
        medir("horas por projeto (por quadro)", quadro, || {
            sessoes::horas_por_projeto(&dados.sessoes).len()
        });
        let filtro = anotacoes::Filtro {
            busca: "conteúdo".into(),
            ..Default::default()
        };
        medir("buscar anotações (por quadro)", quadro, || {
            anotacoes::filtrar(&dados.anotacoes, &filtro).len()
        });
        medir("gerar contexto de projeto", quadro, || {
            let c = contexto::montar(
                &dados,
                1,
                &contexto::Opcoes::default(),
                contexto::Modelo::ClaudeCode,
                agora,
            )
            .unwrap();
            contexto::renderizar(&c, contexto::Formato::Markdown).len()
        });

        std::fs::remove_dir_all(pasta).unwrap();
    }
}
