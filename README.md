# FranksDevHub

Central pessoal de organização e continuidade de desenvolvimento.

O FranksDevHub reúne num só lugar os projetos em que você trabalha, as
tarefas de cada um, o tempo dedicado, as anotações e o estado dos
repositórios Git locais, para que seja fácil saber **onde parou** e **qual é
o próximo passo** ao voltar a um projeto, mesmo depois de dias ou semanas.

É um aplicativo desktop para Windows, escrito em Rust, que funciona
totalmente offline e guarda os dados em arquivos JSON locais.

## Funcionalidades principais

- **Retomar projeto**: a central de retomada reúne, para o projeto
  escolhido, onde paramos, o próximo passo, as tarefas prioritárias, a
  última atividade, as sessões recentes, os últimos commits, as anotações
  fixadas e os comandos para executar o projeto. Acesso pelo menu lateral e
  pelo botão **Retomar** dos cartões do dashboard.
- **Dashboard**: projetos ativos, tarefas pendentes e concluídas, horas dos
  últimos 7 dias, atividade recente e commits por projeto.
- **Projetos**: nome, linguagem, descrição, status, prioridade, progresso,
  diretório local, repositório, última atividade e próximo passo.
- **Biblioteca de comandos**: comandos de instalação, desenvolvimento,
  compilação e testes de cada projeto, organizados por categoria, com pasta
  relativa ao diretório do projeto (o mesmo cadastro serve em computadores
  diferentes). Os comandos são apenas copiados para a área de
  transferência: o aplicativo não os executa. Comandos que parecem conter
  senhas, tokens ou chaves são recusados.
- **Tarefas e roadmap**: tarefas por projeto com prioridade, status
  (pendente, em andamento, bloqueada, concluída) e etapas, em quadro Kanban.
- **Diário de sessões**: cronômetro com pausa, registro manual e notas por
  sessão (atividades, dificuldades, decisões, onde paramos, próximos passos),
  com recuperação de sessões interrompidas e horas por dia.
- **Caderno de anotações**: anotações por projeto com categorias (ideias,
  arquitetura, bugs, comandos, documentação, instruções para IA, próximos
  passos), anotações fixadas e exportação em Markdown.
- **Exportar contexto**: gera um resumo do projeto em Markdown, TXT ou JSON,
  incluindo os comandos do projeto, pronto para retomar o trabalho ou
  compartilhar com um assistente de IA. Linhas que parecem conter
  credenciais são omitidas.
- **Git local**: branch atual, último commit, histórico, commits por
  dia/semana/mês e alterações pendentes, lidos diretamente da pasta `.git`.
- **Dados e backups**: backups manuais e automáticos, restauração,
  importação e exportação, detecção de conflitos e modo de recuperação.
- **Terminal**: um segundo executável com menu em modo texto para as
  operações básicas.

## Tecnologias

- [Rust](https://www.rust-lang.org/) (edição 2024)
- [egui / eframe](https://github.com/emilk/egui) 0.31 para a interface
- [serde](https://serde.rs/) e `serde_json` para persistência
- `chrono` para datas e `flate2` para descompactar objetos Git

O leitor de repositórios Git é implementado no próprio projeto
(`src/git_local/`): lê objetos soltos, packfiles, referências compactadas e o
índice sem executar o `git` nem acessar a rede.

## Edições Core e Completa

O mesmo código gera duas edições, escolhidas por *feature* do Cargo.

| | Core (padrão) | Completa |
|---|---|---|
| Projetos, tarefas, sessões, anotações, contexto | ✔ | ✔ |
| Central de retomada e biblioteca de comandos (cópia) | ✔ | ✔ |
| Dados, backups e recuperação | ✔ | ✔ |
| Git local (leitor próprio, somente leitura) | ✔ | ✔ |
| Abrir VS Code, terminais, Claude Code e Explorer | — | ✔ |
| Abrir o repositório no navegador | — | ✔ |
| Git por linha de comando no terminal | — | ✔ |

A edição **Core** não contém código para iniciar outros programas nem usa a
rede. Os arquivos de dados são os mesmos nas duas edições.

## Compilação

Requer o Rust estável (1.85 ou superior) com o toolchain MSVC no Windows.

```powershell
# Edição Core
cargo build --release --bin desktop

# Edição Completa
cargo build --release --bin desktop --features completa

# Versão para terminal
cargo build --release --bin franks-dev-hub

# Testes
cargo test
```

O executável gerado fica em `target\release\desktop.exe` e pode ser
renomeado e copiado para qualquer pasta (modo portátil).

## Armazenamento local e backups

Os dados ficam em `projetos.json`, e as preferências em `configuracoes.json`.
A pasta usada é escolhida nesta ordem:

1. a pasta atual, se já contém dados do FranksDevHub;
2. a pasta do executável, se já contém dados ou permite gravação;
3. `%APPDATA%\FranksDevHub`, quando a pasta do executável é protegida.

A pasta de dados pode ser trocada em **Configurações**.

- As gravações são atômicas (arquivo temporário + substituição), e um arquivo
  corrompido nunca é sobrescrito: o aplicativo abre em modo de recuperação.
- Se o arquivo for alterado por outra instância, a gravação é suspensa e o
  conflito é mostrado antes de qualquer perda.
- Os backups ficam em `backups\` dentro da pasta de dados. O backup
  automático é feito a cada 24 h por padrão, mantendo os 10 mais recentes.
- Antes de restaurar ou importar, o estado atual é salvo em um backup.
- Ao abrir um arquivo de formato anterior, uma cópia exata dele é guardada
  em `backups\antes_migracao_*.json` antes de qualquer gravação.

### Formato dos dados

| Formato | Versões | Novidade |
|---|---|---|
| 1 | 0.14 – 0.15 | marca de versão, sessões e anotações |
| 2 | 0.16 | biblioteca de comandos por projeto |

Arquivos antigos são lidos e convertidos automaticamente, sem perda. Depois
que a versão 0.16 grava os dados, versões anteriores deixam de abri-los e
entram em modo de recuperação, sem gravar nada. Para voltar a uma versão
anterior, feche o aplicativo e use a cópia `backups\antes_migracao_*.json`
como `projetos.json` (as alterações feitas depois da migração ficam de fora).

Os arquivos de dados estão no `.gitignore` e não devem ser versionados.

## Limitações conhecidas

- Testado apenas no Windows.
- Uso individual: não há sincronização entre computadores nem contas.
- Leitor Git:
  - suporta somente repositórios SHA-1; formatos SHA-256, reftable,
    *alternates* e índices *split*/*sparse* são informados como não
    suportados, sem estatísticas parciais;
  - analisa até 20 000 commits e 50 000 arquivos por repositório;
  - aplica um subconjunto das regras do `.gitignore` e aproxima o
    `core.autocrlf`, então o status pode diferir do `git status` em casos raros;
  - não faz operações remotas (push, pull, fetch).
- O executável não é assinado digitalmente.
