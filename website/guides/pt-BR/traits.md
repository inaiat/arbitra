# Como escrever traits

Cada trait descreve um critério de engenharia. Salve um arquivo Markdown por regra em `.agents/traits/` e revise as mudanças em pull requests.

## Formato do arquivo

O nome do arquivo deve corresponder ao campo `name`. Para `colocate-small-domain-errors.md`, use o seguinte cabeçalho YAML no início do arquivo.

```md
---
name: colocate-small-domain-errors
subject: Tipos de erro pequenos e específicos do domínio.
requirement: >-
  Defina erros pequenos junto às operações que os produzem,
  salvo quando dependências ou responsabilidades distintas
  justificarem um módulo separado.
applicability: Módulos do domínio.
purpose: Facilitar a leitura da operação e dos seus possíveis erros.
paths:
  - src/domain/**/*.ts
---

Um erro compartilhado entre vários módulos pode justificar um arquivo próprio.
```

### Campos do cabeçalho

| Campo           | Obrigatório | Uso                                                                            |
| --------------- | ----------- | ------------------------------------------------------------------------------ |
| `name`          | Sim         | Identificador único em kebab-case, até 80 caracteres e sem o prefixo `trait-`. |
| `subject`       | Sim         | Elemento, chamada ou padrão a examinar.                                        |
| `requirement`   | Sim         | Critério completo de avaliação.                                                |
| `purpose`       | Sim         | Motivo da regra. Coloque todas as obrigações em `requirement`.                 |
| `applicability` | Não         | Escopo e exceções. Se presente, precisa ter conteúdo.                          |
| `paths`         | Não         | Lista de padrões glob relativos ao projeto.                                    |
| `tier`          | Não         | `default` ou `fast` para [triagem opcional](./providers.md).                   |
| Corpo Markdown  | Não         | Exemplos e contexto adicional.                                                 |

> [!TIP]
> Mantenha cada trait atômico. O [derive_trait](./mcp-setup.md) pode separar regras compostas e analisar conflitos com o catálogo antes de propor a gravação. Quer exemplos prontos? Explore 10 regras copiáveis na [Galeria de traits prontos](./starter-traits.md).

## Diretórios e precedência

```toml
trait_dirs = [".agents/org-traits", ".agents/traits"]
```

Para nomes repetidos, vale a última definição. O `derive_trait` grava apenas no último diretório (`[repo]`). Os anteriores são compartilhados (`[shared]`). Use `arbitra list` para conferir a origem de cada regra.

## Exceções por arquivo

Insira um comentário antes do código, com dois-pontos e justificativa. A diretiva também aceita o prefixo legado `traits-ignore-file`.

```ts
// arbitra-ignore-file colocate-small-domain-errors: Contrato compartilhado entre pacotes.
```

```python
# arbitra-ignore-file typed-returns: Carregador dinâmico de plugins.
```

Comentários em bloco e HTML também são aceitos conforme a linguagem. A leitura para ao encontrar código, inclusive após um comentário na mesma linha. O analisador reconhece BOM, shebang e cabeçalhos de licença e distingue comentários de seletores CSS, diretivas C, atributos Rust e títulos Markdown.

## Gravações simultâneas

O Arbitra usa um bloqueio de diretório no Unix e `.arbitra/store.lock` nos demais sistemas. Ele confere o SHA-256 da versão analisada e prepara cada arquivo temporário antes da substituição atômica. Se a versão mudou, revise a proposta novamente.
