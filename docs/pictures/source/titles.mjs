// Takes the banner and the headings of the README from titles.html, in a browser window nobody sees.
//   node docs/pictures/source/titles.mjs target/film      then cut.py, as in film-blood.py
import { spawn } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
export const headings = ['Get it', 'What it does', 'Your PC stays yours', 'Any model', 'Free or Pro', 'Good to know', 'Build it', 'Licence'];
const dir = resolve(process.argv[2]), port = 9555, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${dir}/edge`, '--no-first-run', '--allow-file-access-from-files', new URL('titles.html', import.meta.url).href], { stdio: 'ignore' });
let ws, id = 0; const wait = new Map();
for (let i = 0; i < 80 && !ws; i++) { await sleep(150); try { const p = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((x) => x.type === 'page' && x.url.includes('titles')); if (p) { ws = new WebSocket(p.webSocketDebuggerUrl); await new Promise((r) => (ws.onopen = r)); } } catch {} }
ws.onmessage = ({ data }) => { const m = JSON.parse(data); if (m.id) wait.get(m.id)(m.result); };
const send = (method, params = {}) => new Promise((ok) => { wait.set(++id, ok); ws.send(JSON.stringify({ id, method, params })); });
const js = (expression) => send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
const take = async (file, what, k, h) => { await js(`draw(${JSON.stringify(what)}, ${k}); new Promise(r => requestAnimationFrame(() => r(0)))`); const r = await send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 1600, height: h, scale: 1 } }); writeFileSync(file, Buffer.from(r.data, 'base64')); };
await send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 560, deviceScaleFactor: 1, mobile: false });
await js("Promise.all(['300px Anton', '36px Plex'].map(f => document.fonts.load(f)))");
rmSync(`${dir}/titles`, { recursive: true, force: true }); mkdirSync(`${dir}/titles/banner`, { recursive: true });
await take(`${dir}/titles/x.png`, 'x', 1, 176); await sleep(300); rmSync(`${dir}/titles/x.png`);
for (const h of headings) await take(`${dir}/titles/${h.toLowerCase().replaceAll(' ', '-')}.png`, h, 1, 176);
for (let i = 0; i <= 84; i++) await take(`${dir}/titles/banner/${String(Math.round((i * 1000) / 16)).padStart(6, '0')}.png`, 'banner', i / 84, 520);
await send('Browser.close').catch(() => 0); edge.kill(); process.exit(0);
