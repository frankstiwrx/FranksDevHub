//! Testes do leitor contra repositórios reais criados pelo `git` em pastas
//! temporárias (dados fictícios). O `git` é usado somente aqui, para montar
//! os exemplos; o leitor em si nunca executa programas.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use super::*;

fn git_disponivel() -> bool {
    Command::new("git").arg("--version").output().is_ok()
}

struct RepoTeste {
    pasta: PathBuf,
}

impl RepoTeste {
    fn novo(nome: &str) -> Self {
        let pasta = std::env::temp_dir().join(format!(
            "franksdevhub_gitlocal_{}_{}",
            nome,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        Self { pasta }
    }

    fn git_em(pasta: &Path, args: &[&str], data: Option<i64>) -> String {
        let mut c = Command::new("git");
        c.arg("-C").arg(pasta).args([
            "-c",
            "user.name=Pessoa Teste",
            "-c",
            "user.email=teste@exemplo.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "init.defaultBranch=principal",
            "-c",
            "gc.auto=0",
        ]);
        c.args(args);
        if let Some(d) = data {
            let valor = format!("{} +0000", d);
            c.env("GIT_AUTHOR_DATE", &valor)
                .env("GIT_COMMITTER_DATE", &valor);
        }
        let saida = c.output().unwrap();
        assert!(
            saida.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&saida.stderr)
        );
        String::from_utf8_lossy(&saida.stdout).trim().to_owned()
    }

    fn git(&self, args: &[&str]) -> String {
        Self::git_em(&self.pasta, args, None)
    }

    fn escrever(&self, nome: &str, conteudo: &str) {
        let caminho = self.pasta.join(nome);
        if let Some(p) = caminho.parent() {
            std::fs::create_dir_all(p).unwrap();
        }
        std::fs::write(caminho, conteudo).unwrap();
    }

    fn commit(&self, mensagem: &str, data: Option<i64>) {
        Self::git_em(&self.pasta, &["add", "-A"], None);
        Self::git_em(&self.pasta, &["commit", "-q", "-m", mensagem], data);
    }

    fn consultar(&self) -> Result<InfoLocal, ErroGit> {
        consultar(&self.pasta.display().to_string(), agora())
    }
}

impl Drop for RepoTeste {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.pasta);
    }
}

fn agora() -> i64 {
    chrono::Local::now().timestamp()
}

#[test]
fn pasta_sem_repositorio() {
    let r = RepoTeste::novo("sem_repo");
    assert!(matches!(r.consultar(), Err(ErroGit::NaoEncontrado(_))));
    assert!(matches!(
        consultar("Z:/nao/existe/franksdevhub", 0),
        Err(ErroGit::NaoEncontrado(_))
    ));
    assert!(matches!(consultar("  ", 0), Err(ErroGit::NaoEncontrado(_))));
}

#[test]
fn objetos_soltos_e_historico() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("soltos");
    r.git(&["init", "-q"]);
    for i in 1..=3 {
        r.escrever("a.txt", &format!("versão {}\n", i));
        r.commit(&format!("commit número {}", i), None);
    }
    let info = r.consultar().unwrap();
    assert_eq!(info.cabeca, Cabeca::Ramo("principal".into()));
    let ultimo = info.ultimo_commit().unwrap();
    assert_eq!(ultimo.oid.hex(), r.git(&["rev-parse", "HEAD"]));
    assert_eq!(ultimo.mensagem, "commit número 3");
    assert_eq!(ultimo.autor, "Pessoa Teste");
    assert_eq!(ultimo.email, "teste@exemplo.invalid");
    assert_eq!(info.historico.total, Some(3));
    assert!(info.historico.contagens_completas);
    assert!(info.alteracoes.as_ref().unwrap().limpo());
    assert!(info.operacao.is_none());
    assert!(info.remoto.is_none());

    r.git(&[
        "remote",
        "add",
        "origin",
        "https://usuario:segredo@exemplo.invalid/eu/projeto.git",
    ]);
    let info = r.consultar().unwrap();
    assert_eq!(
        info.remoto.as_deref(),
        Some("https://exemplo.invalid/eu/projeto.git"),
        "credenciais removidas"
    );
}

#[test]
fn packfiles_com_deltas_e_refs_compactadas() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("packs");
    r.git(&["init", "-q"]);
    let mut linhas: Vec<String> = (0..200)
        .map(|i| format!("linha {} do arquivo", i))
        .collect();
    for i in 0..30 {
        linhas[i * 5] = format!("alterada no commit {}", i);
        r.escrever("grande.txt", &(linhas.join("\n") + "\n"));
        r.escrever(
            &format!("pasta/arquivo{}.txt", i % 4),
            &format!("conteúdo {}\n", i),
        );
        r.commit(&format!("commit {}", i), None);
    }
    r.git(&["branch", "outra"]);
    r.git(&["repack", "-adq", "--depth=50", "--window=50"]);
    r.git(&["prune-packed"]);
    r.git(&["pack-refs", "--all"]);
    assert!(
        !r.pasta.join(".git/refs/heads/principal").exists(),
        "ref compactada"
    );
    let soltos = r.git(&["count-objects"]);
    assert!(soltos.starts_with("0 objects"), "{}", soltos);
    let deltas = r.git(&["verify-pack", "-v", &{
        let pack = std::fs::read_dir(r.pasta.join(".git/objects/pack"))
            .unwrap()
            .filter_map(|e| e.ok())
            .find(|e| e.path().extension().is_some_and(|x| x == "idx"))
            .unwrap();
        pack.path().display().to_string()
    }]);
    assert!(deltas.contains("chain length"), "o pack deve conter deltas");

    let info = r.consultar().unwrap();
    assert_eq!(info.historico.total, Some(30));
    let esperado: Vec<String> = r
        .git(&["rev-list", "HEAD"])
        .lines()
        .map(str::to_owned)
        .collect();
    let lidos: Vec<String> = info
        .historico
        .recentes
        .iter()
        .map(|c| c.oid.hex())
        .collect();
    assert_eq!(lidos, esperado);
    assert!(
        info.alteracoes.as_ref().unwrap().limpo(),
        "{:?}",
        info.alteracoes
    );

    // Blob reconstruído a partir de deltas é idêntico ao arquivo.
    let mut repo = Repositorio::abrir(&r.pasta).unwrap();
    let oid = Oid::de_hex(&r.git(&["rev-parse", "HEAD~7:grande.txt"])).unwrap();
    let (tipo, conteudo) = repo.objetos.ler(&oid).unwrap().unwrap();
    assert_eq!(tipo, objetos::Tipo::Blob);
    assert_eq!(
        String::from_utf8(conteudo).unwrap(),
        r.git(&["show", "HEAD~7:grande.txt"]) + "\n"
    );

    // Branch resolvida pelo packed-refs.
    r.git(&["checkout", "-q", "outra"]);
    let info = r.consultar().unwrap();
    assert_eq!(info.cabeca, Cabeca::Ramo("outra".into()));
}

#[test]
fn head_destacado_e_merge() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("destacado");
    r.git(&["init", "-q"]);
    r.escrever("a.txt", "1\n");
    r.commit("base", None);
    r.git(&["checkout", "-q", "-b", "recurso"]);
    r.escrever("b.txt", "recurso\n");
    r.commit("recurso", None);
    r.git(&["checkout", "-q", "principal"]);
    r.escrever("c.txt", "principal\n");
    r.commit("principal", None);
    RepoTeste::git_em(
        &r.pasta,
        &["merge", "-q", "--no-ff", "-m", "merge", "recurso"],
        None,
    );

    let info = r.consultar().unwrap();
    let total: usize = r.git(&["rev-list", "--count", "HEAD"]).parse().unwrap();
    assert_eq!(info.historico.total, Some(total));
    assert_eq!(info.ultimo_commit().unwrap().pais.len(), 2);

    r.git(&["checkout", "-q", "--detach", "HEAD~1"]);
    let info = r.consultar().unwrap();
    let alvo = Oid::de_hex(&r.git(&["rev-parse", "HEAD"])).unwrap();
    assert_eq!(info.cabeca, Cabeca::Destacado(alvo));
    assert!(info.cabeca.texto().starts_with("HEAD destacado em"));
}

#[test]
fn branch_sem_commits() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("vazio");
    r.git(&["init", "-q"]);
    r.escrever("novo.txt", "x");
    let info = r.consultar().unwrap();
    assert_eq!(info.cabeca, Cabeca::SemCommits("principal".into()));
    assert_eq!(info.historico.total, Some(0));
    assert!(info.ultimo_commit().is_none());
    assert_eq!(info.alteracoes.unwrap().novos, ["novo.txt"]);
}

#[test]
fn alteracoes_pendentes() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("status");
    r.git(&["init", "-q"]);
    r.escrever(".gitignore", "/target\n*.log\n");
    r.escrever("manter.txt", "a\n");
    r.escrever("modificar.txt", "a\n");
    r.escrever("apagar.txt", "a\n");
    r.escrever("preparar.txt", "a\n");
    r.escrever("src/main.rs", "fn main() {}\n");
    r.commit("inicial", None);

    r.escrever("modificar.txt", "b\n");
    std::fs::remove_file(r.pasta.join("apagar.txt")).unwrap();
    r.escrever("preparar.txt", "preparado\n");
    r.git(&["add", "preparar.txt"]);
    r.escrever("adicionado.txt", "novo e preparado\n");
    r.git(&["add", "adicionado.txt"]);
    r.escrever("src/novo.rs", "// novo\n");
    r.escrever("target/debug/app.exe", "binário");
    r.escrever("erro.log", "log");

    let a = r.consultar().unwrap().alteracoes.unwrap();
    fn nomes(v: &[Alteracao]) -> Vec<(&str, TipoAlteracao)> {
        v.iter().map(|x| (x.caminho.as_str(), x.tipo)).collect()
    }
    assert_eq!(
        nomes(&a.preparadas),
        [
            ("adicionado.txt", TipoAlteracao::Adicionado),
            ("preparar.txt", TipoAlteracao::Modificado)
        ]
    );
    assert_eq!(
        nomes(&a.nao_preparadas),
        [
            ("apagar.txt", TipoAlteracao::Removido),
            ("modificar.txt", TipoAlteracao::Modificado)
        ]
    );
    assert_eq!(a.novos, ["src/novo.rs"], "ignorados não aparecem");
    assert!(a.conflitos.is_empty());
    assert!(a.ultima_modificacao.is_some());
}

#[test]
fn indice_versao_4_e_formatos_nao_suportados() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("formatos");
    r.git(&["init", "-q"]);
    r.escrever("pasta/um.txt", "1\n");
    r.escrever("pasta/dois.txt", "2\n");
    r.commit("inicial", None);

    r.git(&["update-index", "--index-version", "4"]);
    let info = r.consultar().unwrap();
    assert!(
        info.alteracoes.unwrap().limpo(),
        "índice v4 lido corretamente"
    );

    r.git(&["update-index", "--split-index"]);
    let info = r.consultar().unwrap();
    assert!(
        matches!(info.alteracoes, Err(ErroGit::NaoSuportado(_))),
        "índice dividido gera aviso, não números errados"
    );
    assert_eq!(
        info.historico.total,
        Some(1),
        "o histórico continua disponível"
    );

    let sha256 = RepoTeste::novo("sha256");
    RepoTeste::git_em(
        &sha256.pasta,
        &["init", "-q", "--object-format=sha256"],
        None,
    );
    assert!(matches!(sha256.consultar(), Err(ErroGit::NaoSuportado(_))));

    let reftable = RepoTeste::novo("reftable");
    let criado = Command::new("git")
        .arg("-C")
        .arg(&reftable.pasta)
        .args(["init", "-q", "--ref-format=reftable"])
        .output()
        .map(|s| s.status.success())
        .unwrap_or(false);
    if criado {
        assert!(matches!(
            reftable.consultar(),
            Err(ErroGit::NaoSuportado(_))
        ));
    }
}

#[test]
fn clone_raso_e_objeto_ausente() {
    if !git_disponivel() {
        return;
    }
    let origem = RepoTeste::novo("origem_raso");
    origem.git(&["init", "-q"]);
    for i in 0..5 {
        origem.escrever("a.txt", &format!("{}\n", i));
        origem.commit(&format!("c{}", i), None);
    }
    let raso = RepoTeste::novo("raso");
    std::fs::remove_dir_all(&raso.pasta).unwrap();
    let url = format!(
        "file:///{}",
        origem.pasta.display().to_string().replace('\\', "/")
    );
    let saida = Command::new("git")
        .args(["clone", "-q", "--depth", "2", &url])
        .arg(&raso.pasta)
        .output()
        .unwrap();
    assert!(
        saida.status.success(),
        "{}",
        String::from_utf8_lossy(&saida.stderr)
    );
    let info = raso.consultar().unwrap();
    assert!(info.historico.raso);
    assert_eq!(info.historico.total, Some(2));

    // Objeto apagado: erro claro, nunca estatística parcial.
    let quebrado = RepoTeste::novo("quebrado");
    quebrado.git(&["init", "-q"]);
    quebrado.escrever("a.txt", "1\n");
    quebrado.commit("um", None);
    quebrado.escrever("a.txt", "2\n");
    quebrado.commit("dois", None);
    let pai = quebrado.git(&["rev-parse", "HEAD~1"]);
    std::fs::remove_file(
        quebrado
            .pasta
            .join(".git/objects")
            .join(&pai[..2])
            .join(&pai[2..]),
    )
    .unwrap();
    assert!(matches!(quebrado.consultar(), Err(ErroGit::Corrompido(_))));
}

#[test]
fn contagens_por_periodo() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("periodos");
    r.git(&["init", "-q"]);
    let base = agora() - 60;
    // 40, 10 e 3 dias atrás, e agora.
    for (i, dias) in [40i64, 10, 3, 0].iter().enumerate() {
        r.escrever("a.txt", &format!("{}\n", i));
        r.commit(&format!("c{}", i), Some(base - dias * 86_400));
    }
    let h = r.consultar().unwrap().historico;
    assert_eq!(h.total, Some(4));
    assert_eq!(h.hoje, 1);
    assert_eq!(h.semana, 2);
    assert_eq!(h.mes, 3);
    assert_eq!(h.por_dia.len(), DIAS_GRAFICO);
    assert!(h.contagens_completas);
}

/// Desempenho: repositório com milhares de commits e arquivos.
#[test]
fn desempenho_em_repositorio_grande() {
    if !git_disponivel() {
        return;
    }
    let r = RepoTeste::novo("grande");
    r.git(&["init", "-q"]);
    // fast-import cria 3.000 commits em poucos segundos.
    let mut fluxo = String::new();
    let inicio = agora() - 3_000 * 3_600;
    for i in 0..3_000 {
        let conteudo = format!("arquivo {} versão {}\n", i % 50, i);
        fluxo.push_str(&format!(
            "commit refs/heads/principal\nmark :{m}\ncommitter Pessoa Teste <teste@exemplo.invalid> {t} +0000\ndata {l}\ncommit {i}\n{de}M 100644 inline arquivos/a{f}.txt\ndata {c}\n{conteudo}\n",
            m = i + 1,
            t = inicio + i * 3_600,
            l = format!("commit {}", i).len(),
            i = i,
            de = if i > 0 { format!("from :{}\n", i) } else { String::new() },
            f = i % 50,
            c = conteudo.len(),
            conteudo = conteudo
        ));
    }
    let mut cmd = Command::new("git")
        .arg("-C")
        .arg(&r.pasta)
        .args(["fast-import", "--quiet"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    cmd.stdin
        .take()
        .unwrap()
        .write_all(fluxo.as_bytes())
        .unwrap();
    assert!(cmd.wait().unwrap().success());
    r.git(&["checkout", "-q", "principal"]);
    for i in 0..2_000 {
        r.escrever(&format!("extra/d{}/f{}.txt", i % 40, i), "x\n");
    }

    let t = Instant::now();
    let info = r.consultar().unwrap();
    let tempo = t.elapsed();
    println!(
        "consulta de 3.000 commits e 2.000 arquivos novos: {:.0} ms",
        tempo.as_secs_f64() * 1000.0
    );
    assert_eq!(info.historico.total, Some(3_000));
    assert_eq!(info.alteracoes.unwrap().novos.len(), 2_000);
    assert!(tempo.as_secs() < 20, "consulta lenta demais: {:?}", tempo);
}
