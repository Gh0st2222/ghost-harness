// The GitHub tab: signing in, publishing a project, a pull request with its checks, and issues. gh is played by fake-gh.mjs.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const git = (...a) => execFileSync('git', a, { cwd: t.project, encoding: 'utf8' }).trim();
  const hub = () => t.js("document.querySelector('.hub')?.textContent ?? ''");
  const has = (s) => t.until(`document.querySelector('.hub')?.textContent.includes(${JSON.stringify(s)})`, 8000);
  const say = (v) => writeFileSync(`${t.dir}/home/gh.json`, JSON.stringify(v));
  const calls = () => (existsSync(`${t.dir}/home/gh.log`) ? readFileSync(`${t.dir}/home/gh.log`, 'utf8').trim().split('\n').map((l) => JSON.parse(l)) : []);
  const box = () => t.js("document.querySelector('#prompt').value");
  const clear = () => t.js("(() => { const b = document.querySelector('#prompt'); b.value = ''; b.dispatchEvent(new Event('input', { bubbles: true })); })()");
  const done = async () => { await t.until("document.querySelector('.go[aria-label=Send]')", 30000); await t.sleep(700); };
  await t.size(1360, 860);
  await t.type('[hub] Add the tide times'); await t.key('Enter'); await t.until("document.querySelector('footer .files')", 30000); await done();
  const tabs = () => t.js("[...document.querySelectorAll('[role=tab]')].map(e => e.textContent).join()");
  await t.click('files changed', 'footer button'); await t.until("document.querySelector('.stage .files section')"); t.check('no GitHub tab without a repository: ' + (await tabs()), !(await tabs()).includes('GitHub'));
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Test'); git('config', 'user.email', 'test@example.invalid'); git('config', 'core.autocrlf', 'false');
  git('init', '-q', '--bare', '-b', 'main', `${t.dir}/far.git`); git('config', `url.${t.dir}/far.git.insteadOf`, 'https://github.com/ann/tide-clock.git');
  git('add', 'notes.txt'); git('commit', '-qm', 'Start');
  await t.click('Close the side pane', '[aria-label="Close the side pane"]').catch(() => {}); await t.sleep(150); await t.js("document.querySelector('[aria-label=\"Side pane\"]').click()"); await t.until("[...document.querySelectorAll('[role=tab]')].some(e => e.textContent === 'GitHub')", 6000);

  // A Ghost that runs next to the test makes this one report that its stop key is taken. That covers the tabs.
  await t.js("document.querySelector('.toast button')?.click()"); await t.sleep(300);
  await t.click('GitHub', '[role=tab]'); await has('Sign in to GitHub'); await t.shot('g1-signin');
  await t.click('Sign in through the terminal'); await t.until("(document.querySelector('.xterm-rows')?.textContent ?? '').includes('gh auth login')", 15000); await t.sleep(400);
  const typed = await t.js("document.querySelector('.xterm-rows').textContent"); t.check('the command waits for Enter', typed.includes('--web') && !typed.includes('logged')); await t.shot('g2-terminal');

  say({ signed: true }); await t.click('GitHub', '[role=tab]'); await has('Put this project on GitHub'); await t.shot('g3-publish');
  await t.click('Public', '.pub .seg button'); await t.click('Publish', '.pub .main'); await t.sleep(200); t.check('making it public is asked twice', (await hub()).includes('Publish everything to everyone') && !calls().some((c) => c.args[1] === 'create'));
  await t.click('Private', '.pub .seg button'); await t.click('Publish', '.pub .main'); await has('ann/tide-clock');
  const made = calls().find((c) => c.args[0] === 'repo' && c.args[1] === 'create').args; t.check('it is published as private: ' + made.join(' '), made.includes('--private') && !made.includes('--public') && made[2] === 'tide-clock');
  t.check('main needs a branch first', (await hub()).includes('You’re on main.')); await t.click('Make a branch'); t.check('Ghost can make one', (await box()).includes('origin/main')); await clear();

  git('switch', '-q', '-c', 'tides'); git('add', 'tide.js'); git('commit', '-qm', 'Add the tide times');
  const checks = [['test', 'FAILURE'], ['lint', 'SUCCESS'], ['docs', 'SKIPPED'], ['build', '']].map(([name, conclusion]) => ({ name, workflowName: 'CI', status: conclusion ? 'COMPLETED' : 'IN_PROGRESS', conclusion, detailsUrl: 'https://github.com/ann/tide-clock/actions/runs/1' }));
  const ago = (h) => new Date(Date.now() - h * 3600_000).toISOString();
  say({ signed: true, next: { statusCheckRollup: checks, comments: [{}, {}], reviewDecision: 'CHANGES_REQUESTED', mergeable: 'CONFLICTING' },
    pulls: [{ number: 9, title: 'Draw the tide as a wave', url: 'https://github.com/ann/tide-clock/pull/9', state: 'OPEN', author: { login: 'ben' }, headRefName: 'wave', baseRefName: 'main', reviewDecision: 'REVIEW_REQUIRED', updatedAt: ago(5) }],
    issues: [{ number: 4, title: 'Low tide is an hour off in summer', url: 'https://github.com/ann/tide-clock/issues/4', author: { login: 'cleo' }, labels: [{ name: 'bug' }], updatedAt: ago(50) }, { number: 2, title: 'Show the moon', url: 'https://github.com/ann/tide-clock/issues/2', author: { login: 'ann' }, labels: [], updatedAt: ago(400) }] });
  await t.click('Ask GitHub again', '[aria-label="Ask GitHub again"]').catch(() => {}); await has('Draw the tide as a wave');
  await t.click('Open one…'); await t.click('Write it for me'); await t.until("document.querySelector('.form input').value === 'Add the tide times'"); await t.shot('g4-form');
  t.check('the target is filled in', (await t.js("document.querySelector('.into input').value")) === 'main');
  await t.click('Push and open'); await has('#12'); await t.sleep(300); await t.shot('g5-pull');
  const pr = calls().find((c) => c.args[0] === 'pr' && c.args[1] === 'create'); t.check('title, text and branch are right', pr.input === 'The clock needs them.\n\n- `tide.js` has both times' && pr.args.join(' ').includes('--title Add the tide times --body-file - --base main --head tides'));
  t.check('the branch was pushed', execFileSync('git', ['--git-dir', `${t.dir}/far.git`, 'branch'], { encoding: 'utf8' }).includes('tides'));
  const now = await hub(); t.check('its state is shown', ['changes requested', 'It conflicts with main.', '1 check failed.', '2 comments from others.', 'CI / build'].every((s) => now.includes(s)));
  t.check('what failed is on top', (await t.js("document.querySelector('.checks .row').textContent")).includes('CI / test'));
  await t.click('Go through them'); t.check('comments go into the message', (await box()).includes('#12') && (await box()).includes('Don\'t answer on GitHub')); await clear();
  await t.click('Issues 2', '.pick .seg button'); await t.sleep(200); await t.shot('g6-issues'); await t.click('Work on it', '.item .btn'); t.check('an issue goes into the message', (await box()).includes('issue #4')); await clear();
  await t.js("document.documentElement.dataset.theme = 'paper'"); await t.size(760, 760); await t.shot('g7-narrow'); await t.js("document.documentElement.dataset.theme = 'graphite'"); await t.size(1360, 860);

  // Someone else pushed.
  execFileSync('git', ['clone', '-q', '-b', 'tides', `${t.dir}/far.git`, `${t.dir}/other`]); const o = (...a) => execFileSync('git', a, { cwd: `${t.dir}/other` });
  writeFileSync(`${t.dir}/other/new.txt`, 'new\n'); o('add', '.'); o('-c', 'user.name=O', '-c', 'user.email=o@example.invalid', 'commit', '-qm', 'New'); o('push', '-q');
  await t.click('Ask GitHub again', '[aria-label="Ask GitHub again"]'); await t.sleep(1500); await t.click('Changes', '[role=tab]'); await t.until("document.querySelector('.git')?.textContent.includes('Pull 1')", 8000); await t.shot('g8-behind');
  await t.click('Pull 1'); await t.until("!document.querySelector('.git').textContent.includes('Pull 1')", 8000); t.check('the new commit is here', existsSync(`${t.project}/new.txt`));
  await t.click('GitHub', '[role=tab]'); await has('Let Ghost fix it'); await t.click('Let Ghost fix it'); await t.until("document.querySelector('.chat').textContent.includes('The test passes again.')"); await done();
};
