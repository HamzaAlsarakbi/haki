import { spawn } from 'node:child_process';
import crypto from 'node:crypto';
import os from 'node:os';
import { HakiHttpClient, configFromEnv } from './http.js';

export interface StreamUsage {
  input_tokens: number;
  output_tokens: number;
  thinking_tokens: number;
  cache_read_tokens: number;
}

export interface AgyRunResult {
  exitCode: number;
  durationMs: number;
  response: string | null;
  usage: StreamUsage;
  stderr: string;
}

export interface AgyRunOptions {
  bin?: string;
  effort?: 'none' | 'low' | 'medium' | 'high';
  timeout?: string;
  addDir?: string;
  prompt: string;
}

/**
 * Build headless `agy` CLI args. Keeps `--output-format stream-json` before `-p=...`
 * so `-p` never consumes the next flag as its prompt value.
 */
export function buildAgyArgs(opts: AgyRunOptions): string[] {
  const args = [
    '--effort', opts.effort ?? 'low',
    '--output-format', 'stream-json',
    '--disable-slash-commands',
    '--dangerously-skip-permissions',
    '--print-timeout', opts.timeout ?? '180s',
  ];
  if (opts.addDir) {
    args.push('--add-dir', opts.addDir);
  }
  args.push(`-p=${opts.prompt}`);
  return args;
}

export function parseAgyStreamJson(stdout: string): { response: string | null; usage: StreamUsage } {
  const usage: StreamUsage = {
    input_tokens: 0,
    output_tokens: 0,
    thinking_tokens: 0,
    cache_read_tokens: 0,
  };
  let response: string | null = null;

  for (const line of stdout.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    let ev: Record<string, unknown>;
    try {
      ev = JSON.parse(trimmed) as Record<string, unknown>;
    } catch {
      continue;
    }
    if (ev.event === 'step_update' && ev.step_update && typeof ev.step_update === 'object') {
      const su = ev.step_update as Record<string, unknown>;
      if (su.state === 'DONE' && su.usage && typeof su.usage === 'object') {
        const u = su.usage as Record<string, unknown>;
        usage.input_tokens += Number(u.input_tokens ?? 0);
        usage.output_tokens += Number(u.output_tokens ?? 0);
        usage.thinking_tokens += Number(u.thinking_tokens ?? 0);
        usage.cache_read_tokens += Number(u.cache_read_tokens ?? 0);
      }
    } else if (ev.event === 'result' && ev.result && typeof ev.result === 'object') {
      const r = ev.result as Record<string, unknown>;
      if (typeof r.response === 'string') {
        response = r.response;
      }
    }
  }

  return { response, usage };
}

export function runAgyHeadless(opts: AgyRunOptions): Promise<AgyRunResult> {
  const bin = opts.bin ?? 'agy';
  const args = buildAgyArgs(opts);
  const started = Date.now();

  return new Promise((resolve, reject) => {
    const child = spawn(bin, args, {
      stdio: ['ignore', 'pipe', 'pipe'],
      env: {
        PATH: process.env.PATH,
        HOME: process.env.HOME,
        USER: process.env.USER,
        LOGNAME: process.env.LOGNAME,
      },
    });
    let stdout = '';
    let stderr = '';
    child.stdout.setEncoding('utf8');
    child.stderr.setEncoding('utf8');
    child.stdout.on('data', (d) => { stdout += d; });
    child.stderr.on('data', (d) => { stderr += d; });
    child.on('error', reject);
    child.on('close', (code) => {
      const { response, usage } = parseAgyStreamJson(stdout);
      resolve({
        exitCode: code ?? 1,
        durationMs: Date.now() - started,
        response,
        usage,
        stderr,
      });
    });
  });
}

export async function runNodeLoop(env: NodeJS.ProcessEnv, signal?: AbortSignal): Promise<void> {
  const client = new HakiHttpClient(configFromEnv(env));
  const meta = await client.getMeta();
  const nodeId = env.HAKI_NODE_ID?.trim() || `${os.hostname()}-${crypto.randomBytes(3).toString('hex')}`;
  const concurrency = Math.max(1, Number(env.HAKI_CONCURRENCY ?? meta.recommended_concurrency) || 5);
  const pollMs = Math.max(500, Number(env.HAKI_POLL_MS ?? 3000) || 3000);

  process.stderr.write(
    `haki-node: online node_id=${nodeId} contract=${meta.contract_version} concurrency=${concurrency} paused=${meta.work.paused}\n`,
  );

  while (!signal?.aborted) {
    const current = await client.getMeta();
    if (!current.work.enabled || current.work.paused) {
      await sleep(pollMs, signal);
      continue;
    }
    const { status } = await client.requestJson('POST', '/chunks/claim', {
      node_id: nodeId,
      worker_id: `${nodeId}-w1`,
      lease_seconds: 300,
    });
    if (status === 204) {
      await sleep(pollMs, signal);
      continue;
    }
    // Chunk execution wiring lands with the media ingest and chunk queue milestone.
    await sleep(pollMs, signal);
  }
}

function sleep(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(resolve, ms);
    signal?.addEventListener('abort', () => {
      clearTimeout(timer);
      resolve();
    }, { once: true });
  });
}
