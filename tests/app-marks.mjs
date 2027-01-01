// Words marked inside changed lines, and files ticked off in the Changes tab.
import { writeFileSync } from 'node:fs';
export default async (t) => {
  const done = async () => { await t.until("document.querySelector('.go[aria-label=Send]')", 30000); await t.sleep(900); };
  const sum = () => t.js("document.querySelector('.stage .sum, .git ~ .sum, div.sum').textContent");
  const box = (f) => `document.querySelector('[role=checkbox][aria-label="${f}, viewed"]')`;
  const tick = (f) => t.click(`${f}, viewed`, '[role=checkbox]');
  writeFileSync(`${t.project}/clock.js`, 'const harbour = "north";\nconst high = tideAt("14:20", harbour);\nfunction show() {\n  draw(high);\n}\n');
  await t.size(1360, 860);
  await t.type('[marks] Use the time zone'); await t.key('Enter'); await t.until("document.querySelector('footer .files')", 30000); await done();
  if (!(await t.js("!!document.querySelector('.stage')"))) await t.click('files changed', 'footer button');
  await t.until("document.querySelectorAll('.stage section').length === 2"); await t.sleep(900);
  if (!(await t.js("!!document.querySelector('.diff mark')"))) await t.click('clock.js', '.stage .name');
  await t.until("document.querySelector('.diff mark')");
  const marks = await t.js("[...document.querySelectorAll('.diff mark')].map(m => m.textContent)");
  t.check('exactly the changed words are marked: ' + JSON.stringify(marks), JSON.stringify(marks) === JSON.stringify(['14:20', '15:05', ', zone', 'draw', 'drawDial']));
  t.check('the code is unharmed', await t.js("document.querySelector('.diff').textContent.includes('// The <b>dial</b> first.') && !document.querySelector('.diff b')"));
  await t.shot('m1-words'); await t.js("document.documentElement.dataset.theme = 'paper'"); await t.shot('m2-paper'); await t.js("document.documentElement.dataset.theme = 'graphite'");
  await tick('clock.js'); await t.sleep(300);
  t.check('a viewed file is ticked, closed and counted: ' + (await sum()), (await t.js(`${box('clock.js')}.ariaChecked`)) === 'true' && !(await t.js("!!document.querySelector('.diff mark')")) && /1 of 2 viewed/.test(await sum()));
  await tick('tide.txt'); await t.sleep(200); t.check('both', /2 of 2 viewed/.test(await sum())); await t.shot('m3-viewed');
  await tick('tide.txt'); await t.sleep(200); t.check('a tick can be taken back', /1 of 2 viewed/.test(await sum())); await tick('tide.txt');
  await t.js("document.querySelector('#prompt').focus()"); await t.type('Once more'); await t.key('Enter'); await t.until("document.querySelector('.chat').textContent.includes('It is a face now')", 30000); await done(); await t.sleep(900);
  t.check('a file that changed again has to be looked at again', (await t.js(`${box('clock.js')}.ariaChecked`)) === 'false' && (await t.js(`${box('tide.txt')}.ariaChecked`)) === 'true' && (await t.js("document.querySelector('.stage').textContent")).includes('changed since you viewed it'));
  await t.shot('m4-stale'); await t.size(760, 700); await t.shot('m5-narrow'); await t.size(1360, 860);
  t.check('it is remembered', (await t.js("Object.keys(Object.values(JSON.parse(localStorage.viewed))[0]).length")) === 2);
};
