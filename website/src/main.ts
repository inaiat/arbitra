import "./styles.css";

import type { SearchEntry, DocPage } from "./generated/site-data.ts";
import * as english from "./generated/site-data.ts";
import * as portuguese from "./generated/pt-BR/site-data.ts";
import {
  renderAiShowcase,
  renderBenchmarkShowcase,
  renderBottomCta,
  renderDemo,
  renderHeroShowcase,
  renderWorkbenchShowcase,
  type AiTab,
  type BenchTab,
  type ClientTab,
  type HeroTab,
  type ProviderTab,
} from "./home-sections.ts";
import { searchDocs } from "./search.ts";

const pt = new URLSearchParams(globalThis.location.search).get("lang") === "pt-BR";
const { DOC_LOADERS, DOC_TITLES, NAV_SECTIONS, SITE_META } = pt ? portuguese : english;
document.documentElement.lang = pt ? "pt-BR" : "en";

type Route =
  | { readonly view: "home"; readonly anchor?: "demo" }
  | { readonly view: "docs"; readonly slug: string; readonly anchor?: string };

const ALL_ORDERED_SLUGS: readonly string[] = NAV_SECTIONS.flatMap((section) =>
  section.items.map((item) => item.slug),
);

const INSTALL_COMMANDS: Readonly<Record<"npm" | "npx" | "cargo", string>> = {
  npm: "npm install -g arbitra",
  npx: "npx arbitra init",
  cargo: "cargo install --locked arbitra",
};

const homeTitle = pt
  ? "Arbitra — Transforme comentários de revisão em regras de engenharia"
  : document.title;
const searchDialog = document.querySelector<HTMLDialogElement>("#doc-search");
if (!searchDialog) throw new Error("Missing search dialog");
if (pt) {
  searchDialog.setAttribute("aria-label", "Buscar na documentação");
  const input = searchDialog.querySelector("input");
  if (input) {
    input.placeholder = "Buscar guias, opções da CLI, configurações ou ferramentas MCP…";
    input.setAttribute("aria-label", "Buscar na documentação");
  }
  searchDialog.querySelector("button")?.setAttribute("aria-label", "Fechar busca");
}
let searchIndex: readonly SearchEntry[] | undefined = undefined;

const state = {
  installTab: "npm" as "npm" | "npx" | "cargo",
  heroTab: "source" as HeroTab,
  providerTab: "Codex CLI" as ProviderTab,
  clientTab: "Codex" as ClientTab,
  aiTab: "derive" as AiTab,
  benchTab: "context" as BenchTab,
  theme: "dark" as "dark" | "light",
  sidebarOpen: false,
  searchQuery: "",
  searchSelected: 0,
};

const escapeHtml = (value: string): string =>
  value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

const decodeBase64Utf8 = (encoded: string): string => {
  const bytes = Uint8Array.from(atob(encoded), (char) => char.codePointAt(0) ?? 0);
  return new TextDecoder().decode(bytes);
};

const pageCache = new Map<string, DocPage>();

const loadDocPage = async (slug: string): Promise<DocPage | undefined> => {
  const cached = pageCache.get(slug);
  if (cached !== undefined) return cached;
  const loader = DOC_LOADERS[slug] ?? DOC_LOADERS.quickstart;
  if (loader === undefined) return undefined;
  const loaded = await loader();
  pageCache.set(loaded.slug, loaded);
  return loaded;
};

const parseHashRoute = (): Route => {
  const raw = globalThis.location.hash.replace(/^#\/?/u, "");
  if (raw === "demo") return { view: "home", anchor: "demo" };
  if (raw.startsWith("docs/")) {
    const rest = raw.slice("docs/".length);
    const hashIdx = rest.indexOf("#");
    const slug = hashIdx === -1 ? rest : rest.slice(0, hashIdx);
    const anchor = hashIdx === -1 ? undefined : rest.slice(hashIdx + 1);
    const resolvedSlug = DOC_LOADERS[slug] === undefined ? "quickstart" : slug;
    return anchor === undefined
      ? { view: "docs", slug: resolvedSlug }
      : { view: "docs", slug: resolvedSlug, anchor };
  }
  return { view: "home" };
};

const initTheme = (): void => {
  const stored = globalThis.localStorage.getItem("arbitra-theme");
  if (stored === "light" || stored === "dark") {
    state.theme = stored;
  } else if (globalThis.matchMedia("(prefers-color-scheme: light)").matches) {
    state.theme = "light";
  }
  document.documentElement.dataset.theme = state.theme;
};

// Local updates keep an inline demo playing while visitors explore the page.
const replaceSection = (selector: string, html: string): void => {
  const section = document.querySelector(selector);
  if (section) section.outerHTML = html;
};

const toggleTheme = (): void => {
  state.theme = state.theme === "dark" ? "light" : "dark";
  document.documentElement.dataset.theme = state.theme;
  globalThis.localStorage.setItem("arbitra-theme", state.theme);
  replaceSection(".topbar", renderTopbar(parseHashRoute()));
};

const renderDocLinks = (slug: string): string =>
  NAV_SECTIONS.map(
    (section) => `
      <div class="sidebar-group">
        <div class="sidebar-group-title">${escapeHtml(section.group)}</div>
        ${section.items
          .map(
            (item) =>
              `<a class="sidebar-link ${item.slug === slug ? "active" : ""}" ${item.slug === slug ? 'aria-current="page"' : ""} href="#/docs/${escapeHtml(item.slug)}">${escapeHtml(item.title)}</a>`,
          )
          .join("")}
      </div>
    `,
  ).join("");

const renderTopbar = (route: Route): string => {
  const isDocs = route.view === "docs";
  const slug = isDocs ? route.slug : "";
  return `
    <header class="topbar">
      <div class="topbar-left">
        <button class="icon-btn mobile-menu-btn" type="button" data-action="toggle-sidebar" aria-controls="site-menu" aria-expanded="${String(state.sidebarOpen)}" aria-label="${pt ? "Alternar navegação" : "Toggle navigation"}">☰</button>
        <a class="brand" href="#/">
          <span class="brand-mark">A</span>
          <span>Arbitra</span>
          <span class="version-pill">v${escapeHtml(SITE_META.version)}</span>
        </a>
        <nav id="site-menu" class="nav-links ${state.sidebarOpen ? "open" : ""}" aria-label="${pt ? "Navegação principal" : "Main navigation"}">
          <a class="nav-link ${isDocs && ["why-arbitra", "quickstart", "traits", "git-workflows", "overview"].includes(slug) ? "active" : ""}" href="#/docs/why-arbitra">Docs</a>
          <a class="nav-link ${isDocs && ["configuration", "providers"].includes(slug) ? "active" : ""}" href="#/docs/configuration">Config</a>
          <a class="nav-link ${isDocs && slug === "detection" ? "active" : ""}" href="#/docs/detection">${pt ? "Detecção" : "Detection"}</a>
          <a class="nav-link ${isDocs && slug === "cli" ? "active" : ""}" href="#/docs/cli">CLI</a>
          <a class="nav-link ${isDocs && slug === "benchmarks" ? "active" : ""}" href="#/docs/benchmarks">Benchmarks</a>
          <a class="nav-link nav-link-accent ${isDocs && (slug === "mcp-setup" || slug.startsWith("agents/")) ? "active" : ""}" href="#/docs/mcp-setup">${pt ? "MCP e agentes" : "MCP &amp; Agents"}</a>
          ${isDocs && state.sidebarOpen ? `<div class="mobile-doc-links">${renderDocLinks(slug)}</div>` : ""}
        </nav>
      </div>
      <div class="topbar-right">
        <a class="language-link" href="${pt ? "./" : "?lang=pt-BR"}${isDocs ? `#/docs/${escapeHtml(slug)}` : "#/"}" hreflang="${pt ? "en" : "pt-BR"}" lang="${pt ? "en" : "pt-BR"}" aria-label="${pt ? "English" : "Português do Brasil"}">${pt ? "EN" : "PT-BR"}</a>
        <button class="search-trigger" type="button" data-action="open-search">
          <span>${pt ? "Buscar" : "Search"}<span class="search-detail">${pt ? " guias, CLI e configuração…" : " docs, CLI &amp; config…"}</span></span>
          <span class="kbd">⌘K</span>
        </button>
        <button class="icon-btn" type="button" data-action="toggle-theme" title="${pt ? "Alternar tema" : "Toggle theme"}" aria-label="${pt ? "Alternar tema" : "Toggle theme"}">
          ${state.theme === "dark" ? "☀" : "☾"}
        </button>
        <a class="icon-btn" href="https://x.com/inaiat_dev" target="_blank" rel="noopener noreferrer" title="X (@inaiat_dev)" aria-label="X (@inaiat_dev)">𝕏</a>
        <a class="icon-btn" href="${escapeHtml(SITE_META.repoUrl)}" target="_blank" rel="noopener noreferrer" title="GitHub" aria-label="GitHub">GH</a>
      </div>
    </header>
  `;
};

const renderInstallBox = (): string => {
  const installCmd = INSTALL_COMMANDS[state.installTab];
  const installTabs = ["npm", "npx", "cargo"] as const;
  return `
    <div class="install-box" role="group" aria-label="${pt ? "Instalar Arbitra" : "Install Arbitra"}">
      <div class="install-tabs">
        ${installTabs
          .map(
            (tab) =>
              `<button type="button" class="install-tab ${state.installTab === tab ? "active" : ""}" aria-pressed="${String(state.installTab === tab)}" data-install-tab="${tab}">${tab}</button>`,
          )
          .join("")}
      </div>
      <span class="install-cmd">${escapeHtml(installCmd)}</span>
      <button type="button" class="code-btn" data-copy-raw="${escapeHtml(installCmd)}">${pt ? "Copiar" : "Copy"}</button>
    </div>
  `;
};

const renderHome = (): string => `
    <main class="home">
      <section class="hero" aria-labelledby="home-title">
        <div class="hero-grid">
          <div class="hero-intro">
            <div class="hero-eyebrow">
              <span>Arbitra v${escapeHtml(SITE_META.version)}</span>
              <span aria-hidden="true">·</span>
              <span>${pt ? "CLI em Rust + servidor MCP" : "Rust CLI + MCP Server"}</span>
            </div>
            <h1 id="home-title">${pt ? "Transforme comentários de revisão em <em>regras de engenharia reutilizáveis.</em>" : "Turn code review feedback into <em>reusable engineering standards.</em>"}</h1>
          </div>
          ${renderDemo(pt)}
          <div class="hero-details">
            <p class="hero-sub">
              ${pt ? "Seu time já discutiu essa mudança em outro PR? Registre a decisão em Markdown e use o Arbitra para revisar código escrito por pessoas ou agentes, no terminal, via MCP ou no CI." : "Already discussed this change in another pull request? Save the decision in Markdown. Arbitra checks code written by people or agents against your team’s rules from the CLI, via MCP or in CI."}
            </p>
            <div class="hero-tools">
              <div class="hero-actions">
                <a class="btn btn-primary" href="#/docs/quickstart">${pt ? "Começar em 2 minutos →" : "Start in 2 minutes →"}</a>
                <a class="btn" href="#/docs/mcp-setup">${pt ? "Conectar MCP" : "Connect MCP"}</a>
                <a class="home-text-link" href="#/docs/why-arbitra">${pt ? "Por que usar o Arbitra?" : "Why Arbitra?"}</a>
              </div>
              ${renderInstallBox()}
            </div>
            <ul class="hero-proof" aria-label="${pt ? "Destaques" : "Key highlights"}">
              <li><strong>${pt ? "Binário único em Rust" : "Single Rust binary"}</strong> ${pt ? "sem dependências de execução" : "0 runtime deps"}</li>
              <li><strong>${pt ? "Sem chave de API" : "Zero API keys"}</strong> via Codex / Claude / AGY SSO</li>
              <li><strong>${pt ? "Citações verificadas" : "Verified quotes"}</strong> ${pt ? "linhas e regiões SARIF" : "exact line &amp; SARIF regions"}</li>
              <li><strong>${pt ? "Cache SQLite" : "SQLite cache"}</strong> ${pt ? "persistente" : "survives restarts"}</li>
            </ul>
          </div>
        </div>
      </section>

      <section class="hero-grid demo-example" aria-labelledby="example-heading">
        <div>
          <h2 id="example-heading">${pt ? "Como a senha foi parar no log?" : "How did a password end up in the logs?"}</h2>
          <p class="section-sub">${pt ? "O log só precisa do <code>requestId</code>. Os três pontos em <code>...body</code> copiam também o e-mail e a senha. Veja a regra em Markdown e a correção sugerida pelo Arbitra." : "The log only needs the <code>requestId</code>. The three dots in <code>...body</code> copy the email and password too. Explore the Markdown rule and the fix Arbitra suggests."}</p>
        </div>
        ${renderHeroShowcase(state.heroTab, pt)}
      </section>

      <section class="adoption-section" aria-labelledby="fit-heading">
        <header class="section-head">
          <div>
            <h2 id="fit-heading">${pt ? "Onde o Arbitra se encaixa" : "Where Arbitra fits"}</h2>
            <p class="section-sub">${pt ? "Skills orientam a implementação. O Arbitra revisa o resultado." : "Skills guide implementation. Arbitra reviews the result."}</p>
          </div>
          <a class="home-text-link" href="#/docs/why-arbitra">${pt ? "Veja um exemplo de revisão →" : "See a review example →"}</a>
        </header>
        <div class="adoption-grid">
          <article>
            <code>Linters</code>
            <h3>${pt ? "Verifique padrões exatos" : "Check exact patterns"}</h3>
            <p>${pt ? "Bloqueie imports de pacotes específicos em módulos de domínio." : "Block imports from specific packages in domain modules."}</p>
          </article>
          <article>
            <code>Skills &amp; AGENTS.md</code>
            <h3>${pt ? "Oriente o agente" : "Guide the agent"}</h3>
            <p>${pt ? "Mostre como criar um adaptador, registrá-lo e executar os testes." : "Show how to build an adapter, register it and run the tests."}</p>
          </article>
          <article>
            <code>Arbitra</code>
            <h3>${pt ? "Revise decisões de arquitetura" : "Review design decisions"}</h3>
            <p>${pt ? "A interface pública do domínio expõe detalhes do framework usado no adaptador?" : "Does a public domain interface expose details of the framework behind the adapter?"}</p>
          </article>
        </div>
      </section>

      <section class="adoption-section" aria-labelledby="adoption-heading">
        <header class="section-head">
          <h2 id="adoption-heading">${pt ? "Adote uma regra por vez" : "Adopt one standard at a time"}</h2>
        </header>
        <div class="adoption-grid">
          <article>
            <code>01 · Trait</code>
            <h3>${pt ? "Registre a decisão" : "Capture feedback once"}</h3>
            <p>${pt ? "Salve uma regra por arquivo Markdown em <code>.agents/traits/</code> ou aprove uma proposta de <code>derive_trait</code>." : "Save one rule per Markdown file in <code>.agents/traits/</code> or approve a proposal from <code>derive_trait</code>."}</p>
            <a href="#/docs/traits">${pt ? "Escreva um trait →" : "Write a trait →"}</a>
          </article>
          <article>
            <code>02 · CLI</code>
            <h3>${pt ? "Revise suas alterações" : "Review your changes"}</h3>
            <p>${pt ? "Execute <code>arbitra check --diff</code> e analise os resultados. O Arbitra confere as citações no código." : "Run <code>arbitra check --diff</code> and inspect each finding. Arbitra checks quoted evidence against the source."}</p>
            <a href="#/docs/detection">${pt ? "Entenda a detecção →" : "Explore detection and evidence →"}</a>
          </article>
          <article>
            <code>03 · CI</code>
            <h3>${pt ? "Compartilhe a regra" : "Share the rule"}</h3>
            <p>${pt ? "Inclua o trait no Git, revise os PRs no CI e publique o relatório SARIF no GitHub Code Scanning." : "Commit the trait, review pull requests in CI and publish SARIF results to GitHub Code Scanning."}</p>
            <a href="#/docs/git-workflows">${pt ? "Configure o Git e o CI →" : "Configure Git and CI →"}</a>
          </article>
        </div>
      </section>

      ${renderWorkbenchShowcase(state.providerTab, state.clientTab, pt)}

      ${renderAiShowcase(state.aiTab, pt)}

      ${renderBenchmarkShowcase(state.benchTab, pt)}

      ${renderBottomCta(SITE_META.repoUrl, pt)}
    </main>
  `;

const renderDocs = (page: DocPage): string => {
  const index = ALL_ORDERED_SLUGS.indexOf(page.slug);
  const prevSlug = index > 0 ? ALL_ORDERED_SLUGS[index - 1] : undefined;
  const nextSlug =
    index !== -1 && index + 1 < ALL_ORDERED_SLUGS.length ? ALL_ORDERED_SLUGS[index + 1] : undefined;
  const prevTitle = prevSlug === undefined ? undefined : DOC_TITLES[prevSlug];
  const nextTitle = nextSlug === undefined ? undefined : DOC_TITLES[nextSlug];
  const sectionLinks = page.toc
    .map(
      (item) =>
        `<a class="toc-link depth-${item.level}" href="#/docs/${escapeHtml(page.slug)}#${escapeHtml(item.id)}">${escapeHtml(item.text)}</a>`,
    )
    .join("");

  return `
    <div class="docs-layout">
      <nav id="docs-sidebar" class="sidebar" aria-label="${pt ? "Documentação" : "Documentation"}">
        ${renderDocLinks(page.slug)}
      </nav>
      <main class="doc-main">
        <div class="doc-meta">
          <span>${escapeHtml(page.group)} / ${escapeHtml(page.title)}</span>
          <a href="${escapeHtml(SITE_META.repoUrl)}/blob/main/${escapeHtml(page.source)}" target="_blank" rel="noopener noreferrer">${pt ? "Fonte: " : "Source: "}${escapeHtml(page.source)}</a>
        </div>
        ${sectionLinks ? `<details class="compact-toc"><summary>${pt ? "Nesta página" : "On this page"}</summary><nav aria-label="${pt ? "Seções" : "Sections"}">${sectionLinks}</nav></details>` : ""}
        <article class="doc-prose" lang="${page.source.includes("/pt-BR/") ? "pt-BR" : "en"}">${page.html}</article>
        <nav class="doc-pager" aria-label="${pt ? "Paginação" : "Pagination"}">
          ${
            prevSlug !== undefined && prevTitle !== undefined
              ? `<a class="pager-card" href="#/docs/${escapeHtml(prevSlug)}"><span class="pager-label">${pt ? "← Anterior" : "← Previous"}</span><span class="pager-title">${escapeHtml(prevTitle)}</span></a>`
              : "<div></div>"
          }
          ${
            nextSlug !== undefined && nextTitle !== undefined
              ? `<a class="pager-card next" href="#/docs/${escapeHtml(nextSlug)}"><span class="pager-label">${pt ? "Próxima →" : "Next →"}</span><span class="pager-title">${escapeHtml(nextTitle)}</span></a>`
              : "<div></div>"
          }
        </nav>
      </main>
      <aside class="toc" aria-label="${pt ? "Nesta página" : "On this page"}">
        <div class="toc-title">${pt ? "Nesta página" : "On This Page"}</div>
        ${sectionLinks || ""}
      </aside>
    </div>
  `;
};

const ptSearchLabels = {
  guide: "Guia",
  section: "Seção",
  config: "Config",
  mcp: "MCP",
  cli: "CLI",
};

const renderSearchResults = (): string => {
  if (!searchIndex)
    return `<p class="search-message" role="status">${pt ? "Carregando busca…" : "Loading search…"}</p>`;
  const results = searchDocs(searchIndex, state.searchQuery, 16);
  const clampedIdx = Math.min(state.searchSelected, Math.max(0, results.length - 1));
  state.searchSelected = clampedIdx;

  return results.length === 0
    ? `<div class="search-message" role="status">${pt ? "Nenhum resultado para" : "No results for"} "${escapeHtml(state.searchQuery)}"</div>`
    : results
        .map(
          ({ entry }, idx) => `
            <a
              class="search-item ${idx === clampedIdx ? "selected" : ""}"
              href="${escapeHtml(entry.route)}"
              data-search-idx="${idx}"
            >
              <div class="search-item-head">
                <span class="search-badge ${entry.kind}">${pt ? ptSearchLabels[entry.kind] : entry.kind}</span>
                <strong>${escapeHtml(entry.title)}</strong>
              </div>
              <div class="search-item-sub">${escapeHtml(entry.subtitle)}</div>
              <div class="search-item-excerpt">${escapeHtml(entry.excerpt)}</div>
            </a>
          `,
        )
        .join("");
};

const scrollToAnchor = (anchor: string | undefined): void => {
  if (anchor === undefined || anchor.length === 0) {
    globalThis.scrollTo({ top: 0 });
    return;
  }
  globalThis.requestAnimationFrame(() => {
    const target = document.querySelector(`#${CSS.escape(anchor)}`);
    if (target !== null) {
      target.classList.add("anchor-target");
      target.scrollIntoView({ block: "start" });
    }
  });
};

const render = (): void => {
  const root = document.querySelector("#app");
  if (root === null) return;
  const route = parseHashRoute();

  let mainContent = "";
  if (route.view === "home") {
    document.title = homeTitle;
    mainContent = renderHome();
  } else {
    document.title = `${DOC_TITLES[route.slug] ?? "Docs"} · Arbitra`;
    const page = pageCache.get(route.slug);
    if (page === undefined) {
      mainContent = `<main class="doc-main"><p style="color:var(--text-muted)">${pt ? "Carregando documentação…" : "Loading documentation…"}</p></main>`;
      void loadDocPage(route.slug).then(() => {
        const current = parseHashRoute();
        if (current.view === "docs" && current.slug === route.slug) {
          render();
          scrollToAnchor(current.anchor);
        }
      });
    } else {
      mainContent = renderDocs(page);
    }
  }

  root.innerHTML = `${renderTopbar(route)}${mainContent}`;
};

const updateSearchResults = (): void => {
  const results = searchDialog.querySelector(".modal-results");
  if (results) results.innerHTML = renderSearchResults();
};

const openSearch = async (): Promise<void> => {
  state.searchSelected = 0;
  updateSearchResults();
  searchDialog.showModal();
  searchDialog.querySelector<HTMLInputElement>("input")?.focus();
  if (!searchIndex) {
    try {
      const { SEARCH_INDEX } = pt
        ? await import("./generated/pt-BR/search-index.ts")
        : await import("./generated/search-index.ts");
      searchIndex = SEARCH_INDEX;
      if (searchDialog.open) updateSearchResults();
    } catch {
      const results = searchDialog.querySelector(".modal-results");
      if (results)
        results.textContent = pt
          ? "Falha ao carregar. Reabra a busca para tentar de novo."
          : "Search could not load. Reopen it to try again.";
    }
  }
};

const toggleMenu = (): void => {
  state.sidebarOpen = !state.sidebarOpen;
  replaceSection(".topbar", renderTopbar(parseHashRoute()));
  document.querySelector<HTMLButtonElement>(".mobile-menu-btn")?.focus({ preventScroll: true });
};

document.addEventListener("click", (event: MouseEvent) => {
  const { target } = event;
  if (!(target instanceof HTMLElement)) return;

  const actionEl = target.closest<HTMLElement>("[data-action]");
  const action = actionEl?.dataset.action;

  if (action === "watch-demo") {
    const video = document.querySelector<HTMLVideoElement>("#demo-video");
    if (!video) return;
    video.controls = true;
    video.focus({ preventScroll: true });
    // WebKit can leave both tracks disabled despite the default attribute.
    const captions = video.querySelector<HTMLTrackElement>("track[default]");
    if (captions?.readyState === HTMLTrackElement.NONE) captions.track.mode = "showing";
    void video.play().catch(() => {
      video.controls = false;
      actionEl?.focus({ preventScroll: true });
    });
    return;
  }
  if (action === "open-search") {
    void openSearch();
    return;
  }
  if (target === searchDialog || action === "close-search") {
    searchDialog.close();
    return;
  }
  if (action === "toggle-theme") {
    toggleTheme();
    return;
  }
  if (action === "toggle-sidebar") {
    toggleMenu();
    return;
  }

  const installBtn = target.closest<HTMLElement>("[data-install-tab]");
  if (installBtn?.dataset.installTab !== undefined) {
    const tab = installBtn.dataset.installTab;
    if (tab === "npm" || tab === "npx" || tab === "cargo") {
      state.installTab = tab;
      replaceSection(".install-box", renderInstallBox());
      document
        .querySelector<HTMLButtonElement>(`[data-install-tab="${tab}"]`)
        ?.focus({ preventScroll: true });
    }
    return;
  }

  const heroBtn = target.closest<HTMLElement>("[data-hero-tab]");
  if (heroBtn?.dataset.heroTab !== undefined) {
    const tab = heroBtn.dataset.heroTab;
    if (tab === "trait" || tab === "source" || tab === "output") {
      state.heroTab = tab;
      replaceSection(".hero-code-card", renderHeroShowcase(tab, pt));
      document
        .querySelector<HTMLButtonElement>(`[data-hero-tab="${tab}"]`)
        ?.focus({ preventScroll: true });
    }
    return;
  }

  const aiBtn = target.closest<HTMLElement>("[data-ai-tab]");
  if (aiBtn?.dataset.aiTab !== undefined) {
    const tab = aiBtn.dataset.aiTab;
    if (tab === "derive" || tab === "check" || tab === "skill") {
      state.aiTab = tab;
      replaceSection(".ai-section", renderAiShowcase(tab, pt));
      document
        .querySelector<HTMLButtonElement>(`[data-ai-tab="${tab}"]`)
        ?.focus({ preventScroll: true });
    }
    return;
  }

  const benchBtn = target.closest<HTMLElement>("[data-bench-tab]");
  if (benchBtn?.dataset.benchTab !== undefined) {
    const tab = benchBtn.dataset.benchTab;
    if (tab === "context" || tab === "cache" || tab === "pairs") {
      state.benchTab = tab;
      replaceSection(".bench-section", renderBenchmarkShowcase(tab, pt));
      document
        .querySelector<HTMLButtonElement>(`[data-bench-tab="${tab}"]`)
        ?.focus({ preventScroll: true });
    }
    return;
  }

  const provider = target.closest<HTMLElement>("[data-provider]")?.dataset.provider;
  const client = target.closest<HTMLElement>("[data-client]")?.dataset.client;
  if (
    provider === "Codex CLI" ||
    provider === "Claude CLI" ||
    provider === "AGY CLI" ||
    provider === "TypeSafe Jev" ||
    provider === "Ollama / HTTP"
  ) {
    state.providerTab = provider;
  } else if (
    client === "Codex" ||
    client === "Claude Code" ||
    client === "Antigravity" ||
    client === "GitHub CI"
  ) {
    state.clientTab = client;
  }
  const stack = target.closest<HTMLElement>(".service-showcase");
  if (stack && (provider !== undefined || client !== undefined)) {
    const expanded = stack.querySelector("details")?.open ?? false;
    stack.outerHTML = renderWorkbenchShowcase(state.providerTab, state.clientTab, pt, expanded);
    document
      .querySelector<HTMLButtonElement>(
        provider === undefined
          ? `[data-client="${state.clientTab}"]`
          : `[data-provider="${state.providerTab}"]`,
      )
      ?.focus({ preventScroll: true });
    return;
  }

  const copyBtn = target.closest<HTMLElement>("[data-copy], [data-copy-raw]");
  if (copyBtn !== null) {
    const raw =
      copyBtn.dataset.copyRaw ??
      (copyBtn.dataset.copy === undefined ? "" : decodeBase64Utf8(copyBtn.dataset.copy));
    void navigator.clipboard?.writeText(raw);
    const prev = copyBtn.textContent;
    copyBtn.textContent = pt ? "Copiado!" : "Copied!";
    setTimeout(() => {
      copyBtn.textContent = prev;
    }, 1400);
    return;
  }

  if (target.closest(".search-item") !== null) {
    searchDialog.close();
  }
  if (state.sidebarOpen && target.closest("#site-menu a") !== null) {
    toggleMenu();
  }
});

document.addEventListener("input", (event: Event) => {
  const { target } = event;
  if (target instanceof HTMLInputElement && target.id === "search-input") {
    state.searchQuery = target.value;
    state.searchSelected = 0;
    updateSearchResults();
  }
});

document.addEventListener("keydown", (event: KeyboardEvent) => {
  if (event.isComposing) return;
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    if (searchDialog.open) searchDialog.close();
    else void openSearch();
    return;
  }
  if (
    event.key === "/" &&
    !searchDialog.open &&
    !(document.activeElement instanceof HTMLInputElement) &&
    !(document.activeElement instanceof HTMLTextAreaElement)
  ) {
    event.preventDefault();
    void openSearch();
    return;
  }
  if (!searchDialog.open) {
    if (event.key === "Escape" && state.sidebarOpen) toggleMenu();
    return;
  }
  if (event.key === "Escape") {
    event.preventDefault();
    searchDialog.close();
    return;
  }
  if (event.key === "Tab") {
    const controls = [...searchDialog.querySelectorAll<HTMLElement>("input, button, a[href]")];
    const first = controls[0];
    const last = controls.at(-1);
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last?.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first?.focus();
    }
    return;
  }
  if (!(event.target instanceof HTMLInputElement)) return;
  const links = searchDialog.querySelectorAll<HTMLAnchorElement>(".search-item");
  if (links.length === 0) return;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    links[state.searchSelected]?.classList.remove("selected");
    const delta = event.key === "ArrowDown" ? 1 : -1;
    state.searchSelected = Math.max(0, Math.min(links.length - 1, state.searchSelected + delta));
    const selected = links[state.searchSelected];
    selected?.classList.add("selected");
    selected?.scrollIntoView({ block: "nearest" });
  } else if (event.key === "Enter") {
    event.preventDefault();
    links[state.searchSelected]?.click();
  }
});

globalThis.addEventListener("hashchange", () => {
  const route = parseHashRoute();
  state.sidebarOpen = false;
  if (searchDialog.open) searchDialog.close();
  render();
  scrollToAnchor(route.anchor);
});

initTheme();
const initialRoute = parseHashRoute();
render();
if (initialRoute.anchor !== undefined) scrollToAnchor(initialRoute.anchor);
