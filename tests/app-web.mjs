// The agent searches the web without a key: pages are read, passages come back, and a source that wants a break gets it.
export default async (t) => {
  await t.size(1360, 860);
  await t.type('[web] How do the gears work?'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('The gears need a ratio of 12 hours and 25 minutes.')"); await t.until("document.querySelector('.go[aria-label=Send]')"); await t.shot('w1-done');
  if (!(await t.js("document.body.textContent.includes('Searched the web for')"))) { await t.js("[...document.querySelectorAll('.chat button[aria-expanded=false]')].forEach(b => b.click())"); await t.sleep(200); }
  const step = (n) => `[...document.querySelectorAll('.step')].filter(s => s.textContent.includes('Searched the web'))[${n}]`;
  t.check('three searches', (await t.js("[...document.querySelectorAll('.step')].filter(s => s.textContent.includes('Searched the web')).length")) === 3);
  t.check('it says how much was read', (await t.js(`${step(0)}.textContent`)).includes('2 pages read'));
  if (!(await t.js(`!!${step(0)}.querySelector('.found')`))) { await t.js(`${step(0)}.querySelector('.line').click()`); await t.sleep(200); }
  const list = await t.js(`${step(0)}.querySelector('.found')?.textContent ?? ''`);
  t.check('the results are listed: ' + list, list.includes('Gears of a tide clock') && list.includes('2026-03-01') && list.includes('not opened')); await t.shot('w2-results');
  await t.click('Settings'); await t.sleep(300);
  await t.click('How Ghost works', '[role=dialog] button, .settings button, nav button, button'); await t.sleep(300);
  await t.js("[...document.querySelectorAll('*')].find(e => e.children.length === 0 && e.textContent === 'Paid search as a reserve')?.scrollIntoView({ block: 'center' })"); await t.shot('w3-settings');
  t.check('the settings explain it', await t.js("document.body.textContent.includes('Free. Ghost asks several sources')"));
};
