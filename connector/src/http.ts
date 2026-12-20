import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { assertContractCompatible, type MetaResponse } from './contract.js';

export class TransportError extends Error {
  readonly code: string;
  readonly status?: number;
  constructor(code: string, message?: string, status?: number) {
    super(message ?? code);
    this.name = 'TransportError';
    this.code = code;
    this.status = status;
  }
}

export interface HakiClientConfig {
  apiUrl: string;
  token: string;
  cacheDir: string;
}

export function configFromEnv(env: NodeJS.ProcessEnv): HakiClientConfig {
  const rawUrl = env.HAKI_API_URL?.trim();
  const token = env.HAKI_API_TOKEN?.trim() || env.HAKI_WORKER_TOKEN?.trim();
  if (!rawUrl || !token) {
    throw new TransportError('missing_config', 'HAKI_API_URL and HAKI_API_TOKEN (or HAKI_WORKER_TOKEN) are required');
  }
  const parsed = new URL(rawUrl);
  const isLoopback = parsed.hostname === '127.0.0.1' || parsed.hostname === 'localhost' || parsed.hostname === '::1';
  const allowHttp = env.HAKI_ALLOW_HTTP === '1' || isLoopback;
  if (parsed.protocol !== 'https:' && !allowHttp) {
    throw new TransportError('insecure_url', 'Use https:// or set HAKI_ALLOW_HTTP=1 on Tailscale');
  }
  const apiUrl = rawUrl.replace(/\/+$/, '');
  const cacheDir = env.HAKI_CACHE_DIR?.trim() || path.join(os.tmpdir(), 'haki-connector-cache');
  return { apiUrl, token, cacheDir };
}

export class HakiHttpClient {
  readonly config: HakiClientConfig;

  constructor(config: HakiClientConfig) {
    this.config = config;
  }

  private urlFor(route: string): string {
    const clean = route.startsWith('/') ? route : `/${route}`;
    return `${this.config.apiUrl}${clean}`;
  }

  async requestJson<T>(
    method: 'GET' | 'POST' | 'PUT' | 'PATCH',
    route: string,
    body?: unknown,
    extraHeaders?: Record<string, string>,
  ): Promise<{ status: number; data: T | null }> {
    const headers: Record<string, string> = {
      authorization: `Bearer ${this.config.token}`,
      accept: 'application/json',
      ...extraHeaders,
    };
    if (body !== undefined) {
      headers['content-type'] = 'application/json';
    }
    const res = await fetch(this.urlFor(route), {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    if (res.status === 204) {
      return { status: 204, data: null };
    }
    if (!res.ok) {
      throw new TransportError(`http_${res.status}`, `Server returned HTTP ${res.status}`, res.status);
    }
    const data = (await res.json()) as T;
    return { status: res.status, data };
  }

  async getMeta(): Promise<MetaResponse> {
    const { data } = await this.requestJson<MetaResponse>('GET', '/meta');
    if (!data) throw new TransportError('empty_meta', 'Empty /meta response');
    assertContractCompatible(data);
    return data;
  }

  async stageAudio(chunkId: string, audioRoute: string, expectedSha256?: string): Promise<string> {
    await fs.mkdir(this.config.cacheDir, { recursive: true });
    const res = await fetch(this.urlFor(audioRoute), {
      headers: { authorization: `Bearer ${this.config.token}` },
    });
    if (!res.ok) {
      throw new TransportError(`audio_http_${res.status}`, `Audio fetch failed (${res.status})`, res.status);
    }
    const buf = Buffer.from(await res.arrayBuffer());
    if (expectedSha256) {
      const actual = crypto.createHash('sha256').update(buf).digest('hex');
      if (actual !== expectedSha256.toLowerCase()) {
        throw new TransportError('audio_sha_mismatch', 'Chunk audio SHA-256 verification failed');
      }
    }
    const safeId = chunkId.replace(/[^a-zA-Z0-9_-]/g, '_');
    const target = path.join(this.config.cacheDir, `${safeId}.mp3`);
    await fs.writeFile(target, buf);
    return target;
  }

  async cleanupStagedAudio(chunkId: string): Promise<void> {
    const safeId = chunkId.replace(/[^a-zA-Z0-9_-]/g, '_');
    const target = path.join(this.config.cacheDir, `${safeId}.mp3`);
    await fs.rm(target, { force: true });
  }
}
