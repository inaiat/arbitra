# Servidor MCP e agentes

Registre o **`arbitra mcp`** uma única vez globalmente e use em todos os seus repositórios. O Arbitra usa JSON-RPC 2.0 bidirecional por stdio e aceita as versões de protocolo MCP `2025-11-25`, `2025-06-18`, `2025-03-26` e `2024-11-05`.

## Registre o servidor

### Codex, Antigravity e Claude Code (CLI)

```sh
# Codex
codex mcp add arbitra -- arbitra mcp

# Antigravity (AGY)
agy mcp add arbitra arbitra mcp

# Claude Code
claude mcp add arbitra -- arbitra mcp
```

### Cursor, VS Code, Windsurf, Zed e Claude Desktop (JSON)

Em qualquer cliente MCP configurado via JSON (como `.cursor/mcp.json`, `.vscode/mcp.json`, Windsurf, Zed ou `claude_desktop_config.json`), registre o `arbitra` como servidor stdio:

```json
{ "mcpServers": { "arbitra": { "command": "arbitra", "args": ["mcp"] } } }
```

Se preferir não instalar o `arbitra` globalmente, use `npx`:

```json
{ "mcpServers": { "arbitra": { "command": "npx", "args": ["-y", "arbitra", "mcp"] } } }
```

### Instruções no repositório e skills incluídas

O `arbitra init` instala as skills de [revisão](../../../skills/arbitra/SKILL.md) e de [auditoria](../../../skills/arbitra-prune/SKILL.md). Você também pode incluir estas instruções em `AGENTS.md` ou `CLAUDE.md`:

```md
## Arbitra

- Proponha preferências recorrentes com `derive_trait` e aguarde aprovação.
- Após editar o código, execute `check_traits` com `projectRoot` e `diffBase: "HEAD"`.
- Confira `summary.status`. Zero avaliações significa que nada foi revisado.
```

## Ferramentas disponíveis

### `derive_trait`

Propõe uma regra, verifica sobreposições, identifica conflitos e pode dividir critérios compostos.

| Parâmetro       | Tipo       | Obrigatório | Descrição                                                                                 |
| --------------- | ---------- | ----------- | ----------------------------------------------------------------------------------------- |
| `proposedTrait` | `TraitDoc` | Sim         | Objeto com `name`, `subject`, `requirement`, `purpose` e [campos opcionais](./traits.md). |
| `approved`      | `boolean`  | Não         | Omita ou use `false` na primeira chamada.                                                 |
| `approvalId`    | `string`   | Não         | Token de uso único vinculado ao projeto e à proposta.                                     |
| `projectRoot`   | `string`   | Não         | Raiz do repositório quando o servidor executa em outro diretório.                         |

#### Aprovação

1. Chame a ferramenta sem aprovação prévia. Clientes com formulário MCP oferecem `approve`, `revise` e `skip`.
2. Sem formulário, `ApprovalRequired` devolve a prévia das gravações e remoções. Mostre a proposta completa. Só após confirmação explícita repita `proposedTrait` e `projectRoot` sem alterações, com `approved: true` e o `approvalId` recebido.
3. Se receber `RevisionRequired`, incorpore o `feedback` e proponha novamente.

Cada projeto mantém uma prévia pendente por nome. Edições concorrentes nos arquivos de destino invalidam a prévia correspondente.

### `check_traits`

Avalia arquivos do projeto com cache persistente em SQLite.

| Parâmetro       | Tipo       | Obrigatório | Descrição                                                                        |
| --------------- | ---------- | ----------- | -------------------------------------------------------------------------------- |
| `include`       | `string[]` | Não         | Caminhos ou padrões glob relativos à raiz ou absolutos dentro dela.              |
| `diffBase`      | `string`   | Não         | Compara a cópia de trabalho e arquivos novos com o commit indicado, como `HEAD`. |
| `staged`        | `boolean`  | Não         | Revisa o índice do Git. Incompatível com `diffBase`.                             |
| `traitNames`    | `string[]` | Não         | Se omitido, usa todos os traits. Uma lista vazia seleciona zero regras.          |
| `circumstances` | `string`   | Não         | Contexto adicional tratado como dado sem autoridade sobre as regras.             |
| `projectRoot`   | `string`   | Não         | Limita caminhos, links simbólicos e padrões glob ao repositório.                 |

```json
{ "projectRoot": "/workspace/meu-servico", "diffBase": "HEAD" }
```

## Isolamento e recarga

Um único processo global `arbitra mcp` atende vários repositórios com segurança:

- **Fronteira estrita de `projectRoot`:** caminhos relativos (`../outro/segredo.ts`), caminhos absolutos externos, links simbólicos e globs que escapam da raiz são rejeitados antes de qualquer leitura.
- **Isolamento de `.env` por projeto:** cada repositório mantém seu próprio mapa de variáveis sem alterar o ambiente global do processo.
- **Recarga automática:** alterações em `arbitra.toml` ou `.env` são detectadas na chamada seguinte.
- **Proteção contra recursão:** com `ARBITRA_NESTED=1`, os subprocessos filhos recebem `tools/list` vazio (`[]`).

> [!TIP]
> Se o cliente MCP falhar ao iniciar o `arbitra`, rode `arbitra validate` no repositório para validar o provedor e conferir se o binário está no `PATH`, ou informe o caminho absoluto no campo `command`.
