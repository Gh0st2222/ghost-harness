// The finish line of a stage and the score: chosen by Ghost, measured by the app, never more than advice. Then the second copy in another folder.
// Set GHOST_PATIENCE=3, so that a number stands still after seconds instead of hours.
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const git = (...a) => execFileSync('git', a, { cwd: t.project, encoding: 'utf8' }).trim();
  const call = (name, args = {}) => t.js(`window.__TAURI_INTERNALS__.invoke('${name}', ${JSON.stringify(args)})`);
  const text = (s) => t.js(`document.querySelector(${JSON.stringify(s)})?.textContent.replace(/\\s+/g, ' ').trim() ?? ''`);
  const has = (s, ms) => t.until(`document.querySelector('.chat').textContent.includes(${JSON.stringify(s)})`, ms);
  const wait = async (what, ok, ms = 20000) => { for (const end = Date.now() + ms; Date.now() < end; await t.sleep(300)) if (await ok()) return t.check(what, true); t.check(what, false); };
  await t.size(1360, 860);
  // The list is one line until it's opened.
  await t.js("localStorage.plan = 'open'; location.reload()"); await t.sleep(600); await t.until("document.querySelector('#prompt')");
  writeFileSync(`${t.project}/score.txt`, '0\n');
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Test'); git('config', 'user.email', 'test@example.invalid'); git('add', '.'); git('commit', '-qm', 'Start');

  // The second copy, chosen before the work starts.
  const other = `${t.dir}/other drive`; execFileSync('cmd', ['/c', 'mkdir', other.replaceAll('/', '\\')]);
  await t.key(',', 2, 188); await t.click('Second copy', 'nav button'); await t.sleep(200); await t.shot('s0-off');
  t.check('no copy until a folder is chosen', (await text('[role=dialog] main')).includes('Off until you choose a folder'));
  t.check('a folder inside the project is refused', await t.js(`window.__TAURI_INTERNALS__.invoke('set_spare', { folder: ${JSON.stringify(t.project + '/copy')} }).then(() => false, () => true)`));
  await call('set_spare', { folder: other });
  await t.js("window.__TAURI_INTERNALS__.invoke('boot').then(b => 0)");
  const root = `${other}/Ghost copy`, kept = () => { const p = `${root}/projects`; return existsSync(p) ? readdirSync(p).map((n) => `${p}/${n}`) : []; };
  await wait('the project is copied', () => kept().length === 1 && existsSync(`${kept()[0]}/files/score.txt`) && existsSync(`${root}/ghost-copy.json`));
  t.check('with its history', execFileSync('git', ['--git-dir', `${kept()[0]}/history.git`, 'log', '--all', '--format=%s'], { encoding: 'utf8' }).trim() === 'Start');
  t.check('and says how to get it back', readFileSync(`${root}/How to get things back.txt`, 'utf8').length > 300);
  await t.key('Escape');

  await t.js(`window.told = []; { const i = window.__TAURI_INTERNALS__; i.invoke('plugin:event|listen', { event: 'ghost', target: { kind: 'Any' }, handler: i.transformCallback((e) => e.payload.kind === 'standing' && window.told.push(e.payload.text)) }) }`);
  await t.type('[score] Make programs run'); await t.key('Enter');
  await t.until("document.querySelector('.score')"); await t.sleep(300); await t.shot('s1-chosen');
  t.check('the finish line stands under the stage: ' + (await text('.road .aim')), (await text('.road .aim')) === 'Done when hello.exe prints Hello');
  t.check('and the score below: ' + (await text('.score')), (await text('.score')).startsWith('Programs that run 0 of 3'));
  // Auto mode asks before a commit.
  await t.until("document.querySelector('.card pre')", 30000); await t.click('Allow once');
  await t.until("document.querySelector('.score .v').textContent.startsWith('2')"); await t.shot('s2-moved');
  t.check('the commit moved it', true);
  await t.until("document.querySelector('.road .aim')?.textContent.includes('print their name')");
  await has('The third one needs more time.'); await t.until("document.querySelector('.go[aria-label=Send]')"); await t.sleep(400); await t.shot('s3-end');
  const id = (await call('sessions'))[0].id, all = JSON.stringify((await call('open_session', { id })).entries);
  const facts = [...all.matchAll(/your score \\"Programs that run\\" ([^."]*)/g)].map((m) => m[1]);
  t.check('Ghost heard of it, as a fact: ' + facts.join(' | '), facts.length === 3 && facts[0].startsWith('is still 0 (target 3) after') && facts[1].startsWith('is still 0') && facts[2].startsWith('went from 0 to 2') && all.includes('This is only a fact to think about, not an order.'));
  const told = await t.js('window.told'); t.check('the user hears of it the second time: ' + told.join(), told.length === 1 && told[0].startsWith('Programs that run is still 0 after'));
  const steps = () => t.js("[...document.querySelectorAll('.step .line')].map(l => l.querySelector('.verb').textContent + ': ' + (l.querySelector('.what')?.textContent ?? '')).join(' | ')");
  t.check('both changes stay in the chat: ' + (await steps()), (await steps()) === 'Set a finish line: Done when hello.exe prints Hello | Changed a finish line: Done when all three print their name');
  await t.js("document.querySelectorAll('.step .line').forEach(l => l.click())"); await t.sleep(300); await t.shot('s4-open');
  t.check('with the reason', (await text('.step dl')).includes('Nothing else shows whether') && (await text('.step dl')).includes('Get-Content score.txt'));
  const box = await t.js("(() => { const r = document.querySelector('.score svg').getBoundingClientRect(); return [r.x + 8, r.y + 12] })()");
  await t.mouse('mouseMoved', box); await t.sleep(150); await t.shot('s5-hover'); t.check('the start can be read from the line: ' + (await text('.score')), (await text('.score')).includes('0 of 3') && (await text('.score')).includes('of work'));
  for (const theme of ['paper', 'glass']) { await t.js(`document.documentElement.dataset.theme = '${theme}'`); await t.shot('s6-' + theme); }
  await t.js("document.documentElement.dataset.theme = 'graphite'"); await t.key('j', 2); await t.size(760, 700); await t.shot('s7-narrow'); await t.size(1360, 860);

  // The copy follows by itself. There is at least a minute between two of them.
  await wait('the copy follows by itself', () => readFileSync(`${kept()[0]}/files/score.txt`, 'utf8').trim() === '2' && readdirSync(`${root}/chats`).some((n) => n.startsWith(id)), 90000);
  t.check('with the commit', execFileSync('git', ['--git-dir', `${kept()[0]}/history.git`, 'log', '--all', '--format=%s'], { encoding: 'utf8' }).startsWith('Two programs run'));
  t.check('no keys are in it', !existsSync(`${root}/settings.json`) && !execFileSync('cmd', ['/c', 'dir', '/s', '/b', root.replaceAll('/', '\\')], { encoding: 'utf8' }).toLowerCase().includes('key'));

  // The drive is gone.
  renameSync(other, other + ' away'); await call('copy_now');
  await t.js('location.reload()'); await t.until("document.querySelector('.shell')"); await t.until("document.querySelector('.failed')"); await t.sleep(300); await t.shot('s8-failed');
  t.check('a failed copy is said where it is seen', (await text('.failed')).includes('second copy'));
  t.check('nothing is made in its place', !existsSync(other));
  await t.click('The second copy didn’t work', '.failed'); await t.sleep(300); await t.shot('s9-settings');
  t.check('the settings say why: ' + (await text('[role=alert]')), (await text('[role=alert]')).length > 40);
  renameSync(other + ' away', other); await t.click('Copy now'); await t.until("!document.querySelector('.failed')"); t.check('and it is fine again', true); await t.sleep(300); await t.shot('s10-fine');
  t.check('the same disk is mentioned', (await text('[role=dialog] main')).includes('On the same disk as this folder: your chats and notes, tide-clock.')); await t.key('Escape');
  await call('delete_session', { id, withCopy: false });
  await wait('a deleted chat leaves the copy too', () => !readdirSync(`${root}/chats`).some((n) => n.startsWith(id)));
};
