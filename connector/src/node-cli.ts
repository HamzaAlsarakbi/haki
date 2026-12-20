#!/usr/bin/env node
import { ContractError } from './contract.js';
import { TransportError } from './http.js';
import { runNodeLoop } from './node.js';

const controller = new AbortController();
process.on('SIGINT', () => controller.abort());
process.on('SIGTERM', () => controller.abort());

try {
  await runNodeLoop(process.env, controller.signal);
} catch (error) {
  const code = error instanceof TransportError || error instanceof ContractError ? error.code : 'node_failed';
  process.stderr.write(`haki-node: ${code}\n`);
  process.exitCode = 1;
}
