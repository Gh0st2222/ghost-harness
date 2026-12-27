// Many commits of one kind bring Ghost to ask itself what they are for, and a small last message doesn't hide the real goal.
// Set GHOST_PATIENCE=6, so that hours become seconds.
import { execFileSync } from 'node:child_process';
export default async (t) => {
  const git = (...a) => execFileSync('git', a, { cwd: t.project, encoding: 'utf8' }).trim();
  await t.size(1360, 860);
  git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Test'); git('config', 'user.email', 'test@example.invalid'); git('add', '.'); git('commit', '-qm', 'Start');
  await t.js(`window.told = []; { const i = window.__TAURI_INTERNALS__; i.invoke('plugin:event|listen', { event: 'ghost', target: { kind: 'Any' }, handler: i.transformCallback((e) => e.payload.kind === 'standing' && window.told.push(e.payload.title + ': ' + e.payload.text)) }) }`);
  await t.type('[circles] Build a system that runs real programs, and later games too, on this computer'); await t.key('Enter');
  await t.until("[...document.querySelectorAll('button')].some(e => e.textContent.trim() === 'Allow once')", 30000); await t.click('Allow once');
  await t.until("document.querySelector('.chat').textContent.includes('I stop here.')", 60000); t.check('the chat says that it was asked', (await t.js("document.querySelector('.chat').textContent")).split('Ghost asked it where its many commits lead').length === 3); await t.until("document.querySelector('.go[aria-label=Send]')");
  const told = await t.js('window.told'); t.check('the user hears of it the second time: ' + told.join(), told.length === 1 && told[0].startsWith('Many commits, no visible step: 11 commits in'));
  await t.js("document.querySelector('#prompt').focus()"); await t.type('close that window'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('The programs come next.')", 30000); t.check('the last check still knows the goal', true); await t.shot('c1-end');
};
