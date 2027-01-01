// Drives the real app through its debugging port. Usage: node tests/app.mjs <ghost-app.exe> <scratch folder> <script.mjs>
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const [exe, folder, script, portArg] = process.argv.slice(2);
const dir = resolve(folder).replaceAll('\\', '/');
const port = +(portArg ?? 9333), fake = port + 1000;
const home = `${dir}/home`, project = `${dir}/tide-clock`;
// The folder is emptied, so only an empty one or one from an earlier run will do.
if (existsSync(dir) && readdirSync(dir).length && !existsSync(`${dir}/.ghost-test`)) { console.log(`${dir} holds other files. Choose an empty folder.`); process.exit(2); }
rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
mkdirSync(home, { recursive: true }); mkdirSync(project, { recursive: true });
writeFileSync(`${dir}/.ghost-test`, '');
writeFileSync(`${project}/notes.txt`, 'hello from notes\n');
// Notifications off: these runs would show them on the user's desktop, and under PowerShell's name, since only an installed Ghost has its own.
writeFileSync(`${home}/settings.json`, JSON.stringify({ notify: false, window: 'web', recent_projects: [project.replaceAll('/', '\\')] }));
const env = { ...process.env, GHOST_QUIET: process.env.SHOW_AT ?? '1', GHOST_GH: `${process.cwd()}\\tests\\fake-gh.cmd`, GHOST_HOME: home, GHOST_YOUR_BROWSER: process.env.GHOST_YOUR_BROWSER ?? 'none', GHOST_BASE_URL: `http://127.0.0.1:${fake}`, GHOST_PRO_URL: `http://127.0.0.1:${fake}/pro`, GHOST_SEARCH_URL: `http://127.0.0.1:${fake}/web`, WEBVIEW2_USER_DATA_FOLDER: `${dir}/webview`,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-allow-origins=* --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-features=CalculateNativeWinOcclusion` };
env.GHOST_API_KEY = process.env.NO_KEY ? '' : 'test-key';
const model = spawn('node', ['tests/fake-model.mjs', String(fake)], { env: { ...process.env, FAKE_DELAY: process.env.FAKE_DELAY ?? '4' } });
const app = spawn(exe, [], { env, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let ws, id = 0; const wait = new Map(), errors = [];
const stop = () => { app.kill(); model.kill(); };
process.on('exit', stop);
const send = (method, params = {}) => new Promise((ok, no) => { wait.set(++id, [ok, no]); ws.send(JSON.stringify({ id, method, params })); setTimeout(() => no(new Error(method + ' timed out')), 20000); });
for (let i = 0; i < 100 && !ws; i++) {
  await sleep(150);
  try { const t = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((x) => x.type === 'page'); if (t) { ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r)); } } catch {}
}
if (!ws) { console.log('the app did not open its debugging port'); process.exit(1); }
ws.onmessage = ({ data }) => {
  const m = JSON.parse(data);
  if (m.id) { const [ok, no] = wait.get(m.id) ?? []; m.error ? no?.(new Error(m.error.message)) : ok?.(m.result); }
  if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
  if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map((a) => a.value ?? a.description).join(' '));
  if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') errors.push(m.params.entry.text + ' ' + (m.params.entry.url ?? ''));
};
await send('Runtime.enable'); await send('Log.enable'); await send('Page.enable'); await send('Emulation.setFocusEmulationEnabled', { enabled: true });
export const t = {
  dir, project, sleep, send, errors, pid: app.pid,
  js: async (code) => { const r = await send('Runtime.evaluate', { expression: code, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? 'failed: ' + code); return r.result.value; },
  until: async (code, ms = 20000) => { ms *= 4; const end = Date.now() + ms; while (Date.now() < end) { if (await t.js(`!!(${code})`)) return true; await sleep(60); } t.check('waiting for ' + code, false); return false; },
  size: (width, height) => send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false }),
  shot: async (name) => { await sleep(260); const r = await send('Page.captureScreenshot', { format: 'png' }); writeFileSync(`${dir}/${name}.png`, Buffer.from(r.data, 'base64')); },
  click: async (text, sel = 'button') => { const p = await t.js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].filter(e => e.offsetParent !== null || e.getClientRects().length).find(e => (e.textContent.trim() + '|' + (e.ariaLabel ?? '')).includes(${JSON.stringify(text)})); if (!e) return null; e.scrollIntoView({block:'nearest'}); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`); if (!p) { t.check('find ' + text, false); return; }
    await t.mouse('mouseMoved', p); await t.mouse('mousePressed', p); await t.mouse('mouseReleased', p); await sleep(120); },
  mouse: (type, [x, y], more = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', clickCount: 1, ...more }),
  type: (text) => send('Input.insertText', { text }),
  key: async (key, mod = 0, code = { Enter: 13, Escape: 27, Tab: 9, ArrowDown: 40, ArrowUp: 38 }[key] ?? key.toUpperCase().charCodeAt(0)) => { for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key, code: key.length === 1 ? 'Key' + key.toUpperCase() : key, windowsVirtualKeyCode: code, modifiers: mod, ...(type === 'keyDown' && key === 'Enter' ? { text: '\r' } : {}) }); await sleep(80); },
  bad: 0,
  check: (name, ok) => { console.log((ok ? 'ok   ' : 'FAIL ') + name); if (!ok) t.bad++; },
  problems: async () => JSON.parse(await (await fetch(`http://127.0.0.1:${fake}/problems`)).text()),
};
try { await t.until("document.querySelector('.shell')"); await (await import(pathToFileURL(script).href)).default(t); } catch (e) { console.log('FAIL', e.message); t.bad++; }
const p = await t.problems(); if (p.length) (console.log('model server:', p), (t.bad += p.length));
if (errors.length) console.log('page errors:', [...new Set(errors)]);
console.log(`${t.bad} problems`);
stop(); process.exit(t.bad ? 1 : 0);
