# Servidor MCP e agentes

O Arbitra usa JSON-RPC 2.0 bidirecional por stdio. As versões de MCP aceitas são `2025-11-25`, `2025-06-18`, `2025-03-26` e `2024-11-05`.

## Registre o servidor

Escolha o comando do seu cliente. Em outros clientes MCP, configure o executável `arbitra` com o argumento `mcp`.

```sh
# Codex
codex mcp add arbitra -- arbitra mcp

# Antigravity
agy mcp add arbitra arbitra mcp

# Claude Code
claude mcp add arbitra -- arbitra mcp
```

O `arbitra init` instala as skills de [revisão](../../../skills/arbitra/SKILL.md) e de [auditoria](../../../skills/arbitra-prune/SKILL.md). Você também pode incluir estas instruções em `AGENTS.md` ou `CLAUDE.md`.

```md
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

Ao compartilhar o servidor entre projetos, informe `projectRoot` com um diretório existente. Caminhos que escapam da raiz são rejeitados. A configuração e o `.env` de cada projeto são recarregados na chamada seguinte à edição. Com `ARBITRA_NESTED=1`, os subprocessos recebem uma lista vazia de ferramentas para evitar recursão.
