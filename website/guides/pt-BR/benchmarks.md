# Benchmarks e validação

Os resultados abaixo descrevem três experimentos com conjuntos de dados diferentes. A qualidade pode variar conforme o modelo, a linguagem e as regras.

## 1. Cem pares de alterações em Python

O [script de validação](../../../scripts/validate-real-pairs.py) extrai 200 trechos de três PRs públicos aprovados e verifica os diffs por SHA-256. Cada par contém o código anterior e o posterior à mudança. A ordenação usa o hash do conteúdo e o modelo não recebe os rótulos esperados.

| Projeto    | PR     | Migração                                                      | Pares |
| ---------- | ------ | ------------------------------------------------------------- | ----- |
| pytest     | #7852  | `.format` para f-strings                                      | 42    |
| Matplotlib | #24837 | `.format` para f-strings                                      | 18    |
| pandas     | #23592 | `tm.assert_raises_regex` para `pytest.raises(..., match=...)` | 40    |

Com o mesmo modelo Codex, houve 200 decisões corretas, sendo 100 violações e 100 casos conformes. As 100 linhas foram verificadas em 20 chamadas com `--batch-size 10`. Nenhum caso ficou inconclusivo.

### Como reproduzir

```sh
python3 scripts/validate-real-pairs.py > corpus.json
python3 scripts/validate-real-pairs.py --model "$CODEX_MODEL" --arbitra target/release/arbitra > results.json
```

> Os rótulos foram inferidos das mudanças aprovadas em cada PR. Não houve anotação independente de cada trecho. O resultado se limita às migrações avaliadas.

## 2. Contexto distante e múltiplas ocorrências

A suíte reúne 26 casos de TypeScript, JavaScript, Python, Rust, Go e Java. São 12 arquivos com violações e 14 controles, incluindo nomes locais que ocultam declarações externas.

| Métrica                          | Com `source.bindings` e várias evidências | Sem contexto distante |
| -------------------------------- | ----------------------------------------- | --------------------- |
| Arquivos com violação detectados | 12/12                                     | 5/12                  |
| Linhas exatas verificadas        | 16/16                                     | 5/16                  |
| Falsos positivos                 | 0/14                                      | 0/14                  |
| Chamadas adicionais              | 0                                         | 0                     |

## 3. Serviço TypeScript em produção

O teste cobriu 202 arquivos, 11 traits e 365 avaliações com o mesmo modelo Codex. O Arbitra localizou as seis ocorrências em três arquivos, incluindo as linhas 25 e 34 de `readiness.route.ts`. Os nove controles de regressão passaram e nenhum resultado ficou inconclusivo.

Repetições com cache foram 5,6 vezes mais rápidas que a referência sem cache. Após reiniciar o servidor MCP, o SQLite permitiu repetir a revisão sem chamadas ao modelo.
