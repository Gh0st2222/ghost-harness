// Publishing and pushing while Ghost works, and what the buttons that wait for it say. gh is played by fake-gh.mjs.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const git = (...a) => execFileSync('git', a, { cwd: t.project, encoding: 'utf8' }).trim();
  const far = (...a) => execFileSync('git', ['--git-dir', `${t.dir}/far.git`, ...a], { encoding: 'utf8' }).trim();
  const text = (s) => t.js(`document.querySelector(${JSON.stringify(s)})?.textContent ?? ''`);
  const working = () => t.js("!!document.querySelector('.go[aria-label=Stop]')");
  const card = "document.querySelector('.git .card')";
  await t.size(1360, 860);
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Test'); git('config', 'user.email', 'test@example.invalid'); git('config', 'core.autocrlf', 'false');
  git('init', '-q', '--bare', '-b', 'main', `${t.dir}/far.git`); git('config', `url.${t.dir}/far.git.insteadOf`, 'https://github.com/ann/tide-clock.git');
  git('add', 'notes.txt'); git('commit', '-qm', 'Start');
  writeFileSync(`${t.dir}/home/gh.json`, JSON.stringify({ signed: true }));
  await t.type('[upload] Take the steps'); await t.key('Enter'); await t.until("document.querySelector('.card .btn')"); await t.click('Allow once');
  for (let i = 0; i < 60 && +git('rev-list', '--count', 'HEAD') < 3; i++) await t.sleep(300);
  await t.js("document.querySelector('.toast button')?.click()");
  await t.js("document.querySelector('[aria-label=\"Side pane\"]').click()"); await t.until("[...document.querySelectorAll('[role=tab]')].some(e => e.textContent.includes('GitHub'))", 8000);

  await t.click('GitHub', '[role=tab]'); await t.until("document.querySelector('.pub .main')", 8000); await t.sleep(300); await t.shot('b1-publish');
  t.check('Publish can be pressed while Ghost works', (await working()) && !(await t.js("document.querySelector('.pub .main').disabled")));
  t.check('later commits would follow by themselves', (await t.js("document.querySelector('.pub [role=switch]').ariaChecked")) === 'true'); await t.click('Auto-push', '.pub [role=switch]');
  await t.click('Publish', '.pub .main'); await t.until("document.querySelector('.hub')?.textContent.includes('ann/tide-clock')", 15000);
  for (let i = 0; i < 30 && !far('branch'); i++) await t.sleep(200); await t.sleep(300);
  const first = +far('rev-list', '--count', 'main'); t.check(`it is published, with ${first} commits, and Ghost still works`, first >= 3 && (await working()));

  // It goes on committing, and a push takes that along.
  for (let i = 0; i < 30 && +git('rev-list', '--count', 'HEAD') < first + 2; i++) await t.sleep(300);
  await t.click('Changes', '[role=tab]'); await t.until("document.querySelector('.git')"); writeFileSync(`${t.project}/mine.txt`, 'mine\n');
  await t.until("[...document.querySelectorAll('.git .btn')].some(e => /^Push \\d/.test(e.textContent))", 15000).catch(() => {});
  await t.click('Push', '.git .line .btn'); await t.until(card); await t.sleep(200); await t.shot('b2-push');
  t.check('it says what goes where: ' + (await text('.git .card p')), /^Push \d+ commits? from main to origin\/main\?/.test(await text('.git .card p')));
  await t.click('Push', '.git .card .main'); await t.until(`!${card}`, 15000); const second = +far('rev-list', '--count', 'main');
  t.check(`${second - first} more commits are there, and Ghost still works`, second > first && (await working()));
  t.check('uncommitted files stay here', !far('ls-tree', '--name-only', 'main').includes('mine.txt') && existsSync(`${t.project}/mine.txt`));

  // The user is asked about main, and Ghost switches the branch before they answer.
  for (let i = 0; i < 30 && +git('rev-list', '--count', 'HEAD') <= second; i++) await t.sleep(300);
  await t.sleep(900); await t.until("[...document.querySelectorAll('.git .btn')].some(e => /^Push \\d/.test(e.textContent))", 15000).catch(() => {});
  await t.click('Push', '.git .line .btn'); await t.until(card);
  writeFileSync(`${t.project}/go.txt`, ''); for (let i = 0; i < 60 && git('branch', '--show-current') !== 'other'; i++) await t.sleep(300);
  await t.click('Push', '.git .card .main'); await t.until("document.querySelector('.toast')?.textContent.includes('Nothing was pushed')", 8000); await t.shot('b3-switched');
  t.check('another branch is not pushed by mistake: ' + (await text('.toast')), far('branch', '--format=%(refname:short)') === 'main' && +far('rev-list', '--count', 'main') === second);
  await t.js("document.querySelector('.toast button')?.click()"); await t.until(`!${card}`);

  // Committing waits, and says so. The message can already be written.
  await t.click('Commit…', '.git .line .btn'); await t.until(card); await t.type('My own file'); await t.sleep(300); await t.shot('b4-waits');
  t.check('Commit is grey and says why', (await t.js("document.querySelector('.git .card .main').disabled")) && (await text('.git .wait')).startsWith('Ghost is working. This is possible when it stops.'));
  await t.size(760, 760); await t.js("document.documentElement.dataset.theme = 'paper'"); await t.shot('b5-narrow'); await t.js("document.documentElement.dataset.theme = 'graphite'"); await t.size(1360, 860);
  await t.click('Stop when safe', '.git .wait .btn'); await t.until("document.querySelector('.git .wait')?.textContent.includes('at the next safe point')"); await t.shot('b6-stopping');
  writeFileSync(`${t.project}/end.txt`, ''); await t.until("document.querySelector('.go[aria-label=Send]')", 40000); await t.until("!document.querySelector('.git .wait')"); await t.sleep(900); await t.shot('b7-stopped');
  t.check('the message is still there', (await t.js("document.querySelector('.git textarea')?.value")) === 'My own file');
  const boxes = await t.js("[...document.querySelectorAll('.git .card label')].map(l => l.textContent.trim().split(/\\s/)[0] + ':' + l.querySelector('input').checked).join()");
  t.check('what Ghost wrote meanwhile belongs to the session: ' + boxes, /half\.txt(new)?:true/.test(boxes));
  t.check('Ghost lost nothing', +git('rev-list', '--count', 'HEAD') - 1 === readFileSync(`${t.project}/steps.txt`, 'utf8').trim().split('\n').length && git('fsck') === '');
};
