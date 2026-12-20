#!/usr/bin/env node
import { ProtocolError, ProtocolErrorCode, Server } from '@modelcontextprotocol/server';
import { StdioServerTransport } from '@modelcontextprotocol/server/stdio';
import { ContractError } from './contract.js';
import { TransportError } from './http.js';
import { createHakiTools } from './tools.js';

const server = new Server(
  { name: 'haki-connector', version: '0.1.0' },
  { capabilities: { tools: {} } },
);

try {
  const configured = process.env.HAKI_API_URL !== undefined || process.env.HAKI_API_TOKEN !== undefined;
  const tools = configured ? await createHakiTools(process.env) : undefined;

  server.setRequestHandler('tools/list', () => tools?.list() ?? { tools: [] });
  server.setRequestHandler('tools/call', (request) => {
    if (tools) return tools.call(request.params.name, request.params.arguments);
    throw new ProtocolError(
      ProtocolErrorCode.InvalidParams,
      'Set HAKI_API_URL and HAKI_API_TOKEN to connect haki-connector to your Haki server.',
    );
  });

  await server.connect(new StdioServerTransport());
} catch (error) {
  const code = error instanceof TransportError || error instanceof ContractError ? error.code : 'startup_failed';
  process.stderr.write(`haki-connector: ${code}\n`);
  process.exitCode = 1;
}
