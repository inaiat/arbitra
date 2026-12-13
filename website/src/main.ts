import "./styles.css";

import {
  DOC_LOADERS,
  DOC_TITLES,
  NAV_SECTIONS,
  type SearchEntry,
  SITE_META,
  type DocPage,
} from "./generated/site-data.ts";
import {
  renderAiShowcase,
  renderBenchmarkShowcase,
  renderBottomCta,
  renderHeroShowcase,
  renderWorkbenchShowcase,
  type AiTab,
  type BenchTab,
  type ClientTab,
  type HeroTab,
  type ProviderTab,
} from "./home-sections.ts";
import { searchDocs } from "./search.ts";

type Route =
  | { readonly view: "home" }
  | { readonly view: "docs"; readonly slug: string; readonly anchor?: string };

const ALL_ORDERED_SLUGS: readonly string[] = NAV_SECTIONS.flatMap((section) =>
  section.items.map((item) => item.slug),
);

const INSTALL_COMMANDS: Readonly<Record<"npm" | "npx" | "cargo", string>> = {
  npm: "npm install -g arbitra",
  npx: "npx arbitra init",
  cargo: "cargo install --locked arbitra",
};

const homeTitle = document.title;
const searchDialog = document.querySelector<HTMLDialogElement>("#doc-search");
if (!searchDialog) throw new Error("Missing search dialog");
let searchIndex: readonly SearchEntry[] | undefined = undefined;

const state = {
  installTab: "npm" as "npm" | "npx" | "cargo",
  heroTab: "trait" as HeroTab,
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
  if (raw.length === 0) return { view: "home" };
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

const toggleTheme = (): void => {
  state.theme = state.theme === "dark" ? "light" : "dark";
  document.documentElement.dataset.theme = state.theme;
  globalThis.localStorage.setItem("arbitra-theme", state.theme);
  render();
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
        <button class="icon-btn mobile-menu-btn" type="button" data-action="toggle-sidebar" aria-controls="site-menu" aria-expanded="${String(state.sidebarOpen)}" aria-label="Toggle navigation">☰</button>
        <a class="brand" href="#/">
          <span class="brand-mark">A</span>
          <span>Arbitra</span>
          <span class="version-pill">v${escapeHtml(SITE_META.version)}</span>
        </a>
        <nav id="site-menu" class="nav-links ${state.sidebarOpen ? "open" : ""}" aria-label="Main navigation">
          <a class="nav-link ${isDocs && ["quickstart", "traits", "git-workflows", "overview"].includes(slug) ? "active" : ""}" href="#/docs/quickstart">Docs</a>
          <a class="nav-link ${isDocs && ["configuration", "providers"].includes(slug) ? "active" : ""}" href="#/docs/configuration">Config</a>
          <a class="nav-link ${isDocs && slug === "detection" ? "active" : ""}" href="#/docs/detection">Detection</a>
          <a class="nav-link ${isDocs && slug === "cli" ? "active" : ""}" href="#/docs/cli">CLI</a>
          <a class="nav-link ${isDocs && slug === "benchmarks" ? "active" : ""}" href="#/docs/benchmarks">Benchmarks</a>
          <a class="nav-link nav-link-accent ${isDocs && (slug === "mcp-setup" || slug.startsWith("agents/")) ? "active" : ""}" href="#/docs/mcp-setup">MCP &amp; Agents</a>
          ${isDocs && state.sidebarOpen ? `<div class="mobile-doc-links">${renderDocLinks(slug)}</div>` : ""}
        </nav>
      </div>
      <div class="topbar-right">
        <button class="search-trigger" type="button" data-action="open-search">
          <span>Search<span class="search-detail"> docs, CLI &amp; config…</span></span>
          <span class="kbd">⌘K</span>
        </button>
        <button class="icon-btn" type="button" data-action="toggle-theme" title="Toggle theme" aria-label="Toggle theme">
          ${state.theme === "dark" ? "☀" : "☾"}
        </button>
        <a class="icon-btn" href="${escapeHtml(SITE_META.repoUrl)}" target="_blank" rel="noopener noreferrer" title="GitHub" aria-label="GitHub">GH</a>
      </div>
    </header>
  `;
};

const renderHome = (): string => {
  const installCmd = INSTALL_COMMANDS[state.installTab];
  const installTabs = ["npm", "npx", "cargo"] as const;

  return `
    <main class="home">
      <section class="hero" aria-labelledby="home-title">
        <div class="hero-grid">
          <div class="hero-intro">
            <div class="hero-eyebrow">
              <span>Arbitra v${escapeHtml(SITE_META.version)}</span>
              <span aria-hidden="true">·</span>
              <span>Rust CLI + MCP Server</span>
            </div>
            <h1 id="home-title">Calibrate your coding agent. <em>Enforce your standards with verified evidence.</em></h1>
            <p class="hero-sub">
              Turn engineering feedback into version-controlled Markdown traits in
              <code>.agents/traits/</code>. Review files, Git diffs, or staged snapshots with
              Tree-sitter context, distant import resolution, exact line verification, and
              persistent SQLite caching.
            </p>
            <div class="hero-tools">
              <div class="hero-actions">
                <a class="btn btn-primary" href="#/docs/quickstart">Start in 2 minutes →</a>
                <a class="btn" href="#/docs/mcp-setup">Connect MCP</a>
                <a class="home-text-link" href="#/docs/detection">How detection works</a>
              </div>
              <div class="install-box" role="group" aria-label="Install Arbitra">
                <div class="install-tabs">
                  ${installTabs
                    .map(
                      (tab) =>
                        `<button type="button" class="install-tab ${state.installTab === tab ? "active" : ""}" aria-pressed="${String(state.installTab === tab)}" data-install-tab="${tab}">${tab}</button>`,
                    )
                    .join("")}
                </div>
                <span class="install-cmd">${escapeHtml(installCmd)}</span>
                <button type="button" class="code-btn" data-copy-raw="${escapeHtml(installCmd)}">Copy</button>
              </div>
            </div>
            <ul class="hero-proof" aria-label="Key highlights">
              <li><strong>Single Rust binary</strong> 0 runtime deps</li>
              <li><strong>Zero API keys</strong> via Codex / Claude / AGY SSO</li>
              <li><strong>Verified quotes</strong> exact line &amp; SARIF regions</li>
              <li><strong>SQLite cache</strong> survives restarts</li>
            </ul>
          </div>
          ${renderHeroShowcase(state.heroTab)}
        </div>
      </section>

      <section class="adoption-section" aria-labelledby="adoption-heading">
        <header class="section-head">
          <div>
            <h2 id="adoption-heading">Adopt one standard at a time</h2>
            <p class="section-sub">Plain Markdown files in Git, zero vendor lock-in. Start with one convention and scale across every repository.</p>
          </div>
        </header>
        <div class="adoption-grid">
          <article>
            <code>Stage 1 · Derive</code>
            <h3>Capture feedback once</h3>
            <p>When you correct an agent or agree on an idiom in PR review, save it as an atomic <code>.agents/traits/&lt;name&gt;.md</code> file with explicit approval via <code>derive_trait</code>.</p>
            <a href="#/docs/traits">Trait format &amp; layering →</a>
          </article>
          <article>
            <code>Stage 2 · Check</code>
            <h3>Verify every branch &amp; alias</h3>
            <p>Evaluate explicit globs, <code>--diff</code>, or <code>--staged</code> blobs. Tree-sitter keeps declarations intact, traces distant imports, and verifies every quoted line verbatim.</p>
            <a href="#/docs/detection">Explore detection &amp; evidence →</a>
          </article>
          <article>
            <code>Stage 3 · Enforce</code>
            <h3>Gate CI &amp; multi-repo agents</h3>
            <p>Share one global <code>arbitra mcp</code> across repos with strict <code>projectRoot</code> and <code>.env</code> isolation, and upload SARIF 2.1.0 directly to GitHub Code Scanning.</p>
            <a href="#/docs/git-workflows">Configure Git diffs &amp; SARIF →</a>
          </article>
        </div>
      </section>

      ${renderWorkbenchShowcase(state.providerTab, state.clientTab)}

      ${renderAiShowcase(state.aiTab)}

      ${renderBenchmarkShowcase(state.benchTab)}

      ${renderBottomCta(SITE_META.repoUrl)}
    </main>
  `;
};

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
      <nav id="docs-sidebar" class="sidebar" aria-label="Documentation">
        ${renderDocLinks(page.slug)}
      </nav>
      <main class="doc-main">
        <div class="doc-meta">
          <span>${escapeHtml(page.group)} / ${escapeHtml(page.title)}</span>
          <a href="${escapeHtml(SITE_META.repoUrl)}/blob/main/${escapeHtml(page.source)}" target="_blank" rel="noopener noreferrer">Source: ${escapeHtml(page.source)}</a>
        </div>
        ${sectionLinks ? `<details class="compact-toc"><summary>On this page</summary><nav aria-label="Sections">${sectionLinks}</nav></details>` : ""}
        <article class="doc-prose">${page.html}</article>
        <nav class="doc-pager" aria-label="Pagination">
          ${
            prevSlug !== undefined && prevTitle !== undefined
              ? `<a class="pager-card" href="#/docs/${escapeHtml(prevSlug)}"><span class="pager-label">← Previous</span><span class="pager-title">${escapeHtml(prevTitle)}</span></a>`
              : "<div></div>"
          }
          ${
            nextSlug !== undefined && nextTitle !== undefined
              ? `<a class="pager-card next" href="#/docs/${escapeHtml(nextSlug)}"><span class="pager-label">Next →</span><span class="pager-title">${escapeHtml(nextTitle)}</span></a>`
              : "<div></div>"
          }
        </nav>
      </main>
      <aside class="toc" aria-label="On this page">
        <div class="toc-title">On This Page</div>
        ${sectionLinks || '<span class="toc-link">Top of page</span>'}
      </aside>
    </div>
  `;
};

const renderSearchResults = (): string => {
  if (!searchIndex) return '<p class="search-message" role="status">Loading search…</p>';
  const results = searchDocs(searchIndex, state.searchQuery, 16);
  const clampedIdx = Math.min(state.searchSelected, Math.max(0, results.length - 1));
  state.searchSelected = clampedIdx;

  return results.length === 0
    ? `<div class="search-message" role="status">No results for "${escapeHtml(state.searchQuery)}"</div>`
    : results
        .map(
          ({ entry }, idx) => `
            <a
              class="search-item ${idx === clampedIdx ? "selected" : ""}"
              href="${escapeHtml(entry.route)}"
              data-search-idx="${idx}"
            >
              <div class="search-item-head">
                <span class="search-badge ${entry.kind}">${entry.kind}</span>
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
      mainContent = `<main class="doc-main"><p style="color:var(--text-muted)">Loading documentation…</p></main>`;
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
      const { SEARCH_INDEX } = await import("./generated/search-index.ts");
      searchIndex = SEARCH_INDEX;
      if (searchDialog.open) updateSearchResults();
    } catch {
      const results = searchDialog.querySelector(".modal-results");
      if (results) results.textContent = "Search could not load. Reopen it to try again.";
    }
  }
};

const toggleMenu = (): void => {
  state.sidebarOpen = !state.sidebarOpen;
  render();
  document.querySelector<HTMLButtonElement>(".mobile-menu-btn")?.focus({ preventScroll: true });
};

document.addEventListener("click", (event: MouseEvent) => {
  const { target } = event;
  if (!(target instanceof HTMLElement)) return;

  const actionEl = target.closest<HTMLElement>("[data-action]");
  const action = actionEl?.dataset.action;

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
      render();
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
      render();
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
      render();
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
      render();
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
    stack.outerHTML = renderWorkbenchShowcase(state.providerTab, state.clientTab, expanded);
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
    copyBtn.textContent = "Copied!";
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
  scrollToAnchor(route.view === "docs" ? route.anchor : undefined);
});

initTheme();
const initialRoute = parseHashRoute();
render();
if (initialRoute.view === "docs") {
  scrollToAnchor(initialRoute.anchor);
}
