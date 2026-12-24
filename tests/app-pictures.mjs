// Pictures: from the clipboard to the model, as a file for the agent, in its answer, and back when a message is taken back.
import { existsSync, readdirSync, statSync } from 'node:fs';
export default async (t) => {
  const has = (s, ms) => t.until(`document.querySelector('.chat').textContent.includes(${JSON.stringify(s)})`, ms);
  const box = () => t.js("document.querySelector('#prompt').value");
  const idle = () => t.until("document.querySelector('.go[aria-label=Send]')");
  await t.size(1360, 860);
  await t.js(`(async () => { const c = new OffscreenCanvas(3000, 2000), x = c.getContext('2d'); x.fillStyle = '#10201c'; x.fillRect(0, 0, 3000, 2000);
    for (let i = 0; i < 40000; i++) { x.fillStyle = 'hsl(' + (i * 7 % 360) + ' 60% 60%)'; x.fillRect(Math.random() * 3000, Math.random() * 2000, 14, 14); }
    x.fillStyle = '#96eccd'; x.beginPath(); x.arc(1500, 1000, 620, 0, 7); x.fill();
    const d = new DataTransfer(); d.items.add(new File([await c.convertToBlob()], 'clock.png', { type: 'image/png' }));
    document.querySelector('#prompt').dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); })()`);
  await t.until("document.querySelector('.pics .see img')"); await t.type('[pictures] Use this logo'); await t.shot('p1-pasted');
  await t.key('Enter'); await has('Here it is:'); await idle();
  await t.until("document.querySelector('.md img[data-path]')?.complete"); await t.sleep(400); await t.shot('p2-answer');
  t.check('the agent got the full picture as a file', existsSync(`${t.project}/logo.png`) && statSync(`${t.project}/logo.png`).size > 200000);
  const kept = readdirSync(`${t.dir}/home/sessions`).flatMap((s) => { try { return readdirSync(`${t.dir}/home/sessions/${s}/images`); } catch { return []; } });
  t.check('a smaller one went to the model: ' + kept.join(), kept.length === 2);
  t.check('a missing one is named', (await t.js("document.querySelector('.md').textContent")).includes('Picture not found: nope.png'));
  t.check('one from the web stays a link', await t.js("!!document.querySelector('.md a[href=\"https://example.com/a.png\"]')"));
  t.check('the changes show the picture', await t.js("!!document.querySelector('.seen img')?.naturalWidth"));
  await t.js("document.querySelector('.md img[data-path]').click()"); await t.until("document.querySelector('.zoom img')"); await t.shot('p3-large');
  await t.key('Escape'); t.check('Escape closes it', !(await t.js("!!document.querySelector('.zoom')")));

  // Waiting messages can be changed one by one.
  await t.js("document.querySelector('#prompt').focus()");
  await t.type('Go on'); await t.key('Enter'); await t.until("document.querySelector('.step.running')");
  for (const m of ['first', 'second', 'third']) { await t.type(m); await t.key('Enter'); await t.sleep(150); }
  await t.shot('p4-waiting'); t.check('each has its own line', (await t.js("document.querySelectorAll('.queue > div').length")) === 3);
  await t.js("document.querySelectorAll('.queue [aria-label=\"Take back and edit\"]')[1].click()"); await t.sleep(400); t.check('one comes back to edit', (await box()) === 'second');
  await t.js("document.querySelectorAll('.queue [aria-label=\"Discard this message\"]')[1].click()"); await has('Got the first one.'); await idle();
  t.check('the draft is still there', (await box()) === 'second');

  // Going back brings the picture back, and each session keeps its own draft.
  await t.until(`document.querySelector('[aria-label="Go back to here and edit"]')`);
  await t.js(`document.querySelector('[aria-label="Go back to here and edit"]').click()`); await t.sleep(700); await t.click('Conversation only');
  await t.until("document.querySelector('.pics .see img')"); await t.shot('p5-back');
  t.check('text and picture are back', (await box()).includes('[pictures] Use this logo') && (await t.js("document.querySelectorAll('.pics .see').length")) === 1);
  await t.click('New session', 'nav button'); await t.sleep(200); t.check('the start page has its own draft', (await box()) === '');
  await t.type('something new'); await t.click('Use this logo', 'nav .open'); await t.sleep(400);
  t.check('the session kept its own', (await box()).includes('[pictures] Use this logo') && (await t.js("document.querySelectorAll('.pics .see').length")) === 1);
  await t.click('New session', 'nav button'); await t.sleep(200); t.check('and the start page too', (await box()) === 'something new');
  const blind = await t.js(`(() => { const b = document.querySelector('.model'); if (!b) return 'none'; b.click(); return ''; })()`);
  if (blind !== 'none') { await t.sleep(200); await t.shot('p6-models'); t.check('the menu stays in the window', await t.js("(() => { const r = document.querySelector('.menu').getBoundingClientRect(); return r.top > 0 && r.bottom < innerHeight; })()")); await t.key('Escape'); } else console.log('     (only one model known, so no choice of models)');
};
