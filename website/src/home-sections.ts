export type HeroTab = "trait" | "source" | "output";
export type ProviderTab = "Codex CLI" | "Claude CLI" | "AGY CLI" | "TypeSafe Jev" | "Ollama / HTTP";
export type ClientTab = "Codex" | "Claude Code" | "Antigravity" | "GitHub CI";
export type AiTab = "derive" | "check" | "skill";
export type BenchTab = "context" | "cache" | "pairs";

export const encodeBase64Utf8 = (text: string): string => {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCodePoint(byte);
  }
  return btoa(binary);
};

const escapeHtml = (value: string): string =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

const CODE_TOKEN_RE =
  /(\/\/[^\n]*|\/\*[\s\S]*?\*\/|`(?:\\.|[^`\\])*`|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\b(?:import|export|from|type|interface|class|const|let|var|function|return|if|else|async|await|new|readonly|true|false|null)\b|\b(?:Date|Temporal|Promise|Request|Response|Clock|string|number|boolean)\b|\b\d+(?:\.\d+)?\b)/g;

const highlightTs = (code: string): string => {
  const tokens: string[] = [];
  let last = 0;
  for (const match of code.matchAll(CODE_TOKEN_RE)) {
    const index = match.index;
    if (index > last) tokens.push(escapeHtml(code.slice(last, index)));
    const text = match[0];
    const escaped = escapeHtml(text);
    if (text.startsWith("//") || text.startsWith("/*")) {
      tokens.push(`<span class="tok-com">${escaped}</span>`);
    } else if (text.startsWith("'") || text.startsWith('"') || text.startsWith("`")) {
      tokens.push(`<span class="tok-str">${escaped}</span>`);
    } else if (/^\d/.test(text)) {
      tokens.push(`<span class="tok-num">${escaped}</span>`);
    } else if (/^[A-Z]/.test(text) || /^(?:string|number|boolean)$/.test(text)) {
      tokens.push(`<span class="tok-type">${escaped}</span>`);
    } else {
      tokens.push(`<span class="tok-kw">${escaped}</span>`);
    }
    last = index + text.length;
  }
  if (last < code.length) tokens.push(escapeHtml(code.slice(last)));
  return tokens.join("");
};

const highlightToml = (code: string): string =>
  code
    .split("\n")
    .map((line) => {
      const trimmed = line.trim();
      if (trimmed.startsWith("#")) return `<span class="tok-com">${escapeHtml(line)}</span>`;
      if (trimmed === "---") return `<span class="tok-kw">${escapeHtml(line)}</span>`;
      if (/^\[[^\]]+\]$/.test(trimmed)) return `<span class="tok-type">${escapeHtml(line)}</span>`;
      const kv = /^(\s*)([A-Za-z0-9_.-]+)(\s*[:=]\s*)(.*)$/.exec(line);
      if (kv) {
        const [, indent = "", key = "", sep = "", val = ""] = kv;
        const coloredVal = escapeHtml(val)
          .replaceAll(/(&quot;[^&]*?&quot;)/g, '<span class="tok-str">$1</span>')
          .replaceAll(/\b(true|false)\b/g, '<span class="tok-kw">$1</span>')
          .replaceAll(/\b(\d+)\b/g, '<span class="tok-num">$1</span>');
        return `${escapeHtml(indent)}<span class="tok-type">${escapeHtml(key)}</span>${escapeHtml(sep)}${coloredVal}`;
      }
      return escapeHtml(line);
    })
    .join("\n");

const highlightShell = (code: string): string =>
  code
    .split("\n")
    .map((line) => {
      if (line.trim().startsWith("#")) return `<span class="tok-com">${escapeHtml(line)}</span>`;
      return escapeHtml(line)
        .replaceAll(/(&quot;[^&]*?&quot;)/g, '<span class="tok-str">$1</span>')
        .replaceAll(/\b(arbitra|npx|codex|claude|agy|export)\b/g, '<span class="tok-kw">$1</span>')
        .replaceAll(/(--[a-z0-9-]+(?==|\b))/g, '<span class="tok-type">$1</span>');
    })
    .join("\n");

const highlightJson = (code: string): string =>
  escapeHtml(code).replaceAll(
    /(&quot;(?:\\.|[^&\\]|&(?!quot;))*?&quot;)(\s*:)?|\b(true|false|null)\b|\b(-?\d+(?:\.\d+)?)\b/g,
    (match, str?: string, colon?: string, kw?: string, num?: string) => {
      if (str !== undefined) {
        return colon === undefined
          ? `<span class="tok-str">${str}</span>`
          : `<span class="tok-type">${str}</span>${colon}`;
      }
      if (kw !== undefined) return `<span class="tok-kw">${kw}</span>`;
      if (num !== undefined) return `<span class="tok-num">${num}</span>`;
      return match;
    },
  );

const highlightMarkdown = (code: string): string =>
  code
    .split("\n")
    .map((line) => {
      if (line.startsWith("## ")) return `<span class="tok-type">${escapeHtml(line)}</span>`;
      return escapeHtml(line).replaceAll(/(`[^`]+`)/g, '<span class="tok-str">$1</span>');
    })
    .join("\n");

const HERO_SNIPPETS: Readonly<
  Record<
    HeroTab,
    {
      readonly fileLabel: string;
      readonly badge: string;
      readonly badgePt: string;
      readonly tone: "typed" | "untyped";
      readonly raw: string;
      readonly render: () => string;
    }
  >
> = {
  source: {
    fileLabel: "src/routes/login.ts:9",
    badge: "Login handler",
    badgePt: "Rota de login",
    tone: "untyped",
    raw: `type LoginBody = { email: string, password: string }
type Logger = { warn(fields: object): void }

export function onLoginFailure(
  log: Logger,
  requestId: string,
  body: LoginBody,
) {
  log.warn({ requestId, ...body })
}`,
    render: () => highlightTs(HERO_SNIPPETS.source.raw).replace("...body", "<mark>...body</mark>"),
  },
  trait: {
    fileLabel: ".agents/traits/structured-logs-without-pii.md",
    badge: "Versioned trait",
    badgePt: "Trait versionado",
    tone: "typed",
    raw: `---
name: structured-logs-without-pii
subject: Application logs and error telemetry.
requirement: >-
  Do not log raw secrets, authorization headers, API keys, passwords, or
  sensitive personal identifiers. Log safe correlation IDs and
  redacted metadata instead.
purpose: Trace failures without exposing credentials.
paths:
  - src/**
---`,
    render: () => highlightToml(HERO_SNIPPETS.trait.raw),
  },
  output: {
    fileLabel: "arbitra check --diff",
    badge: "Verified quote",
    badgePt: "Citação verificada",
    tone: "typed",
    raw: `src/routes/login.ts:9  [VIOLATION 100%]  structured-logs-without-pii
  Spreading the login body into the warning logs
  the raw password and email address.
  > log.warn({ requestId, ...body })

  Suggested change — Replace the call with
  log.warn({ requestId }) to preserve failure
  correlation without exposing credentials.

1 finding(s) across 1 file(s).`,
    render: () =>
      escapeHtml(HERO_SNIPPETS.output.raw)
        .replaceAll(/(\[VIOLATION \d+%\])/g, '<span class="tok-num">$1</span>')
        .replaceAll(/([a-zA-Z0-9_./-]+\.[a-z]+:\d+)/g, '<span class="tok-str">$1</span>')
        .replaceAll(/(Suggested change — [^\n]+)/g, '<span class="tok-type">$1</span>'),
  },
};

export const renderHeroShowcase = (activeTab: HeroTab, pt: boolean): string => {
  const current = HERO_SNIPPETS[activeTab];
  const encoded = encodeBase64Utf8(current.raw);
  const demoTitle = pt ? "Como a senha foi parar no log?" : "Spot the password leak";
  return `
    <div class="hero-code-card">
      <button id="demo" class="demo-trigger" type="button" data-action="watch-demo" aria-haspopup="dialog" aria-controls="demo-dialog">
        <span class="demo-play" aria-hidden="true">▶︎</span>
        <span>
          <strong>${demoTitle}</strong>
          ${pt ? "Assistir à demonstração" : "Watch the demo"}
        </span>
        <time datetime="PT36S">0:36</time>
      </button>
      <dialog id="demo-dialog" class="modal-backdrop" aria-labelledby="demo-title">
        <div class="modal-card">
          <form method="dialog">
            <strong id="demo-title">${demoTitle}</strong>
            <button class="icon-btn" aria-label="${pt ? "Fechar vídeo" : "Close video"}">×</button>
          </form>
          <video controls playsinline preload="none" src="./arbitra-demo.mp4" aria-labelledby="demo-title">
            <track kind="captions" src="./arbitra-demo.en.vtt" srclang="en" label="English" ${pt ? "" : "default"}>
            <track kind="subtitles" src="./arbitra-demo.pt-BR.vtt" srclang="pt-BR" label="Português (Brasil)" ${pt ? "default" : ""}>
          </video>
        </div>
      </dialog>
      <div class="hero-code-head">
        <div class="seg-tabs hero-tabs" role="group" aria-label="${pt ? "Ver fluxo do Arbitra" : "Inspect Arbitra workflow"}">
          ${(
            [
              ["source", pt ? "1. Código" : "1. Source"],
              ["trait", "2. Trait"],
              ["output", pt ? "3. Resultado" : "3. Output"],
            ] as const
          )
            .map(
              ([key, label]) => `<button
                type="button"
                class="seg-tab ${activeTab === key ? "active" : ""}"
                aria-pressed="${String(activeTab === key)}"
                data-hero-tab="${key}"
              >${label}</button>`,
            )
            .join("")}
        </div>
        <div class="code-actions">
          <button class="code-btn code-btn-copy" type="button" data-copy="${encoded}">${pt ? "Copiar" : "Copy"}</button>
        </div>
      </div>
      <pre class="hero-pre"><code>${current.render()}</code></pre>
      <div class="hero-type-bar ${current.tone}">
        <span class="hero-type-badge">${pt ? current.badgePt : current.badge}</span>
        <code>${escapeHtml(current.fileLabel)}</code>
      </div>
    </div>
  `;
};

const PROVIDER_CONFIGS: Readonly<
  Record<ProviderTab, { readonly toml: string; readonly note: string }>
> = {
  "Codex CLI": {
    toml: `# Zero API keys — reuses \`codex login\` SSO session
[decision_model]
provider = "codex"
model = "gpt-5.4-mini"
effort = "low"

[language_model]
provider = "codex"`,
    note: "Runs in an ephemeral read-only sandbox with ARBITRA_NESTED=1.",
  },
  "Claude CLI": {
    toml: `# Zero API keys — reuses \`claude\` SSO login
[decision_model]
provider = "claude"
model = "haiku"
effort = "low"

[language_model]
provider = "claude"
model = "sonnet"`,
    note: 'Disables tools (--tools "") and user MCP configs (--strict-mcp-config).',
  },
  "AGY CLI": {
    toml: `# Zero API keys — reuses \`agy login\` SSO session
[decision_model]
provider = "agy"
effort = "low"

[language_model]
provider = "agy"
effort = "low"`,
    note: "Streams structured NDJSON with --disable-slash-commands and --json-schema.",
  },
  "TypeSafe Jev": {
    toml: `# Two-stage fast tier: Jev screens \`tier: fast\` traits, Codex verifies findings
[decision_model]
provider = "codex"
effort = "low"

[fast_decision_model]
enabled = true
provider = "openrouter-decisions"
model = "~typesafe/jev-latest"
api_key_env = "OPENROUTER_API_KEY"
concurrency = 16
verify_findings = true`,
    note: 'Or use provider = "typesafe" directly on api.typesafe.ai/v1/systemone.',
  },
  "Ollama / HTTP": {
    toml: `# Local Ollama or corporate OpenAI-compatible gateway
[decision_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen2.5-coder:14b"
strict_json_schema = false

[language_model]
provider = "openai-compatible"
base_url = "http://localhost:11434/v1"
model = "qwen2.5-coder:14b"
strict_json_schema = false`,
    note: `Supports custom headers with \${VAR} expansion and ARBITRA_ALLOWED_HOSTS.`,
  },
};

const CLIENT_SNIPPETS: Readonly<
  Record<
    ClientTab,
    {
      readonly code: string;
      readonly lang: "sh" | "yaml";
      readonly link: string;
      readonly linkLabel: string;
    }
  >
> = {
  Codex: {
    lang: "sh",
    code: `# Register once globally across all repositories
codex mcp add arbitra -- arbitra mcp

# Initialize traits & bundled skill in your repo
arbitra init
arbitra validate`,
    link: "#/docs/mcp-setup",
    linkLabel: "MCP server & multi-repo isolation",
  },
  "Claude Code": {
    lang: "sh",
    code: `# Register once globally across all repositories
claude mcp add arbitra -- arbitra mcp

# Check only uncommitted working-tree changes
arbitra check --diff --format human`,
    link: "#/docs/mcp-setup",
    linkLabel: "Approval & form elicitation flow",
  },
  Antigravity: {
    lang: "sh",
    code: `# Register once globally across all repositories
agy mcp add arbitra arbitra mcp

# Review staged index blobs before committing
arbitra check --staged --fail-on any`,
    link: "#/docs/mcp-setup",
    linkLabel: "Agent Skill & MCP setup",
  },
  "GitHub CI": {
    lang: "yaml",
    code: `# In a trusted pull_request job using the TypeSafe provider
- uses: actions/checkout@v6
  with:
    fetch-depth: 0
    persist-credentials: false

- uses: inaiat/arbitra-action@v1
  env:
    TYPESAFE_API_KEY: \${{ secrets.TYPESAFE_API_KEY }}
  with:
    fail-on: violation
    cache: false`,
    link: "#/docs/git-workflows",
    linkLabel: "Full GitHub Code Scanning guide",
  },
};

export const renderWorkbenchShowcase = (
  provider: ProviderTab,
  client: ClientTab,
  pt: boolean,
  expanded = false,
): string => {
  const prov = PROVIDER_CONFIGS[provider];
  const cli = CLIENT_SNIPPETS[client];
  const renderedClient = cli.lang === "yaml" ? highlightToml(cli.code) : highlightShell(cli.code);

  return `
    <section class="service-showcase" aria-labelledby="workbench-heading">
      <header class="section-head">
        <div>
          <h2 id="workbench-heading">${pt ? "Escolha o provedor para o seu fluxo de trabalho" : "Pick your backend. Keep your workflow."}</h2>
          <p class="section-sub">${pt ? "Use a sessão da sua CLI, o classificador TypeSafe Jev ou um modelo local com Ollama. Conecte o Arbitra ao agente ou ao CI." : "Use your existing SSO coding CLI with zero API keys, connect TypeSafe Jev for dedicated classification, or run completely local on Ollama — then plug into Codex, Claude Code, Antigravity, or CI."}</p>
        </div>
      </header>
      <div class="stack-workbench">
        <div class="stack-panes">
          <div class="stack-pane">
            <h3>${pt ? "Configure o <code>arbitra.toml</code>" : "Configure <code>arbitra.toml</code>"}</h3>
            <div class="seg-tabs" role="group" aria-label="${pt ? "Provedor do modelo" : "Model provider"}">
              ${(["Codex CLI", "Claude CLI", "AGY CLI", "TypeSafe Jev", "Ollama / HTTP"] as const)
                .map(
                  (name) =>
                    `<button type="button" class="seg-tab ${name === provider ? "active" : ""}" aria-pressed="${String(name === provider)}" data-provider="${name}">${name}</button>`,
                )
                .join("")}
            </div>
            <pre><code>${highlightToml(prov.toml)}</code></pre>
            <a href="#/docs/providers">${pt ? "Configurar o provedor" : escapeHtml(prov.note)} →</a>
          </div>
          <div class="stack-pane">
            <h3>${pt ? "Conecte seu agente ou CI" : "Connect your agent or CI"}</h3>
            <div class="seg-tabs" role="group" aria-label="${pt ? "Agente ou cliente de CI" : "Agent or CI client"}">
              ${(["Codex", "Claude Code", "Antigravity", "GitHub CI"] as const)
                .map(
                  (name) =>
                    `<button type="button" class="seg-tab ${name === client ? "active" : ""}" aria-pressed="${String(name === client)}" data-client="${name}">${name}</button>`,
                )
                .join("")}
            </div>
            <pre><code>${renderedClient}</code></pre>
            <a href="${cli.link}">${pt ? "Ver instruções" : escapeHtml(cli.linkLabel)} →</a>
          </div>
        </div>
        <dl class="route-responses" aria-label="${pt ? "Execução" : "Runtime guarantees"}">
          <div><dt>${pt ? "Uso do cache" : "Cache hit"}</dt><dd><samp>${pt ? "Sem chamadas ao modelo · o SQLite persiste ao reiniciar o MCP" : "0 model calls · persistent SQLite survives MCP restarts"}</samp></dd></div>
          <div><dt>${pt ? "Códigos de saída" : "Exit codes"}</dt><dd><samp>${pt ? "0 abaixo do limite · 1 limite atingido · 2 sem avaliações ou erro" : "0 clean · 1 findings · 2 zero assessments or error"}</samp></dd></div>
          <div><dt>${pt ? "Isolamento" : "Isolation"}</dt><dd><samp>${pt ? ".env por projeto · caminhos limitados a projectRoot" : "Per-project .env · strict projectRoot path boundary"}</samp></dd></div>
        </dl>
        <details class="stack-source" ${expanded ? "open" : ""}>
          <summary>${pt ? "Copiar configuração de" : "Copy setup for"} ${escapeHtml(provider)} + ${escapeHtml(client)}</summary>
          <div class="code-block">
            <div class="code-header">
              <span>arbitra.toml</span>
              <div class="code-actions"><button class="code-btn code-btn-copy" type="button" data-copy="${encodeBase64Utf8(prov.toml)}">${pt ? "Copiar" : "Copy"}</button></div>
            </div>
            <pre><code>${highlightToml(prov.toml)}</code></pre>
          </div>
          <div class="code-block">
            <div class="code-header">
              <span>${escapeHtml(client)}</span>
              <div class="code-actions"><button class="code-btn code-btn-copy" type="button" data-copy="${encodeBase64Utf8(cli.code)}">${pt ? "Copiar" : "Copy"}</button></div>
            </div>
            <pre><code>${renderedClient}</code></pre>
          </div>
        </details>
      </div>
    </section>
  `;
};

const AI_SNIPPETS: Readonly<
  Record<
    AiTab,
    { readonly fileLabel: string; readonly code: string; readonly render: () => string }
  >
> = {
  derive: {
    fileLabel: "MCP · derive_trait (preview → explicit approval)",
    code: `{
  "name": "derive_trait",
  "arguments": {
    "projectRoot": "/workspace/my-service",
    "proposedTrait": {
      "name": "use-injected-clock",
      "subject": "Wall-clock reads in routes.",
      "requirement": "Read the current time through the injected clock.",
      "purpose": "Keep tests deterministic.",
      "paths": ["src/routes/**/*.ts"]
    }
  }
}`,
    render: () => highlightJson(AI_SNIPPETS.derive.code),
  },
  check: {
    fileLabel: "MCP · check_traits (working-tree diff)",
    code: `{
  "name": "check_traits",
  "arguments": {
    "projectRoot": "/workspace/my-service",
    "diffBase": "HEAD",
    "include": ["src/**/*.ts"]
  }
}`,
    render: () => highlightJson(AI_SNIPPETS.check.code),
  },
  skill: {
    fileLabel: ".agents/skills/arbitra/SKILL.md",
    code: `## Arbitra agent contract
- Call \`derive_trait\` without \`approved: true\` first;
  never auto-approve trait writes or removals.
- Pass \`projectRoot\` with a global \`arbitra mcp\`.
- Run \`check_traits\` with \`diffBase: "HEAD"\` or
  \`staged: true\` after editing files.
- Check \`summary.status\`; 0 assessments != clean.`,
    render: () => highlightMarkdown(AI_SNIPPETS.skill.code),
  },
};

export const renderAiShowcase = (activeTab: AiTab, pt: boolean): string => {
  const snippet = AI_SNIPPETS[activeTab];
  const encoded = encodeBase64Utf8(snippet.code);
  return `
    <section class="ai-section" aria-labelledby="ai-heading">
      <header class="section-head">
        <div>
          <h2 id="ai-heading">${pt ? "Da conversa ao trait" : "From a conversation to a trait"}</h2>
          <p class="section-sub">${pt ? "O agente pode propor um trait via MCP. Você revisa as alterações antes de o Arbitra gravá-las." : "An agent can propose a trait through MCP. You review the changes before Arbitra saves them."}</p>
        </div>
        <div class="seg-tabs" role="group" aria-label="${pt ? "Fluxo MCP" : "MCP workflow"}">
          ${(
            [
              ["derive", "derive_trait"],
              ["check", "check_traits"],
              ["skill", "SKILL.md"],
            ] as const
          )
            .map(
              ([key, label]) =>
                `<button type="button" aria-pressed="${String(key === activeTab)}" class="seg-tab ${key === activeTab ? "active" : ""}" data-ai-tab="${key}">${label}</button>`,
            )
            .join("")}
        </div>
      </header>
      <dl class="review-chat">
        <dt>${pt ? "Você" : "You"}</dt>
        <dd>${pt ? "Use o relógio injetado nas rotas para controlarmos a hora nos testes." : "Use the injected clock in routes so we can control time in tests."}</dd>
        <dt>${pt ? "Agente" : "Agent"}</dt>
        <dd>${pt ? "Preparei a regra use-injected-clock para src/routes/**/*.ts. Confira a proposta antes de aprovar." : "I drafted use-injected-clock for src/routes/**/*.ts. Please review the proposal before approving it."}</dd>
        <dt>${pt ? "Você" : "You"}</dt>
        <dd>${pt ? "Revisei a proposta. Pode salvar o trait e verificar as rotas alteradas." : "I reviewed the proposal. Save the trait and check the changed routes."}</dd>
      </dl>
      <div class="ai-grid">
        <div class="code-block ai-code">
          <div class="code-header">
            <span>${escapeHtml(snippet.fileLabel)}</span>
            <div class="code-actions">
              <button class="code-btn code-btn-copy" type="button" data-copy="${encoded}">${pt ? "Copiar" : "Copy"}</button>
            </div>
          </div>
          <pre><code>${snippet.render()}</code></pre>
        </div>
        <div class="ai-card">
          <h3>${pt ? "Evidências para revisão" : "A finding the agent can verify"}</h3>
          <dl class="contract-fields">
            <div><dt>Trait</dt><dd><code>use-injected-clock</code></dd></div>
            <div><dt>${pt ? "Evidência" : "Evidence"}</dt><dd><code>${pt ? "linhas 25 e 34 verificadas com citações únicas" : "verified · lines 25 &amp; 34 (unique quotes)"}</code></dd></div>
            <div><dt>${pt ? "Resumo" : "Summary"}</dt><dd><code>${pt ? "findings · 1 avaliação · 0 inconclusivas" : "findings · 1 assessment · 0 inconclusive"}</code></dd></div>
          </dl>
          <p>${pt ? "O Arbitra confere cada citação na versão analisada. Com todas as avaliações em cache, o SQLite fornece os resultados sem novas chamadas ao modelo." : "Every quote is verified verbatim against the reviewed snapshot (with CRLF/LF ambiguity checks). On warm re-runs, SQLite serves the same verified findings with zero model calls."}</p>
          <div class="ai-actions">
            <a href="#/docs/mcp-setup">${pt ? "Configurar MCP" : "Set up MCP"}</a>
            <a href="#/docs/agents/skill">${pt ? "Ler SKILL.md" : "Read SKILL.md"}</a>
            <a href="./llms.txt">llms.txt</a>
          </div>
        </div>
      </div>
    </section>
  `;
};

interface BenchDataset {
  readonly metric: string;
  readonly takeaway: string;
  readonly description: string;
  readonly title: string;
  readonly unit: string;
  readonly setup: string;
  readonly source: string;
  readonly axisLabels: readonly [string, string, string];
  readonly axisMax: number;
  readonly result: { readonly label: string; readonly value: number; readonly display: string };
  readonly baseline: { readonly label: string; readonly value: number; readonly display: string };
}

const BENCH_DATASETS: Readonly<Record<BenchTab, BenchDataset>> = {
  context: {
    metric: "12 / 12",
    takeaway: "distant-context violations caught with zero false positives",
    description:
      "Across 26 labeled cases spanning TypeScript, JavaScript, Python, Rust, Go, and Java (12 violating files with 16 offending lines + 14 compliant controls including shadowing), Tree-sitter source.bindings resolved every distant import and alias without extra model calls.",
    title: "Violating files confirmed (distant imports & aliases)",
    unit: "Files confirmed out of 12 (higher is better)",
    setup:
      "26-case contextual suite · 16/16 exact verified lines · 0/14 false positives · 0 extra calls",
    source: "#/docs/benchmarks#2-distant-context-multi-occurrence-suite",
    axisLabels: ["0", "6", "12"],
    axisMax: 12,
    result: { label: "Arbitra (source.bindings + multi-evidence)", value: 12, display: "12 / 12" },
    baseline: { label: "Without distant bindings", value: 5, display: "5 / 12" },
  },
  cache: {
    metric: "5.6×",
    takeaway: "faster warm repeat runs with persistent SQLite caching",
    description:
      "On a 202-file production TypeScript service (11 traits, 365 assessments, identical Codex model), Arbitra's persistent SQLite cache cut warm re-checks by 5.6× and survived full MCP server restarts with 0 new model calls.",
    title: "Warm repeat check speed (relative to uncached server)",
    unit: "Speedup multiplier (higher is better)",
    setup: "202 TypeScript files · 365 assessments · persistent SQLite across MCP restarts",
    source: "#/docs/benchmarks#3-production-typescript-monorepo-202-files-365-assessments",
    axisLabels: ["0×", "3×", "6×"],
    axisMax: 6,
    result: { label: "Arbitra persistent SQLite cache", value: 5.6, display: "5.6×" },
    baseline: { label: "Baseline repeat run", value: 1, display: "1.0×" },
  },
  pairs: {
    metric: "100%",
    takeaway: "exact line verification on 100 real Python PR pairs",
    description:
      "Reproducible corpus of 200 snippets extracted from approved pull requests in pytest (#7852), Matplotlib (#24837), and pandas (#23592). Arbitra classified all 200 snippets accurately with 0 false positives, 0 misses, and 100/100 exact verified lines in 20 batched calls.",
    title: "Real PR migration pairs — exact verified lines",
    unit: "Violations localized to the exact target line (out of 100)",
    setup: "scripts/validate-real-pairs.py · SHA-256 verified diffs · 20 calls for 200 snippets",
    source: "#/docs/benchmarks#1-reproducible-100-pair-python-pr-benchmark",
    axisLabels: ["0", "50", "100"],
    axisMax: 100,
    result: { label: "Arbitra verified exact line matches", value: 100, display: "100 / 100" },
    baseline: { label: "False positives & misses", value: 0, display: "0 / 200" },
  },
};

export const renderBenchmarkShowcase = (activeTab: BenchTab, pt: boolean): string => {
  const data = BENCH_DATASETS[activeTab];
  const translation = {
    context: {
      takeaway: "arquivos com violações detectados",
      description:
        "Em 26 casos de seis linguagens, o Arbitra localizou as 16 linhas com violações sem falsos positivos nos 14 controles.",
      title: "Arquivos identificados",
      setup: "Imports e aliases distantes · 26 casos · nenhuma chamada adicional",
      result: "Com contexto distante",
      baseline: "Sem contexto distante",
    },
    cache: {
      takeaway: "mais rápido com o cache persistente",
      description:
        "No serviço TypeScript avaliado, o SQLite permitiu repetir a verificação sem chamadas ao modelo após reiniciar o servidor MCP.",
      title: "Velocidade relativa da revisão",
      setup: "202 arquivos TypeScript · 11 traits · 365 avaliações",
      result: "Com cache SQLite",
      baseline: "Sem cache",
    },
    pairs: {
      takeaway: "de acerto na localização das 100 violações",
      description:
        "O conjunto de teste inclui 100 pares de trechos anteriores e posteriores a mudanças em PRs do pytest, Matplotlib e pandas.",
      title: "Migrações de código Python",
      setup: "200 trechos · 20 chamadas · diffs verificados por SHA-256",
      result: "Linhas exatas",
      baseline: "Falsos positivos e violações perdidas",
    },
  }[activeTab];
  return `
    <section class="bench-section" aria-labelledby="bench-heading">
      <header class="section-head">
        <h2 id="bench-heading">${pt ? "Resultados em projetos reais" : "Measured on real codebases"}</h2>
        <div class="seg-tabs" role="group" aria-label="${pt ? "Cenário do benchmark" : "Benchmark workload"}">
          ${(
            [
              ["context", pt ? "Contexto distante" : "Distant context"],
              ["cache", pt ? "Cache ativo" : "Warm cache"],
              ["pairs", pt ? "100 pares de PRs" : "100 PR pairs"],
            ] as const
          )
            .map(
              ([key, label]) =>
                `<button type="button" aria-pressed="${String(key === activeTab)}" class="seg-tab ${key === activeTab ? "active" : ""}" data-bench-tab="${key}">${label}</button>`,
            )
            .join("")}
        </div>
      </header>
      <div class="bench-card">
        <div class="bench-comparison">
          <div class="bench-story">
            <h3><strong>${escapeHtml(data.metric)}</strong>${escapeHtml(pt ? translation.takeaway : data.takeaway)}</h3>
            <p>${escapeHtml(pt ? translation.description : data.description)}</p>
          </div>
          <figure class="bench-plot">
            <figcaption>${escapeHtml(pt ? translation.title : data.title)}<small>${pt ? "" : escapeHtml(data.unit)}</small></figcaption>
            ${[data.result, data.baseline]
              .map(
                (row) => `
              <div class="bench-series">
                <span>${escapeHtml(pt ? (row === data.result ? translation.result : translation.baseline) : row.label)}</span><b>${escapeHtml(row.display)}</b>
                <div class="bench-track" aria-hidden="true"><i style="width:${Math.max(row.value === 0 ? 0 : 3, (100 * row.value) / data.axisMax)}%"></i></div>
              </div>`,
              )
              .join("")}
            <div class="bench-axis" aria-hidden="true"><span>${data.axisLabels[0]}</span><span>${data.axisLabels[1]}</span><span>${data.axisLabels[2]}</span></div>
          </figure>
        </div>
        <footer class="bench-footer">
          <span>${escapeHtml(pt ? translation.setup : data.setup)}</span>
          <a href="${pt ? "#/docs/benchmarks" : data.source}">${pt ? "Ver metodologia e reproduzir →" : "View methodology &amp; reproduce →"}</a>
        </footer>
      </div>
    </section>
  `;
};

export const renderBottomCta = (repoUrl: string, pt: boolean): string => `
  <section class="home-cta">
    <div>
      <h2>${pt ? "Transforme comentários de revisão em verificações." : "Turn code-review feedback into verified checks."}</h2>
      <p>${pt ? "Crie seu primeiro trait em <code>.agents/traits/</code> com a sessão do Codex, Claude Code ou Antigravity." : "Initialize <code>.agents/traits/</code> in two minutes — zero API keys required with Codex, Claude Code, or Antigravity."}</p>
    </div>
    <div class="home-cta-actions">
      <a class="btn btn-primary" href="#/docs/quickstart">${pt ? "Começar em 2 minutos →" : "Start in 2 minutes →"}</a>
      <a class="home-text-link" href="${escapeHtml(repoUrl)}" target="_blank" rel="noopener noreferrer">${pt ? "Ver no GitHub" : "View on GitHub"}</a>
    </div>
  </section>
`;
