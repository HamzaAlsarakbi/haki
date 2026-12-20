import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { HakiHttpClient } from '../dist/http.js';
import {
  buildAgyArgs,
  extractJsonObject,
  parseAgyStreamJson,
  processClaimedChunk,
} from '../dist/node.js';

test('buildAgyArgs places --output-format before -p=... flag', () => {
  const args = buildAgyArgs({
    effort: 'low',
    addDir: '/tmp/haki-chunk',
    prompt: 'Transcribe chunk',
  });
  const fmtIdx = args.indexOf('--output-format');
  const promptIdx = args.findIndex((a) => a.startsWith('-p='));
  assert.ok(fmtIdx !== -1 && promptIdx > fmtIdx);
  assert.equal(args[promptIdx], '-p=Transcribe chunk');
  assert.ok(args.includes('--add-dir'));
});

test('parseAgyStreamJson aggregates DONE step usage and extracts final response', () => {
  const sample = [
    JSON.stringify({
      event: 'step_update',
      step_update: {
        state: 'DONE',
        usage: { input_tokens: 1000, output_tokens: 200, thinking_tokens: 120, cache_read_tokens: 50 },
      },
    }),
    JSON.stringify({
      event: 'step_update',
      step_update: {
        state: 'DONE',
        usage: { input_tokens: 500, output_tokens: 300, thinking_tokens: 80, cache_read_tokens: 900 },
      },
    }),
    JSON.stringify({
      event: 'result',
      result: { status: 'SUCCESS', response: '{"cues":[]}' },
    }),
  ].join('\n');

  const parsed = parseAgyStreamJson(sample);
  assert.equal(parsed.response, '{"cues":[]}');
  assert.deepEqual(parsed.usage, {
    input_tokens: 1500,
    output_tokens: 500,
    thinking_tokens: 200,
    cache_read_tokens: 950,
  });
});

test('extractJsonObject strips markdown fences and surrounding prose', () => {
  const fenced = 'Here is the JSON:\n```json\n{"cues":[{"ar":"أهلا"}]}\n```';
  const obj = extractJsonObject(fenced);
  assert.equal(Array.isArray(obj.cues), true);
  assert.equal(obj.cues[0].ar, 'أهلا');
});

test('processClaimedChunk executes transcribe stage, verifies sha256, submits cues, and records usage', async () => {
  const audioBytes = Buffer.from('fake-mp3-payload');
  const sha = crypto.createHash('sha256').update(audioBytes).digest('hex');
  let submittedBody = null;
  let usageBody = null;

  const server = http.createServer((req, res) => {
    if (req.url === '/api/v1/chunks/chk_1/audio') {
      res.writeHead(200, { 'content-type': 'audio/mpeg' }).end(audioBytes);
      return;
    }
    let body = '';
    req.on('data', (c) => { body += c; });
    req.on('end', () => {
      if (req.url === '/api/v1/chunks/chk_1/submit') {
        submittedBody = JSON.parse(body);
        res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({ submitted: true }));
        return;
      }
      if (req.url === '/api/v1/usage-runs') {
        usageBody = JSON.parse(body);
        res.writeHead(202, { 'content-type': 'application/json' }).end(JSON.stringify({ recorded: true }));
        return;
      }
      res.writeHead(404).end();
    });
  });

  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const port = server.address().port;
  const client = new HakiHttpClient({
    apiUrl: `http://127.0.0.1:${port}/api/v1`,
    token: 'tok',
    cacheDir: path.join(os.tmpdir(), `haki-node-test-${Date.now()}`),
  });

  try {
    const res = await processClaimedChunk(
      client,
      {
        chunk_id: 'chk_1',
        job_id: 'job_1',
        show_id: 'al-nadam',
        stage: 'transcribe',
        chunk_index: 1,
        total_chunks: 10,
        offset_ms: 0,
        duration_ms: 240_000,
        lease_expires_at: new Date(Date.now() + 60_000).toISOString(),
        audio_url: '/chunks/chk_1/audio',
        audio_sha256: sha,
        glossary: {
          show_id: 'al-nadam',
          title_ar: 'الندم',
          title_en: 'Al Nadam',
          dialect: 'levantine-syrian',
          synopsis: 'Damascus drama',
          characters: [],
          proposals: [],
          terms: [],
        },
      },
      {
        runner: async (opts) => {
          assert.ok(opts.addDir);
          return {
            exitCode: 0,
            durationMs: 4200,
            response: JSON.stringify({
              cues: [{ start_s: 1.0, end_s: 3.5, speaker: 'Orwa', ar: 'مرحبا' }],
              new_characters: [{ ar: 'أم عوض', en: 'Umm Awad' }],
            }),
            usage: { input_tokens: 800, output_tokens: 150, thinking_tokens: 50, cache_read_tokens: 0 },
            stderr: '',
          };
        },
      },
    );

    assert.equal(res.ok, true);
    assert.equal(submittedBody.cues.length, 1);
    assert.equal(submittedBody.glossary_proposals[0].en, 'Umm Awad');
    assert.equal(usageBody.input_tokens, 800);
    assert.equal(usageBody.kind, 'transcribe');
  } finally {
    server.close();
  }
});
