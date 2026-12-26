// Takes the README pictures from the real app. Usage, from the project folder:
//   FAKE_SCENES=file:///<project>/docs/pictures/source/scenes.mjs GHOST_LOG=<HarbourLog.exe> FAKE_DELAY=14
//   node tests/app.mjs <ghost-app.exe> target/demo <project>/docs/pictures/source/shoot.mjs
// The folder shows in the address bar, so not one with your name in it.
import { execFileSync } from 'node:child_process';
import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { legs, night } from './scenes.mjs';
export default async (t) => {
  const view = (width, height) => t.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: false });
  const theme = (n) => t.js(`document.documentElement.dataset.theme = '${n}'`);
  const both = async (name) => { await t.mouse('mouseMoved', [640, 4]); await t.shot(`${name}-dark`); await theme('paper'); await t.shot(`${name}-light`); await theme('graphite'); };
  const ask = async (text) => { await t.key('n', 2); await t.sleep(300); await t.type(text); await t.key('Enter'); await t.sleep(400); };
  const git = (...a) => execFileSync('git', a, { cwd: t.project });
  rmSync(`${t.project}/notes.txt`);
  const tide = readFileSync(new URL('tide.js', import.meta.url), 'utf8');
  writeFileSync(`${t.project}/tide.js`, tide.replace('min, and 50 minutes later each day.', 'min.').replace('tides(day) {\n  const high = (FIRST_HIGH + day * 0.84) % PERIOD;', 'tides() {\n  const high = FIRST_HIGH;'));
  writeFileSync(`${t.project}/README.md`, '# Tide clock\n\nShows high and low water for one harbour. `tide.js` has the times.\n');
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Demo'); git('config', 'user.email', 'demo@example.invalid'); git('config', 'core.autocrlf', 'false'); git('add', '.'); git('commit', '-qm', 'Start');
  await view(1280, 780); await t.sleep(600);
  // Says that another program owns the stop shortcut. True on some computers, but not part of the picture.
  await t.js("document.querySelector('[aria-label=Dismiss]')?.click()"); await t.sleep(200);

  await ask('Sort the invoices in this folder by customer and month'); await t.until("document.querySelector('.chat').textContent.includes('All 48')");
  await ask('Why does the export test fail at night?'); await t.until("document.querySelector('.chat').textContent.includes('UTC')");

  await ask('Build a tide clock for our harbour. One page, today and tomorrow, no libraries.');
  await t.until("[...document.querySelectorAll('.step')].some(e => e.textContent.includes('Clicked'))", 40000); await t.sleep(1500); await both('hero');
  await t.until("document.querySelector('footer .files')", 40000); await t.sleep(900);
  await t.click('files changed', 'footer button'); await t.until("document.querySelector('.stage .diff')"); await t.sleep(900);
  await t.js("[...document.querySelectorAll('.stage section')].at(-1).scrollIntoView({ block: 'start' })"); await t.sleep(300);
  const line = "[...document.querySelectorAll('.diff .l')].find(l => l.textContent.includes('0.84'))";
  let plus = [0, 0, '0'];
  for (let i = 0; i < 20 && plus[2] !== '1'; i++) {
    await t.mouse('mouseMoved', await t.js(`(() => { const l = ${line}; l.scrollIntoView({ block: 'center' }); const r = l.getBoundingClientRect(); return [r.x + 90 + ${i}, r.y + r.height / 2]; })()`)); await t.sleep(150);
    plus = await t.js(`(() => { const b = ${line}.querySelector('.plus'); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2, getComputedStyle(b).opacity]; })()`);
  }
  for (const e of ['mousePressed', 'mouseReleased']) await t.mouse(e, plus.slice(0, 2));
  await t.until("document.activeElement?.getAttribute('aria-label') === 'Comment'"); await t.type('Name this number. What is 0.84?'); await t.key('Enter'); await t.sleep(300);
  await t.js(`${line}.scrollIntoView({ block: 'center' })`); await t.sleep(300);
  await both('changes');

  await ask('Design a poster for the chamber concert in the old swimming pool');
  await t.until("document.querySelector('.card .opt')"); await t.sleep(300); await both('question');
  await t.click('A cello bow'); await t.until("document.querySelector('.chat').textContent.includes('The bow it is')");

  await ask('Add the morning arrivals to the harbour log');
  // It opens on Ghost's own screen, where a program from the project or the temp folder needs no permission.
  await t.until("[...document.querySelectorAll('.step')].some(e => e.textContent.includes('Clicked'))", 40000); await t.sleep(1200); await both('window');

  // Work of hours, while the user sleeps.
  await ask('Turn the clock into a display for the harbour office. It has to run day and night');
  await t.js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => window.__TAURI_INTERNALS__.invoke('set_away', { id: s.find(x => x.title === 'Harbour display' || x.running).id, limit: 5, goal: 'all is done' }))");
  await t.until("[...document.querySelectorAll('.step')].some(e => e.textContent.includes('Opened'))", 40000); await t.until("document.querySelector('.road')"); await t.sleep(900);
  const id = await t.js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => s.find(x => x.title === 'Harbour display').id)");
  await t.js(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'ghost', payload: { session: '${id}', kind: 'plan', steps: ${JSON.stringify(night(1))}, stages: ${JSON.stringify(legs.map((l) => ({ ...l, since: 0, late: 0 })))} } })`);
  // A score takes hours to move, so it is filled in as well.
  const H = 3600000, at = [0, 1.2, 2.4, 3.1, 4.4, 5.6], value = [0, 6, 6, 14, 17, 23];
  const score = { name: 'Checks that pass', command: 'node checks.js', target: 30, worked: 6.1 * H, since: 0, moved: 5.6 * H, trouble: '', points: at.map((x, i) => ({ ts: 0, at: x * H, value: value[i] })) };
  await t.js(`window.__TAURI_INTERNALS__.invoke('open_session', { id: '${id}' }).then(s => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'ghost', payload: { session: '${id}', kind: 'meta', meta: { ...s.meta, plan: ${JSON.stringify(night(1))}, stages: ${JSON.stringify(legs.map((l) => ({ ...l, since: 0, late: 0 })))}, score: ${JSON.stringify(score)} } } }))`);
  await t.sleep(400); await both('road');
};
