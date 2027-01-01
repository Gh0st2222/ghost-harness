// A chat of days: only the newest part is loaded, the rest comes when it's looked at, and nothing is forgotten.
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const idle = "document.querySelector('.go[aria-label=Send]')";
  const call = (name, args = {}) => t.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)})`);
  await t.size(1360, 860);
  await t.type('[long ago] Start a clock'); await t.key('Enter');
  await t.until("document.querySelector('.chat')?.textContent.includes('I still know all of it.')"); await t.until(idle); await t.sleep(500);

  // The same chat again, but with 12,000 steps in 400 turns.
  const dir = `${t.dir}/home/sessions`, id = readdirSync(dir).find((d) => d.startsWith('ses_')), long = 'ses_long0long0long0';
  const meta = { ...JSON.parse(readFileSync(`${dir}/${id}/meta.json`, 'utf8')), id: long, title: 'A very long clock' };
  const first = readFileSync(`${dir}/${id}/log.jsonl`, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
  const png = 'iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAIAAAACUFjqAAAAEklEQVR4nGPQDb+DBzGMTGkAGbSWl0eNX4cAAAAASUVORK5CYII=';
  mkdirSync(`${dir}/${long}/images`, { recursive: true }); writeFileSync(`${dir}/${long}/images/img_old.png`, Buffer.from(png, 'base64'));
  const old = first.find((e) => e.type === 'user'), start = Date.now() - 86400000, out = [];
  let ts = start;
  for (let n = 0; n < 400; n++) {
    out.push({ ...old, id: `u${n}`, ts: (ts += 1000), text: `Wish number ${n}` });
    for (let s = 0; s < 15; s++) {
      out.push({ type: 'assistant', id: `a${n}_${s}`, ts: (ts += 1000), reasoning: 'I look.', text: '', calls: [{ id: `c${n}_${s}`, name: 'read', args: '{"path":"notes.txt"}' }] });
      out.push({ type: 'tool', id: `t${n}_${s}`, ts: (ts += 100), call_id: `c${n}_${s}`, name: 'read', ok: true, output: 'hello '.repeat(300), images: n === 3 && !s ? ['images/img_old.png'] : [], ms: 100 });
    }
    out.push({ type: 'assistant', id: `a${n}`, ts: (ts += 1000), reasoning: '', text: `Answer number ${n}`, calls: [] });
    out.push({ type: 'turn', id: `e${n}`, ts, ms: 20000, files: n === 5 ? [{ path: 'dial.txt', added: 1, removed: 0, kind: 'added' }] : [] });
  }
  writeFileSync(`${dir}/${long}/log.jsonl`, out.map((e) => JSON.stringify(e)).join('\n') + '\n'); writeFileSync(`${dir}/${long}/meta.json`, JSON.stringify(meta));
  await t.js('location.reload()'); await t.sleep(600); await t.until("document.querySelector('nav')?.textContent.includes('A very long clock')");
  const shown = () => t.js("[...document.querySelectorAll('.chat article')].length"), has = (s) => t.js(`document.querySelector('.chat').textContent.includes(${JSON.stringify(s)})`);
  const began = Date.now(); await t.click('A very long clock', 'nav button'); await t.until("document.querySelector('.chat')?.textContent.includes('Answer number 399')"); const took = Date.now() - began;
  await t.sleep(400); const n = await shown();
  t.check(`only the newest part is there: ${n} turns after ${took} ms`, n < 60 && !(await has('Wish number 200 ')) && took < 1500); await t.shot('l1-open');
  const at = await t.js("(() => { const b = document.querySelector('.chat .scroll') ?? [...document.querySelectorAll('.chat, .chat *')].find(e => e.scrollHeight > e.clientHeight + 50 && /auto|scroll/.test(getComputedStyle(e).overflowY)); window.box = b; return b.scrollHeight - b.scrollTop - b.clientHeight; })()");
  t.check('it opens at the end: ' + at, at < 5);

  // Scrolling up brings more, and what is on the screen stays where it is.
  await t.js("box.scrollTop = 300"); const mark = () => t.js("(() => { const a = [...document.querySelectorAll('.chat article')].find(a => a.textContent.includes(window.what)); return a ? Math.round(a.getBoundingClientRect().top) : null; })()");
  await t.js("window.what = [...document.querySelectorAll('.chat article')].find(a => a.getBoundingClientRect().top > 60).textContent.match(/Answer number \\d+/)[0]"); const before = await mark();
  await t.until(`document.querySelectorAll('.chat article').length > ${n}`); await t.sleep(300); const after = await mark();
  t.check(`more came, and the place stayed: ${before} and ${after}`, Math.abs(before - after) <= 2); await t.shot('l2-older');
  for (let i = 0; i < 90 && !(await has('Wish number 0')); i++) { await t.js('box.scrollTop = 0'); await t.sleep(120); }
  const ids = await t.js("[...document.querySelectorAll('.chat article')].map(a => +a.textContent.match(/Answer number (\\d+)/)?.[1])");
  t.check('up to the first message, each once and in order: ' + ids.length, ids.length === 400 && ids.every((x, i) => x === i) && !(await t.js("!!document.querySelector('.before')")));

  // Opened anew, the side pane and the keys still know the old part.
  await t.js('location.reload()'); await t.sleep(600); await t.until("document.querySelector('nav')?.textContent.includes('A very long clock')"); await t.click('A very long clock', 'nav button'); await t.until("document.querySelector('.chat')?.textContent.includes('Answer number 399')"); await t.sleep(400);
  const s = await call('open_session', { id: long });
  t.check(`the rest is summed up: ${s.entries.length} of ${s.early.count + s.entries.length}`, s.early.count + s.entries.length === out.length && s.early.files[0] === 'dial.txt' && s.early.turn === 'e5' && s.early.pictures.length === 1 && s.early.pictures[0].call.name === 'read');
  await t.js("document.querySelector('#prompt').focus()"); for (let i = 0; i < 60; i++) await t.key('ArrowUp');
  t.check('arrow up reaches messages that are not loaded: ' + (await t.js("document.querySelector('#prompt').value")), (await t.js("document.querySelector('#prompt').value")) === 'Wish number 340');
  await t.js("document.querySelector('#prompt').value = ''; document.querySelector('#prompt').dispatchEvent(new Event('input', { bubbles: true }))");
  await t.type('One more'); await t.key('Enter'); await t.until("document.querySelector('.chat').textContent.includes('One more')"); await t.until(idle); await t.sleep(300);
  t.check('it can be continued', await has('Answer number 399')); await t.shot('l3-continued');

  // Going back to the first message that is loaded brings the part before it.
  await t.js('location.reload()'); await t.sleep(600); await t.until("document.querySelector('nav')?.textContent.includes('A very long clock')"); await t.click('A very long clock', 'nav button'); await t.until("document.querySelector('.chat')?.textContent.includes('One more')"); await t.sleep(300);
  await t.js("(() => { const a = document.querySelector('.chat article'); window.first = a.textContent.match(/number (\\d+)/)[1]; a.querySelector('[aria-label=\"Go back to here and edit\"]').click(); })()"); await t.until("document.querySelector('.back')"); await t.shot('l4-back');
  const n1 = await t.js('+window.first'); await t.js("[...document.querySelectorAll('.back button')].find(b => b.textContent === 'Conversation only').click()"); await t.until(`!document.querySelector('.chat').textContent.includes('Answer number ${n1}') && document.querySelector('.chat').textContent.includes('Answer number ${n1 - 1}')`); await t.sleep(300);
  t.check(`back before message ${n1}`, !(await has(`Answer number ${n1}`)) && (await shown()) > 5);
};
