// A session in its own copy leaves the project alone until the user merges, and a conflict never lands in the project.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const git = (...a) => execFileSync('git', a, { cwd: t.project, encoding: 'utf8' }).trim();
  const text = (s) => t.js(`document.querySelector(${JSON.stringify(s)})?.textContent ?? ''`);
  const read = (f) => readFileSync(`${t.project}/${f}`, 'utf8');
  const done = async () => { await t.until("document.querySelector('.go[aria-label=Send]')", 30000); await t.sleep(900); };
  const commit = async (n, m) => { await t.click('Commit…'); await t.until("document.querySelector('.git .card')"); await t.type(m); await t.click(n); await t.until("!document.querySelector('.git .card')"); await t.sleep(500); };
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Test'); git('config', 'user.email', 'test@example.invalid'); git('config', 'core.autocrlf', 'false');
  git('add', '.'); git('commit', '-qm', 'Start'); writeFileSync(`${t.project}/loose.txt`, 'not committed\n');
  await t.js('location.reload()'); await t.sleep(600); await t.until("document.querySelector('.under')");
  await t.size(1360, 860);
  await t.until("document.querySelector('.under').textContent.includes('In the project folder')");

  // Another session at work in the folder is a reason for a copy.
  await t.type('[busy] Busy here'); await t.key('Enter'); await t.sleep(700); await t.key('n', 2);
  await t.until("document.querySelector('.home p')"); await t.shot('c1-hint'); t.check('the hint names the other session', (await text('.home')).includes('is working in this folder too'));
  await t.click('In the project folder', '.under button'); await t.sleep(150); await t.shot('c2-menu'); await t.click('In its own copy', '.menu button'); await t.sleep(150);
  t.check('it says what stays behind', (await text('.home')).includes('Starts from the last commit on main. 1 uncommitted file isn’t part of the copy.')); await t.shot('c3-apart');
  await t.type('[copy] A tide page'); await t.key('Enter');
  await t.until("document.querySelector('footer .files')", 30000); await done();
  t.check('the project is untouched', read('notes.txt') === 'hello from notes\n' && !existsSync(`${t.project}/tide.txt`));
  const [copy] = readdirSync(`${t.dir}/home/copies`), root = `${t.dir}/home/copies/${copy}`;
  t.check('the work is in the copy', readFileSync(`${root}/notes.txt`, 'utf8') === 'hello from the copy\n' && existsSync(`${root}/tide.txt`));
  if (!(await t.js("!!document.querySelector('.stage')"))) await t.click('Side pane');
  await t.until("document.querySelector('.git')"); await t.sleep(400); await t.shot('c4-changes');
  t.check('the branch is shown', (await text('header')).includes('ghost/a-tide-page') && (await text('.git')).includes('ghost/a-tide-page'));
  await commit('Commit 2 files', 'Add a tide page');

  // The user changes the same line meanwhile.
  writeFileSync(`${t.project}/notes.txt`, 'hello from the user\n'); git('commit', '-qam', 'My own line');
  await t.until("[...document.querySelectorAll('.git button')].some(b => b.textContent.includes('Merge into main'))");
  await t.click('Merge into main'); await t.sleep(150); await t.shot('c5-merge'); await t.click('Merge', '.git .card .main');
  if (await t.js("!!document.querySelector('nav .run')")) {
    await t.until("document.body.textContent.includes('is working in this project')"); t.check('no merge while another session works there', read('notes.txt') === 'hello from the user\n');
    await t.until("!document.querySelector('nav .run')", 60000); await t.click('Merge into main'); await t.sleep(150); await t.click('Merge', '.git .card .main');
  } else t.check('the other session was still busy', false);
  await t.until("document.querySelector('.git').textContent.includes('Nothing was merged')"); await t.shot('c6-conflict');
  t.check('a conflict leaves the project clean', read('notes.txt') === 'hello from the user\n' && git('status', '--porcelain') === '?? loose.txt');
  await t.click('Let Ghost resolve it');
  let asked = 0;
  for (const end = Date.now() + 40000; Date.now() < end && !(await text('.chat')).includes('The conflict is resolved.');) { if (await t.js("!!document.querySelector('.card h3')")) { asked++; await t.shot('c7-ask'); await t.click('Allow once'); } await t.sleep(200); }
  t.check('merging and committing by itself needs a yes', asked === 2);
  await done(); await t.until("[...document.querySelectorAll('.git button')].some(b => b.textContent.includes('Merge into main') && !b.disabled)");
  await t.click('Merge into main'); await t.sleep(150); await t.click('Merge', '.git .card .main'); await t.until("!document.querySelector('.git .card')"); await t.sleep(500); await t.shot('c8-merged');
  t.check('the merge reached the project', read('notes.txt') === 'hello from the copy and the user\n' && existsSync(`${t.project}/tide.txt`) && read('loose.txt') === 'not committed\n');

  // Deleting says what would be lost.
  writeFileSync(`${root}/extra.txt`, 'left behind\n');
  await t.js("document.querySelector('nav .s.on .more button').click()"); await t.sleep(100); await t.click('Delete', '.menu button'); await t.until("document.querySelector('.sure')"); await t.shot('c9-delete');
  t.check('lost files are counted', (await text('.sure')).includes('1 uncommitted file would be lost'));
  await t.click('Delete both'); await t.until("!document.querySelector('.sure')"); for (let i = 0; i < 60 && (existsSync(root) || git('branch', '--list', 'ghost/*')); i++) await t.sleep(200);
  if (existsSync(root)) { console.log('still there. The app says:', await text('.toast'), '| sidebar:', await text('nav .list')); await t.shot('c10-stuck'); }
  t.check('copy and merged branch are gone', !existsSync(root) && !git('branch', '--list', 'ghost/*') && git('worktree', 'list').split('\n').length === 1);
  t.check('the project is still there', read('loose.txt') === 'not committed\n' && read('tide.txt') === '14:20\n');
};
