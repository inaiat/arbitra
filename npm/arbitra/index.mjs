import { spawn, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

export const PLATFORM_PACKAGES = Object.freeze({
  "darwin-arm64": "@inaiat/arbitra-darwin-arm64",
  "darwin-x64": "@inaiat/arbitra-darwin-x64",
  "linux-arm64": "@inaiat/arbitra-linux-arm64",
  "linux-x64": "@inaiat/arbitra-linux-x64",
  "win32-arm64": "@inaiat/arbitra-win32-arm64",
  "win32-x64": "@inaiat/arbitra-win32-x64",
});

/**
 * Return the expected optional native package name for the given platform/arch pair.
 */
export function platformPackageName(
  platform = process.platform,
  arch = process.arch,
) {
  return PLATFORM_PACKAGES[`${platform}-${arch}`];
}

/**
 * Resolve the absolute path to the native `arbitra` executable.
 *
 * Resolution order:
 * 1. `ARBITRA_BINARY_PATH` environment variable (useful for local development or custom builds).
 * 2. Installed platform optional dependency (`@inaiat/arbitra-<os>-<arch>`).
 */
export function resolveBinaryPath({
  env = process.env,
  platform = process.platform,
  arch = process.arch,
  resolve = require.resolve,
} = {}) {
  const override = env.ARBITRA_BINARY_PATH?.trim();
  if (override) {
    if (!existsSync(override)) {
      throw new Error(
        `ARBITRA_BINARY_PATH points to a missing binary: ${override}`,
      );
    }
    return override;
  }

  const pkg = platformPackageName(platform, arch);
  if (!pkg) {
    throw new Error(
      `arbitra does not publish a prebuilt binary for ${platform}/${arch}. ` +
        `Install from the source checkout with \`cargo install --locked --path .\` or set ARBITRA_BINARY_PATH.`,
    );
  }

  try {
    return resolve(pkg);
  } catch {
    throw new Error(
      `Missing optional native package "${pkg}" for ${platform}/${arch}.\n` +
        `Reinstall arbitra with optional dependencies enabled (do not pass --no-optional), ` +
        `or set ARBITRA_BINARY_PATH to a local arbitra binary.`,
    );
  }
}

/**
 * Execute the native `arbitra` binary synchronously and return the `spawnSync` result.
 */
export function runArbitraSync(args = [], options = {}) {
  const binary = resolveBinaryPath();
  return spawnSync(binary, args, {
    encoding: "utf8",
    ...options,
  });
}

/**
 * Spawn the native `arbitra` binary with inherited stdio and signal forwarding
 * (recommended for long-lived `arbitra mcp` stdio sessions).
 */
export function launchArbitra(args = process.argv.slice(2), options = {}) {
  const binary = resolveBinaryPath();
  const child = spawn(binary, args, {
    stdio: "inherit",
    ...options,
  });

  const forwardSignal = (signal) => {
    if (!child.killed) {
      child.kill(signal);
    }
  };

  const signals = ["SIGINT", "SIGTERM", "SIGHUP"];
  for (const sig of signals) {
    process.on(sig, forwardSignal);
  }

  return new Promise((resolve, reject) => {
    const cleanup = () => {
      for (const sig of signals) {
        process.off(sig, forwardSignal);
      }
    };

    child.on("error", (err) => {
      cleanup();
      reject(new Error(`Unable to execute arbitra binary (${binary}): ${err.message}`));
    });

    child.on("close", (code, signal) => {
      cleanup();
      if (signal) {
        resolve(128);
      } else {
        resolve(code ?? 1);
      }
    });
  });
}
