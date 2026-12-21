#!/usr/bin/env node
import { chmodSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const cargoTomlPath = join(root, "Cargo.toml");
const mainPkgPath = join(root, "npm/arbitra/package.json");
const serverManifestPath = join(root, "server.json");

export const TARGETS = [
  {
    pkg: "@inaiat/arbitra-darwin-arm64",
    rustTarget: "aarch64-apple-darwin",
    os: "darwin",
    cpu: "arm64",
    binName: "arbitra",
    description: "Native arbitra binary for macOS ARM64",
  },
  {
    pkg: "@inaiat/arbitra-darwin-x64",
    rustTarget: "x86_64-apple-darwin",
    os: "darwin",
    cpu: "x64",
    binName: "arbitra",
    description: "Native arbitra binary for macOS x64",
  },
  {
    pkg: "@inaiat/arbitra-linux-arm64",
    rustTarget: "aarch64-unknown-linux-gnu",
    os: "linux",
    cpu: "arm64",
    libc: "glibc",
    binName: "arbitra",
    description: "Native arbitra binary for Linux ARM64 (glibc)",
  },
  {
    pkg: "@inaiat/arbitra-linux-x64",
    rustTarget: "x86_64-unknown-linux-gnu",
    os: "linux",
    cpu: "x64",
    libc: "glibc",
    binName: "arbitra",
    description: "Native arbitra binary for Linux x64 (glibc)",
  },
  {
    pkg: "@inaiat/arbitra-win32-arm64",
    rustTarget: "aarch64-pc-windows-msvc",
    os: "win32",
    cpu: "arm64",
    binName: "arbitra.exe",
    description: "Native arbitra binary for Windows ARM64",
  },
  {
    pkg: "@inaiat/arbitra-win32-x64",
    rustTarget: "x86_64-pc-windows-msvc",
    os: "win32",
    cpu: "x64",
    binName: "arbitra.exe",
    description: "Native arbitra binary for Windows x64",
  },
];

function readCargoVersion() {
  const raw = readFileSync(cargoTomlPath, "utf8");
  const match = raw.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error(`Could not find package version in ${cargoTomlPath}`);
  }
  return match[1];
}

function readMainManifest() {
  return JSON.parse(readFileSync(mainPkgPath, "utf8"));
}

function readServerManifest() {
  return JSON.parse(readFileSync(serverManifestPath, "utf8"));
}

function checkVersionSync(version) {
  const manifest = readMainManifest();
  const errors = [];
  if (process.env.GITHUB_REF_TYPE === "tag" && process.env.GITHUB_REF_NAME !== "v" + version) {
    throw new Error("Release tag must match v" + version + " from Cargo.toml");
  }
  if (manifest.version !== version) {
    errors.push(`npm/arbitra/package.json version (${manifest.version}) != Cargo.toml (${version})`);
  }
  for (const t of TARGETS) {
    const depVer = manifest.optionalDependencies?.[t.pkg];
    if (depVer !== version) {
      errors.push(`optionalDependencies.${t.pkg} (${depVer}) != Cargo.toml (${version})`);
    }
  }
  if (existsSync(serverManifestPath)) {
    const serverManifest = readServerManifest();
    if (serverManifest.version !== version) {
      errors.push(`server.json version (${serverManifest.version}) != Cargo.toml (${version})`);
    }
    if (manifest.mcpName && serverManifest.name !== manifest.mcpName) {
      errors.push(`server.json name (${serverManifest.name}) != npm/arbitra/package.json mcpName (${manifest.mcpName})`);
    }
    for (const pkg of serverManifest.packages ?? []) {
      if (pkg.registryType === "npm" && pkg.identifier === manifest.name && pkg.version !== version) {
        errors.push(`server.json packages[].version (${pkg.version}) != Cargo.toml (${version})`);
      }
    }
  }
  if (errors.length > 0) {
    throw new Error(`Version drift detected:\n- ${errors.join("\n- ")}\nRun \`node scripts/stage-npm-packages.mjs --sync\` to fix.`);
  }
  console.log(`OK: npm/arbitra/package.json and server.json match Cargo.toml version ${version}.`);
}

function syncVersion(version) {
  const manifest = readMainManifest();
  manifest.version = version;
  manifest.optionalDependencies = Object.fromEntries(TARGETS.map((t) => [t.pkg, version]));
  writeFileSync(mainPkgPath, `${JSON.stringify(manifest, null, 2)}\n`);
  if (existsSync(serverManifestPath)) {
    const serverManifest = readServerManifest();
    serverManifest.version = version;
    for (const pkg of serverManifest.packages ?? []) {
      if (pkg.registryType === "npm" && pkg.identifier === manifest.name) {
        pkg.version = version;
      }
    }
    writeFileSync(serverManifestPath, `${JSON.stringify(serverManifest, null, 2)}\n`);
  }
  console.log(`Synced npm/arbitra/package.json and server.json to version ${version}.`);
}

// npm verifies repository metadata against the workflow producing the attestation.
const repository = process.env.GITHUB_REPOSITORY
  ? { type: "git", url: "git+https://github.com/" + process.env.GITHUB_REPOSITORY + ".git" }
  : undefined;

function stagePlatformPackage(outRoot, target, binaryPath, version) {
  const pkgDir = join(outRoot, target.pkg);
  const binDir = join(pkgDir, "bin");
  mkdirSync(binDir, { recursive: true });

  const destBin = join(binDir, target.binName);
  cpSync(binaryPath, destBin);
  if (target.os !== "win32") {
    chmodSync(destBin, 0o755);
  }

  cpSync(join(root, "LICENSE"), join(pkgDir, "LICENSE"));

  const pkgJson = {
    name: target.pkg,
    repository,
    homepage: "https://inaiat.github.io/arbitra/",
    version,
    description: target.description,
    license: "MIT",
    os: [target.os],
    cpu: [target.cpu],
    ...(target.libc ? { libc: [target.libc] } : {}),
    main: `./bin/${target.binName}`,
    files: ["bin", "LICENSE"],
    publishConfig: {
      access: "public",
    },
  };
  writeFileSync(join(pkgDir, "package.json"), `${JSON.stringify(pkgJson, null, 2)}\n`);
  console.log(`Staged ${target.pkg}@${version} -> ${pkgDir}`);
}

function stageMainPackage(outRoot, version) {
  const pkgDir = join(outRoot, "arbitra");
  mkdirSync(join(pkgDir, "bin"), { recursive: true });
  mkdirSync(join(pkgDir, "skills/arbitra"), { recursive: true });
  mkdirSync(join(pkgDir, "skills/arbitra-prune"), { recursive: true });

  cpSync(join(root, "npm/arbitra/bin/arbitra.mjs"), join(pkgDir, "bin/arbitra.mjs"));
  chmodSync(join(pkgDir, "bin/arbitra.mjs"), 0o755);
  cpSync(join(root, "npm/arbitra/index.mjs"), join(pkgDir, "index.mjs"));
  cpSync(join(root, "npm/arbitra/index.d.ts"), join(pkgDir, "index.d.ts"));
  cpSync(join(root, "schema.json"), join(pkgDir, "schema.json"));
  cpSync(join(root, "skills/arbitra/SKILL.md"), join(pkgDir, "skills/arbitra/SKILL.md"));
  cpSync(
    join(root, "skills/arbitra-prune/SKILL.md"),
    join(pkgDir, "skills/arbitra-prune/SKILL.md"),
  );
  const stagedReadme = readFileSync(join(root, "README.md"), "utf8").replaceAll(
    "(website/public/",
    "(https://inaiat.github.io/arbitra/",
  );
  writeFileSync(join(pkgDir, "README.md"), stagedReadme);
  cpSync(join(root, "LICENSE"), join(pkgDir, "LICENSE"));

  const manifest = readMainManifest();
  if (repository) manifest.repository = repository;
  writeFileSync(join(pkgDir, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);
  console.log(`Staged arbitra@${version} -> ${pkgDir}`);
}

function parseArgs(argv) {
  const opts = {
    check: false,
    sync: false,
    current: false,
    binariesDir: null,
    outDir: join(root, "dist/npm"),
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--check") opts.check = true;
    else if (arg === "--sync") opts.sync = true;
    else if (arg === "--current") opts.current = true;
    else if (arg === "--binaries-dir") opts.binariesDir = resolve(argv[++i]);
    else if (arg === "--out-dir") opts.outDir = resolve(argv[++i]);
    else throw new Error(`Unknown argument: ${arg}`);
  }
  return opts;
}

const opts = parseArgs(process.argv.slice(2));
const version = readCargoVersion();

if (opts.sync) {
  syncVersion(version);
  process.exit(0);
}

checkVersionSync(version);
if (opts.check) process.exit(0);

const binaries = [];

if (opts.current) {
  const target = TARGETS.find((t) => t.os === process.platform && t.cpu === process.arch);
  if (!target) {
    throw new Error(`Unsupported host platform for --current: ${process.platform}/${process.arch}`);
  }
  const candidates = [
    join(root, "target/release", target.binName),
    join(root, "target/debug", target.binName),
  ];
  const binary = candidates.find((p) => existsSync(p));
  if (!binary) {
    throw new Error(`No compiled binary found; run \`cargo build --release\` first. Checked: ${candidates.join(", ")}`);
  }
  binaries.push([target, binary]);
} else if (opts.binariesDir) {
  for (const target of TARGETS) {
    const binary = join(opts.binariesDir, target.rustTarget, target.binName);
    if (!existsSync(binary)) {
      throw new Error(`Missing release binary for ${target.rustTarget}: ${binary}`);
    }
    binaries.push([target, binary]);
  }
} else {
  throw new Error("Specify one of: --check, --sync, --current, or --binaries-dir <dir>");
}

// Only the default, generated staging directory is safe to replace.
if (opts.outDir === join(root, "dist/npm")) {
  rmSync(opts.outDir, { recursive: true, force: true });
} else if (existsSync(opts.outDir) && readdirSync(opts.outDir).length > 0) {
  throw new Error("Choose an empty --out-dir for npm staging");
}
for (const [target, binary] of binaries) stagePlatformPackage(opts.outDir, target, binary, version);
stageMainPackage(opts.outDir, version);
