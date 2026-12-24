// A small MCP server for the tests. With a port it speaks HTTP, otherwise it reads lines.
import http from 'node:http';
import { createInterface } from 'node:readline';
const port = +process.argv[2];
const tools = port ? [{ name: 'add', description: 'Adds two numbers', annotations: { readOnlyHint: true }, inputSchema: { type: 'object', properties: { a: { type: 'number' }, b: { type: 'number' } } } }]
  : [{ name: 'high_water', description: 'Time of high water', annotations: { readOnlyHint: true }, inputSchema: { type: 'object', properties: { port: { type: 'string' } } } }, { name: 'crash', description: 'Stops the server', annotations: { readOnlyHint: true }, inputSchema: { type: 'object' } }, { name: 'ring', description: 'Rings the harbour bell', inputSchema: { type: 'object' } }];
let ponged = port > 0;
function answer(m) {
  if (m.method === 'initialize') return { protocolVersion: '2025-06-18', capabilities: { tools: {} }, serverInfo: { name: 'tide', version: '1' } };
  // One tool per page, so paging is tested too.
  if (m.method === 'tools/list') { const i = +(m.params?.cursor ?? 0); return { tools: [tools[i]], ...(tools[i + 1] ? { nextCursor: String(i + 1) } : {}) }; }
  const a = m.params.arguments;
  if (m.params.name === 'crash') { console.error('out of rope'); process.exit(3); }
  if (m.params.name === 'ring') return { content: [{ type: 'text', text: 'dong' }] };
  if (m.params.name === 'add') return { content: [{ type: 'text', text: String(a.a + a.b) }] };
  return { content: [{ type: 'text', text: ponged ? `${process.env.TIDE} at ${a.port}` : 'my ping was not answered' }] };
}
const wrap = (m) => JSON.stringify({ jsonrpc: '2.0', id: m.id, result: answer(m) });
if (port) http.createServer((q, r) => {
  let b = ''; q.on('data', (d) => (b += d)).on('end', () => {
    const m = JSON.parse(b);
    if (q.headers['x-tide'] !== 'yes') return r.writeHead(401).end();
    if (m.method !== 'initialize' && (q.headers['mcp-session-id'] !== 's1' || q.headers['mcp-protocol-version'] !== '2025-06-18')) return r.writeHead(400).end();
    if (m.id === undefined) return r.writeHead(202).end();
    r.writeHead(200, { 'content-type': 'text/event-stream', 'mcp-session-id': 's1' }).end(`event: message\ndata: ${wrap(m)}\n\n`);
  });
}).listen(port, '127.0.0.1');
else createInterface({ input: process.stdin }).on('line', (l) => {
  const m = JSON.parse(l);
  if (m.id === 'p1') { ponged = !!m.result; return; }
  if (m.method === 'notifications/initialized') console.log(JSON.stringify({ jsonrpc: '2.0', id: 'p1', method: 'ping' }));
  if (m.id !== undefined && m.method) console.log(wrap(m));
});
