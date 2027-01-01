// Films the clips in the README from the real app. Usage, from the project folder:
//   FAKE_SCENES=file:///<project>/docs/pictures/source/scenes.mjs GHOST_LOG=<HarbourLog.exe> FAKE_DELAY=14
//   node tests/app.mjs <ghost-app.exe> target/film <project>/docs/pictures/source/film.mjs
//   python docs/pictures/source/cut.py target/film docs/pictures
// The first clip, `build`, comes from film-blood.py, so take that one after this.
// The folder shows in the address bar, so not one with your name in it.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { legs, night } from './scenes.mjs';
export default async (t) => {
  // Each picture is named after the millisecond it was taken, so the cut knows how long it stood.
  let on = '', loop = Promise.resolve();
  const roll = (name) => { on = name; const dir = `${t.dir}/film/${name}`, from = Date.now(); mkdirSync(dir, { recursive: true });
    loop = (async () => { while (on === name) { const at = Date.now() - from, r = await t.send('Page.captureScreenshot', { format: 'jpeg', quality: 94 }); writeFileSync(`${dir}/${String(at).padStart(6, '0')}.jpg`, Buffer.from(r.data, 'base64')); await t.sleep(25); } })(); };
  const cut = async (ms = 900) => { await t.sleep(ms); on = ''; await loop; };
  // The pointer of the user isn't part of a page, so one is drawn.
  const arrow = async (x, y, wait = 420) => { await t.js(`(() => { let p = document.getElementById('ptr'); if (!p) { p = document.createElement('div'); p.id = 'ptr'; p.innerHTML = '<svg width="17" height="25" viewBox="0 0 13 20"><path d="M.7.7V17.2L4.5 13.6L7 19.3L9.6 18.2L7.2 12.6H12.4Z" fill="#fff" stroke="#000"/></svg>'; p.style.cssText = 'position:fixed;left:0;top:0;z-index:99999;pointer-events:none;transition:transform .38s cubic-bezier(.3,.1,.2,1);transform:translate(640px,420px)'; document.body.append(p); p.getBoundingClientRect(); } p.style.transform = 'translate(${x}px,${y}px)'; })()`); await t.mouse('mouseMoved', [x, y]); await t.sleep(wait); };
  // A real click gets lost while pictures are being taken, so the element under the pointer is clicked.
  const press = async (x, y) => { await arrow(x, y); await t.js(`document.elementFromPoint(${x}, ${y}).closest('button, [role], input').click()`); await t.sleep(180); };
  const spot = (text, sel = 'button') => t.js(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].filter(e => e.getClientRects().length).find(e => (e.textContent.trim() + '|' + (e.ariaLabel ?? '')).includes(${JSON.stringify(text)})); e.scrollIntoView({ block: 'nearest' }); const r = e.getBoundingClientRect(); return [r.x + Math.min(r.width / 2, 90), r.y + r.height / 2]; })()`);
  const hit = async (text, sel) => press(...(await spot(text, sel)));
  const write = async (text, each = 26) => { for (const c of text.match(/.{1,2}/gs)) { await t.type(c); await t.sleep(each); } };
  const fresh = async () => { await t.key('n', 2); await t.sleep(400); await t.until("document.querySelector('#prompt')"); };
  const ask = async (text) => { await fresh(); await t.type(text); await t.key('Enter'); await t.sleep(400); };
  const git = (...a) => execFileSync('git', a, { cwd: t.project });
  const clicked = "[...document.querySelectorAll('.step')].some(e => e.textContent.includes('Clicked'))";

  rmSync(`${t.project}/notes.txt`);
  const tide = readFileSync(new URL('tide.js', import.meta.url), 'utf8');
  writeFileSync(`${t.project}/tide.js`, tide.replace('min, and 50 minutes later each day.', 'min.').replace('tides(day) {\n  const high = (FIRST_HIGH + day * 0.84) % PERIOD;', 'tides() {\n  const high = FIRST_HIGH;'));
  writeFileSync(`${t.project}/README.md`, '# Tide clock\n\nShows high and low water for one harbour. `tide.js` has the times.\n');
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Demo'); git('config', 'user.email', 'demo@example.invalid'); git('config', 'core.autocrlf', 'false'); git('add', '.'); git('commit', '-qm', 'Start');
  await t.send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 690, deviceScaleFactor: 1.5, mobile: false }); await t.sleep(600);
  // Says that another program owns the stop shortcut. True on some computers, but not part of the picture.
  await t.js("document.querySelector('[aria-label=Dismiss]')?.click()"); await t.sleep(200);
  await ask('Sort the invoices in this folder by customer and month'); await t.until("document.querySelector('.chat').textContent.includes('All 48')");
  await ask('Why does the export test fail at night?'); await t.until("document.querySelector('.chat').textContent.includes('UTC')");

  await fresh(); await arrow(700, 560, 100); roll('build'); await t.sleep(700);
  await write('Build a tide clock for our harbour. One page, today and tomorrow, no libraries.'); await t.sleep(350); await t.key('Enter');
  await t.until(clicked, 40000); await t.until("document.querySelector('footer .files')", 40000); await cut(2600);

  roll('changes'); await t.sleep(600); await hit('files changed', 'footer button'); await t.until("document.querySelector('.stage .diff')"); await t.sleep(900);
  const line = "[...document.querySelectorAll('.diff .l')].find(l => l.textContent.includes('0.84'))";
  await t.js(`${line}.scrollIntoView({ block: 'center', behavior: 'smooth' })`); await t.sleep(900);
  let plus = [0, 0, '0'];
  for (let i = 0; i < 20 && plus[2] !== '1'; i++) {
    await arrow(...(await t.js(`(() => { const r = ${line}.getBoundingClientRect(); return [r.x + 90 + ${i}, r.y + r.height / 2]; })()`)), 240);
    plus = await t.js(`(() => { const b = ${line}.querySelector('.plus'), r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, getComputedStyle(b).opacity]; })()`);
  }
  await press(plus[0], plus[1]); await t.until("document.activeElement?.getAttribute('aria-label') === 'Comment'"); await write('Name this number. What is 0.84?'); await t.sleep(300); await t.key('Enter'); await cut(1700);

  await fresh(); roll('question'); await t.type('Design a poster for the chamber concert in the old swimming pool'); await t.sleep(500); await t.key('Enter');
  await t.until("document.querySelector('.card .opt')"); await t.sleep(1100); await hit('A cello bow', '.card .opt'); await t.until("document.querySelector('.chat').textContent.includes('The bow it is')"); await cut(1300);

  // It opens on Ghost's own screen, where a program from the project or the temp folder needs no permission.
  await fresh(); roll('window'); await t.type('Add the morning arrivals to the harbour log'); await t.sleep(500); await t.key('Enter');
  await t.until(clicked, 40000); await cut(2400);

  // Work of hours, while the user sleeps.
  await ask('Turn the clock into a display for the harbour office. It has to run day and night');
  await t.until("[...document.querySelectorAll('.step')].some(e => e.textContent.includes('Opened'))", 40000); await t.until("document.querySelector('.road, .head .grow')"); await t.sleep(900);
  const ipc = 'window.__TAURI_INTERNALS__.invoke', id = await t.js(`${ipc}('sessions').then(s => s.find(x => x.title === 'Harbour display').id)`);
  const emit = (payload) => t.js(`${ipc}('plugin:event|emit', { event: 'ghost', payload: ${JSON.stringify({ session: id, ...payload })} })`);
  // A stage and a score take hours to move, so they are filled in.
  const H = 3600000, value = [0, 4, 6, 6, 9, 14, 14, 17, 21, 23], names = legs.map((l) => l.text);
  const road = (done, ms, step) => ({ steps: night(step), stages: legs.map((l, i) => ({ ...l, done_when: i === done ? legs[2].done_when : undefined, text: names[i], status: i < done ? 'done' : i === done ? 'doing' : 'todo', ms: i < done ? legs[i].ms : i === done ? ms : 0, since: 0, late: 0 })) });
  const score = (n) => ({ name: 'Checks that pass', command: 'node checks.js', target: 30, worked: (0.6 + n * 0.62) * H, since: 0, moved: n * 0.62 * H, trouble: '', points: value.slice(0, n + 1).map((v, i) => ({ ts: 0, at: i * 0.62 * H, value: v })) });
  const show = async (done, ms, step, n) => { await emit({ kind: 'plan', ...road(done, ms, step) }); await t.js(`${ipc}('open_session', { id: '${id}' }).then(s => ${ipc}('plugin:event|emit', { event: 'ghost', payload: { session: '${id}', kind: 'meta', meta: { ...s.meta, plan: ${JSON.stringify(road(done, ms, step).steps)}, stages: ${JSON.stringify(road(done, ms, step).stages)}, score: ${JSON.stringify(score(n))} } } }))`); };
  await show(1, 12 * 60000, 0, 3); await t.js("document.querySelector('.bar .head button.grow')?.getAttribute('aria-expanded') === 'false' && document.querySelector('.bar .head button.grow').click()"); await t.sleep(500);
  await t.js("document.querySelector('[aria-label=\"Close the side pane\"]')?.click()"); await t.sleep(700);
  roll('night'); await t.sleep(700); await hit('sleeping'); await t.sleep(900); await t.js("document.querySelector('#goal').focus()"); await write('all stages are done', 50); await t.sleep(300); await hit('up to $3', '.menu .row'); await t.sleep(700);
  for (const [d, m, s, n] of [[1, 30, 1, 4], [1, 46, 2, 5], [2, 4, 0, 6], [2, 14, 1, 7], [2, 20, 1, 8], [2, 26, 2, 9]]) { await show(d, m * 60000, s, n); await t.sleep(620); } await cut(1500);

  await t.js("document.documentElement.dataset.theme = 'blood'"); await t.js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => 0)");
  await hit('Tide clock', 'nav .row'); await t.sleep(900); roll('themes'); await t.sleep(900);
  for (const n of ['graphite', 'paper', 'glass', 'blood']) { await t.js(`document.documentElement.dataset.theme = '${n}'`); await t.sleep(1100); } await cut(300);
};
