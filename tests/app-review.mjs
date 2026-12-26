// Comments on changed lines go to the agent, and the app commits and pushes exactly the chosen files.
import { execFileSync } from 'node:child_process';
import { existsSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const git = (...a) => execFileSync('git', a, { cwd: t.project, encoding: 'utf8' }).trim();
  const text = (s) => t.js(`document.querySelector(${JSON.stringify(s)})?.textContent ?? ''`);
  const done = async () => { await t.until("document.querySelector('.go[aria-label=Send]')", 30000); await t.sleep(900); };
  await t.size(1360, 860);
  // Without a repository there is nothing about Git.
  t.check('no copies without a repository', !(await text('.under')).includes('project folder'));
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Test'); git('config', 'user.email', 'test@example.invalid'); git('config', 'core.autocrlf', 'false');
  git('add', '.'); git('commit', '-qm', 'Start');
  git('init', '-q', '--bare', `${t.dir}/far.git`); git('remote', 'add', 'origin', `${t.dir}/far.git`);
  writeFileSync(`${t.project}/mine.txt`, 'my own work\n');
  await t.type('[review] Add the tide times'); await t.key('Enter');
  await t.until("document.querySelector('footer .files')", 30000); await done();
  writeFileSync(`${t.project}/mixed.txt`, 'by ghost\nand me\n');
  await t.click('files changed', 'footer button'); await t.until("document.querySelector('.stage .files section')"); await t.until("document.querySelector('.git')");
  await t.sleep(900); await t.shot('r1-changes');
  t.check('the branch and the open files are shown', /main.*4 uncommitted/.test(await text('.git')));

  // Two comments: one on a line, one on a file.
  await t.until("document.querySelector('.stage .files').textContent.includes('Also changed outside')");
  // The list may still be moving, so the pointer follows the line until the button shows.
  let plus = [0, 0, '0'];
  for (let i = 0; i < 20 && plus[2] !== '1'; i++) {
    const over = await t.js("(() => { const l = [...document.querySelectorAll('.diff .l')].find(l => l.textContent.includes('20:35')); l.scrollIntoView({block:'nearest'}); const r = l.getBoundingClientRect(); return [r.x + 90 + Math.random() * 9, r.y + r.height / 2] })()");
    await t.mouse('mouseMoved', over); await t.sleep(150);
    plus = await t.js("(() => { const b = [...document.querySelectorAll('.diff .l')].find(l => l.textContent.includes('20:35')).querySelector('.plus'); const r = b.getBoundingClientRect(); return [r.x + r.width/2, r.y + r.height/2, getComputedStyle(b).opacity] })()");
  }
  await t.shot('r2-hover');
  t.check('the button appears on hover', plus[2] === '1');
  for (const e of ['mousePressed', 'mouseReleased']) await t.mouse(e, plus.slice(0, 2));
  await t.until("document.activeElement?.getAttribute('aria-label') === 'Comment'"); await t.type('Use a function here'); await t.shot('r3-writing'); await t.key('Enter');
  await t.js("[...document.querySelectorAll('.stage section')].find(s => s.textContent.includes('notes.txt')).querySelector('[aria-label=\"Comment on this file\"]').click()");
  await t.until("document.activeElement?.getAttribute('aria-label') === 'Comment'"); await t.type('Not this'); await t.key('Escape');
  await t.sleep(100); t.check('Escape drops a comment', (await text('.bar')).includes('') && (await text('.stage .bar')).startsWith('1 comment'));
  await t.js("[...document.querySelectorAll('.stage section')].find(s => s.textContent.includes('notes.txt')).querySelector('[aria-label=\"Comment on this file\"]').click()");
  await t.until("document.activeElement?.getAttribute('aria-label') === 'Comment'"); await t.type('Say goodbye too'); await t.key('Enter'); await t.sleep(200);
  await t.shot('r4-comments'); t.check('both comments wait', (await text('.stage .bar')).startsWith('2 comments'));
  t.check('they survive a restart', Object.values(await t.js('JSON.parse(localStorage.notes)'))[0]?.length === 2);
  // The order of the message follows the order of writing.
  await t.click('Send to Ghost'); await t.until("document.querySelector('.chat').textContent.includes('I followed both comments.')", 30000); await done();
  t.check('sent comments are gone', !(await t.js("!!document.querySelector('.stage .bar') || !!document.querySelector('.note textarea')")));

  // Commit: own files ticked, mixed and foreign ones not.
  await t.click('Commit…'); await t.until("document.querySelector('.git .card')"); await t.sleep(200); await t.shot('r5-commit');
  const card = await text('.git .card');
  t.check('other work is left out: ' + card, card.includes('Also changed outside this session') && card.includes('1 other changed file stays uncommitted') && card.includes('Commit 2 files'));
  await t.click('Write it for me'); await t.until("document.querySelector('.git textarea').value.startsWith('Add the tide times')"); await t.shot('r6-message');
  await t.js("document.documentElement.dataset.theme = 'paper'"); await t.size(700, 760); await t.shot('r6-narrow'); await t.js("document.documentElement.dataset.theme = 'graphite'"); await t.size(1360, 860);
  await t.click('Commit 2 files'); await t.until("!document.querySelector('.git .card')"); await t.sleep(500); await t.shot('r7-committed');
  t.check('exactly these files are committed', git('show', '--name-only', '--format=%s', 'HEAD') === 'Add the tide times\n\nnotes.txt\ntide.js');
  t.check('the others are still open', git('status', '--porcelain') === '?? mine.txt\n?? mixed.txt');

  await t.click('Push 2'); await t.until("document.querySelector('.git .card')"); await t.shot('r8-push');
  t.check('nothing is pushed before the second click', !existsSync(`${t.dir}/far.git/refs/heads/main`));
  await t.click('Push', '.git .card .main'); await t.until("!document.querySelector('.git .card')"); await t.sleep(600);
  t.check('the commits are on the remote', execFileSync('git', ['--git-dir', `${t.dir}/far.git`, 'log', '--format=%s', 'main'], { encoding: 'utf8' }).startsWith('Add the tide times'));
  t.check('nothing is left to push', !(await text('.git')).includes('Push'));
};
