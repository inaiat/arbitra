#!/usr/bin/env node
import { launchArbitra } from "../index.mjs";

try {
  const exitCode = await launchArbitra(process.argv.slice(2));
  process.exitCode = exitCode;
} catch (error) {
  const message = error instanceof Error ? error.message : String(error);
  process.stderr.write(`${message}\n`);
  process.exitCode = 1;
}
