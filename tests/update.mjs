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
writeFileSync(`${home}/settings.json`, JSON.stringify({ notify: false, window: 'web', recent_projects: [project] }));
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
const env = { ...process.env, GHOST_SETUP_TEST: pc, GHOST_UPDATES: base, GHOST_QUIET: '1', GHOST_HOME: home, GHOST_YOUR_BROWSER: 'none', GHOST_API_KEY: 'test-key', GHOST_BASE_URL: `http://127.0.0.1:${model}`, GHOST_SEARCH_URL: `http://127.0.0.1:${model}/web`, WEBVIEW2_USER_DATA_FOLDER: `${dir}\\webview`,
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-allow-origins=* --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-features=CalculateNativeWinOcclusion` };
let bad = 0, ws, id = 0, wait = new Map();
const check = (name, ok) => { console.log((ok ? 'ok   ' : 'FAIL ') + name); if (!ok) bad++; };
async function connect() {
  for (let i = 0; i < 200; i++) {
    await sleep(150);
    try {
      const p = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((x) => x.type === 'page');
      if (!p || p.url === 'about:blank') continue; // A question to the page before the real one is lost.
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
const pids = (names = 'ghost-app,Ghost_99*') => execFileSync('powershell', ['-NoProfile', '-Command', `Get-Process ${names} -ErrorAction SilentlyContinue | Where-Object { $_.Path -like '${dir}\\*' } | ForEach-Object { $_.Id }; exit 0`], { encoding: 'utf8' }).split(/\s+/).filter(Boolean).map(Number);
const fake = spawn('node', ['tests/fake-model.mjs', String(model)], { env: { ...process.env, FAKE_DELAY: '30' } });
try {
  check('the first version installs', spawnSync(setup, ['/S'], { env }).status === 0);
  spawn(`${app}\\ghost-app.exe`, [], { env, stdio: 'ignore', cwd: project });
  await connect(); await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false });
  await until(has('Update to 99.1.0')); check('it hears of the new version by itself', true); await shot('u1-side');
  check('and tells GitHub nothing but its name: ' + asked[0]['user-agent'], /^ghost-harness\/[\d.]+$/.test(asked[0]['user-agent']) && !/gh0st|@|test-key/i.test(JSON.stringify(asked[0])));
  await click('Update to 99.1.0'); await until("document.querySelector('.notes')"); await shot('u2-news');
  check('the notes are only text', await js("document.title !== '1' && !document.querySelector('.notes [onerror]') && ![...document.querySelectorAll('.notes img')].some(i => i.offsetWidth) && !!document.querySelector('.notes strong')"));
  // A file that isn't what GitHub describes.
  await click('Update now'); await until(has("doesn't match the checksum")); check('a wrong download is thrown away', !readdirSync(`${home}/updates`).length); await shot('u3-wrong');
  digest = sha; slow = 60; await js("document.querySelector('.veil').click()"); await click('Settings'); await until("document.querySelector('[aria-label=Settings]')"); await click('Updates'); await until("document.querySelector('.ver .btn.main')"); await js("document.querySelector('.ver .btn.main').click()");
  await js("window.__TAURI_INTERNALS__.invoke('update_look')"); await click('Update now'); await until("document.querySelector('[role=progressbar]')"); await sleep(500); await shot('u4-loading');
  await click('Cancel'); await until("[...document.querySelectorAll('button')].some(b => b.textContent === 'Update now')"); check('the download can be cancelled', true);
  // While work is running. It can be called off, and then the work goes on.
  const prompt = async (text) => { await js("document.querySelector('.veil')?.click()"); await js("document.querySelector('#prompt').focus()"); await send('Input.insertText', { text }); await js("document.querySelector('.go[aria-label=Send]').click()"); await until("document.querySelector('.go[aria-label=Stop]')"); };
  slow = 0; await prompt('[busy] Watch the harbour');
  await click('Update to 99.1.0'); await until(has('Update, then carry on')); await shot('u5-busy'); await click('Update, then carry on'); await until(has('to a safe point first')); check('it waits for a safe point', pids().length === 1); await shot('u6-waiting');
  await js("window.__TAURI_INTERNALS__.invoke('update_cancel')"); await until(has('Update, then carry on')); check('it can be called off', !(await js(has('to a safe point first'))));
  await js("document.querySelector('.veil').click()"); await click('Stop'); await js("document.querySelector('.go[aria-label=Stop]')?.click()"); await until("document.querySelector('.go[aria-label=Send]')");
  // One session works through the night, one doesn't. Both go on after the update.
  await click('New session'); await prompt('[asleep] Wait for the sea'); await js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => window.__TAURI_INTERNALS__.invoke('set_away', { id: s.find(x => x.running).id, limit: 0, goal: 'the tide is in' }))");
  await click('New session'); await prompt('[update] Build a cart');
  await click('Update to 99.1.0'); await until(has('Update, then carry on')); await shot('u7-night');
  // While the installer swaps the files, one can be missing for a moment. It's over when Ghost itself runs again.
  const text = (f) => { try { return readFileSync(`${app}\\${f}`, 'utf8'); } catch { return ''; } };
  const replaced = async (start) => {
    const first = pids()[0]; writeFileSync(`${app}\\skills\\INDEX.md`, 'old'); await start();
    for (const end = Date.now() + 90000; Date.now() < end; await sleep(300)) { const p = pids('ghost-app'); if (p.length === 1 && p[0] !== first) break; }
    const list = text('files.txt').split('\n').filter(Boolean); check(`the files were replaced, and all ${list.length} are there`, list.length > 100 && !['', 'old'].includes(text('skills\\INDEX.md')) && list.every((f) => existsSync(`${app}\\${f}`))); await connect(); await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 800, deviceScaleFactor: 1, mobile: false }); await until("document.querySelector('.shell')");
  };
  await replaced(() => click('Update, then carry on'));
  await until(has('Ghost was updated and carries on')); await shot('u8-back'); check('Ghost is back and carries on', true); check('it is noted only once', !existsSync(`${home}/paused.json`));
  const logs = () => readdirSync(`${home}/sessions`).map((d) => readFileSync(`${home}/sessions/${d}/log.jsonl`, 'utf8')).join('\n');
  for (const end = Date.now() + 60000; Date.now() < end && !(logs().includes('The wheels are painted.') && logs().includes('The tide is in.')); await sleep(300));
  check('the work was finished', logs().includes('The wheels are painted.')); check('so was that of the night', logs().includes('The tide is in.'));
  await sleep(1500); // The end of a turn is written after its last message.
  const busy = readdirSync(`${home}/sessions`).map((d) => readFileSync(`${home}/sessions/${d}/log.jsonl`, 'utf8')).find((l) => l.includes('Watch the harbour'));
  check('what was stopped stays stopped', !busy.includes('has just started again') && (await js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => s.filter(x => x.running).length)")) === 0);
  // Once more, with nothing running.
  await until(has('Update to 99.1.0')); await click('Update to 99.1.0'); await until("[...document.querySelectorAll('button')].some(b => b.textContent === 'Update now')"); await replaced(() => click('Update now'));
  await sleep(1500); check('and nothing starts by itself', (await js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => s.filter(x => x.running).length)")) === 0);
  const wrong = JSON.parse(await (await fetch(`http://127.0.0.1:${model}/problems`)).text()); check('the model saw what it should: ' + wrong.join(' / '), !wrong.length);
  tag = 'v0.0.1'; await js("window.__TAURI_INTERNALS__.invoke('update_look')"); await sleep(400); check('nothing newer, nothing shown', !(await js(has('is out'))));
} catch (e) { check(e.message, false); }
finally {
  for (const p of pids()) try { process.kill(p); } catch {}
  for (let i = 0; i < 40 && pids('ghost-app,Ghost_99*,msedgewebview2').length; i++) await sleep(250);
  fake.kill(); hub.closeAllConnections(); hub.close();
  spawnSync('reg', ['delete', key, '/f'], { env });
  console.log(`${bad} problems`); process.exit(bad ? 1 : 0);
}
