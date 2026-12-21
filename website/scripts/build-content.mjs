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
      { slug: "git-workflows", title: "Git Diffs & CI", source: "website/guides/git-workflows.md" },
    ],
  },
  {
    group: "Configuration & Providers",
    pages: [
      { slug: "configuration", title: "Configuration (arbitra.toml)", source: "website/guides/configuration.md" },
      { slug: "providers", title: "Providers & Security", source: "website/guides/providers.md" },
    ],
  },
  {
    group: "How It Works",
    pages: [
      { slug: "detection", title: "Detection & Evidence", source: "website/guides/detection.md" },
      { slug: "benchmarks", title: "Benchmarks & Validation", source: "website/guides/benchmarks.md" },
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

const slugByAbsPath = new Map(
  [...SECTIONS, ...ptSections].flatMap(({ pages }) =>
    pages.map(({ source, slug }) => [resolve(repoRoot, source), slug]),
  ),
);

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
    } else if (/^[A-Z]/.test(text) || /^(?:string|number|boolean|never|unknown|str|usize|bool)$/.test(text)) {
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
  /(\/\/[^\n]*|\/\*[\s\S]*?\*\/|`(?:\\.|[^`\\])*`|'(?:\\.|[^'\\])*'|"(?:\\.|[^"\\])*"|\b(?:import|export|from|type|interface|class|extends|implements|const|let|var|function|fn|pub|struct|enum|impl|match|def|return|if|else|for|while|switch|case|default|break|continue|async|await|new|throw|try|catch|finally|readonly|as|in|of|void|true|false|null|undefined|None|Some|Ok|Err)\b|\b(?:Date|Temporal|Promise|Error|Map|Set|Array|Record|String|Number|Result|Option|TraitDoc|CheckParams|Evidence|string|number|boolean|never|unknown|str|usize|bool)\b|\b\d+(?:_\d+)*(?:\.\d+)?\b)/g;

const highlightJson = (code) =>
  escapeHtml(code)
    .replaceAll(
      /(&quot;(?:\\.|[^&]|&(?!quot;))*?&quot;)(\s*:)/g,
      '<span class="tok-type">$1</span>$2',
    )
    .replaceAll(
      /(:\s*)(&quot;(?:\\.|[^&]|&(?!quot;))*?&quot;)/g,
      '$1<span class="tok-str">$2</span>',
    )
    .replaceAll(/\b(true|false|null)\b/g, '<span class="tok-kw">$1</span>')
    .replaceAll(/\b(\d+(?:\.\d+)?)\b/g, '<span class="tok-num">$1</span>');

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
      return escapeHtml(line);
    })
    .join("\n");

const highlightShell = (code) =>
  code
    .split("\n")
    .map((line) => {
      if (line.trim().startsWith("#")) {
        return `<span class="tok-com">${escapeHtml(line)}</span>`;
      }
      return escapeHtml(line)
        .replaceAll(/(&quot;[^&]*?&quot;)/g, '<span class="tok-str">$1</span>')
        .replaceAll(/\b(arbitra|cargo|npm|npx|codex|claude|agy|python3|export|git)\b/g, '<span class="tok-kw">$1</span>')
        .replaceAll(/(--[a-z0-9-]+(?==|\b))/g, '<span class="tok-type">$1</span>');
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
    ["ts", "tsx", "mts", "js", "jsx", "mjs", "typescript", "javascript", "rust", "rs", "go"].includes(
      normalized,
    )
  ) {
    return highlightCodeTokens(code, CODE_RE);
  }
  if (normalized === "json" || normalized === "jsonc") {
    return highlightJson(code);
  }
  if (["toml", "yaml", "yml", "md", "markdown"].includes(normalized)) {
    return highlightTomlYaml(code);
  }
  if (["sh", "bash", "shell", "zsh"].includes(normalized)) {
    return highlightShell(code);
  }
  return escapeHtml(code);
};

const resolveLink = (href, sourceFileAbs) => {
  if (/^(?:https?:|mailto:)/i.test(href)) {
    if (href === siteUrl) return "#/";
    if (href.startsWith(`${siteUrl}#/`)) return href.slice(siteUrl.length);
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

  let currentSection = { heading: "", anchor: "", text: [] };
  const flushSection = () => {
    if (currentSection.heading || currentSection.text.length > 0) {
      sections.push({
        heading: currentSection.heading,
        anchor: currentSection.anchor,
        excerpt: stripMarkdown(currentSection.text.join(" ")).slice(0, 260),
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
        currentSection = { heading: plainTitle, anchor: id, text: [] };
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
      currentSection.text.push(quoteLines.join(" "));
      html.push(
        `<blockquote class="callout">${renderInline(quoteLines.join(" "), sourceFileAbs)}</blockquote>`,
      );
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
          if (pageSlug === "configuration" && ["Key", "Variable", "Chave", "Variável"].includes(headers[0])) {
            const title = plain[0] ?? "";
            const desc = plain.at(-1) ?? "";
            anchor = uniqueId(`config-${title}`);
            referenceEntries.push({
              kind: "config",
              title,
              subtitle: `arbitra.toml · ${currentSection.heading || "Configuration"}`,
              route: `#/docs/${pageSlug}#${anchor}`,
              keywords: `${title} ${currentSection.heading} ${plain.join(" ")}`,
              excerpt: desc.slice(0, 180),
            });
          } else if (
            pageSlug === "cli" &&
            ["Command", "Flag", "Command & Flag", "Comando", "Opção", "Comando e opção"].includes(headers[0])
          ) {
            const title = plain[0] ?? "";
            const desc = plain.at(-1) ?? "";
            anchor = uniqueId(`cli-${title}`);
            referenceEntries.push({
              kind: "cli",
              title,
              subtitle: `CLI · ${currentSection.heading || "Commands"}`,
              route: `#/docs/${pageSlug}#${anchor}`,
              keywords: `${title} ${currentSection.heading} ${plain.join(" ")}`,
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
              keywords: `${title} ${currentSection.heading} ${plain.join(" ")}`,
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

    if (/^\s*(?:[-*+]|\d+\.)\s+/.test(line)) {
      const ordered = /^\s*\d+\.\s+/.test(line);
      const tag = ordered ? "ol" : "ul";
      const items = [];
      while (i < lines.length && /^\s*(?:[-*+]|\d+\.)\s+/.test(lines[i])) {
        let itemText = lines[i].replace(/^\s*(?:[-*+]|\d+\.)\s+/, "");
        i++;
        while (
          i < lines.length &&
          lines[i].trim().length > 0 &&
          !/^\s*(?:[-*+]|\d+\.)\s+/.test(lines[i]) &&
          !/^(?:#{1,6}\s|```|>|---|\*{3})/.test(lines[i].trim())
        ) {
          itemText += ` ${lines[i].trim()}`;
          i++;
        }
        currentSection.text.push(itemText);
        items.push(`<li>${renderInline(itemText, sourceFileAbs)}</li>`);
      }
      html.push(`<${tag}>${items.join("")}</${tag}>`);
      continue;
    }

    const paraLines = [];
    while (
      i < lines.length &&
      lines[i].trim().length > 0 &&
      !/^(?:#{1,6}\s|```|>|---|\*{3}|\s*(?:[-*+]|\d+\.)\s+)/.test(lines[i])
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
      toc,
    };

    searchIndex.push({
      kind: "guide",
      title: page.title,
      subtitle: page.group,
      route: `#/docs/${page.slug}`,
      keywords: `${page.title} ${page.group} ${page.source}`,
      excerpt: sections[0]?.excerpt ?? page.title,
    });

    for (const section of sections) {
      if (!section.heading) continue;
      searchIndex.push({
        kind: "section",
        title: section.heading,
        subtitle: `${page.group} · ${page.title}`,
        route: `#/docs/${page.slug}#${section.anchor}`,
        keywords: `${section.heading} ${page.title} ${section.excerpt}`,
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

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const publicDir = join(websiteDir, "public");
  mkdirSync(publicDir, { recursive: true });
  copyFileSync(join(repoRoot, "llms.txt"), join(publicDir, "llms.txt"));
  copyFileSync(join(repoRoot, "schema.json"), join(publicDir, "schema.json"));

  buildContent(SECTIONS, "");
  buildContent(ptSections, "pt-BR");
}
