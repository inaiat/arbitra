# Git e integração contínua

O Git seleciona os arquivos modificados. O Arbitra avalia o conteúdo desses arquivos por trechos e reaproveita as decisões válidas do cache.

## Alterações locais com `--diff`

```sh
arbitra check --diff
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

## Relatórios e GitHub Code Scanning

Use `--format` e grave o resultado com `-o <PATH>`.

| Formato | Uso                                                         |
| ------- | ----------------------------------------------------------- |
| `human` | Links de arquivo e linha no terminal, citações e sugestões. |
| `json`  | Scripts e automações com `summary`, `traits` e `files`.     |
| `sarif` | SARIF 2.1.0 para o GitHub e IDEs.                           |
| `html`  | Relatório independente com filtros de gravidade e trait.    |

O SARIF inclui `physicalLocation.region` para evidências verificadas e aponta o arquivo para as demais. O resumo está em `runs[0].properties.arbitra`. Sem avaliações, `executionSuccessful` fica como `false`.

### Exemplo de GitHub Actions

Configure o [provedor](./providers.md) `typesafe` no repositório e disponibilize o segredo usado pelo exemplo.

```yaml
name: Revisão com Arbitra

on:
  pull_request:

permissions:
  contents: read
  security-events: write

jobs:
  arbitra:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - uses: actions/setup-node@v4
        with:
          node-version: 24

      - name: Revisar arquivos do PR
        env:
          TYPESAFE_API_KEY: ${{ secrets.TYPESAFE_API_KEY }}
        run: |
          npx arbitra check --diff=origin/${{ github.base_ref }} \
            --format sarif \
            --fail-on violation > arbitra.sarif

      - name: Enviar SARIF ao GitHub Code Scanning
        if: always()
        uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: arbitra.sarif
```

## Cache SQLite e histórico

O arquivo `.arbitra/cache.sqlite` guarda avaliações e histórico. Altere o local com `execution.cache_path`. Mantenha `.arbitra/` fora do Git. O Arbitra cria um `.gitignore` nesse diretório.

```sh
arbitra report --format html -o reports/arbitra.html
arbitra history --limit 10
arbitra history --json --limit 1

# Limpe o histórico e o cache separadamente
arbitra history --clear
arbitra cache clear
```

O relatório usa as avaliações em cache sem consultar o modelo. A tabela `check_history` contém apenas metadados das revisões. Para executar com um banco temporário em memória, use `arbitra check --no-cache` com a seleção desejada.
