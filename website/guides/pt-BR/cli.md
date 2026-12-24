# Referência da CLI

```sh
arbitra [--config <PATH>] <COMMAND>
```

A opção global `--config <PATH>` indica um arquivo `arbitra.toml`, `arbitra.jsonc` ou `arbitra.json`. Por padrão, a busca parte do diretório atual e sobe pelos diretórios pais. Sem configuração, a raiz do Git serve de referência.

## Opções globais

| Opção             | Padrão                | Descrição                                                                                                        |
| ----------------- | --------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `--config <PATH>` | descoberta automática | Caminho explícito para `arbitra.toml`, `arbitra.jsonc` ou `arbitra.json` (aceito antes ou depois do subcomando). |
| `-V`, `--version` | —                     | Exibe a versão instalada da CLI do Arbitra.                                                                      |
| `-h`, `--help`    | —                     | Exibe instruções de uso para `arbitra` ou qualquer subcomando.                                                   |

## Comandos

| Comando               | Resumo                                                                                                 |
| --------------------- | ------------------------------------------------------------------------------------------------------ |
| `arbitra init`        | Cria a configuração, `.agents/traits/`, `.arbitra/.gitignore` e as skills `arbitra` e `arbitra-prune`. |
| `arbitra mcp`         | Inicia o servidor MCP via JSON-RPC 2.0 em stdio com `derive_trait` e `check_traits`.                   |
| `arbitra check`       | Avalia caminhos, padrões glob, alterações do Git ou arquivos preparados para commit.                   |
| `arbitra report`      | Gera um relatório a partir do SQLite sem consultar modelos.                                            |
| `arbitra list`        | Lista os traits efetivos das camadas de `trait_dirs` e indica `tier: fast`.                            |
| `arbitra validate`    | Valida configuração, modelo rápido, hosts permitidos, `.env` e traits.                                 |
| `arbitra schema`      | Imprime o JSON Schema (Draft 2020-12) dos três formatos.                                               |
| `arbitra history`     | Consulta ou limpa o histórico local de revisões e decisões por arquivo.                                |
| `arbitra cache clear` | Limpa as avaliações do cache SQLite.                                                                   |

## Opções de `arbitra check`

| Opção                    | Padrão                                 | Descrição                                                                             |
| ------------------------ | -------------------------------------- | ------------------------------------------------------------------------------------- |
| `<INCLUDE>...`           | obrigatório sem `--diff` ou `--staged` | Caminhos ou padrões glob. Também filtram `--diff` e `--staged`.                       |
| `--diff[=BASE]`          | `HEAD` com a opção                     | Compara a cópia de trabalho e arquivos novos com `BASE`. Incompatível com `--staged`. |
| `--staged`               | `false`                                | Lê o índice do Git e ignora alterações posteriores ao `git add`.                      |
| `--traits <LIST>`        | todos                                  | Nomes de traits separados por vírgulas.                                               |
| `--circumstances <TEXT>` | nenhum                                 | Contexto adicional enviado ao modelo.                                                 |
| `--format <FMT>`         | `human`                                | Escolha `human`, `json`, `sarif` ou `html`.                                           |
| `-o`, `--output <PATH>`  | stdout                                 | Grava o relatório em arquivo e cria diretórios se necessário.                         |
| `--fail-on <LEVEL>`      | `violation`                            | Use `violation`, `any` (inclui inconclusivos) ou `never`.                             |
| `--no-cache`             | `false`                                | Usa um SQLite temporário em memória.                                                  |
| `-q`, `--quiet`          | `false`                                | Oculta o progresso em `stderr`.                                                       |
| `-v`, `--verbose`        | `false`                                | Registra os lotes em `stderr`. Incompatível com `--quiet`.                            |

### Códigos de saída

**`arbitra check`:**

- `0` — Houve avaliações e os resultados ficaram abaixo do limite de `--fail-on`.
- `1` — Pelo menos um resultado atingiu o limite.
- `2` — Nenhuma avaliação (`no-traits`, `no-files`, `no-eligible-files`) ou erro de execução ou configuração.

**`arbitra report` (relatório offline a partir do cache):**

- `0` — Relatório renderizado abaixo de `--fail-on`, ou `--fail-on never` (padrão) mesmo quando há `pending_assessments > 0`.
- `1` — Achados em cache atingiram `--fail-on` (ou ocorreu erro de execução/configuração).
- `2` — `--fail-on` é `violation` ou `any` e nenhuma avaliação em cache correspondeu (`summary.assessments == 0`).

Quando existem trechos sem cache, `arbitra report` informa `summary.pending_assessments` em JSON/SARIF/HTML e exibe a contagem pendente no formato `human`, sem consultar modelos.

## Outras opções

| Comando e opção               | Padrão          | Descrição                                                                                                                        |
| ----------------------------- | --------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `arbitra init --format <FMT>` | `toml`          | Gera a configuração em `toml`, `jsonc` ou `json`.                                                                                |
| `arbitra init --force`        | `false`         | Sobrescreve a configuração, `.arbitra/.gitignore` e as skills incluídas.                                                         |
| `arbitra report [INCLUDE]...` | raiz do projeto | Usa dados em cache. Aceita `--diff`, `--staged`, `--traits`, `--circumstances`, `--format`, `-o` e `--fail-on` (padrão `never`). |
| `arbitra list --json`         | `false`         | Emite os traits efetivos em JSON.                                                                                                |
| `arbitra history --limit <N>` | `10`            | Mostra as últimas N revisões concluídas.                                                                                         |
| `arbitra history --json`      | `false`         | Inclui arquivos, intervalos de linhas, revisões e uso do cache.                                                                  |
| `arbitra history --clear`     | `false`         | Limpa o histórico e mantém as avaliações em cache.                                                                               |

## Depuração e diagnóstico

- Use `-v` / `--verbose` em `arbitra check` para registrar cada lote concluído, tempo de execução e reuso de cache em `stderr`.
- Defina `RUST_LOG=arbitra=debug` para acompanhar a descoberta de configuração, validação de hosts e chamadas aos provedores em `stderr`.
