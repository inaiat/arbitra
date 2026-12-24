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
import { renderDemo } from "../src/home-sections.ts";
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
    assert.doesNotMatch(html, /autoplay|<dialog/u);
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

void test("generated docs cover every nav item and all internal links resolve", async () => {
  assert.equal(SITE_META.pageCount, 14);
  assert.ok(SITE_META.configCount >= 18);
  assert.ok(SITE_META.cliCount >= 16);
  assert.ok(SITE_META.mcpCount >= 10);

  const slugSet = new Set(DOC_SLUGS);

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
});

void test("Brazilian Portuguese covers every guide, link and search target", async () => {
  assert.deepEqual(pt.DOC_SLUGS, DOC_SLUGS);
  assert.equal(pt.DOC_TITLES["why-arbitra"], "Por que usar o Arbitra?");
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
});

void test("detection guide renders Mermaid pipeline as interactive flowchart cards", async () => {
  const detection = await DOC_LOADERS.detection?.();
  assert.ok(detection !== undefined);
  assert.match(detection.html, /class="mermaid-flow"/u);
  assert.equal(detection.html.includes("lang-mermaid"), false);
});

void test("search finds guides, config keys, CLI flags, and MCP parameters with unique row anchors", async () => {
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

  const stagedHits = searchDocs(SEARCH_INDEX, "--staged");
  assert.equal(stagedHits[0]?.entry.kind, "cli");
  assert.equal(stagedHits[0]?.entry.title, "--staged");

  const rootHits = searchDocs(SEARCH_INDEX, "projectRoot");
  assert.ok(rootHits.some(({ entry }) => entry.kind === "mcp" && entry.title === "projectRoot"));
});

void test("root llms.txt and published website/public/llms.txt stay in sync", () => {
  const rootLlms = readFileSync(resolve(testsDir, "../../llms.txt"), "utf8");
  const publicLlms = readFileSync(resolve(testsDir, "../public/llms.txt"), "utf8");
  assert.equal(publicLlms, rootLlms);
});

void test("root schema.json and published website/public/schema.json stay in sync", () => {
  const rootSchema = readFileSync(resolve(testsDir, "../../schema.json"), "utf8");
  const publicSchema = readFileSync(resolve(testsDir, "../public/schema.json"), "utf8");
  assert.equal(publicSchema, rootSchema);
  const parsed = JSON.parse(publicSchema) as { $id?: string; title?: string };
  assert.equal(parsed.$id, "https://inaiat.github.io/arbitra/schema.json");
  assert.equal(parsed.title, "Arbitra Configuration");
});

void test("renderInline escapes HTML once and neutralizes unsafe schemes", () => {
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

  const md = renderMarkdown("##### Heading Five\n- Item\n", sourceFile);
  assert.match(md.html, /<h5 id="heading-five">/u);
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

  for (const relPath of ["../src/home-sections.ts", "../src/main.ts"]) {
    const source = readFileSync(resolve(testsDir, relPath), "utf8");
    for (const match of source.matchAll(/#\/docs\/([a-z0-9/_-]+)(?:#([a-z0-9-]+))?/gu)) {
      const [, slug, anchor] = match;
      assert.ok(
        slug !== undefined && slugSet.has(slug),
        `Broken link in ${relPath}: #/docs/${String(slug)}`,
      );
      if (anchor !== undefined) {
        const page = loadedPages.get(slug);
        assert.ok(
          page !== undefined && page.html.includes(`id="${anchor}"`),
          `Missing anchor "${anchor}" on page "${slug}" referenced in ${relPath}`,
        );
      }
    }
  }
});
