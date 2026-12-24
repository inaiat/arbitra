# Por que usar o Arbitra?

Você pediu a mesma alteração em três pull requests. A próxima pessoa começa a trabalhar em outra conversa. Como ela vai saber o que o time decidiu?

O Arbitra transforma um comentário recorrente de code review em um **trait**, uma regra em Markdown que o time revisa e versiona junto com o código. Você pode avaliar código escrito por pessoas ou agentes pelo terminal, via MCP ou no CI.

## De um comentário de revisão a uma verificação

Imagine este contrato em `src/domain/checkpoint.port.ts`. A tipagem está correta, mas quem usa a interface precisa conhecer o mecanismo de persistência do LangGraph.

```ts
import type { BaseCheckpointSaver } from "@langchain/langgraph";

export interface CheckpointPort {
  getSaver(): BaseCheckpointSaver;
}
```

> Só precisamos salvar um checkpoint. Podemos deixar o LangGraph no adaptador para que uma troca de provedor preserve a API do domínio?

Registre a decisão em `.agents/traits/domain-language-ports.md` ou peça ao agente que a proponha com [derive_trait](./mcp-setup.md). Revise o escopo e as exceções antes de aprovar.

```md
---
name: domain-language-ports
subject: Métodos públicos das portas de domínio.
requirement: >-
  Use abstrações do domínio nos parâmetros e retornos.
  Restrinja os tipos de frameworks aos adaptadores de infraestrutura.
purpose: Permitir a troca de provedor sem alterar os contratos de domínio.
paths:
  - src/domain/**/*.ts
---
```

Com o arquivo alterado na cópia de trabalho, execute os comandos abaixo.

```sh
arbitra validate
arbitra check --diff
```

A revisão pode apontar `getSaver(): BaseCheckpointSaver;` porque o método expõe um objeto da biblioteca. Se o domínio já define `Checkpoint`, a porta pode descrever diretamente a operação que os consumidores precisam executar.

```ts
export interface CheckpointPort {
  save(conversationId: string, checkpoint: Checkpoint): Promise<void>;
}
```

Agora o adaptador cuida da conversão. Rode a verificação de novo e confira o resultado. Inclua o trait no commit para que o próximo PR possa usar o mesmo critério.

## Por que usar o Arbitra junto com skills?

Uma skill pode ensinar o agente a escrever um adaptador e executar um script de revisão. O Arbitra fornece o mecanismo de revisão. O time consegue executar as mesmas verificações mesmo quando o autor nunca usou a skill.

| Ferramenta         | Pergunta                             | Exemplo                                          |
| ------------------ | ------------------------------------ | ------------------------------------------------ |
| Linter             | Existe um padrão exato?              | Bloquear imports de determinado módulo.          |
| Skill ou AGENTS.md | Como o agente deve trabalhar?        | Criar e registrar o adaptador e rodar os testes. |
| Trait do Arbitra   | O código respeita a decisão do time? | O contrato público expõe detalhes do framework?  |
| Teste              | O comportamento está correto?        | Conseguimos restaurar um checkpoint salvo?       |

A [skill incluída no projeto](../../../skills/arbitra/SKILL.md) orienta o agente a propor regras duradouras e executar `check_traits` após editar arquivos. No CI, a CLI aplica o mesmo catálogo às contribuições de pessoas.

## Como adotar uma regra no time

1. Escolha um comentário recorrente. Explique o motivo da regra e limite os caminhos de aplicação.
2. Experimente com uma violação conhecida e uma exceção válida. Use `--fail-on never` para avaliar os resultados antes de bloquear PRs.
3. Confira a cobertura. Zero avaliações significa que nada foi revisado. Refine regras amplas e discuta as exceções no Git.

Vários traits podem compartilhar uma chamada ao modelo. O cache guarda decisões por trait e trecho de código. Ao mudar uma regra, as outras avaliações válidas continuam disponíveis.

## Uma configuração para o monorepo

Se a API e o worker seguem a mesma regra de domínio, o time pode manter um único arquivo de configuração na raiz e versionar o trait uma vez. O campo `paths` define quais pacotes e arquivos a regra cobre.

A CLI e o MCP podem reutilizar as avaliações do mesmo SQLite local. Depois de revisar os dois pacotes, altere apenas a API e repita a revisão. Se o modelo, a regra e o contexto do worker continuarem iguais, o Arbitra reaproveita a avaliação dele sem consultar o modelo novamente.

[Veja como configurar o monorepo e o que fica no SQLite](./configuration.md#monorepo).

## O que significa uma evidência verificada?

O Arbitra confirma que a citação identifica uma localização única na versão analisada. O modelo ainda pode interpretar mal a regra ou deixar passar um problema. Confirme a avaliação no code review e prefira verificações determinísticas quando possível.

## Perguntas frequentes

### Por que não usar apenas ESLint, Clippy, Ruff ou Semgrep?

Sempre use linters determinísticos quando existir um padrão sintático exato — eles são instantâneos e 100% determinísticos. Use o Arbitra para decisões que dependem de **intenção e semântica**: perceber que `log.warn({ requestId, ...body })` vaza um campo `password` definido em outro tipo, que uma porta de domínio expôs abstrações de framework ou que um erro deveria viver junto à sua operação.

### O Arbitra envia meu código para servidores externos?

O Arbitra não possui **nenhuma telemetria**. O destino do código depende apenas do provedor que você configurar: com **Ollama** local, tudo fica na sua máquina ou runner; **Codex / Claude / AGY** reutilizam sua sessão SSO; e gateways corporativos podem ser restritos com `security.allowed_hosts` e `ARBITRA_ALLOWED_HOSTS`.

### Revisão com IA não fica lenta ou cara no CI?

Localmente, as CLIs SSO (`codex`, `claude`, `agy`) e o Ollama não exigem nenhuma chave de API extra. No GitHub Actions, a [`inaiat/arbitra-action@v1`](./git-workflows.md) roda Qwen localmente em runners Ubuntu com `cache: true` — reexecuções em cache pulam o Docker completamente (`0 model call(s)`, >90% mais rápidas). Em repositórios grandes, `[fast_decision_model]` faz triagem em milissegundos com TypeSafe Jev.

### E se o modelo inventar um número de linha ou gerar falso positivo?

O Arbitra nunca confia em números de linha gerados pelo modelo. Toda citação é conferida literalmente na versão analisada e classificada como `verified`, `ambiguous`, `unmatched` ou `unavailable`. Casos duvidosos viram `inconclusive` (que não bloqueiam com `--fail-on violation`), e você pode testar regras novas com `--fail-on never`.

### Funciona com Cursor, VS Code, Windsurf ou Zed?

Sim. O `arbitra mcp` implementa MCP padrão em JSON-RPC 2.0 por stdio (versões `2024-11-05` a `2025-11-25`) e funciona em qualquer cliente MCP com um bloco `mcpServers` em JSON. Veja [Servidor MCP e agentes](./mcp-setup.md).

[Primeiros passos](./quickstart.md) · [Galeria de traits prontos](./starter-traits.md) · [Escrever um trait](./traits.md) · [Configurar o CI](./git-workflows.md) · [Entender a detecção](./detection.md)
