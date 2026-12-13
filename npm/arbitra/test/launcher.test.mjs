import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { platformPackageName, resolveBinaryPath } from "../index.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const binLauncher = join(root, "npm/arbitra/bin/arbitra.mjs");
const ext = process.platform === "win32" ? ".exe" : "";
const localBinary = [
  join(root, "target/release", `arbitra${ext}`),
  join(root, "target/debug", `arbitra${ext}`),
].find((p) => existsSync(p));

test("platformPackageName maps all supported targets", () => {
  assert.equal(platformPackageName("darwin", "arm64"), "@inaiat/arbitra-darwin-arm64");
  assert.equal(platformPackageName("darwin", "x64"), "@inaiat/arbitra-darwin-x64");
  assert.equal(platformPackageName("linux", "arm64"), "@inaiat/arbitra-linux-arm64");
  assert.equal(platformPackageName("linux", "x64"), "@inaiat/arbitra-linux-x64");
  assert.equal(platformPackageName("win32", "arm64"), "@inaiat/arbitra-win32-arm64");
  assert.equal(platformPackageName("win32", "x64"), "@inaiat/arbitra-win32-x64");
  assert.equal(platformPackageName("freebsd", "x64"), undefined);
});

test("resolveBinaryPath uses optional dependency resolver", () => {
  const resolved = resolveBinaryPath({
    env: {},
    platform: "darwin",
    arch: "arm64",
    resolve: (id) => `/fake/node_modules/${id}/bin/arbitra`,
  });
  assert.equal(resolved, "/fake/node_modules/@inaiat/arbitra-darwin-arm64/bin/arbitra");
});

test("resolveBinaryPath gives actionable error when optional package is missing", () => {
  assert.throws(
    () =>
      resolveBinaryPath({
        env: {},
        platform: "linux",
        arch: "x64",
        resolve: () => {
          throw new Error("MODULE_NOT_FOUND");
        },
      }),
    /Missing optional native package "@inaiat\/arbitra-linux-x64"/,
  );
});

test("resolveBinaryPath respects ARBITRA_BINARY_PATH override and validates existence", () => {
  assert.throws(
    () =>
      resolveBinaryPath({
        env: { ARBITRA_BINARY_PATH: "/definitely/missing/arbitra" },
      }),
    /ARBITRA_BINARY_PATH points to a missing binary/,
  );

  if (localBinary) {
    assert.equal(
      resolveBinaryPath({ env: { ARBITRA_BINARY_PATH: localBinary } }),
      localBinary,
    );
  }
});

test("CLI launcher forwards --version and MCP stdio JSON-RPC", (t) => {
  if (!localBinary) {
    t.skip("No locally compiled Rust binary found; run cargo build first.");
    return;
  }

  const env = { ...process.env, ARBITRA_BINARY_PATH: localBinary };

  const versionRes = spawnSync(process.execPath, [binLauncher, "--version"], {
    encoding: "utf8",
    env,
  });
  assert.equal(versionRes.status, 0);
  assert.match(versionRes.stdout, /^arbitra \d+\.\d+\.\d+/);

  const mcpRes = spawnSync(process.execPath, [binLauncher, "mcp"], {
    encoding: "utf8",
    env,
    input: `${JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "initialize",
      params: { protocolVersion: "2025-11-25" },
    })}\n`,
  });
  assert.equal(mcpRes.status, 0);
  const reply = JSON.parse(mcpRes.stdout.trim());
  assert.equal(reply.result.serverInfo.name, "arbitra");
});

test("CLI distinguishes empty coverage from a clean review without API keys", (t) => {
  if (!localBinary) {
    t.skip("Run cargo build first.");
    return;
  }
  const cwd = mkdtempSync(join(tmpdir(), "arbitra-empty-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  writeFileSync(join(cwd, "example.ts"), "export const ok = true;\n");
  const env = { ...process.env, ARBITRA_BINARY_PATH: localBinary };
  delete env.OPENROUTER_API_KEY;
  const result = spawnSync(
    process.execPath,
    [binLauncher, "check", "example.ts", "--format", "json", "--no-cache"],
    { cwd, env, encoding: "utf8" },
  );
  assert.equal(result.status, 2, result.stderr);
  const { summary } = JSON.parse(result.stdout);
  assert.equal(summary.status, "no-traits");
  assert.equal(summary.selectedFiles, 1);
  assert.equal(summary.assessments, 0);
});

test("release tags must match Cargo and npm versions", () => {
  const result = spawnSync(process.execPath, [join(root, "scripts/stage-npm-packages.mjs"), "--check"], {
    env: { ...process.env, GITHUB_REF_TYPE: "tag", GITHUB_REF_NAME: "v0.0.0-invalid" },
    encoding: "utf8",
  });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /Release tag must match/);
});

test("packed native dependency runs offline without a binary override", (t) => {
  if (!localBinary || process.platform === "win32") {
    t.skip("Requires a local Unix build and npm.");
    return;
  }
  const cwd = mkdtempSync(join(tmpdir(), "arbitra-pack-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const env = { ...process.env };
  delete env.ARBITRA_BINARY_PATH;
  const opts = { cwd, env, encoding: "utf8" };
  execFileSync(process.execPath, [
    join(root, "scripts/stage-npm-packages.mjs"), "--current", "--out-dir", join(cwd, "packages"),
  ], opts);
  const tarballs = JSON.parse(execFileSync("npm", [
    "pack", "--json", "--ignore-scripts", "./packages/arbitra", "./packages/" + platformPackageName(),
  ], opts)).map((pkg) => "./" + pkg.filename);
  assert.equal(tarballs.length, 2);
  execFileSync("npm", ["install", "--prefix", cwd, "--offline", "--no-audit", "--no-fund", "--ignore-scripts", ...tarballs], opts);
  const cli = join(cwd, "node_modules/.bin/arbitra");
  assert.equal(execFileSync(cli, ["--version"], opts), execFileSync(localBinary, ["--version"], opts));
  assert.match(execFileSync(cli, ["check", "--help"], opts), /--staged/);
  assert.deepEqual(JSON.parse(execFileSync(cli, ["history", "--json"], opts)), []);
});
