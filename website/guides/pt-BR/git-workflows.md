# Git e integração contínua

O Git seleciona apenas os arquivos modificados pelo branch ou pull request. O Arbitra avalia o conteúdo completo desses arquivos por trechos e reaproveita as decisões válidas do cache SQLite, evitando chamadas desnecessárias ao modelo.

## Alterações locais com `--diff`

```sh
# Arquivos rastreados modificados + novos arquivos elegíveis contra HEAD
arbitra check --diff

# Filtrar caminhos específicos comparando com origin/main
arbitra check --diff=origin/main "src/**/*.ts" --format sarif
```

A base padrão é `HEAD`. A seleção inclui arquivos regulares adicionados, modificados ou com mudança de tipo, além dos novos elegíveis. Antes do primeiro commit, o índice e os arquivos novos contam como adições. Arquivos removidos, links simbólicos e submódulos ficam de fora. Conflitos pendentes interrompem a execução.

## Índice do Git com `--staged`

```sh
arbitra check --staged --fail-on any
```

O comando lê o conteúdo preparado com `git cat-file blob <oid>`. Alterações posteriores ao `git add` ficam fora da revisão. Use apenas uma das opções `--staged` e `--diff` por vez.

## Arquivos ignorados e rastreados

Com `exclude_gitignored = true`, o Arbitra ignora arquivos novos cobertos pelo `.gitignore`. Arquivos já rastreados continuam elegíveis via `git ls-files`. O processo MCP reutiliza a lista enquanto o índice permanece igual.

## GitHub Actions (`inaiat/arbitra-action@v1`)

Use a [Arbitra Action](https://github.com/inaiat/arbitra-action) para revisar cada PR contra o commit base. Você pode rodar **gratuitamente e sem nenhuma chave de API** com Ollama local no runner Linux, ou usar o provedor configurado no projeto com envio de SARIF para o GitHub Code Scanning.

### Opção 1: Revisão sem chave de API com Ollama local (mais simples para começar)

Versione suas regras em `.agents/traits/` e salve este workflow de 29 linhas em `.github/workflows/arbitra.yml`:

```yaml
name: Arbitra

on: pull_request

permissions:
  contents: read

jobs:
  review:
    if: github.event.pull_request.head.repo.full_name == github.repository
    runs-on: ubuntu-latest
    timeout-minutes: 20
    steps:
      - uses: actions/checkout@v6
        with:
          fetch-depth: 0
          persist-credentials: false

      - uses: inaiat/arbitra-action@v1
        with:
          provider: ollama
          model: qwen3:4b-instruct
          cache: true
          fail-on: violation
```

Como o modo Ollama funciona:

1. **Consulta o cache antes de abrir o Docker:** Executa `arbitra report` sobre o SQLite restaurado do PR. Se todas as avaliações já estiverem em cache, **nem o Docker nem o Ollama são iniciados** — reexecuções concluem em segundos (`0 model call(s)`, ~93% mais rápidas no CI).
2. **Ciclo automático do container:** Quando há trechos sem cache, a Action sobe um container fixado do Ollama em `127.0.0.1:11434`, baixa o modelo (padrão `qwen3:4b-instruct`), executa a revisão com uma configuração temporária e remove o container e o arquivo temporário ao final.
3. **Skip limpo em PRs fora do escopo:** Se o PR alterar apenas arquivos fora dos `paths` dos traits (como `README.md`), o modo Ollama conclui com sucesso (`skipped=true` e `exit-code=0`). Traits ausentes e erros de execução continuam falhando.

> [!TIP]
> Comece com `fail-on: never` nos primeiros PRs para observar os resultados do Qwen no resumo do job e depois passe para `fail-on: violation`. Em modelos locais pequenos (4B–7B), definir `execution.max_traits_per_batch = 1` no `arbitra.toml` evita que o modelo misture regras ou corte respostas.

### Opção 2: Provedor do projeto + GitHub Code Scanning (SARIF)

O modo padrão `provider: project` usa o `[decision_model]` do repositório (como [TypeSafe Jev ou um gateway compatível com OpenAI](./providers.md)) sem Docker e publica anotações verificadas por linha diretamente no PR via SARIF:

```yaml
name: Arbitra

on: pull_request

permissions:
  contents: read
  security-events: write

jobs:
  review:
    if: github.event.pull_request.head.repo.full_name == github.repository && github.actor != 'dependabot[bot]'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v6
        with:
          fetch-depth: 0
          persist-credentials: false

      - uses: inaiat/arbitra-action@v1
        id: review
        env:
          TYPESAFE_API_KEY: ${{ secrets.TYPESAFE_API_KEY }}
        with:
          provider: project
          fail-on: violation
          cache: true
          format: sarif

      - uses: github/codeql-action/upload-sarif@v4
        if: ${{ !cancelled() && steps.review.outputs.report != '' && steps.review.outputs.exit-code != '2' }}
        with:
          sarif_file: ${{ steps.review.outputs.report }}
```

> [!WARNING]
> Use credenciais apenas em **mudanças confiáveis** (`pull_request` do mesmo repositório, sem forks externos nem bots). O código do checkout controla as regras, endpoints e comandos opcionais do provedor. A Action rejeita `pull_request_target` automaticamente.

### Entradas e saídas da Action

| Entrada    | Padrão                       | Descrição                                                                                    |
| ---------- | ---------------------------- | -------------------------------------------------------------------------------------------- |
| `provider` | `project`                    | `project` usa o `arbitra.toml`; `ollama` inicia um container Docker local em runners Linux.  |
| `model`    | `qwen3:4b-instruct` (Ollama) | Nome e tag do modelo Ollama; válido apenas com `provider: ollama`.                           |
| `fail-on`  | `violation`                  | `violation` bloqueia violações, `any` inclui inconclusivos e `never` apenas relata.          |
| `cache`    | `false`                      | Use `true` em PRs confiáveis do mesmo repositório para reaproveitar `.arbitra/cache.sqlite`. |
| `format`   | `human`                      | Formato do relatório: `human`, `json`, `sarif` ou `html`.                                    |
| `base`     | SHA base do PR               | Referência Git para comparação (obrigatória fora de eventos `pull_request`).                 |
| `version`  | `0.1.9`                      | Versão exata da CLI no npm (`x.y.z`), instalada com `--ignore-scripts`.                      |

| Saída       | Descrição                                                                                                   |
| ----------- | ----------------------------------------------------------------------------------------------------------- |
| `report`    | Caminho absoluto do relatório gerado no runner (inclusive quando achados falham o check).                   |
| `exit-code` | `0` aprovado ou ignorado (`skipped`), `1` limite atingido, `2` erro ou revisão vazia em modo `project`.     |
| `skipped`   | `"true"` quando `provider: ollama` não encontra arquivos alterados compatíveis com os `paths` configurados. |

## Formatos de relatório e HTML interativo

Use `--format` e grave o resultado com `-o <PATH>`.

| Formato | Uso                                                         |
| ------- | ----------------------------------------------------------- |
| `human` | Links de arquivo e linha no terminal, citações e sugestões. |
| `json`  | Scripts e automações com `summary`, `traits` e `files`.     |
| `sarif` | SARIF 2.1.0 para o GitHub e IDEs.                           |
| `html`  | Relatório independente com filtros de gravidade e trait.    |

O SARIF inclui `physicalLocation.region` para evidências verificadas e aponta o arquivo para as demais. O resumo está em `runs[0].properties.arbitra`. Sem avaliações, `executionSuccessful` fica como `false`.

### Relatório HTML independente (`--format html`)

Gere um arquivo HTML completo durante `arbitra check` ou offline a partir do cache SQLite com `arbitra report --format html -o reports/arbitra.html` (sem chamadas ao modelo, alternância de tema claro/escuro, filtros por trait/gravidade e cópia de `arquivo:linha`):

![Relatório HTML interativo do Arbitra com indicadores, filtros por trait e citações verificadas](../../public/arbitra-report-preview.png)

## Cache SQLite e histórico

O arquivo `.arbitra/cache.sqlite` guarda avaliações e histórico. Altere o local com `execution.cache_path`. Mantenha `.arbitra/` fora do Git — o Arbitra cria um `.gitignore` automático nesse diretório.

```sh
# Gera um relatório HTML offline direto do SQLite (0 chamadas ao modelo)
arbitra report --format html -o reports/arbitra.html

arbitra history --limit 10
arbitra history --json --limit 1

# Limpe o histórico e o cache separadamente
arbitra history --clear
arbitra cache clear
```

- A tabela `check_history` contém apenas metadados das revisões (nunca código-fonte, citações ou justificativas).
- No CI com `cache: true`, mantenha o caminho padrão do banco e um caminho de checkout consistente. Como o banco pode conter trechos de código e respostas do modelo, ative o cache apenas quando isso for aceitável para o repositório.
- Para executar com um banco temporário em memória, use `arbitra check --no-cache`.
