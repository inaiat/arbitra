import type { SpawnOptions, SpawnSyncOptionsWithStringEncoding, SpawnSyncReturns } from "node:child_process";

export declare const PLATFORM_PACKAGES: Readonly<Record<string, string>>;

export interface ResolveBinaryOptions {
  readonly env?: NodeJS.ProcessEnv;
  readonly platform?: NodeJS.Platform;
  readonly arch?: string;
  readonly resolve?: (id: string) => string;
}

export declare function platformPackageName(
  platform?: NodeJS.Platform,
  arch?: string,
): string | undefined;

export declare function resolveBinaryPath(options?: ResolveBinaryOptions): string;

export declare function runArbitraSync(
  args?: readonly string[],
  options?: SpawnSyncOptionsWithStringEncoding,
): SpawnSyncReturns<string>;

export declare function launchArbitra(
  args?: readonly string[],
  options?: SpawnOptions,
): Promise<number>;
