// Working notes: Ghost adds, changes and removes them, the user takes one back, and both survive condensing together with the open files.
// Then the gallery with the pictures it looked at.
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const has = (s, ms) => t.until(`document.querySelector('.chat').textContent.includes(${JSON.stringify(s)})`, ms);
  const idle = () => t.until("document.querySelector('.go[aria-label=Send]')");
  const say = async (s) => { await t.js("document.querySelector('#prompt').focus()"); await t.type(s); await t.key('Enter'); };
  const steps = () => t.js("[...document.querySelectorAll('.step .line')].map(l => l.querySelector('.verb').textContent + ': ' + (l.querySelector('.what')?.textContent ?? '')).join(' | ')");
  const mine = `${t.dir}/home/memory.md`, notes = () => (existsSync(mine) ? readFileSync(mine, 'utf8') : '');
  const call = (name, args) => t.js(`window.__TAURI_INTERNALS__.invoke('${name}', ${JSON.stringify(args)})`);
  writeFileSync(`${t.project}/big.rs`, Array.from({ length: 2000 }, (_, i) => `let dial_${i + 1} = "dial ${i + 1} of the clock";\n`).join(''));
  await t.size(1360, 860);
  await say('[notes] You use my mouse. Never do that'); await has('I leave your mouse alone'); await idle(); await t.sleep(300); await t.shot('n1-noted');
  t.check('finished work still shows the notes: ' + (await steps()), (await steps()) === "Noted: Never use the user's mouse or keyboard for tests | Noted: The build takes 40 seconds | Removed a note: The build takes 40 seconds");
  t.check('the note is in the file', notes().startsWith("- Never use the user's mouse or keyboard for tests. Why: they work on this computer meanwhile. (the user said so"));
  await t.js("document.querySelectorAll('.step .line')[2].click()"); await t.sleep(200); await t.shot('n2-open');
  t.check('it says why', (await t.js("document.querySelector('.step dl').textContent")).includes('it only takes 5 now'));
  await t.click('Undo', '.step .btn'); await t.sleep(300);
  t.check('one click takes it back', notes() === '' && (await t.js("document.querySelector('.step .note.plain')?.textContent")) === 'undone'); await t.shot('n3-undone');
  await say('And round dials please'); await has('Round it is.'); await idle();

  // Little room, so the next work is condensed in the middle.
  const boot = await call('boot', {}), id = (await call('sessions', {}))[0].id;
  const now = (await call('open_session', { id })).meta.context;
  await call('save_settings', { settings: { ...boot.settings, compact_at: now + 20400 } });
  await say('[notes] Make dial 110 round'); await has('Nothing else is needed.', 20000); await idle(); await t.sleep(300); await t.shot('n4-condensed');
  t.check('the chat says what stayed open', (await t.js("document.querySelector('.chat').textContent")).includes('to make room. Still open: big.rs'));
  t.check('and the change is right', readFileSync(`${t.project}/big.rs`, 'utf8').includes('let round_110 = "dial 110'));
  const sum = (await call('open_session', { id })).entries.filter((e) => e.type === 'summary');
  t.check(`condensed once, to ${sum[0]?.text.length} characters`, sum.length === 1 && sum[0].kept.join() === 'big.rs');

  // The gallery.
  t.check('no gallery without pictures', !(await t.js("[...document.querySelectorAll('.stage [role=tab]')].some(b => b.textContent.startsWith('Gallery'))")));
  await call('save_settings', { settings: { ...boot.settings } });
  mkdirSync(`${t.project}/pictures`, { recursive: true });
  const some = ['docs/pictures/hero-dark.png', 'app/src-tauri/icons/icon.png', 'docs/pictures/window-light.png', 'app/src-tauri/icons/128x128.png'].filter(existsSync);
  for (let i = 1; i <= 33; i++) copyFileSync(some[i % some.length], `${t.project}/pictures/p${i}.png`);
  writeFileSync(`${t.project}/clock.html`, '<title>Round clock</title><body style="background:#10201c;color:#d8f5e6;font:600 60px system-ui"><h1>14:20</h1>');
  await t.click('New session', 'nav button'); await t.sleep(200);
  await say('[gallery] Look at my pictures'); await has('I looked at all of them.', 20000); await idle();
  await t.click('Gallery', '.stage [role=tab]'); await t.until("document.querySelectorAll('.gallery img').length === 30"); await t.sleep(500); await t.shot('n5-gallery');
  const names = await t.js("[...document.querySelectorAll('.gallery li span')].map(s => s.textContent)");
  t.check('the last 30, newest first: ' + names.slice(0, 3).join(), names.length === 30 && names[0] === 'Round clock' && names[1] === 'p33.png' && names[29] === 'p5.png');
  await t.js("document.querySelector('.gallery .pic').click()"); await t.until("document.querySelector('.zoom img')"); await t.key('ArrowRight', 0, 39); await t.until("document.querySelector('.zoom span')?.textContent === '2 of 30'"); await t.shot('n6-large');
  await t.key('ArrowLeft', 0, 37); await t.until("document.querySelector('.zoom span')?.textContent === '1 of 30'");
  t.check('the first has none before it', await t.js("document.querySelector('.zoom [aria-label=\"Previous picture\"]').disabled"));
  await t.key('Escape'); await t.sleep(100); t.check('Escape closes it', !(await t.js("!!document.querySelector('.zoom')")));
  await t.size(1040, 760); await t.sleep(300); await t.shot('n7-narrow');
  t.check('the pane can still be closed when it is narrow', await t.js("(() => { const r = document.querySelector('.stage [aria-label=\"Close the side pane\"]').getBoundingClientRect(), g = document.querySelector('.stage .on').getBoundingClientRect(); return r.right <= innerWidth && g.right <= r.left + 4; })()"));
  await t.size(1360, 860); await t.js("document.querySelector('.step .line')?.click()");
  await t.key(',', 2, 188); await t.click('Memory', '.dialog button, nav button, button'); await t.sleep(300); await t.shot('n8-memory');
  t.check('Settings has the notes', (await t.js("[...document.querySelectorAll('textarea.field')].map(a => a.value).join()")).includes('round dials')); await t.key('Escape');
  await t.js("document.documentElement.dataset.theme = 'paper'"); await t.sleep(200); await t.shot('n9-light');
};
