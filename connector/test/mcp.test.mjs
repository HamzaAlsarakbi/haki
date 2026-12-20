import assert from 'node:assert/strict';
import http from 'node:http';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { Client } from '@modelcontextprotocol/client';
import { StdioClientTransport } from '@modelcontextprotocol/client/stdio';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const cliPath = path.resolve(__dirname, '../dist/cli.js');

function startMockServer() {
  const server = http.createServer((req, res) => {
    if (req.headers.authorization !== 'Bearer test-token') {
      res.writeHead(401).end();
      return;
    }
    if (req.url === '/api/v1/meta' && req.method === 'GET') {
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify({
        api_version: 1,
        contract_version: '0.1.0',
        work: { enabled: true, paused: false },
        audio: { format: 'mp3', bitrate_kbps: 48, sample_rate_hz: 16000 },
        recommended_concurrency: 5,
        scopes: ['chunks:work', 'jobs:read'],
      }));
      return;
    }
    if (req.url === '/api/v1/chunks/claim' && req.method === 'POST') {
      res.writeHead(204).end();
      return;
    }
    res.writeHead(404).end();
  });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      resolve({ server, url: `http://127.0.0.1:${addr.port}/api/v1` });
    });
  });
}

test('haki-connector negotiates /meta and exposes all 9 scoped MCP tools', async () => {
  const { server, url } = await startMockServer();
  const transport = new StdioClientTransport({
    command: process.execPath,
    args: [cliPath],
    env: {
      PATH: process.env.PATH ?? '',
      HAKI_API_URL: url,
      HAKI_API_TOKEN: 'test-token',
    },
  });
  const client = new Client({ name: 'haki-test-client', version: '0.1.0' });

  try {
    await client.connect(transport);
    const { tools } = await client.listTools();
    assert.equal(tools.length, 9);
    const names = tools.map((t) => t.name);
    assert.ok(names.includes('haki_status'));
    assert.ok(names.includes('haki_claim_chunk'));
    assert.ok(names.includes('haki_submit_stitch'));

    const claim = await client.callTool({
      name: 'haki_claim_chunk',
      arguments: { node_id: 'n1', worker_id: 'w1' },
    });
    const payload = JSON.parse(claim.content[0].text);
    assert.equal(payload.claimed, false);
    assert.equal(payload.reason, 'no_work_available');
  } finally {
    await client.close();
    server.close();
  }
});
