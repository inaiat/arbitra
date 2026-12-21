# Primeiros passos

Transforme um comentário de revisão em uma regra versionada. Para entender onde entram as skills, leia [Por que usar o Arbitra?](./why-arbitra.md).

## 1. Instale o Arbitra

Use o npm ou o `cargo-binstall` para baixar o binário pré-compilado da sua plataforma, ou compile com Cargo e Rust 1.90 ou superior.

```sh
npm install -g arbitra
# Com cargo-binstall (binário pré-compilado)
cargo binstall arbitra
# Ou compilando com Rust
cargo install --locked arbitra

# Opcional: instalar as skills do agente via skills.sh
npx skills add inaiat/arbitra

arbitra --version
```

## 2. Inicialize o repositório

Na raiz do projeto, execute `arbitra init`. Use `--format jsonc` ou `--format json` se preferir outra configuração.

| Caminho                                 | Conteúdo                                                          |
| --------------------------------------- | ----------------------------------------------------------------- |
| `arbitra.toml`                          | Provedores, exclusões, cache e limites de execução                |
| `.agents/traits/`                       | Regras em Markdown para versionar no Git                          |
| `.arbitra/`                             | Cache SQLite, histórico e arquivos de controle ignorados pelo Git |
| `.agents/skills/arbitra/SKILL.md`       | Instruções para propor regras e revisar código                    |
| `.agents/skills/arbitra-prune/SKILL.md` | Instruções para auditar o catálogo                                |

O provedor padrão é a CLI do Codex. Autentique-se com `codex login` ou [configure outro provedor](./providers.md).

## 3. Crie o primeiro trait

Salve o conteúdo abaixo em `.agents/traits/use-injected-clock.md` (ou copie exemplos prontos para TypeScript, Rust, Go, Python e segurança na [galeria de traits de exemplo](../../../examples/README.md)).

```md
---
name: use-injected-clock
subject: Leitura da hora atual nas rotas da aplicação.
requirement: >-
  Leia a hora atual pelo relógio injetado. Evite Date.now(),
  new Date() sem argumentos e Temporal.Now nessas rotas.
purpose: Permitir que os testes controlem os horários de resposta.
paths:
  - src/routes/**/*.ts
---

Use clock.now() para obter a hora atual.
```

## 4. Execute a revisão

Em um projeto de exemplo, crie `src/routes/status.ts` com o trecho abaixo.

```ts
export function status(clock: { now(): Date }) {
  return { timestamp: new Date().toISOString() };
}
```

```sh
arbitra validate
arbitra check src/routes/status.ts
```

O modelo pode apontar a segunda linha. Troque `new Date()` por `clock.now()` e repita o comando. Para revisar alterações locais, use `arbitra check --diff`. Para verificar apenas o que entrou no índice do Git, use `arbitra check --staged`.

## 5. Confira a cobertura

Consulte `summary.status` nos resultados JSON, MCP e SARIF.

| Estado              | Significado                                                           |
| ------------------- | --------------------------------------------------------------------- |
| `clean`             | Houve avaliações sem ocorrências a revisar.                           |
| `findings`          | Há uma possível violação ou resultado inconclusivo.                   |
| `no-traits`         | Nenhum trait selecionado.                                             |
| `no-files`          | A seleção ficou vazia após as exclusões.                              |
| `no-eligible-files` | Todos os arquivos eram vazios, binários, ignorados ou fora do escopo. |

Os três últimos estados encerram a CLI com código 2. Consulte os [códigos de saída](./cli.md) para configurar o limite de falha.

[Escrever traits](./traits.md) · [Conectar um agente](./mcp-setup.md) · [Usar Git e CI](./git-workflows.md)
