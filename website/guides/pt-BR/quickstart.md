# Primeiros passos

Transforme um comentário recorrente de revisão em uma verificação versionada em menos de dois minutos. O Arbitra é um binário único em Rust com suporte integrado a CLIs locais com login SSO (`codex`, `claude`, `agy`), Ollama local e modelos de decisão HTTP.

Novo em traits? [Veja como um comentário de revisão vira um check](./why-arbitra.md).

## 1. Instale o Arbitra

Use o npm ou o `cargo-binstall` para baixar o binário pré-compilado da sua plataforma em segundos, ou compile a partir do código-fonte com Rust 1.90+:

```sh
# Via npm (binário nativo pré-compilado)
npm install -g arbitra

# Via cargo-binstall (binário pré-compilado da release no GitHub)
cargo binstall arbitra

# Ou compilando com Cargo
cargo install --locked arbitra

# Opcional: instalar as skills do agente via skills.sh
npx skills add inaiat/arbitra
```

Confirme a instalação:

```sh
arbitra --version
```

## 2. Inicialize o repositório

Na raiz do projeto, execute `arbitra init` (ou `--format jsonc` / `--format json` para autocompletar com `$schema`):

```sh
arbitra init
# Ou gere JSONC / JSON com $schema embutido:
# arbitra init --format jsonc
```

O comando cria:

| Caminho                                 | Conteúdo                                                                     |
| --------------------------------------- | ---------------------------------------------------------------------------- |
| `arbitra.toml` (ou `.jsonc` / `.json`)  | Provedores, exclusões, divisão em trechos, cache e lista de hosts com schema |
| `.agents/traits/`                       | Diretório limpo para regras em Markdown versionadas no Git                   |
| `.arbitra/`                             | Estado local ignorado pelo Git com cache SQLite, histórico e travas          |
| `.agents/skills/arbitra/SKILL.md`       | Skill para capturar preferências e revisar alterações com agentes            |
| `.agents/skills/arbitra-prune/SKILL.md` | Skill para auditar, calibrar e enxugar catálogos de traits                   |

Sem `arbitra.toml`, o padrão é a CLI local do Codex (`codex login`, sem chave de API). Para usar Claude Code, Antigravity, TypeSafe Jev, Ollama ou um gateway compatível com OpenAI, veja [Provedores e segurança](./providers.md).

## 3. Salve o primeiro trait

Crie `.agents/traits/use-injected-clock.md` — ou copie qualquer uma das 10 regras prontas de segurança, arquitetura, TypeScript, Rust, Go e Python na [Galeria de traits prontos](./starter-traits.md):

```md
---
name: use-injected-clock
subject: Leitura da hora atual nas rotas da aplicação.
requirement: >-
  Leia a hora atual pelo relógio injetado em vez de chamar Date.now(),
  new Date() sem argumentos ou Temporal.Now diretamente.
applicability: Rotas HTTP e serviços de domínio.
purpose: Manter testes dependentes de tempo determinísticos e rápidos.
paths:
  - src/**/*.ts
---

Prefira receber `clock: { now(): Date }` por parâmetro ou injeção de dependência
para que os testes validem timestamps exatos sem monkey-patching global.
```

Valide a configuração e os traits antes de rodar a revisão:

```sh
arbitra validate
```

## 4. Execute a primeira revisão

Revise caminhos específicos ou apenas suas alterações locais no Git:

```sh
# Verificar caminhos ou globs explícitos
arbitra check "src/**/*.ts" --format human

# Revisar alterações da cópia de trabalho e arquivos novos contra HEAD
arbitra check --diff

# Revisar blobs preparados no índice do Git (ideal para hooks pre-commit)
arbitra check --staged --fail-on any

# Gerar relatório HTML interativo offline direto do cache SQLite (0 chamadas ao modelo)
arbitra report --format html -o reports/arbitra.html
```

Exemplo de saída no terminal quando o Arbitra verifica duas ramificações com violação no mesmo arquivo:

```text
Checked 1 of 1 file(s) with 1 of 1 trait(s), 1 assessment(s).
0 cached, 1 model call(s), 842 ms.
src/routes/readiness.route.ts:25  [VIOLATION 96%]  use-injected-clock
  Calls Temporal.Now directly in the healthy branch instead of using the injected clock.
  > timestamp: Temporal.Now.instant().toString(),
  Suggested change — Replace Temporal.Now.instant() with clock.now().
src/routes/readiness.route.ts:34  [VIOLATION 95%]  use-injected-clock
  Calls Temporal.Now directly in the degraded branch as well.
  > timestamp: Temporal.Now.instant().toString(),
  Suggested change — Replace Temporal.Now.instant() with clock.now().

2 finding(s) across 1 file(s).
```

## 5. Entenda a cobertura e os códigos de saída

O Arbitra nunca trata uma revisão vazia como aprovação. Todo relatório JSON, MCP e SARIF inclui `summary.status`:

| `summary.status`    | Código da CLI                      | Significado                                                                      |
| ------------------- | ---------------------------------- | -------------------------------------------------------------------------------- |
| `clean`             | `0`                                | Pelo menos uma avaliação rodou e não há achados pendentes                        |
| `findings`          | `1` (ou `0` com `--fail-on never`) | Há pelo menos uma `violation` ou avaliação `inconclusive` para revisar           |
| `no-traits`         | `2`                                | Nenhum trait existe ou correspondeu a `--traits`                                 |
| `no-files`          | `2`                                | Nenhum arquivo correspondeu após exclusões e `.gitignore`                        |
| `no-eligible-files` | `2`                                | Arquivos corresponderam, mas eram vazios, binários, ignorados ou fora de `paths` |

## Escolha o próximo passo

| Objetivo                                                       | Guia                                             |
| -------------------------------------------------------------- | ------------------------------------------------ |
| Copiar regras prontas para segurança, TS, Rust, Go e Python    | [Galeria de traits prontos](./starter-traits.md) |
| Escrever traits próprios, camadas compartilhadas e exceções    | [Como escrever traits](./traits.md)              |
| Conectar `arbitra mcp` ao Codex, Claude Code, Cursor ou AGY    | [Servidor MCP e agentes](./mcp-setup.md)         |
| Rodar revisões gratuitas no GitHub Actions com Ollama + cache  | [Git e integração contínua](./git-workflows.md)  |
| Escolher entre CLIs SSO, Ollama, TypeSafe Jev ou gateways HTTP | [Provedores e segurança](./providers.md)         |
