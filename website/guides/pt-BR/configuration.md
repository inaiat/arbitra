# Configuração

Escolha `arbitra.toml`, `arbitra.jsonc` (aceita comentários e vírgulas finais) ou `arbitra.json`. Todos usam o mesmo [JSON Schema](https://inaiat.github.io/arbitra/schema.json), disponível em `node_modules/arbitra/schema.json` e via `arbitra schema`.

A busca sobe a partir do diretório atual. Sem configuração, o projeto usa a raiz do Git. Mantenha um único formato por diretório. Vários arquivos ou chaves desconhecidas geram erro, com exceção de `$schema` na raiz.

Campos omitidos mantêm os valores padrão. O servidor MCP recarrega a configuração e o `.env` na próxima chamada após uma edição.

## Monorepo

Execute `arbitra init` uma vez na raiz. A CLI usa o arquivo de configuração mais próximo ao subir a partir do diretório atual. Um arquivo dentro de um pacote passa a valer para comandos iniciados ali, sem combinar as duas configurações. Para escolher explicitamente a da raiz, use `--config`.

| Caminho na raiz         | Conteúdo                                   | Compartilhamento     |
| ----------------------- | ------------------------------------------ | -------------------- |
| `arbitra.toml`          | Provedores e opções de execução            | Versione no Git      |
| `.agents/traits/`       | Regras comuns e específicas de cada pacote | Versione no Git      |
| `.arbitra/cache.sqlite` | Avaliações em cache e histórico local      | Mantenha fora do Git |

No [trait de portas de domínio](./why-arbitra.md), substitua o campo `paths` pelo trecho abaixo para cobrir `packages/api`, `packages/worker` e outros pacotes com a mesma estrutura.

```yaml
paths:
  - packages/*/src/domain/**/*.ts
```

Para restringir a regra à API, use `packages/api/src/domain/**/*.ts`. Na raiz, execute os comandos abaixo.

```sh
arbitra validate
arbitra check "packages/*/src/**/*.ts"
arbitra history --limit 5
```

No MCP, defina `projectRoot` como o caminho absoluto da raiz e use `include` para selecionar pacotes. Assim, os caminhos do trait continuam relativos ao monorepo.

O banco padrão é local a cada cópia do repositório. A tabela `eval_cache` pode conter citações do código, justificativas e sugestões. A tabela `check_history` guarda resumos e metadados. Um clone novo ou uma execução de CI em ambiente limpo começa sem essas avaliações. Consulte os [critérios de reutilização do cache](./detection.md#chave-do-cache).

## Exemplos

### TOML (`arbitra.toml`)

```toml
#:schema https://inaiat.github.io/arbitra/schema.json
trait_dirs = [".agents/traits"]
excludes = ["**/dist/**", "**/target/**", "**/coverage/**", "**/node_modules/**", "**/.arbitra/**"]
exclude_gitignored = true

[execution]
decision_concurrency = 4
max_traits_per_batch = 16
max_batch_bytes = 24000
chunk_lines = 200
context_lines = 12
history_limit = 100
cache_path = ".arbitra/cache.sqlite"

[decision_model]
provider = "codex"
# model = "gpt-5.4-mini"
# effort = "low"

# Triagem opcional para traits com `tier: fast`:
# [fast_decision_model]
# enabled = true
# provider = "openrouter-decisions"
# model = "~typesafe/jev-latest"
# api_key_env = "OPENROUTER_API_KEY"
# concurrency = 16
# verify_findings = true

[language_model]
provider = "codex"

[security]
allowed_hosts = []
```

### JSONC (`arbitra.jsonc`) ou JSON (`arbitra.json`)

Use `arbitra init --format jsonc` ou `arbitra init --format json`.

```json
{
  "$schema": "https://inaiat.github.io/arbitra/schema.json",
  "trait_dirs": [".agents/traits"],
  "decision_model": { "provider": "codex", "effort": "low" },
  "language_model": { "provider": "codex" }
}
```

> [!TIP]
> Para trabalhar offline, indique `./node_modules/arbitra/schema.json` no campo `$schema`.

## Chaves principais

| Chave                | Tipo       | Padrão                                                   | Descrição                                                                                              |
| -------------------- | ---------- | -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| `$schema`            | `string`   | nenhum                                                   | URI para validação e sugestões do editor em JSON e JSONC.                                              |
| `trait_dirs`         | `string[]` | `[".agents/traits"]`                                     | Diretórios em ordem de prioridade crescente. O último recebe gravações.                                |
| `excludes`           | `string[]` | `dist`, `target`, `coverage`, `node_modules`, `.arbitra` | Padrões glob ignorados. O Arbitra sempre exclui `.git`, `.worktrees` e `.arbitra`.                     |
| `exclude_gitignored` | `boolean`  | `true`                                                   | Ignora arquivos não rastreados cobertos pelo `.gitignore` e recupera os rastreados com `git ls-files`. |

## `[execution]`

| Chave                            | Tipo      | Padrão                  | Descrição                                                                                            |
| -------------------------------- | --------- | ----------------------- | ---------------------------------------------------------------------------------------------------- |
| `execution.decision_concurrency` | `integer` | `4`                     | Máximo de lotes simultâneos do modelo principal (mínimo 1).                                          |
| `execution.max_traits_per_batch` | `integer` | `16`                    | Máximo de traits sem cache por chamada em cada trecho (mínimo 1; use `1` em modelos locais menores). |
| `execution.max_batch_bytes`      | `integer` | `24000`                 | Orçamento em bytes para código e perguntas serializados (mínimo 1024).                               |
| `execution.chunk_lines`          | `integer` | `200`                   | Meta de linhas por trecho antes do ajuste pelo Tree-sitter (mínimo 1).                               |
| `execution.context_lines`        | `integer` | `12`                    | Linhas vizinhas de cada lado e limite de `source.bindings`. Zero desativa ambos.                     |
| `execution.history_limit`        | `integer` | `100`                   | Revisões concluídas em `check_history`. Zero desativa o histórico.                                   |
| `execution.cache_path`           | `string`  | `.arbitra/cache.sqlite` | Caminho do banco SQLite de histórico e cache relativo à raiz do projeto.                             |

## `[decision_model]` e `[language_model]`

O primeiro avalia código e identifica relações entre traits. O segundo separa regras compostas e redige a proposta conciliada do `derive_trait`.

| Chave                | Tipo      | Padrão      | Descrição                                                                                                                     |
| -------------------- | --------- | ----------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `provider`           | `string`  | `"codex"`   | Ambos aceitam `codex`, `agy`, `claude` e `openai-compatible`. O de decisão também aceita `typesafe` e `openrouter-decisions`. |
| `base_url`           | `string`  | do provedor | Endereço HTTP do modelo ou gateway.                                                                                           |
| `model`              | `string`  | do provedor | Identificador do modelo. Opcional para CLIs.                                                                                  |
| `api_key_env`        | `string`  | do provedor | Nome da variável que contém o token de autenticação.                                                                          |
| `strict_json_schema` | `boolean` | `true`      | Envia `json_schema` estrito. Use `false` para serviços que só aceitam `json_object`.                                          |
| `command`            | `string`  | nome da CLI | Caminho do executável da CLI.                                                                                                 |
| `effort`             | `string`  | nenhum      | Esforço de raciocínio, como `low`, `medium` ou `high`.                                                                        |
| `headers`            | `table`   | `{}`        | Cabeçalhos adicionais com expansão de `${VAR_NAME}` pelo ambiente ou `.env`.                                                  |
| `timeout_secs`       | `integer` | `120`       | Tempo limite da requisição ou do subprocesso em segundos.                                                                     |

### Padrões internos por provedor

Quando `base_url`, `model` ou `api_key_env` não são informados, o Arbitra aplica os seguintes valores padrão:

| Provedor                   | `base_url` padrão (rota HTTP)                             | `model` padrão         | `api_key_env` padrão (apenas sem `base_url` customizado) |
| -------------------------- | --------------------------------------------------------- | ---------------------- | -------------------------------------------------------- |
| `codex` / `claude` / `agy` | CLI local (sem HTTP)                                      | Padrão da CLI          | Nenhum (reutiliza o login SSO local)                     |
| `typesafe`                 | `https://api.typesafe.ai/v1` (`POST /v1/systemone`)       | `jev-latest`           | `TYPESAFE_API_KEY`                                       |
| `openrouter-decisions`     | `https://openrouter.ai/api` (`POST /api/alpha/decisions`) | `~typesafe/jev-latest` | `OPENROUTER_API_KEY`                                     |
| `openai-compatible`        | `https://openrouter.ai/api/v1` (`POST /chat/completions`) | `openai/gpt-4.1-mini`  | `OPENROUTER_API_KEY`                                     |

> [!IMPORTANT]
> **Regra para `base_url` customizado:** sempre que você informar um `base_url` próprio (como `https://api.openai.com/v1` ou um proxy corporativo), o Arbitra **não** assume `OPENROUTER_API_KEY` nem `TYPESAFE_API_KEY`. Defina `api_key_env` explicitamente se o endpoint exigir Bearer token, ou omita para servidores locais sem autenticação como o Ollama (`http://localhost:11434/v1`).

## `[fast_decision_model]` (opcional)

A triagem vale para traits com `tier: fast`. Sem configuração, com `enabled = false` ou sem a chave HTTP necessária, o Arbitra usa `[decision_model]`.

O modelo rápido aceita as chaves do modelo principal e as opções abaixo.

| Chave                                 | Tipo      | Padrão                           | Descrição                                                                                     |
| ------------------------------------- | --------- | -------------------------------- | --------------------------------------------------------------------------------------------- |
| `fast_decision_model.enabled`         | `boolean` | `true`                           | Ativa a triagem sem alterar as demais opções.                                                 |
| `fast_decision_model.provider`        | `string`  | `"openrouter-decisions"`         | Provedor da triagem, com as mesmas opções do modelo de decisão.                               |
| `fast_decision_model.concurrency`     | `integer` | `execution.decision_concurrency` | Limite independente de lotes rápidos simultâneos (mínimo 1).                                  |
| `fast_decision_model.verify_findings` | `boolean` | `true`                           | Confirma `violation` e `inconclusive` com o modelo principal para obter citações e sugestões. |

## `[security]`

| Chave                    | Tipo       | Padrão | Descrição                                                                          |
| ------------------------ | ---------- | ------ | ---------------------------------------------------------------------------------- |
| `security.allowed_hosts` | `string[]` | `[]`   | Hosts ou padrões como `*.corp.local`, aplicados junto com `ARBITRA_ALLOWED_HOSTS`. |

## Variáveis de ambiente

| Variável                | Escopo              | Descrição                                                                                         |
| ----------------------- | ------------------- | ------------------------------------------------------------------------------------------------- |
| `ARBITRA_ALLOWED_HOSTS` | Ambiente ou `.env`  | Hosts separados por vírgulas. O ambiente do processo tem prioridade sobre o arquivo.              |
| `ARBITRA_NESTED`        | Subprocessos        | O valor `1` desativa as ferramentas MCP nos processos filhos para evitar recursão.                |
| `ARBITRA_BINARY_PATH`   | Inicializador npm   | Caminho de um binário compilado localmente para substituir o pacote nativo opcional.              |
| `RUST_LOG`              | Diagnóstico CLI/MCP | Filtro de logs em `stderr` (padrão `warn`; use `RUST_LOG=arbitra=debug` para depurar provedores). |
