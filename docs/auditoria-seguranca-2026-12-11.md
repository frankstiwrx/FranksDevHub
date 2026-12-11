# Auditoria de segurança — detecção do Kaspersky (11/12/2026)

## Ocorrência

- **Detecção:** `VHO:Trojan-PSW.Win64.Convagent.gen` (Kaspersky Premium).
- **Arquivos bloqueados:** `target/release/desktop.exe` e a cópia `FranksDevHub.exe`
  gerados às 02:56 (6.133.760 bytes). O antivírus bloqueia inclusive a leitura,
  por isso o SHA-256 não pôde ser calculado.
- **Build anterior, das 02:45** (6.119.936 bytes, SHA-256
  `8a089c840baf3827c85d6bba33a65623abeed4b677a1614651a4a6cdd8ee1f8b`): foi
  executada sem bloqueio, embora já tivesse os mesmos comportamentos descritos
  abaixo.
- **Ação imediata:** todas as tentativas de execução foram interrompidas. O
  antivírus não foi desativado e nenhuma exceção foi criada.

O prefixo `VHO:` indica um veredito heurístico de comportamento, sem
assinatura de uma ameaça conhecida. `Convagent.gen` é uma família genérica.

## Escopo verificado (somente análise estática, sem executar binários)

### 1. Histórico e repositório
- Os 61 commits são do mesmo autor (Frank William); nenhum foi feito por terceiros.
- Não há hooks ativos em `.git/hooks`. A configuração do Git é a padrão do
  Git for Windows (LFS e gerenciador de credenciais).
- Os arquivos versionados são somente código-fonte, `Cargo.toml`, `Cargo.lock`
  e `.gitignore`.

### 2. Código-fonte
- **Sem rede:** nenhum uso de `std::net`, sockets ou bibliotecas HTTP.
- **Sem `unsafe`, FFI, `#[link]` ou binários embutidos** (`include_bytes`).
- **Sem leitura de credenciais, navegadores, Registro ou DPAPI.**
- Processos executados, todos com argumentos fixos:
  - `git` (somente leitura) — `src/git.rs`
  - `rundll32 url.dll,FileProtocolHandler <url>` para abrir endereços — `src/sistema.rs`
  - `cmd /C start "" <programa>` para abrir terminais — `src/ferramentas.rs`
  - `explorer.exe <pasta>` e `Code.exe <pasta>`
- Arquivos acessados: os dados do aplicativo (`projetos.json`,
  `configuracoes.json`, `backups/`, `exportacoes/`) e verificações de
  existência de executáveis.

### 3. Dependências
- Há 4 dependências diretas: `eframe`, `serde`, `serde_json` e `chrono`.
- Os 399 pacotes do `Cargo.lock` vêm do registro oficial crates.io e têm checksum.
- Desde o início das entregas, só entraram três pacotes: `chrono`,
  `iana-time-zone` e `iana-time-zone-haiku`. Este último só é compilado no
  sistema Haiku. Nenhum outro pacote foi alterado.
- Os 188 arquivos `.crate` baixados para Windows foram conferidos por SHA-256
  contra o `Cargo.lock`: todos iguais, nenhum divergente.
- `chrono` não tem script de compilação (`build.rs`).

### 4. Cadeia de compilação
- Toolchain oficial `stable-x86_64-pc-windows-msvc` (rustc 1.100.1), instalada pelo rustup.
- Não há `~/.cargo/config.toml`, `.cargo/` no projeto nem `rust-toolchain`.
- Não há `RUSTFLAGS`, `RUSTC_WRAPPER` nem variáveis `CARGO_*` alterando a compilação.
- O projeto não tem `build.rs`.

## Conclusão

Não foi encontrado código malicioso, dependência adulterada nem alteração na
cadeia de compilação. A causa mais provável é um **falso positivo heurístico**,
provocado pela combinação de características legítimas do aplicativo que se
parecem com as de programas que roubam senhas (*password stealers*):

1. **Lista de padrões de credenciais embutida no executável** (`src/seguranca.rs`):
   `password`, `token`, `secret`, `api_key`, `private_key`, `Authorization`,
   `Bearer`, `-----BEGIN`, `ghp_`, `github_pat_`, `AKIA`, `sk-`, `xoxb-` etc.
   Ela existe para **impedir** que credenciais sejam exportadas no contexto
   para IA, mas é o tipo de lista que ladrões de tokens usam para procurar segredos.
2. **Execução de processos sem janela:** `cmd.exe` e `git` com
   `CREATE_NO_WINDOW`, `cmd /C start` e `rundll32 url.dll,FileProtocolHandler`,
   comandos do próprio Windows frequentemente abusados por malware.
3. **Acesso a pastas do perfil e busca de executáveis:** `APPDATA`,
   `LOCALAPPDATA`, `USERPROFILE\.local\bin`, `ProgramFiles` e varredura do `PATH`.
4. **Teste de gravação na pasta do executável e criação de
   `%APPDATA%\FranksDevHub`.**
5. **Executável novo, sem assinatura digital e sem reputação** na rede do Kaspersky.

O fato de a build das 02:45, com as mesmas características, ter rodado e a das
02:56, com mudanças apenas de layout, ter sido bloqueada é compatível com uma
pontuação heurística próxima do limite, e não com a introdução de código malicioso.

**Limite desta conclusão:** a análise foi estática. Somente o próprio
Kaspersky pode confirmar o falso positivo, pela análise do arquivo enviado
pelo usuário.

## Recomendações

1. Enviar o arquivo bloqueado ao Kaspersky para análise de falso positivo.
   O envio deve ser feito pelo usuário, porque o arquivo está em quarentena no
   antivírus dele.
2. Não distribuir a v1.0.0 até o resultado dessa análise.
3. Para a distribuição pública: assinar o executável com um certificado de
   assinatura de código (Authenticode), que é o caminho correto para reduzir
   detecções por falta de reputação.
4. Possíveis mudanças legítimas de projeto, a decidir pelo proprietário (não
   têm o objetivo de enganar o antivírus):
   - abrir endereços e terminais pela API `ShellExecute` do Windows, em vez de
     `rundll32` e de um `cmd` intermediário sem janela;
   - deixar de testar a gravação criando um arquivo na pasta do executável.
