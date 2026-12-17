# Checklist de migração para o FranksDevHub Core

Objetivo: passar a usar a edição Core no dia a dia com os dados reais, sem
risco de perda e com retorno simples ao estado anterior.

## Referências

| Item | Valor |
|------|-------|
| Executável aprovado | `build_core_release_dcfac30\release\desktop.exe` (commit `dcfac30`) |
| Tamanho | 6.286.336 bytes |
| SHA-256 do executável | `74273b7a29dc14a973dc1e1e3c887dd6938100bd3edbbf904798ae14e0c09e55` |
| Kaspersky (sob demanda, somente relatório) | 0 detecções, 0 suspeitas, bases de 16/12/2026 |
| Dados atuais | `franks-dev-hub\projetos.json`, 1.049 bytes |
| SHA-256 dos dados atuais | `a5e4f451e7b8a811db161a7a5385910b8aacc035d6b13031ecd3a099c1dc1ed0` |

## 1. Antes de começar
- [ ] Fechar qualquer janela do FranksDevHub e qualquer terminal do projeto
      (`cargo run`), para que ninguém grave os dados durante a cópia.
- [ ] Confirmar que o Kaspersky está ativo e sem exceções.
- [ ] Não usar nenhum executável da edição completa nem os binários bloqueados antes.

## 2. Cópia de segurança dos dados atuais
- [ ] Criar uma pasta de cópia fora do repositório, por exemplo
      `C:\Users\frank\Documents\FranksDevHub-copia-2026-12-16\`.
- [ ] Copiar para ela `projetos.json` e a pasta `backups\` que estão no repositório.
- [ ] Conferir o SHA-256 da cópia (deve ser igual ao da tabela acima):
      `Get-FileHash .\projetos.json -Algorithm SHA256`
- [ ] Não apagar nada no repositório nesta etapa.

## 3. Pasta definitiva do aplicativo
Recomendação: uma pasta própria, fora do código-fonte, com o executável e os
dados juntos (modo portátil). Por exemplo, `C:\Users\frank\Documents\FranksDevHub\`.

- [ ] Criar a pasta. Não usar `Program Files`: sem permissão de gravação, os
      dados iriam para `%APPDATA%\FranksDevHub`.
- [ ] Copiar o executável aprovado para essa pasta como `FranksDevHub.exe`.
      Se o Windows avisar que o arquivo está em uso logo após a cópia,
      aguardar: o antivírus pode estar analisando o arquivo novo.
- [ ] Conferir que o SHA-256 da cópia é igual ao do executável aprovado
      (renomear não altera o hash).
- [ ] **Copiar** (não mover) `projetos.json` para a mesma pasta.

## 4. Primeira execução com os dados reais (requer autorização)
- [ ] Abrir `FranksDevHub.exe` com dois cliques.
- [ ] Conferir em **Configurações → Pasta de dados** que a pasta atual é a
      pasta definitiva, e não a do repositório.
- [ ] Conferir no **Dashboard** e em **Projetos** a quantidade de projetos e
      tarefas (deve ser a mesma do aplicativo anterior).
- [ ] Conferir que surgiu `backups\auto_*.json` na pasta definitiva.
- [ ] Fazer um **backup manual** em Configurações → Backups.
- [ ] Em **Git local**, informar o diretório de cada projeto e clicar em
      Atualizar. Repositórios em formatos não suportados mostram aviso.

Observação sobre o formato: na primeira gravação, o arquivo passa a incluir
os campos novos (versão do formato, sessões, anotações). Versões antigas do
aplicativo leriam o arquivo, mas **apagariam esses campos ao salvar**. Depois
da migração, não use versões anteriores à 0.15.0.

## 5. Validação nos primeiros dias
- [ ] Registrar uma sessão real com o cronômetro e conferir o histórico.
- [ ] Criar uma anotação e reabrir o aplicativo para conferir que ela continua lá.
- [ ] Mover uma tarefa no Kanban e conferir no Dashboard.
- [ ] Exportar o contexto de um projeto e revisar o texto antes de usá-lo
      em uma ferramenta de IA.
- [ ] Ao fechar, conferir que nenhuma mensagem de "Alterações não salvas" ficou pendente.

## 6. Como voltar atrás
1. Fechar o FranksDevHub Core.
2. Substituir `projetos.json` da pasta definitiva pela cópia do passo 2, ou
   usar Configurações → Backups → Restaurar (o aplicativo guarda antes uma
   cópia dos dados atuais).
3. Se preciso, voltar a usar o arquivo original do repositório, que continua intacto.

## 7. Uso diário
- Manter **uma única janela** aberta. O aplicativo detecta gravações de
  outra janela ou do terminal e não sobrescreve, mas pede uma decisão.
- Backups automáticos a cada 24 h (os 10 últimos são mantidos). Fazer backup
  manual antes de importações, restaurações ou mudança da pasta de dados.
- A pasta de dados, os backups e as exportações nunca devem ir para o Git:
  o `.gitignore` já cobre isso no repositório, e a pasta definitiva fica fora dele.
- A cada nova versão: compilar em pasta isolada, conferir o SHA-256 e passar
  pelo Kaspersky antes de substituir o executável. Manter o anterior até a
  nova versão ser validada.
- Depois de alguns dias de uso estável, decidir o que fazer com o
  `projetos.json` antigo do repositório (arquivar ou excluir manualmente).
