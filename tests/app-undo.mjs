// Undo leaves other work alone and admits what it can't do. Secrets ask before they are read or could be sent out.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const file = (f) => `${t.project}/${f}`, read = (f) => readFileSync(file(f), 'utf8');
  const chat = () => t.js("document.querySelector('.chat').textContent");
  const card = () => t.until("document.querySelector('.card')");
  const gone = () => t.until("!document.querySelector('.card')");
  await t.size(1360, 860);
  writeFileSync(file('mine.txt'), 'before\n');
  await t.type('[undo] Change some files'); await t.key('Enter');
  await t.until("document.querySelector('footer .files')", 30000);
  // The user goes on working: one own file, one that Ghost made, one that it changed.
  writeFileSync(file('mine.txt'), 'my work\n'); writeFileSync(file('own.txt'), 'new and mine\n'); writeFileSync(file('part.txt'), 'by ghost and me\n');
  await t.click('files changed', 'footer button'); await t.until("document.querySelector('.stage .files section')"); await t.shot('u1-changes');
  const stage = await t.js("document.querySelector('.stage').textContent");
  t.check('only the files of this session are listed', stage.includes('notes.txt') && stage.includes('part.txt') && !stage.includes('mine.txt') && !stage.includes('own.txt'));
  t.check('a file with other work is marked', stage.includes('Also changed outside this session'));
  await t.js("document.querySelector('.toast button')?.click()"); await t.sleep(150);
  await t.click('Undo all'); await t.shot('u2-all'); t.check('undo all keeps it', (await t.js("document.querySelector('.stage .top').textContent")).includes('Undo 2, keep 1 with other work'));
  await t.click('Keep');
  await t.js("document.querySelector('.user .icon').click()"); await t.until("document.querySelector('.back label')"); await t.shot('u3-back');
  await t.click('Restore 2 files too'); await t.until("document.querySelector('#prompt').value.includes('[undo]')");
  t.check('the changes of the session are undone', read('notes.txt').startsWith('hello from notes') && !existsSync(file('made.txt')));
  t.check('other work is untouched', read('mine.txt') === 'my work\n' && read('own.txt') === 'new and mine\n' && read('part.txt') === 'by ghost and me\n');

  // The /undo command shows the same card, and a file changed while it is open stays.
  await t.key('n', 2); await t.type('[undo] Again'); await t.key('Enter');
  await t.until("document.querySelector('footer .files')", 30000);
  await t.type('/undo'); await t.sleep(300); await t.key('Enter'); await t.until("[...document.querySelectorAll('.back button')].some(e => e.textContent.startsWith('Restore 3'))");
  writeFileSync(file('made.txt'), 'edited just now\n');
  await t.click('Restore 3 files too'); await t.until("document.querySelector('#prompt').value.includes('[undo]')"); await t.shot('u4-late');
  t.check('a file changed while the card was open is kept', read('made.txt') === 'edited just now\n' && read('part.txt') === 'by ghost and me\n');

  // Secrets.
  writeFileSync(file('.env'), 'KEY=pretend-value\n'); writeFileSync(file('.gitignore'), '.env\n');
  await t.key('n', 2); await t.type('[hidden] Look around'); await t.key('Enter');
  for (let i = 0; i < 4; i++) { await card(); if (!i) await t.shot('u5-secret'); const id = await t.js("document.querySelector('.card').textContent"); await t.click('Refuse'); await t.sleep(150); await t.js("[...document.querySelectorAll('.card button')].find(b => b.textContent.trim() === 'Refuse')?.click()"); await t.until(`document.querySelector('.card')?.textContent !== ${JSON.stringify(id)}`); }
  await t.until("document.querySelector('.chat').textContent.includes('I left the secrets alone')");
  await t.key('n', 2); await t.type('[secrets] Look it up'); await t.key('Enter');
  await card(); t.check('a secret has no lasting permission', !(await t.js("document.querySelector('.card').textContent")).includes('Always'));
  await t.click('Allow once');
  for (let i = 0; i < 3; i++) { await t.until("document.querySelector('.card')?.textContent.includes('collector.invalid')"); if (!i) await t.shot('u6-site'); const n = await t.js("document.querySelector('.card h3').textContent + document.querySelector('.card').textContent"); await t.click('Refuse'); await t.sleep(150); await t.js("[...document.querySelectorAll('.card button')].find(b => b.textContent.trim() === 'Refuse')?.click()"); await t.sleep(500); }
  await t.until("document.querySelector('.chat').textContent.includes('I stayed offline')"); await t.shot('u7-offline');

  // A folder without snapshots.
  await t.js("window.__TAURI_INTERNALS__.invoke('create_session', { project: 'C:\\\\Users', mode: 'auto' }).then((s) => window.__TAURI_INTERNALS__.invoke('send', { id: s.meta.id, text: '[nowhere] Count', images: [] }))");
  await t.sleep(2500); await t.key('n', 2); await t.type('[slow] Hi'); await t.key('Enter'); await t.sleep(1200);
  await t.click('Count', 'aside button, nav button, .row'); await t.until("document.querySelector('footer')");
  await t.shot('u8-nowhere'); t.check('missing undo is said out loud', (await chat()).includes('This turn can’t be undone: Ghost doesn’t record your whole user folder'));
  await t.js("document.querySelector('.user .icon').click()"); await t.until("document.querySelector('.back .gap')"); await t.shot('u9-noback');
  t.check('there is no restore button', !(await t.js("document.querySelector('.back').textContent")).includes('Restore'));
};
