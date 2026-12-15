# FranksDevHub Core — arquitetura e avaliação técnica

Documento de decisão da edição **Core** (v0.15.0), preparada enquanto a
detecção do Kaspersky na build completa está em investigação
(ver `auditoria-seguranca-2026-12-11.md`).

## 1. Separação das edições

Proposta: **Cargo features**, no mesmo repositório e sem reescrever o histórico.

| Edição   | Comando de compilação                                        | Inclui |
|----------|--------------------------------------------------------------|--------|
| Core     | `cargo build --release --bin desktop` (padrão)               | tudo, exceto integrações externas |
| Completa | `cargo build --release --bin desktop --features completa`    | Core + integrações externas |

- A feature `completa` liga os módulos `ferramentas` (VS Code, CMD,
  PowerShell, Claude Code, Explorer), `sistema` (navegador) e o antigo `git`
  por linha de comando, além da barra de atalhos e da seção de ferramentas nas
  Configurações.
- Na Core, esses módulos **não são compilados** (`#[cfg(feature = "completa")]`).
  O executável Core não contém código para abrir programas externos.
- Os dados (`projetos.json`, `configuracoes.json`, backups) são os mesmos nas
  duas edições. Campos usados só pela Completa (caminhos de ferramentas)
  continuam sendo lidos e gravados pela Core, sem perda.
- A edição aparece no menu lateral ("FranksDevHub Core v0.15.0").

## 2. Leitura local de repositórios Git

### Requisito
Branch, último commit (hash, mensagem, autor, data), histórico, commits por
dia/semana/mês, arquivos modificados, alterações pendentes e última
atividade — **sem executar processos externos** e sem nenhuma operação remota.

### Opção A — biblioteca `gix` 0.91 (gitoxide)
Configuração mínima avaliada: `default-features = false,
features = ["revision", "excludes", "sha1"]`.

**Vantagens:** biblioteca madura e mantida, escrita em Rust e com suporte
completo aos formatos do Git (packs, deltas, versões do índice).

**Problemas encontrados na análise do código-fonte (sem compilar):**
- **+75 pacotes novos** no `Cargo.lock`, 97 compilados no Windows.
- `gix-protocol`, `gix-transport` e `gix-command` são dependências
  **obrigatórias**, mesmo sem nenhuma feature de rede.
- `gix-path` contém código que **executa `git`, `cygpath` e um shell** e
  **lê o Registro do Windows** (`winreg`) para localizar a instalação do Git.
  Dá para desativar em tempo de execução (`gix::open::Options::isolated()`),
  mas o código vai para dentro do executável.
- A feature `status` (arquivos modificados) liga `attributes`, que liga
  `command`: o Git pode executar filtros externos (por exemplo, `git-lfs`, que
  está configurado no seu Git global).
- Exige Rust 1.95 ou superior (atendido).

### Opção B — leitor próprio somente leitura (recomendada)
Um módulo `git_local.rs` que lê diretamente os arquivos da pasta `.git`:
- `HEAD`, referências soltas e `packed-refs`;
- objetos soltos (descompressão zlib) e arquivos de pack (`.idx` v2, deltas
  `OFS`/`REF`), para ler commits e histórico;
- `.git/index` (versões 2, 3 e 4) comparado com os arquivos da pasta: tamanho e
  data primeiro e, quando diferem, o hash SHA-1 do conteúdo;
- arquivos novos não ignorados, com suporte aos padrões comuns do `.gitignore`.

**Dependências:** apenas `flate2` 1.1, **que já é compilado hoje**
(dependência do `eframe`), com o backend `miniz_oxide`, em Rust puro.
**Nenhum pacote novo.** O SHA-1 é implementado no próprio módulo e validado
contra os hashes gerados pelo Git nos testes.

**Vantagens:** zero pacotes novos; nenhum código de processo, rede ou Registro;
cerca de 800 linhas auditáveis, com testes contra repositórios reais criados
pelo Git (o `git` roda apenas dentro dos testes, para montar os repositórios
de exemplo, nunca no aplicativo).

**Limitações (documentadas e exibidas como aviso quando detectadas):**
- repositórios no formato SHA-256 e referências `reftable` não são lidos;
- índices divididos ou esparsos (*split/sparse index*) não são suportados;
- `.gitignore` com suporte aos padrões comuns, sem toda a semântica do Git;
- filtros de conteúdo (Git LFS) não são aplicados: arquivos LFS alterados
  aparecem como modificados;
- conversão de fim de linha (`core.autocrlf`) tratada de forma aproximada.

**Riscos:** a manutenção fica conosco. Formatos novos do Git exigiriam
atualizar o leitor.

## 3. Indicadores de produtividade

- Horas por projeto e por dia/semana/mês: **somente a partir das sessões
  registradas**. Horas nunca são estimadas pela quantidade de commits.
- Commits por projeto e período: contados no histórico local de cada
  repositório (até um limite de commits lidos por consulta).
- Tarefas pendentes e concluídas por projeto e atividade recente: a partir dos
  dados do aplicativo.

## 4. Segurança da edição Core

- Não executa nenhum programa externo, não usa a rede e não lê o Registro.
- Continua contendo a lista de padrões de credenciais usada para **omitir**
  segredos do contexto exportado para IA (`seguranca.rs`). É uma proteção do
  usuário e é mantida.
- A Core passará por avaliação de segurança antes do uso, e só será compilada
  e executada com autorização expressa.
