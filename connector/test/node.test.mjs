import assert from 'node:assert/strict';
import test from 'node:test';
import { buildAgyArgs, parseAgyStreamJson } from '../dist/node.js';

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
