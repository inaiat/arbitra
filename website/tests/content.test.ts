import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { test } from "node:test";

import { renderInline, renderMarkdown } from "../scripts/build-content.mjs";
import {
  DOC_LOADERS,
  DOC_SLUGS,
  NAV_SECTIONS,
  SITE_META,
  type DocPage,
} from "../src/generated/site-data.ts";
import { SEARCH_INDEX } from "../src/generated/search-index.ts";
import * as pt from "../src/generated/pt-BR/site-data.ts";
import { SEARCH_INDEX as ptIndex } from "../src/generated/pt-BR/search-index.ts";
import {
  renderBenchmarkShowcase,
  renderDemo,
  renderFooter,
  renderWorkbenchShowcase,
} from "../src/home-sections.ts";
import { searchDocs } from "../src/search.ts";

const testsDir = import.meta.dirname;

void test("home shows the video poster before inline playback with localized captions", () => {
  for (const language of ["en", "pt-BR"]) {
    const html = renderDemo(language === "pt-BR");
    assert.match(html, /id="demo"/u);
    assert.match(
      html,
      /<video [^>]*playsinline[^>]*preload="none"[^>]*poster="\.\/arbitra-demo\.webp"/u,
    );
    assert.match(html, /<button [^>]*data-action="watch-demo"[^>]*aria-controls="demo-video"/u);
    assert.ok(html.includes(language === "en" ? "Watch the demo" : "Assistir ao vídeo"));
    assert.doesNotMatch(html, /autoplay|<dialog|<iframe/u);
    assert.match(html, /<a [^>]*href="https:\/\/youtu\.be\/QoJpJY12IzI"/u);
    assert.ok(
      html.includes(
        language === "en" ? "Full tutorial on YouTube" : "Tutorial completo no YouTube",
      ),
    );
    assert.match(html, /<time datetime="PT2M15S">2:15<\/time>/u);
    assert.deepEqual(
      [...html.matchAll(/<track [^>]*srclang="([^"]+)"[^>]* default>/gu)].map((match) => match[1]),
      [language],
    );
    const media = [...html.matchAll(/(?:src|poster)="\.\/([^"]+)"/gu)];
    assert.equal(media.length, 4);
    for (const [, file] of media) {
      assert.ok(
        file !== undefined && existsSync(resolve(testsDir, "../public", file)),
        `Missing ${file}`,
      );
    }
  }
});

void test("workbench exposes direct copy buttons, Ollama CI, Cursor MCP JSON, and footer links", () => {
  const ghCi = renderWorkbenchShowcase("Ollama / HTTP", "GitHub CI", false);
  assert.match(ghCi, /provider:\s*ollama|provider<\/span>:\s*ollama/u);
  assert.match(ghCi, /qwen3:4b-instruct/u);
  assert.match(ghCi, /data-copy="/u);
  assert.doesNotMatch(ghCi, /stack-source/u);

  const cursorPt = renderWorkbenchShowcase("Codex CLI", "Cursor / MCP", true);
  assert.match(cursorPt, /mcpServers/u);
  assert.match(cursorPt, /Executa em sandbox efêmero/u);

  const pairsPlot = renderBenchmarkShowcase("pairs", true);
  assert.match(pairsPlot, /100%/u);
  assert.match(pairsPlot, /#\/docs\/benchmarks#1-cem-pares-de-alteracoes-em-python/u);
  assert.doesNotMatch(pairsPlot, /\b0 \/ 200\b/u);

  const footer = renderFooter("https://github.com/inaiat/arbitra", "0.1.9", false);
  assert.match(footer, /arbitra-action/u);
  assert.match(footer, /@inaiat_dev/u);
  assert.match(footer, /\.\/llms\.txt/u);
});

void test("generated docs cover every nav item, starter traits gallery, markdown copy, and all internal links resolve", async () => {
  assert.equal(SITE_META.pageCount, 15);
  assert.ok(SITE_META.configCount >= 19);
  assert.ok(SITE_META.cliCount >= 19);
  assert.ok(SITE_META.mcpCount >= 10);

  const slugSet = new Set(DOC_SLUGS);
  assert.ok(slugSet.has("starter-traits"));

  const navItems = NAV_SECTIONS.flatMap((section) => section.items);
  const pages = await Promise.all(
    navItems.map(async (item) => {
      const loader = DOC_LOADERS[item.slug];
      assert.ok(loader !== undefined, `Missing DOC_LOADERS entry for ${item.slug}`);
      return [item, await loader()] as const;
    }),
  );

  for (const [item, page] of pages) {
    assert.ok(page.html.length > 100, `Expected non-empty HTML for ${item.slug}`);
    assert.ok(page.markdown.length > 100, `Expected non-empty raw Markdown for ${item.slug}`);
    assert.equal(
      page.html.includes("&amp;amp;"),
      false,
      `Page "${item.slug}" contains double-escaped "&amp;amp;"`,
    );
    for (const anchor of page.html.matchAll(/class="heading-anchor" href="([^"]+)"/gu)) {
      assert.ok(
        anchor[1]?.startsWith(`#/docs/${item.slug}#`) === true,
        `Heading anchor escaped ${item.slug}: ${anchor[1]}`,
      );
    }
    for (const match of page.html.matchAll(/href="#\/docs\/([^"#]+)(?:#[^"]*)?"/gu)) {
      const targetSlug = match[1];
      assert.ok(
        targetSlug !== undefined && slugSet.has(targetSlug),
        `Page "${item.slug}" contains broken internal link to "#/docs/${String(targetSlug)}"`,
      );
    }
  }

  const traitsPage = await DOC_LOADERS.traits?.();
  assert.ok(traitsPage !== undefined);
  assert.equal(traitsPage.html.includes("_why_"), false);
  assert.match(traitsPage.html, /<em>why<\/em>/u);

  const galleryPage = await DOC_LOADERS["starter-traits"]?.();
  assert.ok(galleryPage !== undefined);
  assert.equal((galleryPage.html.match(/<article class="trait-card\b/gu) ?? []).length, 10);
  assert.match(galleryPage.html, /structured-logs-without-pii/u);
  assert.match(galleryPage.markdown, /name: structured-logs-without-pii/u);

  const skillPage = await DOC_LOADERS["agents/skill"]?.();
  assert.ok(skillPage !== undefined);
  assert.match(skillPage.html, /<ol>[\s\S]*<ul><li>Clients supporting MCP form elicitation/u);

  const overviewPage = await DOC_LOADERS.overview?.();
  assert.ok(overviewPage !== undefined);
  assert.match(overviewPage.html, /href="#demo"/u);
  assert.match(
    overviewPage.html,
    /<a href="https:\/\/youtu\.be\/QoJpJY12IzI"[^>]*><img src="\.\/arbitra-tutorial\.jpg"/u,
  );
  assert.equal(overviewPage.html.includes('href="https://inaiat.github.io/arbitra/#demo"'), false);
  assert.equal(overviewPage.html.includes('stage-<span class="tok-kw">npm</span>-packages'), false);
});

void test("Brazilian Portuguese covers every guide, link and search target", async () => {
  assert.deepEqual(pt.DOC_SLUGS, DOC_SLUGS);
  assert.equal(pt.DOC_TITLES["why-arbitra"], "Por que usar o Arbitra?");
  assert.equal(pt.DOC_TITLES["starter-traits"], "Galeria de traits prontos");
  const pages = new Map<string, DocPage>();
  const loaded = await Promise.all(Object.values(pt.DOC_LOADERS).map(async (loader) => loader()));
  for (const page of loaded) {
    assert.ok(page !== undefined && page.title.length > 0 && page.group.length > 0);
    const { slug } = page;
    if (page.source.startsWith("website/guides/")) {
      assert.equal(page.source, `website/guides/pt-BR/${slug}.md`);
      assert.match(page.html, /<h1 /u);
    } else {
      assert.match(page.title, /\(EN\)$/u);
    }
    pages.set(slug, page);
  }
  const routes = ptIndex.map(({ route }) => route);
  for (const page of pages.values()) {
    for (const match of page.html.matchAll(/href="(#\/docs\/[^"]+)"/gu)) {
      if (match[1] !== undefined) routes.push(match[1]);
    }
  }
  for (const route of routes) {
    const [slug, anchor] = route.slice("#/docs/".length).split("#");
    const target = pages.get(slug ?? "");
    assert.ok(target, route);
    if (anchor !== undefined) assert.ok(target.html.includes(`id="${anchor}"`), route);
  }
  for (const kind of ["cli", "config", "mcp"]) {
    const entries = (index: typeof ptIndex) =>
      index.filter((entry) => entry.kind === kind).map((entry) => entry.title);
    assert.deepEqual(entries(ptIndex), entries(SEARCH_INDEX));
  }
  assert.equal(searchDocs(ptIndex, "configuracao")[0]?.entry.title, "Configuração");
  assert.equal(searchDocs(ptIndex, "--staged")[0]?.entry.kind, "cli");
  assert.match(pages.get("detection")?.html ?? "", /class="mermaid-flow"/u);
  assert.equal(
    ((pages.get("starter-traits")?.html ?? "").match(/<article class="trait-card\b/gu) ?? [])
      .length,
    10,
  );
});

void test("detection guide renders Mermaid pipeline as interactive flowchart cards", async () => {
  const detection = await DOC_LOADERS.detection?.();
  assert.ok(detection !== undefined);
  assert.match(detection.html, /class="mermaid-flow"/u);
  assert.equal(detection.html.includes("lang-mermaid"), false);
});

void test("search finds guides, config keys, CLI flags, MCP parameters, and deep section content", async () => {
  const refEntries = SEARCH_INDEX.filter(
    ({ kind }) => kind === "config" || kind === "cli" || kind === "mcp",
  );
  assert.equal(new Set(refEntries.map((entry) => entry.route)).size, refEntries.length);

  const configPage = await DOC_LOADERS.configuration?.();
  const cliPage = await DOC_LOADERS.cli?.();
  const mcpPage = await DOC_LOADERS["mcp-setup"]?.();
  assert.ok(configPage && cliPage && mcpPage);

  const pageByKind: Record<"config" | "cli" | "mcp", DocPage> = {
    config: configPage,
    cli: cliPage,
    mcp: mcpPage,
  };

  for (const entry of refEntries) {
    const kind = entry.kind as "config" | "cli" | "mcp";
    const anchor = entry.route.split("#")[2];
    assert.ok(
      anchor !== undefined &&
        anchor.length > 0 &&
        pageByKind[kind].html.includes(`<tr id="${anchor}">`),
      entry.route,
    );
  }

  const hostsHits = searchDocs(SEARCH_INDEX, "ARBITRA_ALLOWED_HOSTS");
  assert.equal(hostsHits[0]?.entry.kind, "config");
  assert.equal(hostsHits[0]?.entry.title, "ARBITRA_ALLOWED_HOSTS");

  const configFlagHits = searchDocs(SEARCH_INDEX, "--config");
  assert.equal(configFlagHits[0]?.entry.kind, "cli");

  const stagedHits = searchDocs(SEARCH_INDEX, "--staged");
  assert.equal(stagedHits[0]?.entry.kind, "cli");
  assert.equal(stagedHits[0]?.entry.title, "--staged");

  const rootHits = searchDocs(SEARCH_INDEX, "projectRoot");
  assert.ok(rootHits.some(({ entry }) => entry.kind === "mcp" && entry.title === "projectRoot"));

  const ignoreHits = searchDocs(SEARCH_INDEX, "arbitra-ignore-file");
  assert.ok(ignoreHits.some(({ entry }) => entry.route.startsWith("#/docs/traits#")));

  const qwenHits = searchDocs(SEARCH_INDEX, "qwen3:4b-instruct");
  assert.ok(qwenHits.some(({ entry }) => entry.route.startsWith("#/docs/git-workflows#")));

  const cursorHits = searchDocs(SEARCH_INDEX, "cursor");
  assert.ok(cursorHits.some(({ entry }) => entry.route.startsWith("#/docs/mcp-setup#")));

  assert.equal(searchDocs(SEARCH_INDEX, "").length, 12);
});

void test("root llms.txt, schema.json, and SEO files stay published and in sync", () => {
  const rootLlms = readFileSync(resolve(testsDir, "../../llms.txt"), "utf8");
  const publicLlms = readFileSync(resolve(testsDir, "../public/llms.txt"), "utf8");
  assert.equal(publicLlms, rootLlms);

  const rootSchema = readFileSync(resolve(testsDir, "../../schema.json"), "utf8");
  const publicSchema = readFileSync(resolve(testsDir, "../public/schema.json"), "utf8");
  assert.equal(publicSchema, rootSchema);
  const parsed = JSON.parse(publicSchema) as { $id?: string; title?: string };
  assert.equal(parsed.$id, "https://inaiat.github.io/arbitra/schema.json");
  assert.equal(parsed.title, "Arbitra Configuration");

  assert.ok(existsSync(resolve(testsDir, "../public/robots.txt")));
  assert.ok(existsSync(resolve(testsDir, "../public/sitemap.xml")));
  assert.ok(existsSync(resolve(testsDir, "../public/arbitra-report-preview.png")));
});

void test("renderInline escapes HTML once, parses _italics_, and neutralizes unsafe schemes", () => {
  const sourceFile = resolve(testsDir, "../../README.md");
  const xssLink = renderInline(
    "[click <script>alert(1)</script>](javascript:alert%281%29) and [ok](https://example.com/?a=1&b=2)",
    sourceFile,
  );
  assert.doesNotMatch(xssLink, /javascript:/iu);
  assert.match(xssLink, /<a href="#">click &lt;script&gt;alert\(1\)&lt;\/script&gt;<\/a>/u);
  assert.match(xssLink, /href="https:\/\/example\.com\/\?a=1&amp;b=2"/u);

  const xssImg = renderInline(
    "![alt](JaVaScRiPt:alert(1)) ![data](data:image/svg+xml,<svg/>)",
    sourceFile,
  );
  assert.doesNotMatch(xssImg, /javascript:/iu);
  assert.doesNotMatch(xssImg, /data:/iu);

  const emphasis = renderInline("Explains _why_ api_key_env stays untouched.", sourceFile);
  assert.match(emphasis, /<em>why<\/em>/u);
  assert.ok(emphasis.includes("api_key_env"));

  const md = renderMarkdown(
    "##### Heading Five\n1. Parent\n   - Nested bullet\n2. Second\n\n> [!TIP]\n> Helpful note.\n\n```sh\nvpx scripts/stage-npm-packages.mjs --current\n```\n",
    sourceFile,
  );
  assert.match(md.html, /<h5 id="heading-five">/u);
  assert.match(
    md.html,
    /<ol><li>Parent<ul><li>Nested bullet<\/li><\/ul><\/li><li>Second<\/li><\/ol>/u,
  );
  assert.match(md.html, /class="callout callout-tip"/u);
  assert.equal(md.html.includes('stage-<span class="tok-kw">npm</span>-packages'), false);
});

void test("home-sections and main doc links resolve to real pages and heading anchors", async () => {
  const slugSet = new Set(DOC_SLUGS);
  const loadedPages = new Map<string, DocPage>(
    await Promise.all(
      DOC_SLUGS.map(async (slug) => {
        const loader = DOC_LOADERS[slug];
        assert.ok(loader !== undefined);
        return [slug, await loader()] as const;
      }),
    ),
  );

  const ptPages = new Map<string, DocPage>(
    await Promise.all(
      pt.DOC_SLUGS.map(async (slug) => {
        const loader = pt.DOC_LOADERS[slug];
        assert.ok(loader !== undefined);
        return [slug, await loader()] as const;
      }),
    ),
  );

  for (const relPath of ["../src/home-sections.ts", "../src/main.ts"]) {
    const source = readFileSync(resolve(testsDir, relPath), "utf8");
    for (const match of source.matchAll(/#\/docs\/([a-z0-9/_-]+)(?:#([a-z0-9-]+))?/gu)) {
      const [, slug, anchor] = match;
      assert.ok(
        slug !== undefined && slugSet.has(slug),
        `Broken link in ${relPath}: #/docs/${String(slug)}`,
      );
      if (anchor !== undefined) {
        const enPage = loadedPages.get(slug);
        const ptPage = ptPages.get(slug);
        assert.ok(
          (enPage !== undefined && enPage.html.includes(`id="${anchor}"`)) ||
            (ptPage !== undefined && ptPage.html.includes(`id="${anchor}"`)),
          `Missing anchor "${anchor}" on page "${slug}" referenced in ${relPath}`,
        );
      }
    }
  }
});
