import { spawn } from 'node:child_process';
import crypto from 'node:crypto';
import os from 'node:os';
import path from 'node:path';
import { HakiHttpClient, TransportError, configFromEnv } from './http.js';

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

export interface CharacterEntry {
  ar: string;
  en: string;
  note?: string;
}

export interface ShowGlossary {
  show_id: string;
  title_ar: string;
  title_en: string;
  dialect: string;
  synopsis: string;
  characters: CharacterEntry[];
  proposals: CharacterEntry[];
  terms: Array<{ ar: string; en: string; note?: string }>;
}

export interface TranslateContextCue {
  id: number;
  start_s: number;
  end_s: number;
  speaker: string;
  ar: string;
}

export interface ChunkClaim {
  chunk_id: string;
  job_id: string;
  show_id: string;
  stage: 'transcribe' | 'translate' | string;
  chunk_index: number;
  total_chunks: number;
  offset_ms: number;
  duration_ms: number;
  lease_expires_at: string;
  audio_url?: string;
  audio_sha256?: string;
  translate_payload?: {
    prev_context: TranslateContextCue[];
    cues: TranslateContextCue[];
    next_context: TranslateContextCue[];
  };
  glossary: ShowGlossary;
}

export type AgyRunner = (opts: AgyRunOptions) => Promise<AgyRunResult>;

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
    '--print-timeout', opts.timeout ?? '240s',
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

export function extractJsonObject(raw: string): Record<string, unknown> {
  const trimmed = raw.trim();
  const fenced = /```(?:json)?\s*([\s\S]*?)```/i.exec(trimmed);
  const candidate = fenced ? fenced[1].trim() : trimmed;
  try {
    const parsed = JSON.parse(candidate);
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
      return parsed as Record<string, unknown>;
    }
  } catch {
    // Fall through to brace scan.
  }
  const first = candidate.indexOf('{');
  const last = candidate.lastIndexOf('}');
  if (first !== -1 && last > first) {
    const slice = candidate.slice(first, last + 1);
    const parsed = JSON.parse(slice);
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
      return parsed as Record<string, unknown>;
    }
  }
  throw new Error('Could not extract JSON object from model output');
}

function formatGlossaryBlock(g: ShowGlossary): string {
  const chars = [...(g.characters ?? []), ...(g.proposals ?? [])];
  const charLines = chars.length > 0
    ? chars.map((c) => `- ${c.ar} = ${c.en}${c.note ? ` (${c.note})` : ''}`).join('\n')
    : '- (none yet)';
  const termLines = (g.terms ?? []).length > 0
    ? g.terms.map((t) => `- ${t.ar} -> ${t.en}${t.note ? ` (${t.note})` : ''}`).join('\n')
    : '';

  const parts = [
    `Show: ${g.title_en}${g.title_ar ? ` (${g.title_ar})` : ''}`,
    `Dialect: ${g.dialect || 'levantine-syrian'}`,
  ];
  if (g.synopsis) parts.push(`Synopsis: ${g.synopsis}`);
  parts.push(`Known characters:\n${charLines}`);
  if (termLines) parts.push(`Recurring terms:\n${termLines}`);
  return parts.join('\n');
}

export function buildTranscribePrompt(claim: ChunkClaim, localAudioPath: string): string {
  const durS = (claim.duration_ms / 1000).toFixed(1);
  return [
    `Transcribe the spoken Arabic dialogue in this audio file: ${localAudioPath}`,
    `First call read_file on ${localAudioPath} to listen to the full ${durS}s clip.`,
    '',
    formatGlossaryBlock(claim.glossary),
    '',
    'Rules:',
    '- Transcribe spoken Levantine Arabic faithfully in Arabic script (preserve dialectal wording, do not rewrite into Modern Standard Arabic).',
    '- Ignore opening/closing theme songs, background radio music, and purely instrumental stretches. Only transcribe spoken dialogue and narration.',
    '- Segment into natural subtitle cues (roughly 1 to 6 seconds each) with accurate timestamps in seconds relative to the start of this clip (`start_s`, `end_s`).',
    '- Identify the speaker using English names from Known characters when confident, otherwise "Unknown".',
    '- If you hear a character name spoken that is not in Known characters, list it in `new_characters`.',
    '- Return ONLY raw JSON with no prose or markdown fences matching this exact schema:',
    '{"cues":[{"start_s":0.0,"end_s":2.5,"speaker":"Unknown","ar":"..."}],"new_characters":[{"ar":"...","en":"...","note":"..."}]}',
  ].join('\n');
}

export function buildTranslatePrompt(claim: ChunkClaim): string {
  const payload = claim.translate_payload ?? { prev_context: [], cues: [], next_context: [] };
  return [
    'Translate the Levantine Arabic subtitle cues in `cues` into idiomatic, natural, broadcast-grade English subtitles.',
    '',
    formatGlossaryBlock(claim.glossary),
    '',
    'Rules:',
    '- Translate EVERY cue in `cues`, preserving its exact `id`. Do NOT translate `prev_context` or `next_context`; use them only for pronoun, tone, and speaker continuity.',
    '- Keep each subtitle crisp and readable: max 2 lines, <=42 characters per line, target <=17 characters/second.',
    '- Use exact English spellings from Known characters for character names.',
    '- Render Levantine idioms, sarcasm, and intimacy naturally in English rather than stiff literal translations.',
    '- Return ONLY raw JSON with no prose or markdown fences matching this exact schema:',
    '{"translations":[{"id":1,"speaker":"Unknown","en":"..."}]}',
    '',
    'Input JSON:',
    JSON.stringify(payload),
  ].join('\n');
}

export function runAgyHeadless(opts: AgyRunOptions): Promise<AgyRunResult> {
  const bin = opts.bin ?? 'agy';
  const args = buildAgyArgs(opts);
  const started = Date.now();

  return new Promise((resolve, reject) => {
    const cleanEnv: Record<string, string | undefined> = {
      PATH: process.env.PATH,
      HOME: process.env.HOME,
      USER: process.env.USER,
      LOGNAME: process.env.LOGNAME,
      XDG_CONFIG_HOME: process.env.XDG_CONFIG_HOME,
      XDG_DATA_HOME: process.env.XDG_DATA_HOME,
      XDG_CACHE_HOME: process.env.XDG_CACHE_HOME,
    };
    const child = spawn(bin, args, {
      stdio: ['ignore', 'pipe', 'pipe'],
      env: cleanEnv,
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

function classifyFailure(err: unknown, res?: AgyRunResult): string {
  const msg = `${err instanceof Error ? err.message : String(err)} ${res?.stderr ?? ''}`.toLowerCase();
  if (msg.includes('rate') || msg.includes('429') || msg.includes('quota') || msg.includes('overloaded')) {
    return 'rate_limited';
  }
  if (msg.includes('timeout') || msg.includes('timed out')) {
    return 'timeout';
  }
  if (msg.includes('audio') || msg.includes('sha-256')) {
    return 'audio_unreadable';
  }
  return 'schema_error';
}

export async function processClaimedChunk(
  client: HakiHttpClient,
  claim: ChunkClaim,
  opts: {
    runner?: AgyRunner;
    bin?: string;
    effort?: 'none' | 'low' | 'medium' | 'high';
  } = {},
): Promise<{ ok: boolean; rateLimited: boolean }> {
  const runner = opts.runner ?? runAgyHeadless;
  const effort = opts.effort ?? 'low';
  const runId = `run_${crypto.randomUUID().replace(/-/g, '')}`;
  let localAudioPath: string | undefined;
  let lastRun: AgyRunResult | undefined;

  try {
    if (claim.stage === 'transcribe') {
      if (!claim.audio_url) {
        throw new Error('Missing audio_url for transcribe chunk');
      }
      localAudioPath = await client.stageAudio(claim.chunk_id, claim.audio_url, claim.audio_sha256);
      const prompt = buildTranscribePrompt(claim, localAudioPath);
      lastRun = await runner({
        bin: opts.bin,
        effort,
        timeout: '240s',
        addDir: path.dirname(localAudioPath),
        prompt,
      });
      if (lastRun.exitCode !== 0 || !lastRun.response) {
        throw new Error(`agy transcribe exited ${lastRun.exitCode}: ${lastRun.stderr.slice(0, 200)}`);
      }
      const parsed = extractJsonObject(lastRun.response);
      const cues = Array.isArray(parsed.cues) ? parsed.cues : [];
      const proposals = Array.isArray(parsed.new_characters)
        ? parsed.new_characters
        : Array.isArray(parsed.glossary_proposals)
          ? parsed.glossary_proposals
          : [];

      await client.requestJson(
        'POST',
        `/chunks/${encodeURIComponent(claim.chunk_id)}/submit`,
        { cues, glossary_proposals: proposals },
        { 'idempotency-key': runId },
      );
    } else if (claim.stage === 'translate') {
      const prompt = buildTranslatePrompt(claim);
      lastRun = await runner({
        bin: opts.bin,
        effort,
        timeout: '180s',
        prompt,
      });
      if (lastRun.exitCode !== 0 || !lastRun.response) {
        throw new Error(`agy translate exited ${lastRun.exitCode}: ${lastRun.stderr.slice(0, 200)}`);
      }
      const parsed = extractJsonObject(lastRun.response);
      const cues = Array.isArray(parsed.translations)
        ? parsed.translations
        : Array.isArray(parsed.cues)
          ? parsed.cues
          : [];
      if (cues.length === 0 && (claim.translate_payload?.cues.length ?? 0) > 0) {
        throw new Error('Model returned empty translations array');
      }
      await client.requestJson(
        'POST',
        `/chunks/${encodeURIComponent(claim.chunk_id)}/submit`,
        { cues, glossary_proposals: [] },
        { 'idempotency-key': runId },
      );
    } else {
      throw new Error(`Unsupported chunk stage: ${claim.stage}`);
    }

    await client
      .requestJson('POST', '/usage-runs', {
        run_id: runId,
        kind: claim.stage,
        job_id: claim.job_id,
        chunk_id: claim.chunk_id,
        model: 'neon',
        effort,
        status: 'ok',
        duration_ms: lastRun.durationMs,
        input_tokens: lastRun.usage.input_tokens,
        output_tokens: lastRun.usage.output_tokens,
        thinking_tokens: lastRun.usage.thinking_tokens,
        cache_read_tokens: lastRun.usage.cache_read_tokens,
      })
      .catch(() => {});

    return { ok: true, rateLimited: false };
  } catch (err) {
    const code = classifyFailure(err, lastRun);
    const detail = err instanceof Error ? err.message.slice(0, 300) : String(err).slice(0, 300);
    await client
      .requestJson('POST', `/chunks/${encodeURIComponent(claim.chunk_id)}/fail`, { code, detail })
      .catch(() => {});
    if (lastRun) {
      await client
        .requestJson('POST', '/usage-runs', {
          run_id: runId,
          kind: claim.stage,
          job_id: claim.job_id,
          chunk_id: claim.chunk_id,
          model: 'neon',
          effort,
          status: code,
          duration_ms: lastRun.durationMs,
          input_tokens: lastRun.usage.input_tokens,
          output_tokens: lastRun.usage.output_tokens,
          thinking_tokens: lastRun.usage.thinking_tokens,
          cache_read_tokens: lastRun.usage.cache_read_tokens,
        })
        .catch(() => {});
    }
    return { ok: false, rateLimited: code === 'rate_limited' };
  } finally {
    if (localAudioPath) {
      await client.cleanupStagedAudio(claim.chunk_id).catch(() => {});
    }
  }
}

export async function runNodeLoop(env: NodeJS.ProcessEnv, signal?: AbortSignal): Promise<void> {
  const client = new HakiHttpClient(configFromEnv(env));
  const nodeId = env.HAKI_NODE_ID?.trim() || `${os.hostname()}-${crypto.randomBytes(3).toString('hex')}`;
  const pollMs = Math.max(500, Number(env.HAKI_POLL_MS ?? 2000) || 2000);
  const effort = (env.HAKI_EFFORT?.trim() as 'none' | 'low' | 'medium' | 'high') || 'low';
  const bin = env.HAKI_AGY_BIN?.trim() || 'agy';

  // Wait for server to come up cleanly during boot
  let meta;
  while (!signal?.aborted) {
    try {
      meta = await client.getMeta();
      break;
    } catch (err) {
      if (err instanceof TransportError && (err.status === 401 || err.status === 403)) {
        throw err;
      }
      process.stderr.write(`haki-node: waiting for server (${err instanceof Error ? err.message : String(err)})\n`);
      await sleep(2500, signal);
    }
  }
  if (!meta || signal?.aborted) return;

  const concurrency = Math.max(1, Number(env.HAKI_CONCURRENCY ?? meta.recommended_concurrency) || 5);
  process.stderr.write(
    `haki-node: online node_id=${nodeId} contract=${meta.contract_version} concurrency=${concurrency} effort=${effort}\n`,
  );

  let activeWorkers = 0;
  let rateLimitUntil = 0;

  const sendHeartbeat = async () => {
    try {
      await client.requestJson('POST', '/node/heartbeat', {
        node_id: nodeId,
        status: activeWorkers > 0 ? 'working' : 'idle',
        active_workers: activeWorkers,
        version: '0.1.0',
      });
    } catch {
      // Best-effort heartbeat; main loops handle transport recovery.
    }
  };

  await sendHeartbeat();
  const hbTimer = setInterval(() => {
    void sendHeartbeat();
  }, 10_000);
  hbTimer.unref?.();

  const workerLoop = async (slot: number) => {
    const workerId = `${nodeId}-w${slot}`;
    // Stagger startup slightly so workers don't stampede simultaneously when idle
    await sleep((slot - 1) * 200, signal);

    while (!signal?.aborted) {
      const now = Date.now();
      if (now < rateLimitUntil) {
        await sleep(Math.min(pollMs, rateLimitUntil - now), signal);
        continue;
      }

      let claimed: ChunkClaim | null = null;
      try {
        const { status, data } = await client.requestJson<ChunkClaim>('POST', '/chunks/claim', {
          node_id: nodeId,
          worker_id: workerId,
          lease_seconds: 300,
        });
        if (status === 204 || !data) {
          await sleep(pollMs, signal);
          continue;
        }
        claimed = data;
      } catch (err) {
        process.stderr.write(`haki-node[${workerId}]: claim error: ${err instanceof Error ? err.message : String(err)}\n`);
        await sleep(Math.max(pollMs, 3000), signal);
        continue;
      }

      activeWorkers += 1;
      void sendHeartbeat();
      process.stderr.write(
        `haki-node[${workerId}]: ${claimed.stage} ${claimed.chunk_index}/${claimed.total_chunks} job=${claimed.job_id}\n`,
      );

      const result = await processClaimedChunk(client, claimed, { bin, effort });
      activeWorkers = Math.max(0, activeWorkers - 1);
      void sendHeartbeat();

      if (result.rateLimited) {
        rateLimitUntil = Date.now() + 20_000;
        process.stderr.write(`haki-node[${workerId}]: rate limited, backing off 20s\n`);
      } else if (!result.ok) {
        process.stderr.write(`haki-node[${workerId}]: chunk ${claimed.chunk_id} failed\n`);
        await sleep(1500, signal);
      }
    }
  };

  try {
    await Promise.all(Array.from({ length: concurrency }, (_, i) => workerLoop(i + 1)));
  } finally {
    clearInterval(hbTimer);
  }
}

function sleep(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    if (signal?.aborted) {
      resolve();
      return;
    }
    const timer = setTimeout(resolve, ms);
    signal?.addEventListener(
      'abort',
      () => {
        clearTimeout(timer);
        resolve();
      },
      { once: true },
    );
  });
}
