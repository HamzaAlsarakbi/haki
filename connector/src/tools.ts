import crypto from 'node:crypto';
import { ProtocolError, ProtocolErrorCode } from '@modelcontextprotocol/server';
import type { CallToolResult, Tool } from '@modelcontextprotocol/server';
import type { MetaResponse, TokenScope } from './contract.js';
import { configFromEnv, HakiHttpClient } from './http.js';

interface ToolDef {
  tool: Tool;
  scope: TokenScope;
}

const TOOL_DEFS: ToolDef[] = [
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_status',
      description: 'Read Haki server capabilities, contract version, pause state, and active scopes.',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    },
  },
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_claim_chunk',
      description: 'Claim the next pending audio chunk lease, verify and cache its MP3 locally, and return local_audio_path with show glossary.',
      inputSchema: {
        type: 'object',
        required: ['node_id', 'worker_id'],
        properties: {
          node_id: { type: 'string' },
          worker_id: { type: 'string' },
          lease_seconds: { type: 'integer', minimum: 30, maximum: 900 },
        },
        additionalProperties: false,
      },
    },
  },
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_submit_chunk',
      description: 'Submit transcribed Arabic and/or translated English cues and glossary proposals for a claimed chunk.',
      inputSchema: {
        type: 'object',
        required: ['chunk_id', 'cues'],
        properties: {
          chunk_id: { type: 'string' },
          idempotency_key: { type: 'string' },
          cues: { type: 'array', items: { type: 'object' } },
          glossary_proposals: { type: 'array', items: { type: 'object' } },
        },
        additionalProperties: false,
      },
    },
  },
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_fail_chunk',
      description: 'Release a claimed chunk with a structured failure code.',
      inputSchema: {
        type: 'object',
        required: ['chunk_id', 'code'],
        properties: {
          chunk_id: { type: 'string' },
          code: { type: 'string', enum: ['audio_unreadable', 'rate_limited', 'timeout', 'schema_error'] },
          detail: { type: 'string' },
        },
        additionalProperties: false,
      },
    },
  },
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_claim_stitch',
      description: 'Claim a completed episode cue list for the fast cross-chunk speaker and glossary stitch pass.',
      inputSchema: {
        type: 'object',
        required: ['node_id'],
        properties: { node_id: { type: 'string' } },
        additionalProperties: false,
      },
    },
  },
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_submit_stitch',
      description: 'Submit harmonized cue edits and merged glossary entries, triggering final SRT export and Plex injection.',
      inputSchema: {
        type: 'object',
        required: ['job_id', 'edits'],
        properties: {
          job_id: { type: 'string' },
          idempotency_key: { type: 'string' },
          edits: { type: 'array', items: { type: 'object' } },
          glossary_updates: { type: 'array', items: { type: 'object' } },
        },
        additionalProperties: false,
      },
    },
  },
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_get_glossary',
      description: 'Read a show glossary (synopsis, characters, recurring Levantine terms).',
      inputSchema: {
        type: 'object',
        required: ['show_id'],
        properties: { show_id: { type: 'string' } },
        additionalProperties: false,
      },
    },
  },
  {
    scope: 'chunks:work',
    tool: {
      name: 'haki_propose_glossary',
      description: 'Propose new character names or recurring idioms for a show glossary.',
      inputSchema: {
        type: 'object',
        required: ['show_id', 'entries'],
        properties: {
          show_id: { type: 'string' },
          entries: { type: 'array', items: { type: 'object' } },
        },
        additionalProperties: false,
      },
    },
  },
  {
    scope: 'jobs:read',
    tool: {
      name: 'haki_list_jobs',
      description: 'List active and recent Plex and YouTube subtitle jobs with progress counts.',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    },
  },
];

function jsonResult(value: unknown): CallToolResult {
  return {
    content: [{ type: 'text', text: JSON.stringify(value, null, 2) }],
  };
}

function hasScope(scopes: TokenScope[], required: TokenScope): boolean {
  return scopes.includes('admin') || scopes.includes(required);
}

export interface HakiToolRegistry {
  meta: MetaResponse;
  list(): { tools: Tool[] };
  call(name: string, args?: Record<string, unknown>): Promise<CallToolResult>;
}

export async function createHakiTools(env: NodeJS.ProcessEnv): Promise<HakiToolRegistry> {
  const client = new HakiHttpClient(configFromEnv(env));
  const meta = await client.getMeta();
  const visible = TOOL_DEFS.filter((d) => hasScope(meta.scopes, d.scope));
  const allowedNames = new Set(visible.map((d) => d.tool.name));

  return {
    meta,
    list() {
      return { tools: visible.map((d) => d.tool) };
    },
    async call(name: string, rawArgs?: Record<string, unknown>): Promise<CallToolResult> {
      if (!allowedNames.has(name)) {
        throw new ProtocolError(ProtocolErrorCode.MethodNotFound, `Unknown or unscoped tool: ${name}`);
      }
      const args = rawArgs ?? {};
      switch (name) {
        case 'haki_status':
          return jsonResult(await client.getMeta());
        case 'haki_list_jobs': {
          const { data } = await client.requestJson('GET', '/jobs');
          return jsonResult(data);
        }
        case 'haki_get_glossary': {
          const showId = String(args.show_id ?? '');
          const { data } = await client.requestJson('GET', `/shows/${encodeURIComponent(showId)}/glossary`);
          return jsonResult(data);
        }
        case 'haki_propose_glossary': {
          const showId = String(args.show_id ?? '');
          const { data } = await client.requestJson('POST', `/shows/${encodeURIComponent(showId)}/glossary/proposals`, {
            entries: args.entries ?? [],
          });
          return jsonResult(data);
        }
        case 'haki_claim_chunk': {
          const { status, data } = await client.requestJson<Record<string, unknown>>('POST', '/chunks/claim', args);
          if (status === 204 || !data) {
            return jsonResult({ claimed: false, reason: 'no_work_available' });
          }
          let localAudioPath: string | undefined;
          if (typeof data.audio_url === 'string' && typeof data.chunk_id === 'string') {
            localAudioPath = await client.stageAudio(
              data.chunk_id,
              data.audio_url,
              typeof data.audio_sha256 === 'string' ? data.audio_sha256 : undefined,
            );
          }
          return jsonResult({ claimed: true, ...data, local_audio_path: localAudioPath });
        }
        case 'haki_submit_chunk': {
          const chunkId = String(args.chunk_id ?? '');
          const idem = typeof args.idempotency_key === 'string' ? args.idempotency_key : crypto.randomUUID();
          const { data } = await client.requestJson(
            'POST',
            `/chunks/${encodeURIComponent(chunkId)}/submit`,
            { cues: args.cues, glossary_proposals: args.glossary_proposals ?? [] },
            { 'idempotency-key': idem },
          );
          await client.cleanupStagedAudio(chunkId);
          return jsonResult(data ?? { submitted: true, chunk_id: chunkId });
        }
        case 'haki_fail_chunk': {
          const chunkId = String(args.chunk_id ?? '');
          const { data } = await client.requestJson('POST', `/chunks/${encodeURIComponent(chunkId)}/fail`, {
            code: args.code,
            detail: args.detail,
          });
          await client.cleanupStagedAudio(chunkId);
          return jsonResult(data ?? { failed: true, chunk_id: chunkId });
        }
        case 'haki_claim_stitch': {
          const { status, data } = await client.requestJson('POST', '/stitch/claim', args);
          if (status === 204 || !data) return jsonResult({ claimed: false, reason: 'no_stitch_available' });
          return jsonResult({ claimed: true, ...(data as object) });
        }
        case 'haki_submit_stitch': {
          const jobId = String(args.job_id ?? '');
          const idem = typeof args.idempotency_key === 'string' ? args.idempotency_key : crypto.randomUUID();
          const { data } = await client.requestJson(
            'POST',
            `/stitch/${encodeURIComponent(jobId)}/submit`,
            { edits: args.edits, glossary_updates: args.glossary_updates ?? [] },
            { 'idempotency-key': idem },
          );
          return jsonResult(data ?? { submitted: true, job_id: jobId });
        }
        default:
          throw new ProtocolError(ProtocolErrorCode.MethodNotFound, `Unhandled tool: ${name}`);
      }
    },
  };
}
