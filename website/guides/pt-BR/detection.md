# Detecção e evidências

O Arbitra combina trechos de código, contexto de imports e regras aplicáveis. A validação da localização é separada do julgamento do modelo.

## Etapas da avaliação

```mermaid
flowchart LR
  Select["1. Seleção<br/>Caminhos, glob, diff ou índice"]
  Chunk["2. Tree-sitter<br/>Trechos e linhas vizinhas"]
  Bind["3. Contexto<br/>Imports e aliases"]
  Eval["4. Avaliação<br/>Lotes e cache SQLite"]
  Verify["5. Evidências<br/>Citações únicas e linhas"]
  Report["6. Relatório<br/>CLI · JSON · MCP · SARIF · HTML"]
  Select -->|"Código UTF-8"| Chunk
  Chunk -->|"Nomes usados"| Bind
  Bind -->|"Trechos sem cache"| Eval
  Eval -->|"Citações"| Verify
  Verify -->|"Resultados"| Report
```

## Divisão com Tree-sitter

Cada linha pertence a um único intervalo de revisão, de `reviewStartLine` a `reviewEndLine`. A meta padrão é de 200 linhas. Mais 12 linhas de cada lado fornecem contexto em `contextBefore` e `contextAfter`.

O Tree-sitter procura preservar funções, classes e instruções em TypeScript, TSX, JavaScript, JSX, Python, Rust, Go e Java. Para outros arquivos ou estruturas grandes, valem os limites de linhas e bytes. Um trecho final curto pode ser incorporado ao anterior.

## Imports e aliases distantes

Imagine que a linha 250 chama `emit()`, a linha 2 importa `send as dispatch` e a linha 3 define `const emit = dispatch`. O campo `source.bindings` pode fornecer as duas declarações ao modelo.

O Arbitra busca imports e atribuições curtas no nível do módulo e segue os aliases usados. O limite é de 3 KiB e `context_lines` linhas, respeitando o orçamento restante. Em Go, imports agrupados também são considerados. Nomes locais podem ocultar declarações anteriores. Defina `execution.context_lines = 0` para desligar esse recurso e as linhas vizinhas.

## Verificação das citações

O modelo pode fornecer `evidence`, `suggestion` e `additionalEvidence`. Cada citação é comparada com a versão analisada, normalizando finais de linha CRLF e LF.

| Estado        | Significado                                   | Localização                   |
| ------------- | --------------------------------------------- | ----------------------------- |
| `verified`    | A citação aparece uma única vez no intervalo. | Linhas exatas e região SARIF. |
| `ambiguous`   | A citação se repete.                          | Trecho ou arquivo no SARIF.   |
| `unmatched`   | O texto não foi encontrado.                   | Trecho ou arquivo no SARIF.   |
| `unavailable` | O modelo não forneceu citação.                | Trecho ou arquivo no SARIF.   |

Uma avaliação pode encontrar várias ocorrências independentes. O Arbitra agrupa instruções que formam uma só violação e elimina duplicatas por trait e linha final. Uma violação tem precedência sobre um resultado inconclusivo. Confirme a revisão do arquivo antes de publicar uma anotação.

## Triagem opcional

Com `[fast_decision_model]` ativo, traits com `tier: fast` usam lotes com concorrência própria. Resultados `compliant` e `not-applicable` vão para o cache. Com `verify_findings = true`, o modelo principal confirma possíveis violações e resultados inconclusivos. Se a triagem estiver desativada ou faltar a chave HTTP necessária, o modelo principal assume a avaliação.

## Chave do cache

Vários traits podem compartilhar uma chamada ao modelo. O cache SQLite usa uma chave por trait e trecho, calculada a partir dos itens abaixo.

1. Versão do esquema (`arbitra-eval-v1`).
2. Provedor, endereço, modelo, modo de esquema, comando e esforço de raciocínio.
3. Caminho do arquivo e posições `start_line`, `review_start` e `review_end`.
4. SHA-256 do trait, exceto `tier`, e contexto opcional `circumstances`.
5. Código completo do trecho, linhas vizinhas e declarações de `source.bindings`.

Um commit novo por si só não invalida a avaliação. Uma edição que desloca linhas ou modifica um import pode afetar mais de um trecho.
