# Galeria de traits prontos

Dez traits em Markdown validados e prontos para uso, cobrindo segurança, fronteiras de arquitetura e confiabilidade em TypeScript, Rust, Go e Python. Cada regra abaixo vem diretamente de [`examples/traits/`](../../../examples/traits/) e passa em `arbitra validate`.

> [!TIP]
> Comece adotando **um único trait** baseado em um comentário que o time já repete em pull requests. Rode `arbitra check --diff --fail-on never` antes de bloquear o CI para calibrar os `paths` e confirmar a qualidade dos achados.

## Duas formas de adotar os traits

### Copiar um trait específico

Clique em **Copiar trait** (ou **Copiar comando**) em qualquer card abaixo, salve em `.agents/traits/<name>.md` e valide:

```sh
arbitra validate
arbitra check --diff --fail-on never
```

### Ou montar a galeria como camada compartilhada somente leitura

Compartilhe regras da organização e sobrescreva apenas o necessário no repositório em `arbitra.toml`:

```toml
trait_dirs = ["./examples/traits", ".agents/traits"]
```

Diretórios posteriores sobrescrevem regras com o mesmo `name`, e o `derive_trait` sempre grava apenas no último diretório.

## Explorar e copiar traits

<!-- STARTER_TRAITS_GALLERY -->

> [!NOTE]
> Prefira linters determinísticos (`eslint`, `oxlint`, `clippy`, `ruff`, `golangci-lint`) para padrões sintáticos exatos. Use traits do Arbitra para decisões de design, vazamentos semânticos (como `...body` levando uma senha ao log) e contratos arquiteturais que regras AST não capturam bem.

[Escrever um trait próprio](./traits.md) · [Configurar no GitHub Actions](./git-workflows.md) · [Conectar MCP](./mcp-setup.md)
