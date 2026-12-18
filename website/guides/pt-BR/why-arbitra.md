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

[Primeiros passos](./quickstart.md) · [Escrever um trait](./traits.md) · [Configurar o CI](./git-workflows.md) · [Entender a detecção](./detection.md)
