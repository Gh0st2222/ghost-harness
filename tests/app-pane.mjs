// The side pane with a lot in it: many files, coloured changes, page sizes, the console, local pages and several terminals.
import { createServer } from 'node:http';
export default async (t) => {
  const text = (s) => t.js(`document.querySelector(${JSON.stringify(s)})?.textContent ?? ''`);
  const rows = "(document.querySelector('.xterm-rows')?.textContent ?? '')";
  const done = async () => { await t.until("document.querySelector('.go[aria-label=Send]')", 30000); await t.sleep(700); };
  const server = createServer((q, r) => { r.setHeader('content-type', 'text/html'); r.end('<title>Tide page</title><body style="font:20px sans-serif"><h1>Tides</h1><p id=w></p><script>console.error("the tide is late");const f=()=>w.textContent=innerWidth+" wide, "+(matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light");f();onresize=f;matchMedia("(prefers-color-scheme: dark)").onchange=f</script>'); });
  let port = 0;
  for (const p of [8787, 8501, 7860, 6006, 1313]) if (await new Promise((ok) => server.once('error', () => ok(false)).listen(p, '127.0.0.1', () => ok(true)))) { port = p; break; }
  try {
    await t.size(1360, 860);
    await t.type('[pane] Write many files'); await t.key('Enter'); await t.until("document.querySelector('footer .files')", 30000); await done();
    if (!(await t.js("!!document.querySelector('.stage')"))) await t.click('files changed', 'footer button');
    await t.until("document.querySelectorAll('.stage .dir').length === 3"); await t.shot('s1-many');
    t.check('the tab counts them: ' + (await text('[role=tab]')), (await text('[role=tab]')) === 'Changes 11'.replace(' ', ''));
    t.check('the sum is shown', (await text('.sum')).includes('11 files'));
    await t.js("document.querySelector('.sum .field').focus()"); await t.type('tide'); await t.sleep(200); t.check('files are found', (await t.js("document.querySelectorAll('.stage section').length")) === 1);
    await t.click('tide.ts', '.stage .name'); await t.until("document.querySelector('.stage .diff')"); await t.shot('s2-colours');
    t.check('code has colours, over several lines too', await t.js("[...document.querySelectorAll('.diff .l')].find(l => l.textContent.includes('second line of it'))?.querySelector('.hljs-comment') !== null"));
    t.check('nothing in the code became a page', await t.js("!document.querySelector('.diff .t img') && document.querySelector('.diff').textContent.includes('<img src=x>')"));
    const fits = () => t.js("(() => { const d = document.querySelector('.diff'); return d.scrollWidth <= d.clientWidth })()");
    t.check('long lines are wrapped', await fits()); await t.click('Wrap long lines', '[aria-label="Wrap long lines"]'); await t.sleep(200); t.check('unless the user wants them whole', !(await fits())); await t.shot('s3-whole');
    await t.click('Wrap long lines', '[aria-label="Wrap long lines"]'); await t.sleep(200);
    await t.js("document.querySelector('.sum .field').focus()"); await t.key('Escape'); await t.sleep(150); await t.click('Close all'); await t.click('Open all'); await t.sleep(300); t.check('all are open', (await t.js("document.querySelectorAll('.stage .diff').length")) === 11); await t.shot('s4-all');
    await t.click('Close all'); await t.click('src/', '.dir'); await t.sleep(150); t.check('a folder closes', (await t.js("document.querySelectorAll('.stage section').length")) < 11);
    await t.js("document.documentElement.dataset.theme = 'paper'"); await t.shot('s5-paper'); await t.js("document.documentElement.dataset.theme = 'graphite'");

    await t.click('Browser', '[role=tab]'); await t.until("document.querySelector('.near')?.textContent.includes('Tide page')"); await t.shot('b1-near');
    await t.click('Tide page', '.near .row'); await t.until("document.querySelector('.page img')", 25000); await t.sleep(900); await t.shot('b2-page');
    const menu = async (name) => { await t.click('Page size and more', '[aria-label="Page size and more"]'); await t.sleep(150); if (name === 'Phone') await t.shot('b3-menu'); await t.click(name, '.menu button'); await t.sleep(900); };
    await menu('Phone'); await t.until("document.querySelector('.page img')?.naturalWidth < 600"); await t.shot('b4-phone');
    // The first choice depends on whether Windows is dark, so only the switch itself is checked.
    const offered = async () => { await t.click('Page size and more'); const n = await t.js("[...document.querySelectorAll('button')].map(b => b.textContent.trim()).find(x => /^(Dark|Light) colours/.test(x)) ?? ''"); await t.key('Escape'); await t.sleep(200); return n; };
    const before = await offered(); await menu('colours'); await t.sleep(600); const after = await offered();
    t.check('the colours of the page switch', before && after && before !== after, `${before} -> ${after}`); await menu('Show the console'); await t.until("document.querySelector('.talk pre').textContent.includes('the tide is late')"); await t.shot('b5-console');
    await menu('Put a picture into the message'); t.check('the picture is in the message', await t.js("!!document.querySelector('.pics img')"));
    await t.click('Give it to Ghost', '.talk button'); t.check('and the console', (await t.js("document.querySelector('#prompt').value")).includes('the tide is late'));

    await t.click('Terminal', '[role=tab]'); await t.until(`${rows}.includes('PS ')`, 20000); await t.type('$who = "first"; echo "I am $who"'); await t.key('Enter'); await t.until(`${rows}.includes('I am first')`);
    await t.click('Another terminal', '[aria-label="Another terminal"]'); await t.until(`${rows}.includes('PS ') && !${rows}.includes('I am first')`, 20000); await t.type('echo "I am ($who)"'); await t.key('Enter'); await t.until(`${rows}.includes('I am ()')`); await t.shot('t1-two');
    await t.click('PowerShell 1', '.one button'); await t.until(`${rows}.includes('I am first')`); t.check('the first is as it was', !(await t.js(rows)).includes('I am ()'));
    await t.click('Give the output to Ghost', '[aria-label="Give the output to Ghost"]'); t.check('its output goes into the message', (await t.js("document.querySelector('#prompt').value")).includes('I am first'));
    await t.click('Start the terminal again', '[aria-label="Start the terminal again"]'); await t.until(`${rows}.includes('PS ') && !${rows}.includes('I am first')`, 20000); await t.click('PowerShell 1', '.one button'); await t.js("document.querySelector('.xterm-helper-textarea').focus()"); await t.type('echo "now ($who)"'); await t.key('Enter'); await t.until(`${rows}.includes('now ()')`); t.check('it is a new shell', true);
    await t.js("document.querySelectorAll('.one .x')[1].click()"); await t.sleep(300); t.check('one is left', (await t.js("document.querySelectorAll('.one').length")) === 1); await t.shot('t2-one');
    await t.click('Window', '[role=tab]'); await t.sleep(200); await t.shot('w1-empty');
  } finally { server.closeAllConnections?.(); server.close(); }
};
