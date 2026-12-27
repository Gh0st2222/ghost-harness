// Commits that go to the remote by themselves: the switch, what is held back, and what the user sees of it. gh is played by fake-gh.mjs.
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
  await say('[auto] Build the clock'); await t.until("document.querySelector('.chat').textContent.includes('I am ready.')"); await idle();
  await t.js("document.querySelector('[aria-label=\"Side pane\"]').click()"); await t.until("document.querySelector('.git .line')"); await t.sleep(400);

  await t.click('Push', '.git .line .btn'); await t.until("document.querySelector('.git .card .auto')"); await t.shot('a1-offer');
  t.check('off until the user wants it', (await t.js("document.querySelector('.git [role=switch]').ariaChecked")) === 'false' && far('branch') === '');
  await t.click('Auto-push', '.git [role=switch]');
  await wait('what was waiting goes out at once', () => far('branch') !== '' && there() === 'Start', 10000);
  await t.until("document.querySelector('.git .card [role=status]')?.textContent.startsWith('Pushed 1 commit at')"); await t.shot('a2-on'); t.check('and it says so', !(await text('.git .card')).startsWith('Push '));

  await say('Go on'); await t.until("document.querySelector('.chat').textContent.includes('Try it out')", 5000);
  t.check('commits need no question', !(await t.js("!!document.querySelector('.card .cmd, .ask')")) && git('log', '--format=%s').startsWith('Write '));
  await wait('the next commit follows, without the one after it', async () => !!(await text('.failed')), 70000);
  await t.shot('a3-held'); t.check('a key stays here: ' + there(), !there().includes('Write b') && !far('ls-tree', '-r', '--name-only', 'main').includes('old.txt'));
  t.check('the sidebar says it', (await text('.failed')) === 'tide-clock isn’t being pushed');
  t.check('the pane says why: ' + (await text('.git .card .auto p')), /something in old\.txt that looks like a key.*Ghost knows and will see to it/.test(await text('.git .card .auto p')));
  writeFileSync(`${t.project}/go.txt`, ''); await t.until("[...document.querySelectorAll('button')].some(e => e.textContent.trim() === 'Allow once')", 30000); await t.click('Allow once');
  await t.until("document.querySelector('.chat').textContent.includes('The key stays here now.')"); await idle();
  await wait('and once it is put right, it goes on: ', () => there() === 'Write b without the key, Write a, Start', 70000);
  await t.until("!document.querySelector('.failed')", 5000); t.check('without the key', !far('ls-tree', '-r', '--name-only', 'main').includes('old.txt')); await t.sleep(300); await t.shot('a4-fine');

  // The states that need the user, shown as the app would tell them.
  const show = (error, who) => t.js(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'ghost', payload: { session: '', kind: 'uploads', list: [{ project: ${JSON.stringify(t.project.replaceAll('/', '\\'))}, busy: false, at: 1, sent: 1, error: ${JSON.stringify(error)}, who: '${who}' }] } })`);
  await show('origin/main has commits that aren’t here. They have to be fetched and merged first.', 'agent'); await t.sleep(300); await t.shot('a5-behind'); t.check('Ghost can be sent to fix it', (await text('.git .card .auto .main')) === 'Let Ghost fix it');
  await show('origin/main can’t be reached right now.', 'later'); await t.sleep(300); await t.shot('a6-offline'); await t.click('Close', '.git .card .btn'); await t.until("document.querySelector('.git .line .auto')"); t.check('no alarm without a connection: ' + (await text('.git .line')), !(await text('.failed')) && (await text('.git .line')).endsWith('Waiting to push'));
  await show('', ''); await t.sleep(300); await t.shot('a7-line'); t.check('the line stays short: ' + (await text('.git .line')), (await text('.git .line')).endsWith('Auto-push'));

  await t.click('GitHub', '[role=tab]'); await t.until("document.querySelector('.hub [role=switch]')", 10000); await t.sleep(400); await t.shot('a8-github');
  for (const theme of ['paper', 'glass']) { await t.js(`document.documentElement.dataset.theme = '${theme}'`); await t.shot('a9-' + theme); } await t.js("document.documentElement.dataset.theme = 'graphite'");
  await t.click('Auto-push', '.hub [role=switch]'); await t.until("document.querySelector('.hub [role=switch]').ariaChecked === 'false'"); git('commit', '-q', '--allow-empty', '-m', 'Mine');
  await t.click('Changes', '[role=tab]'); await t.until("[...document.querySelectorAll('.git .line .btn')].some(e => e.textContent.trim() === 'Push 1')", 10000); await t.sleep(2500);
  t.check('switched off, nothing goes out by itself', !there().includes('Mine'));
};
