//! Regras do diário de desenvolvimento: cronômetro, registros, filtros e estatísticas.
//! As funções recebem o instante atual como parâmetro para facilitar os testes.

use chrono::{Local, NaiveDate, NaiveTime, TimeZone};

use crate::modelo::{Dados, NotasSessao, Sessao, SessaoAtiva};

/// Intervalo, em segundos, entre os registros automáticos da sessão ativa.
pub const INTERVALO_REGISTRO: i64 = 30;

const DIA: i64 = 24 * 60 * 60;

pub fn agora() -> i64 {
    Local::now().timestamp()
}

fn decorrido(de: i64, ate: i64) -> u64 {
    (ate - de).max(0) as u64
}

impl SessaoAtiva {
    pub fn nova(projeto_id: u32, agora: i64) -> Self {
        Self {
            projeto_id,
            inicio: agora,
            acumulado: 0,
            em_execucao_desde: Some(agora),
            ultimo_registro: agora,
            interrompida: false,
            notas: NotasSessao::default(),
        }
    }

    pub fn em_execucao(&self) -> bool {
        self.em_execucao_desde.is_some()
    }

    /// Tempo efetivo, sem contar os períodos pausados.
    pub fn duracao(&self, agora: i64) -> u64 {
        self.acumulado
            + self
                .em_execucao_desde
                .map_or(0, |desde| decorrido(desde, agora))
    }

    pub fn pausar(&mut self, agora: i64) {
        if let Some(desde) = self.em_execucao_desde.take() {
            self.acumulado += decorrido(desde, agora);
        }
        self.ultimo_registro = agora;
    }

    pub fn retomar(&mut self, agora: i64) {
        if self.em_execucao_desde.is_none() {
            self.em_execucao_desde = Some(agora);
        }
        self.ultimo_registro = agora;
        self.interrompida = false;
    }

    /// Confirma que o cronômetro continua ativo neste instante.
    pub fn registrar(&mut self, agora: i64) {
        self.ultimo_registro = self.ultimo_registro.max(agora);
    }

    pub fn precisa_registrar(&self, agora: i64) -> bool {
        self.em_execucao() && agora - self.ultimo_registro >= INTERVALO_REGISTRO
    }

    /// Chamada ao abrir o aplicativo. Se a sessão estava em execução, o
    /// aplicativo foi encerrado sem finalizá-la: o tempo é contado só até o
    /// último registro e o cronômetro fica pausado. Retorna `true` nesse caso.
    pub fn recuperar(&mut self) -> bool {
        let Some(desde) = self.em_execucao_desde.take() else {
            return false;
        };
        self.acumulado += decorrido(desde, self.ultimo_registro);
        self.interrompida = true;
        true
    }
}

fn gerar_id(dados: &mut Dados) -> Result<u32, String> {
    let maior = dados.sessoes.iter().map(|s| s.id).max().unwrap_or(0);
    let id = dados.proximo_id_sessao.max(maior.saturating_add(1)).max(1);
    let proximo = id
        .checked_add(1)
        .ok_or_else(|| "Limite de IDs de sessão atingido.".to_string())?;
    dados.proximo_id_sessao = proximo;
    Ok(id)
}

pub fn iniciar(dados: &mut Dados, projeto_id: u32, agora: i64) -> Result<(), String> {
    if dados.sessao_ativa.is_some() {
        return Err("Já existe uma sessão em andamento.".into());
    }
    if !dados.projetos.iter().any(|p| p.id == projeto_id) {
        return Err("Projeto não encontrado.".into());
    }
    dados.sessao_ativa = Some(SessaoAtiva::nova(projeto_id, agora));
    Ok(())
}

/// Encerra a sessão ativa e a adiciona ao histórico. Retorna o ID criado.
pub fn finalizar(dados: &mut Dados, agora: i64) -> Result<u32, String> {
    let Some(mut ativa) = dados.sessao_ativa.take() else {
        return Err("Nenhuma sessão em andamento.".into());
    };
    let id = match gerar_id(dados) {
        Ok(id) => id,
        Err(erro) => {
            dados.sessao_ativa = Some(ativa);
            return Err(erro);
        }
    };
    // Uma sessão recuperada termina no último registro confirmado.
    let fim = if ativa.em_execucao() {
        agora
    } else {
        ativa.ultimo_registro
    };
    ativa.pausar(fim);
    dados.sessoes.push(Sessao {
        id,
        projeto_id: ativa.projeto_id,
        inicio: ativa.inicio,
        fim: fim.max(ativa.inicio),
        duracao: ativa.acumulado,
        manual: false,
        notas: ativa.notas,
    });
    Ok(id)
}

pub fn registrar_manual(
    dados: &mut Dados,
    projeto_id: u32,
    inicio: i64,
    duracao: u64,
    notas: NotasSessao,
) -> Result<u32, String> {
    if !dados.projetos.iter().any(|p| p.id == projeto_id) {
        return Err("Projeto não encontrado.".into());
    }
    let id = gerar_id(dados)?;
    dados.sessoes.push(Sessao {
        id,
        projeto_id,
        inicio,
        fim: inicio + duracao as i64,
        duracao,
        manual: true,
        notas,
    });
    Ok(id)
}

pub fn editar(
    dados: &mut Dados,
    id: u32,
    projeto_id: u32,
    inicio: i64,
    duracao: u64,
    notas: NotasSessao,
) -> Result<(), String> {
    if !dados.projetos.iter().any(|p| p.id == projeto_id) {
        return Err("Projeto não encontrado.".into());
    }
    let sessao = dados
        .sessoes
        .iter_mut()
        .find(|s| s.id == id)
        .ok_or_else(|| "Sessão não encontrada.".to_string())?;
    sessao.projeto_id = projeto_id;
    // Mantém o intervalo original (com pausas) quando só as notas mudam.
    if sessao.inicio != inicio || sessao.duracao != duracao {
        sessao.inicio = inicio;
        sessao.fim = inicio + duracao as i64;
        sessao.duracao = duracao;
    }
    sessao.notas = notas;
    Ok(())
}

pub fn excluir(dados: &mut Dados, id: u32) -> bool {
    let antes = dados.sessoes.len();
    dados.sessoes.retain(|s| s.id != id);
    dados.sessoes.len() != antes
}

/// Remove as sessões (e a sessão ativa) de um projeto excluído.
pub fn remover_do_projeto(dados: &mut Dados, projeto_id: u32) {
    dados.sessoes.retain(|s| s.projeto_id != projeto_id);
    if dados
        .sessao_ativa
        .as_ref()
        .is_some_and(|a| a.projeto_id == projeto_id)
    {
        dados.sessao_ativa = None;
    }
}

/// Remove sessões e anotações cujo projeto não existe mais.
#[allow(dead_code)] // usada pelo terminal
pub fn remover_orfas(dados: &mut Dados) {
    let ids: Vec<u32> = dados.projetos.iter().map(|p| p.id).collect();
    dados.sessoes.retain(|s| ids.contains(&s.projeto_id));
    dados.anotacoes.retain(|a| ids.contains(&a.projeto_id));
    if dados
        .sessao_ativa
        .as_ref()
        .is_some_and(|a| !ids.contains(&a.projeto_id))
    {
        dados.sessao_ativa = None;
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Periodo {
    #[default]
    Todos,
    Ultimos7Dias,
    Ultimos30Dias,
}

impl Periodo {
    pub fn texto(&self) -> &str {
        match self {
            Self::Todos => "Todo o período",
            Self::Ultimos7Dias => "Últimos 7 dias",
            Self::Ultimos30Dias => "Últimos 30 dias",
        }
    }

    fn inclui(&self, inicio: i64, agora: i64) -> bool {
        match self {
            Self::Todos => true,
            Self::Ultimos7Dias => inicio >= agora - 7 * DIA,
            Self::Ultimos30Dias => inicio >= agora - 30 * DIA,
        }
    }
}

#[derive(Default, Clone, Debug)]
pub struct Filtro {
    pub projeto: Option<u32>,
    pub periodo: Periodo,
    pub busca: String,
}

fn contem(notas: &NotasSessao, busca: &str) -> bool {
    [
        &notas.atividades,
        &notas.dificuldades,
        &notas.decisoes,
        &notas.onde_paramos,
        &notas.proximos_passos,
    ]
    .iter()
    .any(|texto| texto.to_lowercase().contains(busca))
}

/// Sessões que atendem ao filtro, da mais recente para a mais antiga.
pub fn filtrar<'a>(sessoes: &'a [Sessao], filtro: &Filtro, agora: i64) -> Vec<&'a Sessao> {
    let busca = filtro.busca.trim().to_lowercase();
    let mut lista: Vec<&Sessao> = sessoes
        .iter()
        .filter(|s| filtro.projeto.is_none_or(|p| s.projeto_id == p))
        .filter(|s| filtro.periodo.inclui(s.inicio, agora))
        .filter(|s| busca.is_empty() || contem(&s.notas, &busca))
        .collect();
    lista.sort_by(|a, b| b.inicio.cmp(&a.inicio).then(b.id.cmp(&a.id)));
    lista
}

#[derive(Default, Debug, PartialEq)]
pub struct Estatisticas {
    pub sessoes: usize,
    pub total: u64,
    /// Desde o início do dia (horário local).
    pub hoje: u64,
    pub ultimos_7_dias: u64,
    pub ultimos_30_dias: u64,
    pub media: u64,
}

pub fn estatisticas(sessoes: &[Sessao], projeto: Option<u32>, agora: i64) -> Estatisticas {
    let mut est = Estatisticas::default();
    for s in sessoes
        .iter()
        .filter(|s| projeto.is_none_or(|p| s.projeto_id == p))
    {
        est.sessoes += 1;
        est.total += s.duracao;
        if s.inicio >= inicio_do_dia(agora) {
            est.hoje += s.duracao;
        }
        if Periodo::Ultimos7Dias.inclui(s.inicio, agora) {
            est.ultimos_7_dias += s.duracao;
        }
        if Periodo::Ultimos30Dias.inclui(s.inicio, agora) {
            est.ultimos_30_dias += s.duracao;
        }
    }
    if est.sessoes > 0 {
        est.media = est.total / est.sessoes as u64;
    }
    est
}

/// Início do dia (00:00, horário local) que contém o instante.
pub fn inicio_do_dia(timestamp: i64) -> i64 {
    local(timestamp)
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|d| Local.from_local_datetime(&d).earliest())
        .map(|d| d.timestamp())
        .unwrap_or(timestamp - timestamp.rem_euclid(DIA))
}

/// Segundos trabalhados por dia (índice 0 = hoje), pelas sessões registradas.
pub fn horas_por_dia(
    sessoes: &[Sessao],
    projeto: Option<u32>,
    agora: i64,
    dias: usize,
) -> Vec<u64> {
    let hoje = inicio_do_dia(agora);
    let mut por_dia = vec![0u64; dias];
    for s in sessoes
        .iter()
        .filter(|s| projeto.is_none_or(|p| s.projeto_id == p))
    {
        let dia = (hoje - inicio_do_dia(s.inicio)).div_euclid(DIA);
        if (0..dias as i64).contains(&dia) {
            por_dia[dia as usize] += s.duracao;
        }
    }
    por_dia
}

/// Total de segundos por projeto, do maior para o menor.
pub fn horas_por_projeto(sessoes: &[Sessao]) -> Vec<(u32, u64)> {
    let mut totais: Vec<(u32, u64)> = Vec::new();
    for s in sessoes {
        match totais.iter_mut().find(|(id, _)| *id == s.projeto_id) {
            Some((_, total)) => *total += s.duracao,
            None => totais.push((s.projeto_id, s.duracao)),
        }
    }
    totais.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    totais
}

// ----- Formatação e leitura de datas -----

pub fn formatar_cronometro(segundos: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        segundos / 3600,
        segundos / 60 % 60,
        segundos % 60
    )
}

pub fn formatar_duracao(segundos: u64) -> String {
    let horas = segundos / 3600;
    let minutos = segundos / 60 % 60;
    match (horas, minutos) {
        (0, 0) if segundos > 0 => "< 1min".into(),
        (0, m) => format!("{}min", m),
        (h, 0) => format!("{}h", h),
        (h, m) => format!("{}h {:02}min", h, m),
    }
}

/// Duração no formato usado pelo formulário: `h:mm`.
pub fn duracao_para_texto(segundos: u64) -> String {
    format!("{}:{:02}", segundos / 3600, segundos / 60 % 60)
}

fn local(timestamp: i64) -> chrono::DateTime<Local> {
    Local
        .timestamp_opt(timestamp, 0)
        .single()
        .unwrap_or_else(Local::now)
}

pub fn formatar_data(timestamp: i64) -> String {
    local(timestamp).format("%d/%m/%Y").to_string()
}

pub fn formatar_hora(timestamp: i64) -> String {
    local(timestamp).format("%H:%M").to_string()
}

/// Converte data (`dd/mm/aaaa`) e hora (`hh:mm`) locais em segundos Unix.
pub fn ler_data_hora(data: &str, hora: &str) -> Result<i64, String> {
    let data = NaiveDate::parse_from_str(data.trim(), "%d/%m/%Y")
        .map_err(|_| "Data inválida. Use dd/mm/aaaa.".to_string())?;
    let hora = NaiveTime::parse_from_str(hora.trim(), "%H:%M")
        .map_err(|_| "Horário inválido. Use hh:mm.".to_string())?;
    Local
        .from_local_datetime(&data.and_time(hora))
        .earliest()
        .map(|d| d.timestamp())
        .ok_or_else(|| "Horário inexistente no fuso local.".to_string())
}

/// Lê uma duração em `h:mm` ou em minutos (`90`).
pub fn ler_duracao(texto: &str) -> Result<u64, String> {
    let texto = texto.trim();
    let invalida = || "Duração inválida. Use h:mm ou minutos.".to_string();
    let minutos = match texto.split_once(':') {
        Some((h, m)) => {
            let h: u64 = h.trim().parse().map_err(|_| invalida())?;
            let m: u64 = m.trim().parse().map_err(|_| invalida())?;
            if m >= 60 {
                return Err(invalida());
            }
            h * 60 + m
        }
        None => texto.parse().map_err(|_| invalida())?,
    };
    if minutos == 0 {
        return Err("A duração deve ser maior que zero.".into());
    }
    if minutos > 24 * 60 {
        return Err("A duração não pode passar de 24 horas.".into());
    }
    Ok(minutos * 60)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::Projeto;

    fn dados_com_projetos() -> Dados {
        let mut dados = Dados::default();
        for (id, nome) in [(1, "Hub"), (2, "Jogo")] {
            dados.projetos.push(Projeto {
                id,
                nome: nome.into(),
                ..Default::default()
            });
        }
        dados
    }

    fn sessao(id: u32, projeto_id: u32, inicio: i64, duracao: u64) -> Sessao {
        Sessao {
            id,
            projeto_id,
            inicio,
            fim: inicio + duracao as i64,
            duracao,
            ..Default::default()
        }
    }

    #[test]
    fn duracao_nao_inclui_pausas() {
        let mut ativa = SessaoAtiva::nova(1, 1_000);
        assert_eq!(ativa.duracao(1_600), 600);
        ativa.pausar(1_600);
        assert_eq!(ativa.duracao(5_000), 600);
        ativa.retomar(5_000);
        assert_eq!(ativa.duracao(5_300), 900);
        ativa.pausar(5_300);
        ativa.pausar(9_000);
        assert_eq!(ativa.duracao(9_999), 900);
    }

    #[test]
    fn relogio_retroativo_nao_gera_tempo_negativo() {
        let ativa = SessaoAtiva::nova(1, 1_000);
        assert_eq!(ativa.duracao(500), 0);
    }

    #[test]
    fn retomar_sessao_em_execucao_nao_reinicia_trecho() {
        let mut ativa = SessaoAtiva::nova(1, 1_000);
        ativa.retomar(1_500);
        assert_eq!(ativa.duracao(2_000), 1_000);
    }

    #[test]
    fn recuperacao_conta_ate_o_ultimo_registro() {
        let mut ativa = SessaoAtiva::nova(1, 1_000);
        ativa.registrar(1_030);
        ativa.registrar(1_060);
        assert!(ativa.recuperar());
        assert!(!ativa.em_execucao());
        assert!(ativa.interrompida);
        assert_eq!(ativa.duracao(99_999), 60);
        assert!(!ativa.recuperar());
    }

    #[test]
    fn registro_periodico() {
        let ativa = SessaoAtiva::nova(1, 1_000);
        assert!(!ativa.precisa_registrar(1_029));
        assert!(ativa.precisa_registrar(1_030));
    }

    #[test]
    fn iniciar_e_finalizar() {
        let mut dados = dados_com_projetos();
        assert!(iniciar(&mut dados, 9, 0).is_err());
        iniciar(&mut dados, 1, 1_000).unwrap();
        assert!(iniciar(&mut dados, 2, 1_100).is_err());

        let ativa = dados.sessao_ativa.as_mut().unwrap();
        ativa.notas.onde_paramos = "Cronômetro".into();
        ativa.pausar(1_300);
        ativa.retomar(2_000);

        let id = finalizar(&mut dados, 2_100).unwrap();
        assert!(dados.sessao_ativa.is_none());
        let s = dados.sessoes.iter().find(|s| s.id == id).unwrap();
        assert_eq!(s.duracao, 400);
        assert_eq!((s.inicio, s.fim), (1_000, 2_100));
        assert!(!s.manual);
        assert_eq!(s.notas.onde_paramos, "Cronômetro");
        assert!(finalizar(&mut dados, 3_000).is_err());
    }

    #[test]
    fn finalizar_sessao_recuperada_usa_ultimo_registro() {
        let mut dados = dados_com_projetos();
        iniciar(&mut dados, 1, 1_000).unwrap();
        dados.sessao_ativa.as_mut().unwrap().registrar(1_090);
        dados.sessao_ativa.as_mut().unwrap().recuperar();
        let id = finalizar(&mut dados, 50_000).unwrap();
        let s = dados.sessoes.iter().find(|s| s.id == id).unwrap();
        assert_eq!(s.duracao, 90);
        assert_eq!(s.fim, 1_090);
    }

    #[test]
    fn ids_unicos_mesmo_com_contador_desatualizado() {
        let mut dados = dados_com_projetos();
        dados.sessoes.push(sessao(7, 1, 0, 60));
        dados.proximo_id_sessao = 3;
        let id = registrar_manual(&mut dados, 1, 100, 60, NotasSessao::default()).unwrap();
        assert_eq!(id, 8);
        assert_eq!(dados.proximo_id_sessao, 9);
    }

    #[test]
    fn registro_manual_editar_e_excluir() {
        let mut dados = dados_com_projetos();
        assert!(registrar_manual(&mut dados, 5, 0, 60, NotasSessao::default()).is_err());
        let id = registrar_manual(&mut dados, 1, 10_000, 3_600, NotasSessao::default()).unwrap();
        assert!(dados.sessoes[0].manual);
        assert_eq!(dados.sessoes[0].fim, 13_600);

        let notas = NotasSessao {
            decisoes: "Usar chrono".into(),
            ..Default::default()
        };
        editar(&mut dados, id, 2, 20_000, 1_800, notas).unwrap();
        let s = &dados.sessoes[0];
        assert_eq!(
            (s.projeto_id, s.inicio, s.fim, s.duracao),
            (2, 20_000, 21_800, 1_800)
        );
        assert_eq!(s.notas.decisoes, "Usar chrono");
        assert!(editar(&mut dados, 99, 1, 0, 60, NotasSessao::default()).is_err());

        assert!(excluir(&mut dados, id));
        assert!(!excluir(&mut dados, id));
        assert!(dados.sessoes.is_empty());
    }

    #[test]
    fn editar_somente_notas_preserva_intervalo() {
        let mut dados = dados_com_projetos();
        dados.sessoes.push(Sessao {
            id: 1,
            projeto_id: 1,
            inicio: 1_000,
            fim: 5_000,
            duracao: 600,
            ..Default::default()
        });
        editar(&mut dados, 1, 1, 1_000, 600, NotasSessao::default()).unwrap();
        assert_eq!(dados.sessoes[0].fim, 5_000);
    }

    #[test]
    fn remover_sessoes_de_projeto_excluido() {
        let mut dados = dados_com_projetos();
        dados.sessoes = vec![sessao(1, 1, 0, 60), sessao(2, 2, 0, 60)];
        iniciar(&mut dados, 1, 100).unwrap();
        remover_do_projeto(&mut dados, 1);
        assert_eq!(dados.sessoes.len(), 1);
        assert_eq!(dados.sessoes[0].projeto_id, 2);
        assert!(dados.sessao_ativa.is_none());
    }

    #[test]
    fn remover_sessoes_orfas() {
        let mut dados = dados_com_projetos();
        dados.sessoes = vec![sessao(1, 1, 0, 60), sessao(2, 9, 0, 60)];
        dados.sessao_ativa = Some(SessaoAtiva::nova(9, 0));
        dados.anotacoes = vec![
            crate::modelo::Anotacao {
                id: 1,
                projeto_id: 1,
                ..Default::default()
            },
            crate::modelo::Anotacao {
                id: 2,
                projeto_id: 9,
                ..Default::default()
            },
        ];
        remover_orfas(&mut dados);
        assert_eq!(dados.anotacoes.len(), 1);
        assert_eq!(dados.sessoes.len(), 1);
        assert!(dados.sessao_ativa.is_none());
    }

    #[test]
    fn filtros_por_projeto_periodo_e_busca() {
        let agora = 100 * DIA;
        let mut sessoes = vec![
            sessao(1, 1, agora - 40 * DIA, 60),
            sessao(2, 2, agora - 10 * DIA, 60),
            sessao(3, 1, agora - DIA, 60),
        ];
        sessoes[1].notas.dificuldades = "Bug no Salvamento".into();

        let todos = filtrar(&sessoes, &Filtro::default(), agora);
        assert_eq!(todos.iter().map(|s| s.id).collect::<Vec<_>>(), [3, 2, 1]);

        let f = Filtro {
            projeto: Some(1),
            ..Default::default()
        };
        assert_eq!(filtrar(&sessoes, &f, agora).len(), 2);

        let f = Filtro {
            periodo: Periodo::Ultimos30Dias,
            ..Default::default()
        };
        assert_eq!(filtrar(&sessoes, &f, agora).len(), 2);

        let f = Filtro {
            periodo: Periodo::Ultimos7Dias,
            ..Default::default()
        };
        assert_eq!(filtrar(&sessoes, &f, agora)[0].id, 3);

        let f = Filtro {
            busca: " salvamento ".into(),
            ..Default::default()
        };
        assert_eq!(filtrar(&sessoes, &f, agora)[0].id, 2);
    }

    #[test]
    fn estatisticas_de_horas() {
        let agora = 100 * DIA;
        let sessoes = vec![
            sessao(1, 1, agora - 40 * DIA, 3_600),
            sessao(2, 2, agora - 10 * DIA, 1_800),
            sessao(3, 1, agora - DIA, 1_200),
        ];
        let geral = estatisticas(&sessoes, None, agora);
        assert_eq!(
            geral,
            Estatisticas {
                sessoes: 3,
                total: 6_600,
                hoje: 0,
                ultimos_7_dias: 1_200,
                ultimos_30_dias: 3_000,
                media: 2_200,
            }
        );
        assert_eq!(estatisticas(&sessoes, Some(1), agora).total, 4_800);
        assert_eq!(estatisticas(&[], None, agora), Estatisticas::default());
        assert_eq!(horas_por_projeto(&sessoes), [(1, 4_800), (2, 1_800)]);
    }

    #[test]
    fn horas_de_hoje_e_por_dia() {
        let agora = Local::now().timestamp();
        let hoje = inicio_do_dia(agora);
        let sessoes = vec![
            sessao(1, 1, hoje + 60, 1_800),
            sessao(2, 2, hoje - DIA + 3_600, 600),
            sessao(3, 1, hoje - 3 * DIA + 3_600, 900),
            sessao(4, 1, hoje - 40 * DIA, 999),
        ];
        assert_eq!(estatisticas(&sessoes, None, agora).hoje, 1_800);
        let dias = horas_por_dia(&sessoes, None, agora, 14);
        assert_eq!(dias.len(), 14);
        assert_eq!((dias[0], dias[1], dias[2], dias[3]), (1_800, 600, 0, 900));
        assert_eq!(dias.iter().sum::<u64>(), 3_300, "fora da janela não conta");
        assert_eq!(horas_por_dia(&sessoes, Some(2), agora, 14)[1], 600);
    }

    #[test]
    fn formatacao() {
        assert_eq!(formatar_cronometro(3_725), "01:02:05");
        assert_eq!(formatar_duracao(0), "0min");
        assert_eq!(formatar_duracao(30), "< 1min");
        assert_eq!(formatar_duracao(300), "5min");
        assert_eq!(formatar_duracao(7_200), "2h");
        assert_eq!(formatar_duracao(7_500), "2h 05min");
        assert_eq!(duracao_para_texto(5_400), "1:30");
    }

    #[test]
    fn leitura_de_datas_e_duracoes() {
        let ts = ler_data_hora("08/12/2026", "14:30").unwrap();
        assert_eq!(formatar_data(ts), "08/12/2026");
        assert_eq!(formatar_hora(ts), "14:30");
        assert!(ler_data_hora("31/02/2026", "10:00").is_err());
        assert!(ler_data_hora("08/12/2026", "25:00").is_err());

        assert_eq!(ler_duracao("1:30"), Ok(5_400));
        assert_eq!(ler_duracao(" 45 "), Ok(2_700));
        assert!(ler_duracao("0").is_err());
        assert!(ler_duracao("1:75").is_err());
        assert!(ler_duracao("25:00").is_err());
        assert!(ler_duracao("abc").is_err());
    }
}
