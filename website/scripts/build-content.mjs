import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const scriptsDir = dirname(fileURLToPath(import.meta.url));
const websiteDir = resolve(scriptsDir, "..");
const repoRoot = resolve(websiteDir, "..");

const readCargoVersion = () => {
  const raw = readFileSync(join(repoRoot, "Cargo.toml"), "utf8");
  const match = /^version\s*=\s*"([^"]+)"/m.exec(raw);
  return match?.[1] ?? "0.1.0";
};

const version = readCargoVersion();
const githubRepo = (process.env.GITHUB_REPOSITORY || "inaiat/arbitra").trim();
const [owner = "inaiat", repoName = "arbitra"] = githubRepo.split("/");
const repoUrl = `https://github.com/${owner}/${repoName}`;
const siteUrl = `https://${owner}.github.io/${repoName}/`;

const SECTIONS = [
  {
    group: "Getting Started",
    pages: [
      { slug: "why-arbitra", title: "Why Arbitra?", source: "website/guides/why-arbitra.md" },
      { slug: "quickstart", title: "Quickstart", source: "website/guides/quickstart.md" },
      { slug: "traits", title: "Writing Traits", source: "website/guides/traits.md" },
      {
        slug: "starter-traits",
        title: "Starter Traits Gallery",
        source: "website/guides/starter-traits.md",
      },
      { slug: "git-workflows", title: "Git Diffs & CI", source: "website/guides/git-workflows.md" },
    ],
  },
  {
    group: "Configuration & Providers",
    pages: [
      {
        slug: "configuration",
        title: "Configuration (arbitra.toml)",
        source: "website/guides/configuration.md",
      },
      { slug: "providers", title: "Providers & Security", source: "website/guides/providers.md" },
    ],
  },
  {
    group: "How It Works",
    pages: [
      { slug: "detection", title: "Detection & Evidence", source: "website/guides/detection.md" },
      {
        slug: "benchmarks",
        title: "Benchmarks & Validation",
        source: "website/guides/benchmarks.md",
      },
    ],
  },
  {
    group: "Coding Agents & MCP",
    pages: [
      { slug: "mcp-setup", title: "MCP Server & Agents", source: "website/guides/mcp-setup.md" },
      { slug: "agents/skill", title: "Agent Skill (SKILL.md)", source: "skills/arbitra/SKILL.md" },
      {
        slug: "agents/prune",
        title: "Catalog Audit Skill (arbitra-prune)",
        source: "skills/arbitra-prune/SKILL.md",
      },
      { slug: "agents/llms", title: "llms.txt Index", source: "llms.txt" },
    ],
  },
  {
    group: "Reference",
    pages: [
      { slug: "cli", title: "CLI Reference", source: "website/guides/cli.md" },
      { slug: "overview", title: "Project Overview", source: "README.md" },
    ],
  },
];

const ptGroups = {
  "Getting Started": "Introdução",
  "Configuration & Providers": "Configuração e provedores",
  "How It Works": "Como funciona",
  "Coding Agents & MCP": "Agentes e MCP",
  Reference: "Referência",
};

const ptTitles = {
  "why-arbitra": "Por que usar o Arbitra?",
  quickstart: "Primeiros passos",
  traits: "Como escrever traits",
  "starter-traits": "Galeria de traits prontos",
  "git-workflows": "Git e integração contínua",
  configuration: "Configuração",
  providers: "Provedores e segurança",
  detection: "Detecção e evidências",
  benchmarks: "Benchmarks e validação",
  "mcp-setup": "Servidor MCP e agentes",
  cli: "Referência da CLI",
  "agents/skill": "Skill do agente (EN)",
  "agents/prune": "Auditoria do catálogo (EN)",
  "agents/llms": "Índice llms.txt (EN)",
  overview: "README do projeto (EN)",
};

const ptSections = SECTIONS.map(({ group, pages }) => ({
  group: ptGroups[group],
  pages: pages.map(({ slug, source }) => ({
    slug,
    title: ptTitles[slug],
    source: source.replace("website/guides/", "website/guides/pt-BR/"),
  })),
}));

const STARTER_TRAITS_CATALOG = [
  {
    name: "structured-logs-without-pii",
    category: "security",
    lang: "any",
    featured: true,
    summaryEn: "Prevent passwords, tokens, authorization headers, and raw login bodies from reaching logs.",
    summaryPt: "Impede que senhas, tokens, cabeçalhos de autenticação e payloads brutos cheguem aos logs.",
  },
  {
    name: "parameterized-sql-queries",
    category: "security",
    lang: "any",
    featured: false,
    summaryEn: "Require bound SQL parameters instead of string interpolation or concatenation.",
    summaryPt: "Exige parâmetros vinculados em consultas SQL em vez de interpolação ou concatenação de strings.",
  },
  {
    name: "validate-boundaries-before-domain",
    category: "security",
    lang: "typescript",
    featured: false,
    summaryEn: "Validate untrusted request payloads at HTTP boundaries before entering domain logic.",
    summaryPt: "Valida payloads externos nas bordas HTTP antes de passar valores para o domínio.",
  },
  {
    name: "domain-language-ports",
    category: "architecture",
    lang: "typescript",
    featured: false,
    summaryEn: "Keep ORM, SDK, and framework types confined to adapters instead of domain ports.",
    summaryPt: "Mantém tipos de ORM, SDK e frameworks isolados nos adaptadores, longe das portas de domínio.",
  },
  {
    name: "colocate-small-domain-errors",
    category: "architecture",
    lang: "any",
    featured: false,
    summaryEn: "Keep small domain error types beside the operations that produce them.",
    summaryPt: "Mantém pequenos tipos de erro junto às operações de domínio que os produzem.",
  },
  {
    name: "use-injected-clock",
    category: "reliability",
    lang: "typescript",
    featured: false,
    summaryEn: "Read wall-clock time via an injected clock so route and service tests stay deterministic.",
    summaryPt: "Lê a hora atual via relógio injetado para manter testes de rotas e serviços determinísticos.",
  },
  {
    name: "explicit-outbound-timeouts",
    category: "reliability",
    lang: "any",
    featured: false,
    summaryEn: "Require explicit timeouts or deadlines on outbound HTTP, RPC, and API client calls.",
    summaryPt: "Exige timeouts ou deadlines explícitos em chamadas de rede externas (HTTP, RPC e APIs).",
  },
  {
    name: "no-unwrap-in-production-rust",
    category: "reliability",
    lang: "rust",
    featured: false,
    summaryEn: "Avoid panicking .unwrap() and .expect() in non-test Rust production paths.",
    summaryPt: "Evita .unwrap() e .expect() que causam panic em código Rust de produção fora de testes.",
  },
  {
    name: "propagate-context-go",
    category: "reliability",
    lang: "go",
    featured: false,
    summaryEn: "Propagate caller context.Context instead of spawning context.Background() mid-request.",
    summaryPt: "Propaga o context.Context do chamador em vez de criar context.Background() no meio da requisição.",
  },
  {
    name: "explicit-exception-narrowing-python",
    category: "reliability",
    lang: "python",
    featured: false,
    summaryEn: "Catch specific exception types and never silently swallow broad exceptions in Python.",
    summaryPt: "Captura exceções específicas e impede blocos amplos que silenciam erros em Python.",
  },
];

const slugByAbsPath = new Map([
  ...[...SECTIONS, ...ptSections].flatMap(({ pages }) =>
    pages.map(({ source, slug }) => [resolve(repoRoot, source), slug]),
  ),
  [resolve(repoRoot, "examples/README.md"), "starter-traits"],
]);

const escapeHtml = (value) =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

const slugify = (text) =>
  text
    .toLowerCase()
    .normalize("NFD")
    .replaceAll(/\p{M}/gu, "")
    .replaceAll(/`([^`]+)`/g, "$1")
    .replaceAll(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replaceAll(/[^\p{L}\p{N}\s-]/gu, "")
    .trim()
    .replaceAll(/\s+/g, "-");

const stripMarkdown = (text) =>
  text
    .replaceAll(/```[\s\S]*?```/g, " ")
    .replaceAll(/\[!\[([^\]]*)\]\([^)]+\)\]\([^)]+\)/g, "$1")
    .replaceAll(/!?\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replaceAll(
      /`([^`]+)`|\*\*([^*]+)\*\*|~~([^~]+)~~|<br\s*\/?>/g,
      (_, code, bold, deleted) => code ?? bold ?? deleted ?? " ",
    )
    .replaceAll(/(^|[\s(])_([^_\n]+)_(?=[\s).,;:!?]|$)/g, "$1$2")
    .replaceAll(/(^|[\s(])\*([^*\n]+)\*(?=[\s).,;:!?]|$)/g, "$1$2")
    .replaceAll(/\s+/g, " ")
    .trim();

const stripFrontmatter = (source) => {
  if (!source.startsWith("---\n")) return source;
  const end = source.indexOf("\n---\n", 4);
  return end === -1 ? source : source.slice(end + 5);
};

const highlightCodeTokens = (code, pattern) => {
  const tokens = [];
  let last = 0;
  for (const match of code.matchAll(pattern)) {
    const index = match.index ?? 0;
    if (index > last) {
      tokens.push(escapeHtml(code.slice(last, index)));
    }
    const text = match[0];
    const escaped = escapeHtml(text);
    if (text.startsWith("//") || text.startsWith("/*") || text.startsWith("#")) {
      tokens.push(`<span class="tok-com">${escaped}</span>`);
    } else if (text.startsWith("'") || text.startsWith('"') || text.startsWith("`")) {
      tokens.push(`<span class="tok-str">${escaped}</span>`);
    } else if (/^\d/.test(text)) {
      tokens.push(`<span class="tok-num">${escaped}</span>`);
    } else if (
      /^[A-Z]/.test(text) ||
      /^(?:string|number|boolean|never|unknown|str|usize|bool|int|float|dict|list|tuple)$/.test(text)
    ) {
      tokens.push(`<span class="tok-type">${escaped}</span>`);
    } else {
      tokens.push(`<span class="tok-kw">${escaped}</span>`);
    }
    last = index + text.length;
  }
  if (last < code.length) {
    tokens.push(escapeHtml(code.slice(last)));
  }
  return tokens.join("");
};

const CODE_RE =
  /(\/\/[^\n]*|\/\*[\s\S]*?\*\/|`(?:\\.|[^`\\])*`|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\b(?:import|export|from|type|interface|class|extends|implements|const|let|mut|var|function|fn|pub|use|mod|trait|where|struct|enum|impl|match|return|if|else|for|while|switch|case|default|break|continue|async|await|new|throw|try|catch|finally|readonly|as|in|of|void|package|func|defer|go|chan|select|true|false|null|undefined|None|Some|Ok|Err|self|Self)\b|\b(?:Date|Temporal|Promise|Error|Map|Set|Array|Record|String|Number|Result|Option|Context|TraitDoc|CheckParams|Evidence|string|number|boolean|never|unknown|str|usize|bool)\b|\b\d+(?:_\d+)*(?:\.\d+)?\b)/g;

const PYTHON_RE =
  /(#[^\n]*|"""[\s\S]*?"""|'''[\s\S]*?'''|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\b(?:def|class|import|from|as|return|if|elif|else|for|while|break|continue|try|except|finally|raise|with|yield|lambda|pass|and|or|not|is|in|async|await|True|False|None)\b|\b(?:Exception|ValueError|TypeError|RuntimeError|str|int|float|bool|dict|list|tuple)\b|\b\d+(?:_\d+)*(?:\.\d+)?\b)/g;

const highlightJson = (code) =>
  escapeHtml(code).replaceAll(
    /(&quot;(?:\\.|[^&\\]|&(?!quot;))*?&quot;)(\s*:)?|\b(true|false|null)\b|\b(-?\d+(?:\.\d+)?)\b/g,
    (match, str, colon, kw, num) => {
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

const highlightTomlYaml = (code) =>
  code
    .split("\n")
    .map((line) => {
      const trimmed = line.trim();
      if (trimmed.startsWith("#")) {
        return `<span class="tok-com">${escapeHtml(line)}</span>`;
      }
      if (trimmed === "---") {
        return `<span class="tok-kw">${escapeHtml(line)}</span>`;
      }
      if (/^\[[^\]]+\]$/.test(trimmed)) {
        return `<span class="tok-type">${escapeHtml(line)}</span>`;
      }
      const kv = /^(\s*)([A-Za-z0-9_.-]+)(\s*[:=]\s*)(.*)$/.exec(line);
      if (kv) {
        const [, indent, key, sepPart, val] = kv;
        const coloredVal = escapeHtml(val)
          .replaceAll(/(&quot;[^&]*?&quot;)/g, '<span class="tok-str">$1</span>')
          .replaceAll(/\b(true|false)\b/g, '<span class="tok-kw">$1</span>')
          .replaceAll(/\b(\d+)\b/g, '<span class="tok-num">$1</span>');
        return `${escapeHtml(indent)}<span class="tok-type">${escapeHtml(key)}</span>${escapeHtml(sepPart)}${coloredVal}`;
      }
      return escapeHtml(line).replaceAll(/(&quot;[^&]*?&quot;)/g, '<span class="tok-str">$1</span>');
    })
    .join("\n");

const highlightMarkdownCode = (code) => {
  const lines = code.split("\n");
  let inFrontmatter = false;
  let closedFrontmatter = false;
  return lines
    .map((line, index) => {
      const trimmed = line.trim();
      if (index === 0 && trimmed === "---") {
        inFrontmatter = true;
        return `<span class="tok-kw">${escapeHtml(line)}</span>`;
      }
      if (inFrontmatter && !closedFrontmatter) {
        if (trimmed === "---") {
          inFrontmatter = false;
          closedFrontmatter = true;
          return `<span class="tok-kw">${escapeHtml(line)}</span>`;
        }
        return highlightTomlYaml(line);
      }
      if (/^#{1,6}\s/.test(trimmed)) {
        return `<span class="tok-type">${escapeHtml(line)}</span>`;
      }
      if (/^\s*[-*+]\s/.test(line)) {
        return escapeHtml(line)
          .replace(/^(\s*[-*+])(\s)/, '<span class="tok-kw">$1</span>$2')
          .replaceAll(/(`[^`]+`)/g, '<span class="tok-str">$1</span>');
      }
      return escapeHtml(line).replaceAll(/(`[^`]+`)/g, '<span class="tok-str">$1</span>');
    })
    .join("\n");
};

const highlightShell = (code) =>
  code
    .split("\n")
    .map((line) => {
      if (line.trim().startsWith("#")) {
        return `<span class="tok-com">${escapeHtml(line)}</span>`;
      }
      const escaped = escapeHtml(line);
      return escaped.replaceAll(
        /(&quot;(?:\\.|[^&\\]|&(?!quot;))*?&quot;|&#39;[^']*?&#39;|'[^']*?')|(^|(?:&&|\|\||;|\||\$\()\s*)(arbitra|cargo|npm|npx|pnpm|vp|vpx|codex|claude|agy|python3|export|git|mkdir|cp)\b|(^|\s)(--?[a-zA-Z0-9][a-zA-Z0-9-]*(?==|\s|$))/g,
        (match, str, cmdPre, cmd, flagPre, flag) => {
          if (str !== undefined) return `<span class="tok-str">${str}</span>`;
          if (cmd !== undefined) return `${cmdPre}<span class="tok-kw">${cmd}</span>`;
          if (flag !== undefined) return `${flagPre}<span class="tok-type">${flag}</span>`;
          return match;
        },
      );
    })
    .join("\n");

const highlightCss = (code) =>
  code
    .split("\n")
    .map((line) => {
      const trimmed = line.trim();
      if (trimmed.startsWith("/*") || trimmed.endsWith("*/")) {
        return `<span class="tok-com">${escapeHtml(line)}</span>`;
      }
      const prop = /^(\s*)([a-z-]+)(\s*:\s*)(.+?)(;?)$/.exec(line);
      if (prop) {
        const [, indent, key, colon, val, semi] = prop;
        return `${escapeHtml(indent)}<span class="tok-type">${escapeHtml(key)}</span>${escapeHtml(colon)}<span class="tok-str">${escapeHtml(val)}</span>${escapeHtml(semi)}`;
      }
      return escapeHtml(line).replace(/^(\s*[.#]?[A-Za-z0-9_-]+)/, '<span class="tok-kw">$1</span>');
    })
    .join("\n");

const highlightHtml = (code) =>
  escapeHtml(code)
    .replaceAll(/(&lt;!--[\s\S]*?--&gt;)/g, '<span class="tok-com">$1</span>')
    .replaceAll(/(&lt;\/?[a-zA-Z!][a-zA-Z0-9-]*)/g, '<span class="tok-kw">$1</span>')
    .replaceAll(/(&quot;[^&]*?&quot;)/g, '<span class="tok-str">$1</span>');

const highlightDiff = (code) =>
  code
    .split("\n")
    .map((line) => {
      const escaped = escapeHtml(line);
      if (line.startsWith("+") && !line.startsWith("+++")) {
        return `<span class="tok-add">${escaped}</span>`;
      }
      if (line.startsWith("-") && !line.startsWith("---")) {
        return `<span class="tok-del">${escaped}</span>`;
      }
      if (line.startsWith("@@")) {
        return `<span class="tok-type">${escaped}</span>`;
      }
      return escaped;
    })
    .join("\n");

const decodeEntities = (value) =>
  value
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&")
    .replaceAll("&quot;", '"');

const renderMermaidFlowchart = (code) => {
  const lines = code
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && !line.startsWith("flowchart"));
  const nodes = [];
  const edges = [];

  for (const line of lines) {
    const nodeMatch = /^([A-Za-z0-9_]+)\["([\s\S]+)"\]$/.exec(line);
    if (nodeMatch) {
      const parts = nodeMatch[2]
        .split(/<br\s*\/?>/iu)
        .map((part) => decodeEntities(part.replaceAll(/<\/?b>/giu, "").trim()))
        .filter((part) => part.length > 0);
      nodes.push({ id: nodeMatch[1], title: parts[0] ?? nodeMatch[1], details: parts.slice(1) });
      continue;
    }
    const edgeMatch = /^([A-Za-z0-9_]+)\s*-->\|"([^"]+)"\|\s*([A-Za-z0-9_]+)$/.exec(line);
    if (edgeMatch) {
      edges.push({
        from: edgeMatch[1],
        label: decodeEntities(edgeMatch[2]),
        to: edgeMatch[3],
      });
    }
  }

  if (nodes.length === 0) return undefined;
  const nodeById = new Map(nodes.map((n) => [n.id, n]));
  const cards = nodes
    .map(
      (node) => `
      <div class="mermaid-node">
        <strong>${escapeHtml(node.title)}</strong>
        ${node.details.map((line) => `<span>${escapeHtml(line)}</span>`).join("")}
      </div>`,
    )
    .join("");
  const transitions =
    edges.length === 0
      ? ""
      : `<div class="mermaid-edges">${edges
          .map((edge) => {
            const fromTitle = nodeById.get(edge.from)?.title ?? edge.from;
            const toTitle = nodeById.get(edge.to)?.title ?? edge.to;
            return `<span class="mermaid-edge"><code>${escapeHtml(fromTitle)}</code> → <em>${escapeHtml(edge.label)}</em> → <code>${escapeHtml(toTitle)}</code></span>`;
          })
          .join("")}</div>`;

  return `<figure class="mermaid-flow" aria-label="Architecture flow"><div class="mermaid-nodes">${cards}</div>${transitions}</figure>`;
};

const highlightCode = (code, lang) => {
  const normalized = (lang || "").toLowerCase();
  if (
    [
      "ts",
      "tsx",
      "mts",
      "js",
      "jsx",
      "mjs",
      "typescript",
      "javascript",
      "rust",
      "rs",
      "go",
      "java",
    ].includes(normalized)
  ) {
    return highlightCodeTokens(code, CODE_RE);
  }
  if (normalized === "py" || normalized === "python") {
    return highlightCodeTokens(code, PYTHON_RE);
  }
  if (normalized === "json" || normalized === "jsonc") {
    return highlightJson(code);
  }
  if (["toml", "yaml", "yml"].includes(normalized)) {
    return highlightTomlYaml(code);
  }
  if (normalized === "md" || normalized === "markdown") {
    return highlightMarkdownCode(code);
  }
  if (["sh", "bash", "shell", "zsh"].includes(normalized)) {
    return highlightShell(code);
  }
  if (normalized === "css") {
    return highlightCss(code);
  }
  if (normalized === "html" || normalized === "xml") {
    return highlightHtml(code);
  }
  if (normalized === "diff") {
    return highlightDiff(code);
  }
  return escapeHtml(code);
};

const resolveLink = (href, sourceFileAbs) => {
  if (/^(?:https?:|mailto:)/i.test(href)) {
    if (href === siteUrl) return "#/";
    if (href.startsWith(`${siteUrl}#`)) return href.slice(siteUrl.length);
    if (href.startsWith(`${siteUrl}?`)) return href.slice(siteUrl.length);
    const ghPrefix = `${repoUrl}/blob/main/`;
    const rawPrefix = `https://raw.githubusercontent.com/${owner}/${repoName}/main/`;
    for (const prefix of [ghPrefix, rawPrefix]) {
      if (href.startsWith(prefix)) {
        const rest = href.slice(prefix.length);
        const [filePart, anchor] = rest.split("#");
        const abs = resolve(repoRoot, filePart);
        const targetSlug = slugByAbsPath.get(abs);
        if (targetSlug !== undefined) {
          return `#/docs/${targetSlug}${anchor ? `#${anchor}` : ""}`;
        }
      }
    }
    return href;
  }
  if (href.startsWith("#")) {
    const slug = slugByAbsPath.get(sourceFileAbs);
    return slug === undefined || href.startsWith("#/") ? href : `#/docs/${slug}${href}`;
  }
  const [pathPart, anchor] = href.split("#");
  const abs = resolve(dirname(sourceFileAbs), pathPart);
  const targetSlug = slugByAbsPath.get(abs);
  if (targetSlug !== undefined) {
    return `#/docs/${targetSlug}${anchor ? `#${anchor}` : ""}`;
  }
  if (!existsSync(abs)) {
    throw new Error(
      `Broken relative documentation link in ${relative(repoRoot, sourceFileAbs)}: ${href}`,
    );
  }
  const rel = relative(repoRoot, abs).split(sep).join("/");
  return `${repoUrl}/blob/main/${rel}${anchor ? `#${anchor}` : ""}`;
};

const isUnsafeScheme = (rawUrl, allowedSchemes) => {
  const cleaned = rawUrl.replaceAll(/[\u0000-\u0020]+/g, "");
  const schemeMatch = /^([a-z][a-z0-9+.-]*):/i.exec(cleaned);
  if (!schemeMatch) return false;
  return !allowedSchemes.has(schemeMatch[1].toLowerCase());
};

const ALLOWED_LINK_SCHEMES = new Set(["http", "https", "mailto"]);
const ALLOWED_IMAGE_SCHEMES = new Set(["http", "https"]);
const websitePublicDir = resolve(websiteDir, "public");

const resolveImage = (src, sourceFileAbs) => {
  if (isUnsafeScheme(src, ALLOWED_IMAGE_SCHEMES)) return "";
  if (/^https?:/i.test(src)) return src;
  const abs = resolve(dirname(sourceFileAbs), src);
  if (!existsSync(abs)) {
    throw new Error(
      `Broken relative image in ${relative(repoRoot, sourceFileAbs)}: ${src}`,
    );
  }
  const relToPublic = relative(websitePublicDir, abs);
  if (!relToPublic.startsWith("..") && relToPublic !== "") {
    return `./${relToPublic.split(sep).join("/")}`;
  }
  const relToRepo = relative(repoRoot, abs).split(sep).join("/");
  return `https://raw.githubusercontent.com/${owner}/${repoName}/main/${relToRepo}`;
};

const formatEscapedInline = (value) => {
  let out = value
    .replaceAll("<br>", "\u0000BR\u0000")
    .replaceAll("<br/>", "\u0000BR\u0000")
    .replaceAll("<br />", "\u0000BR\u0000");
  out = escapeHtml(out).replaceAll("\u0000BR\u0000", "<br>");
  out = out.replaceAll(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  out = out.replaceAll(/~~([^~]+)~~/g, "<del>$1</del>");
  out = out.replaceAll(/(^|[\s(])\*([^*\n]+)\*(?=[\s).,;:!?]|$)/g, "$1<em>$2</em>");
  out = out.replaceAll(/(^|[\s(])_([^_\n]+)_(?=[\s).,;:!?]|$)/g, "$1<em>$2</em>");
  return out;
};

export const renderInline = (text, sourceFileAbs) => {
  const tokens = [];
  const stash = (html) => {
    const id = tokens.length;
    tokens.push(html);
    return `\u0000TOK${id}\u0000`;
  };

  let output = text.replaceAll("\u0000", "");

  output = output.replaceAll(/`([^`]+)`/g, (_match, inner) =>
    stash(`<code>${escapeHtml(inner)}</code>`),
  );

  output = output.replaceAll(/!\[([^\]]*)\]\(([^)\s]+)\)/g, (_m, alt, src) => {
    const safeSrc = resolveImage(src, sourceFileAbs);
    return stash(`<img src="${escapeHtml(safeSrc)}" alt="${escapeHtml(alt)}" loading="lazy" />`);
  });

  output = output.replaceAll(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_m, label, href) => {
    const resolved = isUnsafeScheme(href, ALLOWED_LINK_SCHEMES)
      ? "#"
      : resolveLink(href, sourceFileAbs);
    const isExternal = /^https?:/i.test(resolved);
    const extra = isExternal ? ' target="_blank" rel="noopener noreferrer"' : "";
    return stash(`<a href="${escapeHtml(resolved)}"${extra}>${formatEscapedInline(label)}</a>`);
  });

  output = formatEscapedInline(output);

  while (output.includes("\u0000TOK")) {
    const next = output.replaceAll(/\u0000TOK(\d+)\u0000/g, (_m, idx) => tokens[Number(idx)] ?? "");
    if (next === output) break;
    output = next;
  }
  return output;
};

const splitTableRow = (line) => {
  const trimmed = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  const cells = [];
  let current = "";
  let inCode = false;
  for (let i = 0; i < trimmed.length; i++) {
    const ch = trimmed[i];
    if (ch === "`") {
      inCode = !inCode;
      current += ch;
    } else if (ch === "\\" && trimmed[i + 1] === "|") {
      current += "|";
      i++;
    } else if (ch === "|" && !inCode) {
      cells.push(current.trim());
      current = "";
    } else {
      current += ch;
    }
  }
  cells.push(current.trim());
  return cells;
};

const LIST_ITEM_RE = /^(\s*)(?:([-*+])|(\d+)\.)\s+(.*)$/;

const parseListBlock = (lines, startIndex, sourceFileAbs, textSink) => {
  const parseAtIndent = (index, baseIndent, ordered) => {
    const tag = ordered ? "ol" : "ul";
    const items = [];
    let i = index;

    while (i < lines.length) {
      const m = LIST_ITEM_RE.exec(lines[i]);
      if (!m) break;
      const indent = m[1].length;
      const isOrdered = m[3] !== undefined;
      if (indent < baseIndent) break;
      if (indent === baseIndent && isOrdered !== ordered) break;
      if (indent > baseIndent) break;

      let itemText = m[4];
      i++;
      const nestedBlocks = [];

      while (i < lines.length) {
        if (lines[i].trim().length === 0) break;
        const nextList = LIST_ITEM_RE.exec(lines[i]);
        if (nextList) {
          const nextIndent = nextList[1].length;
          if (nextIndent > baseIndent) {
            const sub = parseAtIndent(i, nextIndent, nextList[3] !== undefined);
            nestedBlocks.push(sub.html);
            i = sub.nextIndex;
            continue;
          }
          break;
        }
        if (/^(?:#{1,6}\s|```|>|---|\*{3})/.test(lines[i].trim())) break;
        itemText += ` ${lines[i].trim()}`;
        i++;
      }

      textSink.push(itemText);
      items.push(`<li>${renderInline(itemText, sourceFileAbs)}${nestedBlocks.join("")}</li>`);
    }

    return { html: `<${tag}>${items.join("")}</${tag}>`, nextIndex: i };
  };

  const first = LIST_ITEM_RE.exec(lines[startIndex]);
  if (!first) return { html: "", nextIndex: startIndex + 1 };
  return parseAtIndent(startIndex, first[1].length, first[3] !== undefined);
};

const parseTraitFrontmatterSummary = (raw) => {
  const paths = [];
  let tier = "default";
  let inPaths = false;
  for (const line of raw.split("\n")) {
    if (line.trim() === "---" && paths.length > 0) break;
    if (/^tier:\s*fast\b/.test(line.trim())) tier = "fast";
    if (/^paths:\s*$/.test(line.trim())) {
      inPaths = true;
      continue;
    }
    if (inPaths) {
      const m = /^\s*-\s*(.+)$/.exec(line);
      if (m) paths.push(m[1].trim().replaceAll(/^["']|["']$/g, ""));
      else if (line.trim().length > 0) inPaths = false;
    }
  }
  return { paths, tier };
};

const renderStarterTraitsGallery = (pt) => {
  const filters = [
    { key: "all", label: pt ? "Todos (10)" : "All (10)" },
    { key: "security", label: pt ? "Segurança" : "Security" },
    { key: "architecture", label: pt ? "Arquitetura" : "Architecture" },
    { key: "reliability", label: pt ? "Confiabilidade" : "Reliability" },
    { key: "typescript", label: "TypeScript" },
    { key: "rust", label: "Rust" },
    { key: "go", label: "Go" },
    { key: "python", label: "Python" },
  ];

  const categoryLabels = {
    security: pt ? "Segurança" : "Security",
    architecture: pt ? "Arquitetura" : "Architecture",
    reliability: pt ? "Confiabilidade" : "Reliability",
  };

  const searchSnippets = [];
  const cards = STARTER_TRAITS_CATALOG.map((item) => {
    const traitPath = join(repoRoot, "examples/traits", `${item.name}.md`);
    const raw = readFileSync(traitPath, "utf8").trim();
    const { paths, tier } = parseTraitFrontmatterSummary(raw);
    const encoded = Buffer.from(`${raw}\n`, "utf8").toString("base64");
    const targetFile = `.agents/traits/${item.name}.md`;
    const saveCmd = `mkdir -p .agents/traits && cat <<'EOF' > ${targetFile}\n${raw}\nEOF`;
    const saveEncoded = Buffer.from(saveCmd, "utf8").toString("base64");
    const summary = pt ? item.summaryPt : item.summaryEn;
    const tags = [item.category, item.lang].filter((t) => t !== "any").join(" ");
    searchSnippets.push(`${item.name} ${summary} ${paths.join(" ")} ${item.category} ${item.lang}`);

    return `
      <article class="trait-card ${item.featured ? "trait-card-featured" : ""}" data-trait-tags="${escapeHtml(tags)}" id="trait-${escapeHtml(item.name)}">
        <div class="trait-card-head">
          <div>
            <h3><code>${escapeHtml(item.name)}</code></h3>
            <p>${escapeHtml(summary)}</p>
          </div>
          <div class="trait-badges">
            ${item.featured ? `<span class="trait-badge featured">${pt ? "Destaque do vídeo" : "Hero demo"}</span>` : ""}
            <span class="trait-badge">${escapeHtml(categoryLabels[item.category])}</span>
            ${item.lang !== "any" ? `<span class="trait-badge lang">${escapeHtml(item.lang)}</span>` : ""}
            ${tier === "fast" ? '<span class="trait-badge fast">tier: fast</span>' : ""}
          </div>
        </div>
        <div class="trait-paths">
          <span>${pt ? "Escopo:" : "Paths:"}</span>
          ${paths.map((p) => `<code>${escapeHtml(p)}</code>`).join(" ")}
        </div>
        <div class="code-block">
          <div class="code-header">
            <span class="code-lang">${escapeHtml(targetFile)}</span>
            <div class="code-actions">
              <button class="code-btn code-btn-copy" type="button" data-copy="${encoded}">${pt ? "Copiar trait" : "Copy trait"}</button>
              <button class="code-btn code-btn-copy" type="button" data-copy="${saveEncoded}">${pt ? "Copiar comando" : "Copy save cmd"}</button>
            </div>
          </div>
          <pre><code class="lang-md">${highlightMarkdownCode(raw)}</code></pre>
        </div>
      </article>`;
  }).join("\n");

  const html = `
    <div class="trait-gallery">
      <div class="trait-filter-bar" role="group" aria-label="${pt ? "Filtrar traits" : "Filter traits"}">
        ${filters
          .map(
            (f, idx) =>
              `<button type="button" class="seg-tab ${idx === 0 ? "active" : ""}" aria-pressed="${String(idx === 0)}" data-trait-filter="${escapeHtml(f.key)}">${escapeHtml(f.label)}</button>`,
          )
          .join("")}
      </div>
      <div class="trait-grid">${cards}</div>
    </div>`;

  return { html, searchText: searchSnippets.join(" ") };
};

const expandStarterTraitsMarkdown = (rawMarkdown) => {
  if (!rawMarkdown.includes("<!-- STARTER_TRAITS_GALLERY -->")) return rawMarkdown;
  const blocks = STARTER_TRAITS_CATALOG.map((item) => {
    const raw = readFileSync(join(repoRoot, "examples/traits", `${item.name}.md`), "utf8").trim();
    return `### \`${item.name}\`\n\nSave to \`.agents/traits/${item.name}.md\`:\n\n\`\`\`md\n${raw}\n\`\`\``;
  }).join("\n\n");
  return rawMarkdown.replace("<!-- STARTER_TRAITS_GALLERY -->", blocks);
};

const CALLOUT_LABELS = {
  NOTE: { en: "Note", pt: "Nota", cls: "note" },
  TIP: { en: "Tip", pt: "Dica", cls: "tip" },
  IMPORTANT: { en: "Important", pt: "Importante", cls: "important" },
  WARNING: { en: "Warning", pt: "Atenção", cls: "warning" },
};

export const renderMarkdown = (rawMarkdown, sourceFileAbs) => {
  const markdown = stripFrontmatter(rawMarkdown).replaceAll("\r\n", "\n");
  const lines = markdown.split("\n");
  const html = [];
  const toc = [];
  const sections = [];
  const usedIds = new Map();
  const referenceEntries = [];
  const pageSlug = slugByAbsPath.get(sourceFileAbs);
  const pt = sourceFileAbs.split(sep).includes("pt-BR");

  const uniqueId = (raw) => {
    const base = slugify(raw) || `section-${usedIds.size + 1}`;
    const seen = usedIds.get(base) ?? 0;
    usedIds.set(base, seen + 1);
    return seen === 0 ? base : `${base}-${seen}`;
  };

  let currentSection = { heading: "", anchor: "", text: [], extraSearch: [] };
  const flushSection = () => {
    if (currentSection.heading || currentSection.text.length > 0 || currentSection.extraSearch.length > 0) {
      const fullText = stripMarkdown(currentSection.text.join(" "));
      const extraText = currentSection.extraSearch.join(" ").replaceAll(/\s+/g, " ").trim();
      sections.push({
        heading: currentSection.heading,
        anchor: currentSection.anchor,
        excerpt: fullText.slice(0, 220),
        searchText: `${fullText} ${extraText}`.trim().slice(0, 1400),
      });
    }
  };

  let i = 0;
  while (i < lines.length) {
    const line = lines[i];

    if (line.trim() === "") {
      i++;
      continue;
    }

    if (line.trim() === "<!-- STARTER_TRAITS_GALLERY -->") {
      const gallery = renderStarterTraitsGallery(pt);
      html.push(gallery.html);
      currentSection.extraSearch.push(gallery.searchText);
      i++;
      continue;
    }

    const fenceMatch = /^(`{3,})([a-zA-Z0-9_-]*)/.exec(line.trim());
    if (fenceMatch) {
      const fence = fenceMatch[1];
      const lang = fenceMatch[2] || "text";
      const codeLines = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith(fence)) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++;
      const codeText = codeLines.join("\n");
      currentSection.extraSearch.push(codeText.slice(0, 400));
      if (lang.toLowerCase() === "mermaid") {
        const diagram = renderMermaidFlowchart(codeText);
        if (diagram !== undefined) {
          html.push(diagram);
          continue;
        }
      }
      const highlighted = highlightCode(codeText, lang);
      const encoded = Buffer.from(codeText, "utf8").toString("base64");
      html.push(
        `<div class="code-block"><div class="code-header"><span class="code-lang">${escapeHtml(lang)}</span><div class="code-actions"><button class="code-btn code-btn-copy" type="button" data-copy="${encoded}">${pt ? "Copiar" : "Copy"}</button></div></div><pre><code class="lang-${escapeHtml(lang)}">${highlighted}</code></pre></div>`,
      );
      continue;
    }

    const headingMatch = /^(#{1,6})\s+(.+)$/.exec(line);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const rawHeading = headingMatch[2].replace(/\s+#+\s*$/, "").trim();
      const id = uniqueId(rawHeading);

      if (level === 2 || level === 3) {
        flushSection();
        const plainTitle = stripMarkdown(rawHeading);
        toc.push({ level, id, text: plainTitle });
        currentSection = { heading: plainTitle, anchor: id, text: [], extraSearch: [] };
      }

      html.push(
        `<h${level} id="${escapeHtml(id)}"><a class="heading-anchor" href="${escapeHtml(resolveLink(`#${id}`, sourceFileAbs))}" aria-label="${pt ? "Link para a seção" : "Link to section"}">#</a>${renderInline(rawHeading, sourceFileAbs)}</h${level}>`,
      );
      i++;
      continue;
    }

    if (/^(?:-{3,}|\*{3,}|_{3,})$/.test(line.trim())) {
      html.push("<hr />");
      i++;
      continue;
    }

    if (line.trimStart().startsWith(">")) {
      const quoteLines = [];
      while (i < lines.length && lines[i].trimStart().startsWith(">")) {
        quoteLines.push(lines[i].replace(/^\s*>\s?/, ""));
        i++;
      }
      const alertMatch = /^\[!(NOTE|TIP|IMPORTANT|WARNING)\]\s*(.*)$/.exec(quoteLines[0] ?? "");
      if (alertMatch) {
        const meta = CALLOUT_LABELS[alertMatch[1]];
        const rest = [alertMatch[2], ...quoteLines.slice(1)].filter((s) => s.trim().length > 0).join(" ");
        currentSection.text.push(rest);
        html.push(
          `<blockquote class="callout callout-${meta.cls}"><strong class="callout-title">${escapeHtml(pt ? meta.pt : meta.en)}</strong> ${renderInline(rest, sourceFileAbs)}</blockquote>`,
        );
      } else {
        const body = quoteLines.join(" ");
        currentSection.text.push(body);
        html.push(`<blockquote class="callout">${renderInline(body, sourceFileAbs)}</blockquote>`);
      }
      continue;
    }

    if (
      line.includes("|") &&
      i + 1 < lines.length &&
      /^\s*\|?\s*:?-{3,}:?\s*(?:\|\s*:?-{3,}:?\s*)+\|?\s*$/.test(lines[i + 1])
    ) {
      const headers = splitTableRow(line);
      i += 2;
      const rows = [];
      while (i < lines.length && lines[i].trim().length > 0 && lines[i].includes("|")) {
        rows.push(splitTableRow(lines[i]));
        i++;
      }
      const thead = `<thead><tr>${headers.map((h) => `<th>${renderInline(h, sourceFileAbs)}</th>`).join("")}</tr></thead>`;
      const tbody = rows
        .map((row) => {
          let anchor;
          const plain = row.map(stripMarkdown);
          currentSection.extraSearch.push(plain.join(" "));
          if (
            pageSlug === "configuration" &&
            ["Key", "Variable", "Chave", "Variável"].includes(headers[0])
          ) {
            const title = plain[0] ?? "";
            const desc = plain.at(-1) ?? "";
            anchor = uniqueId(`config-${title}`);
            referenceEntries.push({
              kind: "config",
              title,
              subtitle: `arbitra.toml · ${currentSection.heading || "Configuration"}`,
              route: `#/docs/${pageSlug}#${anchor}`,
              keywords: `${currentSection.heading} ${plain.join(" ")}`,
              excerpt: desc.slice(0, 180),
            });
          } else if (
            pageSlug === "cli" &&
            ["Command", "Flag", "Command & Flag", "Comando", "Opção", "Comando e opção"].includes(
              headers[0],
            )
          ) {
            const title = plain[0] ?? "";
            const desc = plain.at(-1) ?? "";
            anchor = uniqueId(`cli-${title}`);
            referenceEntries.push({
              kind: "cli",
              title,
              subtitle: `CLI · ${currentSection.heading || "Commands"}`,
              route: `#/docs/${pageSlug}#${anchor}`,
              keywords: `${currentSection.heading} ${plain.join(" ")}`,
              excerpt: desc.slice(0, 180),
            });
          } else if (pageSlug === "mcp-setup" && ["Parameter", "Parâmetro"].includes(headers[0])) {
            const title = plain[0] ?? "";
            const desc = plain.at(-1) ?? "";
            anchor = uniqueId(`mcp-${currentSection.anchor}-${title}`);
            referenceEntries.push({
              kind: "mcp",
              title,
              subtitle: `MCP · ${currentSection.heading}`,
              route: `#/docs/${pageSlug}#${anchor}`,
              keywords: `${currentSection.heading} ${plain.join(" ")}`,
              excerpt: desc.slice(0, 180),
            });
          }
          const cells = headers
            .map((_, col) => `<td>${renderInline(row[col] ?? "", sourceFileAbs)}</td>`)
            .join("");
          return `<tr${anchor ? ` id="${escapeHtml(anchor)}"` : ""}>${cells}</tr>`;
        })
        .join("");
      html.push(`<div class="table-wrap"><table>${thead}<tbody>${tbody}</tbody></table></div>`);
      continue;
    }

    if (LIST_ITEM_RE.test(line)) {
      const parsed = parseListBlock(lines, i, sourceFileAbs, currentSection.text);
      html.push(parsed.html);
      i = parsed.nextIndex;
      continue;
    }

    const paraLines = [];
    while (
      i < lines.length &&
      lines[i].trim().length > 0 &&
      !/^(?:#{1,6}\s|```|>|---|\*{3})/.test(lines[i]) &&
      !LIST_ITEM_RE.test(lines[i]) &&
      lines[i].trim() !== "<!-- STARTER_TRAITS_GALLERY -->"
    ) {
      if (
        lines[i].includes("|") &&
        i + 1 < lines.length &&
        /^\s*\|?\s*:?-{3,}:?\s*(?:\|\s*:?-{3,}:?\s*)+\|?\s*$/.test(lines[i + 1])
      ) {
        break;
      }
      paraLines.push(lines[i].trim());
      i++;
    }
    const paraText = paraLines.join(" ");
    currentSection.text.push(paraText);
    html.push(`<p>${renderInline(paraText, sourceFileAbs)}</p>`);
  }

  flushSection();
  return { html: html.join("\n"), toc, sections, referenceEntries };
};

const buildContent = (navigation, localeDir) => {
  const pages = navigation.flatMap(({ group, pages }) =>
    pages.map((page) => ({ ...page, group })),
  );
  const docsPages = {};
  const searchIndex = [];

  for (const page of pages) {
    const absPath = resolve(repoRoot, page.source);
    const raw = readFileSync(absPath, "utf8");
    const { html, toc, sections, referenceEntries } = renderMarkdown(raw, absPath);

    searchIndex.push(...referenceEntries);
    docsPages[page.slug] = {
      slug: page.slug,
      title: page.title,
      group: page.group,
      source: page.source,
      html,
      markdown: expandStarterTraitsMarkdown(raw),
      toc,
    };

    searchIndex.push({
      kind: "guide",
      title: page.title,
      subtitle: page.group,
      route: `#/docs/${page.slug}`,
      keywords: `${page.source} ${sections[0]?.searchText.slice(0, 320) ?? ""}`.trim(),
      excerpt: sections[0]?.excerpt ?? page.title,
    });

    for (const section of sections) {
      if (!section.heading) continue;
      searchIndex.push({
        kind: "section",
        title: section.heading,
        subtitle: `${page.group} · ${page.title}`,
        route: `#/docs/${page.slug}#${section.anchor}`,
        keywords: section.searchText || section.heading,
        excerpt: section.excerpt || section.heading,
      });
    }
  }

  const configCount = searchIndex.filter((entry) => entry.kind === "config").length;
  const cliCount = searchIndex.filter((entry) => entry.kind === "cli").length;
  const mcpCount = searchIndex.filter((entry) => entry.kind === "mcp").length;

  const navSections = navigation.map((section) => ({
    group: section.group,
    items: section.pages.map((p) => ({ slug: p.slug, title: p.title })),
  }));

  const outDir = join(websiteDir, "src/generated", localeDir);
  const pagesDir = join(outDir, "pages");
  mkdirSync(pagesDir, { recursive: true });

  const safeModuleName = (slug) => slug.replaceAll("/", "__");
  const loaderEntries = [];
  for (const [slug, page] of Object.entries(docsPages)) {
    const fileName = `${safeModuleName(slug)}.ts`;
    writeFileSync(
      join(pagesDir, fileName),
      `/* eslint-disable */\nimport type { DocPage } from "../site-data.ts";\nexport const page: DocPage = ${JSON.stringify(page)};\n`,
      "utf8",
    );
    loaderEntries.push(
      `  ${JSON.stringify(slug)}: async () => (await import("./pages/${safeModuleName(slug)}.ts")).page,`,
    );
  }

  const outputContent = `/* eslint-disable */
// Auto-generated by website/scripts/build-content.mjs — do not edit by hand.

export interface TocItem {
  readonly level: number;
  readonly id: string;
  readonly text: string;
}

export interface DocPage {
  readonly slug: string;
  readonly title: string;
  readonly group: string;
  readonly source: string;
  readonly html: string;
  readonly markdown: string;
  readonly toc: readonly TocItem[];
}

export interface NavSection {
  readonly group: string;
  readonly items: readonly { readonly slug: string; readonly title: string }[];
}

export interface SearchEntry {
  readonly kind: "guide" | "section" | "config" | "cli" | "mcp";
  readonly title: string;
  readonly subtitle: string;
  readonly route: string;
  readonly keywords: string;
  readonly excerpt: string;
}

export const SITE_META = ${JSON.stringify({
    version,
    repo: githubRepo,
    repoUrl,
    siteUrl,
    pageCount: pages.length,
    configCount,
    cliCount,
    mcpCount,
  })} as const;
export const NAV_SECTIONS: readonly NavSection[] = ${JSON.stringify(navSections)};
export const DOC_SLUGS: readonly string[] = ${JSON.stringify(Object.keys(docsPages))};
export const DOC_TITLES: Readonly<Record<string, string>> = ${JSON.stringify(
    Object.fromEntries(Object.entries(docsPages).map(([slug, p]) => [slug, p.title])),
  )};
export const DOC_LOADERS: Readonly<Record<string, () => Promise<DocPage>>> = {
${loaderEntries.join("\n")}
};
`;

  writeFileSync(
    join(outDir, "search-index.ts"),
    `/* eslint-disable */\nimport type { SearchEntry } from "./site-data.ts";\nexport const SEARCH_INDEX: readonly SearchEntry[] = ${JSON.stringify(searchIndex)};\n`,
    "utf8",
  );
  writeFileSync(join(outDir, "site-data.ts"), outputContent, "utf8");

  console.log(
    `Built Arbitra docs (${localeDir || "en"}): ${pages.length} pages, ${configCount} config keys, ${cliCount} CLI entries, ${mcpCount} MCP params, ${searchIndex.length} search entries.`,
  );
};

const writeSeoFiles = (publicDir) => {
  const robots = `User-agent: *\nAllow: /\n\nSitemap: ${siteUrl}sitemap.xml\n`;
  writeFileSync(join(publicDir, "robots.txt"), robots, "utf8");

  const urls = [siteUrl, `${siteUrl}?lang=pt-BR`, `${siteUrl}llms.txt`, `${siteUrl}schema.json`];
  const sitemap = `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls
    .map((loc) => `  <url><loc>${loc}</loc></url>`)
    .join("\n")}\n</urlset>\n`;
  writeFileSync(join(publicDir, "sitemap.xml"), sitemap, "utf8");
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const publicDir = join(websiteDir, "public");
  mkdirSync(publicDir, { recursive: true });
  copyFileSync(join(repoRoot, "llms.txt"), join(publicDir, "llms.txt"));
  copyFileSync(join(repoRoot, "schema.json"), join(publicDir, "schema.json"));
  writeSeoFiles(publicDir);

  buildContent(SECTIONS, "");
  buildContent(ptSections, "pt-BR");
}
