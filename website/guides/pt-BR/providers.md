# Provedores e segurança

O `[decision_model]` avalia o código. O `[language_model]` escreve e concilia traits. Você pode usar a mesma CLI com SSO para ambos, rodar localmente com Ollama, combinar um classificador rápido como o TypeSafe Jev com uma CLI ou apontar para um gateway corporativo compatível com OpenAI.

## CLIs com login local (sem chave de API)

Os três provedores CLI executam em um diretório temporário isolado com `ARBITRA_NESTED=1` (evitando chamadas MCP recursivas), saída estruturada em JSON Schema e sem acesso a ferramentas ou arquivos do repositório.

### Codex

```toml
[decision_model]
provider = "codex"
model = "gpt-5.4-mini"
effort = "low"

[language_model]
provider = "codex"
```

Autentique-se com `codex login`. O Arbitra chama `codex exec --ephemeral --ignore-user-config --ignore-rules --skip-git-repo-check -s read-only --output-schema ...`.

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

O endereço padrão é `https://api.typesafe.ai/v1/systemone`. Também é possível usar o OpenRouter com `provider = "openrouter-decisions"` (`~typesafe/jev-latest`).

### Triagem em duas etapas

Classificadores como o Jev retornam probabilidades em milissegundos, mas sem citação literal ou sugestão de correção. Para confirmar os resultados, configure o segundo estágio:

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

Use `tier: fast` no cabeçalho de traits simples. Com `verify_findings = true`, resultados `violation` e `inconclusive` passam pelo modelo principal para verificação de linha exata e sugestão. Sem `OPENROUTER_API_KEY`, o Arbitra usa `[decision_model]` automaticamente.

### Ollama local (`openai-compatible`, sem chave de API)

Rode 100% offline na sua máquina ou no GitHub Actions (com `inaiat/arbitra-action@v1` e `provider: ollama`):

```toml
[execution]
# Em modelos locais menores (4B–7B), avalie 1 trait por chamada para evitar confusão entre regras
max_traits_per_batch = 1

[decision_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen3:4b-instruct"
strict_json_schema = false

[language_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen3:4b-instruct"
strict_json_schema = false
```

> [!TIP]
> **Qual modelo usar no Ollama:** `qwen3:4b-instruct` funciona bem em runners CPU no CI (e é o padrão da `arbitra-action`). Em Apple Silicon ou GPUs locais, `qwen2.5-coder:14b` ou superior oferece melhor julgamento em regras arquiteturais sutis. Mantenha `strict_json_schema = false` para o Ollama e `max_traits_per_batch = 1` em modelos compactos — o cache SQLite armazena cada trait separadamente.

### OpenAI, Gemini ou gateway corporativo compatível com OpenAI

Sempre que definir um `base_url` customizado, informe `api_key_env` explicitamente para que o Arbitra envie o cabeçalho `Authorization: Bearer`. Use expansão `${VAR}` nos cabeçalhos sem versionar segredos:

```toml
[decision_model]
provider = "openai-compatible"
base_url = "https://api.openai.com/v1"
model = "gpt-4.1-mini"
api_key_env = "OPENAI_API_KEY"
```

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

Cada repositório tem seu próprio mapa de variáveis do `.env`, sem mutação global do processo. O ambiente do processo tem prioridade. A leitura remove o BOM UTF-8 inicial e arquivos ilegíveis ou malformados falham de forma segura.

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

O Arbitra envia código, comentários e `circumstances` estritamente como dados não confiáveis no JSON `state`. As instruções do modelo proíbem executar comandos embutidos nesses dados. No MCP, informe `projectRoot` para rejeitar caminhos relativos (`../`), caminhos externos, links simbólicos e padrões glob que saiam do projeto.
