// A whole update: an installed Ghost hears of a new version, gets it, closes, is replaced by the installer and comes back.
//   node tests/update.mjs <installer.exe> <scratch folder>
// GitHub is played by this script. Folder, registry key and data are its own, so an installed Ghost isn't touched.
import { spawn, spawnSync, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { resolve } from 'node:path';
const setup = resolve(process.argv[2]), dir = resolve(process.argv[3]), port = 9871, web = 9872, model = 9873;
if (existsSync(dir) && readdirSync(dir).length && !existsSync(`${dir}/.ghost-test`)) { console.log(`${dir} holds other files. Choose an empty folder.`); process.exit(2); }
rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
const pc = `${dir}\\pc`, home = `${dir}\\home`, project = `${dir}\\tide-clock`, app = `${pc}\\Local\\Ghost`;
for (const d of [pc, home, project]) mkdirSync(d, { recursive: true });
writeFileSync(`${dir}/.ghost-test`, ''); writeFileSync(`${project}/notes.txt`, 'hello from notes\n');
writeFileSync(`${home}/settings.json`, JSON.stringify({ notify: false, recent_projects: [project] }));
const key = `HKCU\\Software\\GhostSetupTest\\${pc.replace(/[^A-Za-z0-9]/g, '')}`;
const file = readFileSync(setup), sha = createHash('sha256').update(file).digest('hex');
let digest = 'f'.repeat(64), slow = 0, tag = 'v99.1.0', asked = [];
const base = `http://127.0.0.1:${web}`;
const hub = createServer(async (q, r) => {
  asked.push(q.headers);
  if (q.url === '/releases/latest') return r.end(JSON.stringify({ tag_name: tag, html_url: 'https://example.com', body: '## New\n\n- **Faster** tides\n- <img src=x onerror="document.title=1"> [More](https://example.com)', assets: [{ name: 'Ghost_99.1.0_x64-setup.exe', size: file.length, digest: 'sha256:' + digest, browser_download_url: `${base}/file` }] }));
  r.setHeader('content-length', file.length);
  for (let i = 0; i < file.length && !r.destroyed; i += 400000) { r.write(file.subarray(i, i + 400000)); if (slow) await sleep(slow); }
  r.end();
}).listen(web, '127.0.0.1');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const env = { ...process.env, GHOST_SETUP_TEST: pc, GHOST_UPDATES: base, GHOST_QUIET: '1', GHOST_HOME: home, GHOST_API_KEY: 'test-key', GHOST_BASE_URL: `http://127.0.0.1:${model}`, GHOST_SEARCH_URL: `http://127.0.0.1:${model}/web`, WEBVIEW2_USER_DATA_FOLDER: `${dir}\\webview`,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-allow-origins=* --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-features=CalculateNativeWinOcclusion` };
let bad = 0, ws, id = 0, wait = new Map();
const check = (name, ok) => { console.log((ok ? 'ok   ' : 'FAIL ') + name); if (!ok) bad++; };
async function connect() {
  for (let i = 0; i < 200; i++) {
    await sleep(150);
    try {
      const p = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((x) => x.type === 'page');
      if (!p) continue;
      const s = new WebSocket(p.webSocketDebuggerUrl); await new Promise((ok, no) => { s.onopen = ok; s.onerror = no; });
      s.onmessage = ({ data }) => { const m = JSON.parse(data); if (m.id) wait.get(m.id)?.(m.result); };
      ws = s; await js('1'); return;
    } catch {}
  }
  throw new Error('no window');
}
const send = (method, params = {}) => new Promise((ok, no) => { wait.set(++id, ok); ws.send(JSON.stringify({ id, method, params })); setTimeout(() => no(new Error('no answer to ' + method)), 8000); });
const js = async (expression) => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result.value;
const until = async (what, ms = 30000) => { const end = Date.now() + ms; while (Date.now() < end) { if (await js(`!!(${what})`)) return true; await sleep(50); } check('waiting for ' + what, false); };
const click = (text) => js(`[...document.querySelectorAll('button')].find(b => b.textContent.includes(${JSON.stringify(text)}))?.click()`);
const has = (text) => `document.body.textContent.includes(${JSON.stringify(text)})`;
const shot = async (name) => { await sleep(250); writeFileSync(`${dir}/${name}.png`, Buffer.from((await send('Page.captureScreenshot', { format: 'png' })).data, 'base64')); };
const pids = () => execFileSync('powershell', ['-NoProfile', '-Command', `Get-Process ghost-app,Ghost_99* -ErrorAction SilentlyContinue | Where-Object { $_.Path -like '${dir}\\*' } | ForEach-Object { $_.Id }; exit 0`], { encoding: 'utf8' }).split(/\s+/).filter(Boolean).map(Number);
const fake = spawn('node', ['tests/fake-model.mjs', String(model)], { env: { ...process.env, FAKE_DELAY: '30' } });
try {
  check('the first version installs', spawnSync(setup, ['/S'], { env }).status === 0);
  spawn(`${app}\\ghost-app.exe`, [], { env, stdio: 'ignore', cwd: project });
  await connect(); await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false });
  await until(has('Ghost 99.1.0 is out')); check('it hears of the new version by itself', true); await shot('u1-side');
  check('and tells GitHub nothing but its name: ' + asked[0]['user-agent'], /^ghost-harness\/[\d.]+$/.test(asked[0]['user-agent']) && !/gh0st|@|test-key/i.test(JSON.stringify(asked[0])));
  await click('Ghost 99.1.0 is out'); await until("document.querySelector('.notes')"); await shot('u2-news');
  check('the notes are only text', await js("document.title !== '1' && !document.querySelector('.notes [onerror]') && ![...document.querySelectorAll('.notes img')].some(i => i.offsetWidth) && !!document.querySelector('.notes strong')"));
  // A file that isn't what GitHub describes.
  await click('Update now'); await until(has("doesn't match the checksum")); check('a wrong download is thrown away', !readdirSync(`${home}/updates`).length); await shot('u3-wrong');
  digest = sha; slow = 60; await js("document.querySelector('.veil').click()"); await click('Settings'); await until("document.querySelector('[aria-label=Settings]')"); await click('Agent'); await click('Show it');
  await js("window.__TAURI_INTERNALS__.invoke('update_look')"); await click('Update now'); await until("document.querySelector('[role=progressbar]')"); await sleep(500); await shot('u4-loading');
  await click('Cancel'); await until("[...document.querySelectorAll('button')].some(b => b.textContent === 'Update now')"); check('the download can be cancelled', true);
  // While work is running.
  slow = 0; await js("document.querySelector('.veil').click()"); await js("document.querySelector('#prompt').focus()"); await send('Input.insertText', { text: '[jobs] Start the long build' });
  await js("document.querySelector('.go[aria-label=Send]').click()"); await until("document.querySelector('.go[aria-label=Stop]')");
  await click('Ghost 99.1.0 is out'); await until(has('Update when the work is done')); await shot('u5-busy'); await click('Update when the work is done'); await until(has('as soon as the work is done')); check('it waits for the work', pids().length === 1);
  const first = pids()[0]; writeFileSync(`${app}\\skills\\INDEX.md`, 'old');
  await js("window.__TAURI_INTERNALS__.invoke('update_cancel')"); await sleep(300);
  await click('Stop and update now');
  const end = Date.now() + 60000; let second;
  while (Date.now() < end) { const p = pids(); second = p.find((x) => x !== first); if (!p.includes(first) && p.length === 1 && readFileSync(`${app}\\skills\\INDEX.md`, 'utf8') !== 'old') break; await sleep(300); }
  check('the files were replaced', readFileSync(`${app}\\skills\\INDEX.md`, 'utf8') !== 'old');
  await connect(); await until("document.querySelector('.shell')"); await until(has('Start the long build')); check('Ghost is back, with its session', true); await shot('u6-back');
  tag = 'v0.0.1'; await js("window.__TAURI_INTERNALS__.invoke('update_look')"); await sleep(400); check('nothing newer, nothing shown', !(await js(has('is out'))));
} catch (e) { check(e.message, false); }
finally {
  for (const p of pids()) try { process.kill(p); } catch {}
  fake.kill(); hub.closeAllConnections(); hub.close();
  spawnSync('reg', ['delete', key, '/f'], { env });
  console.log(`${bad} problems`); process.exit(bad ? 1 : 0);
}
