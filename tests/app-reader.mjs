// A second reader looks at larger commits before they go to the remote by themselves, and something serious waits for a repair.
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
export default async (t) => {
  const git = (...a) => execFileSync('git', a, { cwd: t.project, encoding: 'utf8' }).trim();
  const far = (...a) => execFileSync('git', ['--git-dir', `${t.dir}/far.git`, ...a], { encoding: 'utf8' }).trim();
  const text = (s) => t.js(`document.querySelector(${JSON.stringify(s)})?.textContent.replace(/\\s+/g, ' ').trim() ?? ''`);
  const wait = async (what, ok, ms = 60000) => { for (const end = Date.now() + ms; Date.now() < end; await t.sleep(300)) if (await ok()) return t.check(what, true); t.check(what, false); };
  const there = () => far('log', '--format=%s', 'main').split('\n').join(', ');
  const idle = () => t.until("document.querySelector('.go[aria-label=Send]')", 40000);
  const say = async (s) => { await t.js("document.querySelector('#prompt').focus()"); await t.type(s); await t.key('Enter'); };
  await t.size(1360, 860);
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Test'); git('config', 'user.email', 'test@example.invalid'); git('config', 'core.autocrlf', 'false');
  git('init', '-q', '--bare', '-b', 'main', `${t.dir}/far.git`); git('config', `url.${t.dir}/far.git.insteadOf`, 'https://github.com/ann/tide-clock.git'); git('remote', 'add', 'origin', 'https://github.com/ann/tide-clock.git');
  git('add', 'notes.txt'); git('commit', '-qm', 'Start');
  writeFileSync(`${t.dir}/home/gh.json`, JSON.stringify({ signed: true }));
  await say('[reader] Build the table'); await t.until("document.querySelector('.chat').textContent.includes('I am ready.')"); await idle();
  await t.js("document.querySelector('[aria-label=\"Side pane\"]').click()"); await t.until("document.querySelector('.git .line')"); await t.sleep(400);
  await t.click('Push', '.git .line .btn'); await t.until("document.querySelector('.git .card .auto')"); await t.click('Auto-push', '.git [role=switch]');
  await wait('the first commit goes out unread', () => far('branch') !== '' && there() === 'Start', 10000);

  await say('Go on');
  await t.until("document.querySelector('.git .card .auto p')?.textContent.includes('second reader')", 70000); const first = await text('.git .card .auto p'); await t.shot('r1-reads');
  t.check('the pane says that it is read first: ' + first, first === 'A second reader looks at 1 commit first.');
  await t.until("document.querySelector('.git .card .auto p')?.textContent.includes('found something serious')", 30000); await t.shot('r2-held');
  const held = await text('.git .card .auto p');
  t.check('it says what was found and until when it waits: ' + held, held.includes('There are 30 tides') && /The commits go out with the next one, or at \d/.test(held) && held.includes('Ghost knows'));
  t.check('nothing went out', there() === 'Start'); t.check('no alarm while Ghost can see to it', !(await text('.failed')));
  writeFileSync(`${t.project}/go.txt`, ''); await t.until("document.querySelector('.chat').textContent.includes('The table is right now.')"); await idle();
  await wait('after the repair both go out', () => there() === 'Show a tide that exists, Add the table [second], Start', 70000); await t.sleep(300); await t.shot('r3-out');
  t.check('and the pane is calm again: ' + (await text('.git .card .auto p')), (await text('.git .card .auto p')).startsWith('Pushed 2 commits at'));
  await t.click('Close', '.git .card .btn'); await t.sleep(200);

  // The same when nobody works there any more, shown as the app would tell it.
  await t.js(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'ghost', payload: { session: '', kind: 'uploads', list: [{ project: ${JSON.stringify(t.project.replaceAll('/', '\\'))}, busy: false, at: 1, sent: 1, error: 'A second reader found something serious: table.js:31 There are 30 tides.', who: 'agent', reading: 0, next: Date.now() + 1700000 }] } })`);
  await t.sleep(300); await t.shot('r4-alone'); t.check('the sidebar asks for a look: ' + (await text('.failed')), (await text('.failed')) === 'A problem in tide-clock');
  await t.js("document.querySelector('.failed').click()"); await t.until("document.querySelector('.git .card .auto .main')"); await t.sleep(200); await t.shot('r5-choices');
  t.check('Ghost can repair it, or it goes out now', (await text('.git .card .auto .acts')) === 'Let Ghost fix it Push now' || (await text('.git .card .auto .acts')) === 'Let Ghost fix itPush now');
};
