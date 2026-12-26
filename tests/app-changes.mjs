// Reading changes: long lines wrap, very long ones are shortened, the lines between can be shown, and Ctrl+A stays inside of one file.
import { writeFileSync } from 'node:fs';
export default async (t) => {
  const text = (s) => t.js(`document.querySelector(${JSON.stringify(s)})?.textContent ?? ''`);
  const sec = (name) => `[...document.querySelectorAll('.files > section')].find(s => s.querySelector('.name').title === '${name}')`;
  const at = async (code) => { const p = await t.js(`(() => { const e = ${code}; e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect(); return [r.x + Math.min(90, r.width / 2), r.y + r.height / 2] })()`); for (const e of ['mouseMoved', 'mousePressed', 'mouseReleased']) await t.mouse(e, p); await t.sleep(150); };
  const picked = () => t.js('getSelection().toString()');
  await t.size(1360, 860);
  writeFileSync(`${t.project}/clock.js`, Array.from({ length: 200 }, (_, i) => `${i > 100 ? '    ' : ''}const line${i + 1} = ${i + 1};\n`).join(''));
  writeFileSync(`${t.project}/STATUS.md`, `# Status\n\n${Array.from({ length: 5000 }, (_, i) => 'word' + (i + 1)).join(' ')}\n`);
  await t.type('[changes] Tell the clock where it is'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('I looked at it.')", 30000); await t.until("document.querySelector('.go[aria-label=Send]')");
  await t.until("document.querySelectorAll('.files > section .diff').length === 3"); await t.sleep(900); await t.shot('c1-changes');

  // Wrapping.
  const wide = await t.js("[...document.querySelectorAll('.files .diff')].map(d => d.scrollWidth - d.clientWidth)"); t.check('nothing has to be scrolled sideways: ' + wide, wide.every((n) => n <= 0));
  const rows = await t.js(`(() => { const l = [...${sec('clock.js')}.querySelectorAll('.l.add .t')].find(x => x.textContent.includes('line150')); const r = document.createRange(); r.selectNodeContents(l); const ch = l.getBoundingClientRect(); const all = [...r.getClientRects()].filter(x => x.width > 1); const tops = [...new Set(all.map(x => Math.round(x.top)))]; return { rows: tops.length, first: Math.min(...all.filter(x => Math.round(x.top) === tops[0]).map(x => x.left)) - ch.left, next: Math.min(...all.filter(x => Math.round(x.top) > tops[0] + 6).map(x => x.left)) - ch.left }; })()`);
  t.check('a wrapped line goes on below its text: ' + JSON.stringify(rows), rows.rows > 1 && Math.abs(rows.first) < 2 && rows.next > 30);

  // The long line.
  const long = await t.js(`${sec('STATUS.md')}.querySelector('.diff').textContent`);
  t.check(`the long line shows its change only (${long.length} letters)`, long.length < 1500 && long.includes('WORD-FIFTEEN-HUNDRED') && long.includes('word1499') && /[\d,]+ more characters/.test(long));
  await t.js(`${sec('STATUS.md')}.querySelector('.l.add .skip').click()`); await t.sleep(200);
  t.check('a click shows the rest', (await t.js(`${sec('STATUS.md')}.querySelector('.l.add').textContent`)).includes('word4999 word5000'));

  // Between the changes.
  const gaps = () => t.js(`[...${sec('clock.js')}.querySelectorAll('.between')].map(b => b.textContent.trim())`);
  t.check('the gaps say how much is left out: ' + (await gaps()).join(' | '), (await gaps()).join('|') === '46 unchanged lines|93 unchanged lines|Show what follows');
  await t.js(`${sec('clock.js')}.querySelectorAll('.between')[1].click()`); await t.until(`${sec('clock.js')}.textContent.includes('line73 = 73')`); await t.shot('c2-between');
  t.check('a click shows some from both ends: ' + (await gaps()).join(' | '), (await gaps())[1] === '53 unchanged lines' && !(await t.js(`${sec('clock.js')}.textContent`)).includes('line74 = 74') && (await gaps())[2] === '47 unchanged lines');
  await t.js(`${sec('clock.js')}.querySelectorAll('.between')[1].click()`); await t.sleep(150); await t.js(`${sec('clock.js')}.querySelectorAll('.between')[1].click()`); await t.sleep(150); await t.js(`${sec('clock.js')}.querySelector('.between').click()`); await t.sleep(200);
  const lines = await t.js(`[...${sec('clock.js')}.querySelectorAll('.l:not(.del)')].map(l => [l.querySelector('.n').textContent, l.querySelector('.t').textContent.match(/line(\\d+)/)?.[1]])`);
  t.check(`all ${lines.length} lines are there, in order and with their numbers`, lines.length === 200 && lines.every(([n, x], i) => +n === i + 1 && +x === i + 1)); t.check('and no gap is left', (await gaps()).length === 0);

  // Ctrl+A.
  await at(`${sec('clock.js')}.querySelector('.l .t')`); await t.key('a', 2); await t.sleep(250); await t.shot('c3-all');
  let s = await picked(); t.check(`only this file is selected (${s.length} letters)`, s.includes('line1 = 1') && s.includes('line200 = 200') && !s.includes('word1499') && !s.includes('harbour now') && !s.includes('echo hello') && !/\d+ unchanged/.test(s));
  await at("document.querySelector('.chat .md p')"); await t.key('a', 2); await t.sleep(200); s = await picked();
  t.check('in the chat only the answer', s.includes('knows the harbour now') && s.includes('Look at it.') && !s.includes('I looked at it') && !s.includes('line50'));
  await at("document.querySelector('.chat .md pre')"); await t.key('a', 2); await t.sleep(200); t.check('in a code block only the code', (await picked()).trim() === 'const high = "14:20";');
  await t.js("document.querySelector('#prompt').focus()"); await t.type('my words'); await t.js("getSelection().removeAllRanges(); document.querySelector('#prompt').focus()");
  t.check('the message box keeps its own', await t.js("(() => { const e = new KeyboardEvent('keydown', { key: 'a', ctrlKey: true, bubbles: true, cancelable: true }); document.querySelector('#prompt').dispatchEvent(e); return !e.defaultPrevented })()"));

  // Opening. The tests only ask how it would be opened.
  await t.js(`${sec('run.bat')}.querySelector('[aria-label="Open the file"]').click()`); await t.until("document.querySelector('.toast')?.textContent.includes('Opened as text')"); t.check('a script is only shown as text', true);
  t.check('nothing outside the project is opened', await t.js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => window.__TAURI_INTERNALS__.invoke('open_file', { id: s[0].id, path: 'C:\\\\Windows\\\\win.ini' })).then(() => false, () => true)"));
  for (const theme of ['paper', 'glass']) { await t.js(`document.documentElement.dataset.theme = '${theme}'`); await t.shot('c4-' + theme); }
  await t.size(820, 760); await t.shot('c5-narrow');
};
