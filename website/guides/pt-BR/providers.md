# Provedores e segurança

O `[decision_model]` avalia o código. O `[language_model]` escreve e concilia traits. Você pode usar a mesma CLI para ambos ou combinar um classificador com outro modelo.

## CLIs com login local

Os provedores executam em um diretório temporário isolado com `ARBITRA_NESTED=1` e saída estruturada. Os comandos utilizam a sessão já autenticada da CLI.

### Codex

```toml
[decision_model]
provider = "codex"
model = "gpt-5.4-mini"
effort = "low"

[language_model]
provider = "codex"
```

Autentique-se com `codex login`. O Arbitra chama `codex exec` em modo efêmero, com acesso somente para leitura e esquema de saída definido.

### Claude Code

```toml
[decision_model]
provider = "claude"
model = "haiku"
effort = "low"

[language_model]
provider = "claude"
model = "sonnet"
```

A chamada usa `--tools ""`, `--no-session-persistence` e `--strict-mcp-config` com um manifesto MCP vazio.

### Antigravity

```toml
[decision_model]
provider = "agy"
effort = "low"

[language_model]
provider = "agy"
effort = "low"
```

A CLI transmite NDJSON com `--disable-slash-commands` e `--json-schema`.

## APIs e gateways HTTP

### TypeSafe AI Jev

```toml
[decision_model]
provider = "typesafe"
model = "jev-latest"
api_key_env = "TYPESAFE_API_KEY"

[language_model]
provider = "codex"
```

O endereço padrão é `https://api.typesafe.ai/v1/systemone`. Também é possível usar o OpenRouter.

### Triagem em duas etapas

Classificadores como o Jev retornam probabilidades sem citação literal ou sugestão de correção. Para confirmar os resultados, configure o segundo estágio.

```toml
[decision_model]
provider = "codex"
effort = "low"

[fast_decision_model]
enabled = true
provider = "openrouter-decisions"
model = "~typesafe/jev-latest"
api_key_env = "OPENROUTER_API_KEY"
concurrency = 16
verify_findings = true
```

Use `tier: fast` no cabeçalho de traits simples. Com `verify_findings = true`, resultados `violation` e `inconclusive` passam pelo modelo principal. Sem `OPENROUTER_API_KEY`, ele faz a avaliação diretamente.

### Ollama ou gateway compatível com OpenAI

```toml
[decision_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen2.5-coder:14b"
strict_json_schema = false

[language_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen2.5-coder:14b"
strict_json_schema = false
```

Para um gateway corporativo, referencie variáveis de ambiente nos cabeçalhos. Mantenha credenciais fora do Git.

```toml
[decision_model]
provider = "openai-compatible"
base_url = "https://llm.corp.internal/v1"
model = "gpt-4.1-mini"
api_key_env = "CORP_LLM_TOKEN"

[decision_model.headers]
X-Tenant-Id = "${CORP_TENANT_ID}"
```

## Segurança e isolamento

### Ambiente por projeto

Cada repositório tem seu próprio mapa de variáveis do `.env`. O ambiente do processo tem prioridade. A leitura remove o BOM UTF-8 inicial. Arquivos ilegíveis ou inválidos causam erro de configuração.

### Hosts permitidos

```toml
[security]
allowed_hosts = ["llm.corp.internal", "*.ai.internal"]
```

```sh
export ARBITRA_ALLOWED_HOSTS="llm.corp.internal,*.ai.internal"
arbitra validate
```

Quando as duas listas estão configuradas, o host precisa atender a ambas.

### Conteúdo e caminhos

O Arbitra envia código, comentários e `circumstances` como dados no JSON `state`. As instruções do modelo proíbem executar comandos embutidos nesses dados. No MCP, informe `projectRoot` para rejeitar caminhos, links simbólicos e padrões glob que saiam do projeto.
