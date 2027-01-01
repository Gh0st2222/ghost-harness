// Finding, archiving, branching off and saving sessions, reading documents, and small things around them.
import { copyFileSync, readFileSync } from 'node:fs';
export default async (t) => {
  const has = (s, ms) => t.until(`document.querySelector('.chat').textContent.includes(${JSON.stringify(s)})`, ms);
  const ask = (name, args) => t.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)})`);
  const idle = () => t.until("document.querySelector('.go[aria-label=Send]')");
  const list = () => t.js("document.querySelector('nav .list').textContent");
  for (const f of ['tide', 'scan']) copyFileSync(`tests/fixtures/${f}.pdf`, `${t.project}/${f}.pdf`);
  await t.size(1360, 860);
  const project = t.project.replaceAll('/', '\\');
  for (let i = 0; i < 6; i++) await ask('create_session', { project, mode: 'auto', copy: null });
  await t.type('[papers] When is high water?'); await t.key('Enter'); await has('The quayside word is bollard.'); await idle(); await t.shot('l1-papers');
  if (await t.js("!!document.querySelector('.steps > button')")) await t.js("document.querySelector('.steps > button').click()"); await t.sleep(200);
  await t.click('Read', '.step .line'); await t.sleep(200);

  await t.js("document.querySelector('nav label input').focus()"); await t.type('bollard');
  await t.until("document.querySelector('nav .hit')", 4000); await t.shot('l2-found');
  t.check('text inside a session is found', (await list()).includes('The quayside word is bollard'));
  await t.js("(() => { const i = document.querySelector('nav label input'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); })()"); await t.sleep(150);

  await t.click('new session', 'footer button'); await t.until("document.querySelector('.name > span').textContent.endsWith('(2)')", 5000); await t.sleep(300); await t.shot('l3-branch');
  t.check('the new session has the conversation', (await t.js("document.querySelector('.chat').textContent")).includes('bollard') && (await t.js("document.querySelectorAll('nav .s').length")) === 8);
  const id = (await ask('sessions', {})).find((s) => s.title.endsWith('(2)')).id;
  await ask('export_session', { id, path: `${t.dir}/out.md` });
  t.check('it can be saved as text', /^# .*\n\n## You\n\n\[papers\][^]*- `read` tide\.pdf[^]*bollard/.test(readFileSync(`${t.dir}/out.md`, 'utf8')));

  await t.js("document.querySelector('nav .s.on .more button').click()"); await t.sleep(150); await t.shot('l4-menu'); await t.click('Archive', '[role=menuitem]'); await t.sleep(400);
  t.check('an archived session leaves the list', !(await list()).includes('(2)') && (await list()).includes('Archived (1)') && (await t.js("!!document.querySelector('.home')")));
  await t.click('Archived (1)'); await t.sleep(150); await t.shot('l5-archived'); t.check('and can be shown', (await list()).includes('(2)'));

  const size = () => t.js("getComputedStyle(document.body).fontSize");
  await t.key('=', 2, 187); await t.sleep(200); t.check('Ctrl+plus makes text larger', (await size()) === '14px');
  await t.key('0', 2, 48); await t.sleep(200); t.check('Ctrl+0 makes it normal', (await size()) === '13px');
  const menu = (sel) => t.js(`(() => { const e = new MouseEvent('contextmenu', { bubbles: true, cancelable: true }); document.querySelector('${sel}').dispatchEvent(e); return e.defaultPrevented; })()`);
  t.check('the browser menu shows only where it helps', (await menu('nav')) && !(await menu('#prompt')));
  await t.js("document.querySelector('#prompt').focus()"); await t.type('/'); await t.sleep(300); await t.shot('l6-slash');
  t.check('/init and /review are offered', await t.js("['/init', '/review'].every(n => [...document.querySelectorAll('.pop .nm')].some(e => e.textContent === n))"));
  await t.key('Escape'); await t.click('Settings', '.foot'); await t.until("document.querySelector('.spent')", 5000); await t.shot('l7-spent');
  const refused = await t.js(`window.__TAURI_INTERNALS__.invoke('show_picture', ${JSON.stringify({ id, path: '\\\\example.invalid\\share\\a.png' })}).then(() => '', String)`);
  t.check('no pictures from other computers', refused.includes('other computers'));
};
