export default async (t) => {
  await t.size(1360, 860);
  await t.shot('01-home');
  t.check('dark by default', (await t.js('document.documentElement.dataset.theme')) === 'graphite');
  await t.type('[build] Tide clock please, one file'); await t.key('Enter');
  await t.until("document.querySelector('.step')"); await t.shot('02-working');
  await t.until("document.querySelector('.page img')", 25000); await t.shot('03-browser');
  await t.until("document.querySelector('footer .files')", 25000); await t.shot('04-done');
  t.check('table and code are drawn', await t.js("!!document.querySelector('.md table') && !!document.querySelector('.md .code')"));
  await t.click('1 file changed'); await t.until("document.querySelector('.stage .diff')"); await t.shot('05-changes');
  const rows = "(document.querySelector('.xterm-rows')?.textContent ?? '')";
  await t.click('Terminal', '[role=tab]'); await t.until(`${rows}.includes('PS ')`, 15000);
  await t.type('echo "ghost $(1+1)"'); await t.key('Enter'); await t.until(`${rows}.includes('ghost 2')`, 8000); await t.shot('06-terminal');
  // Closing and reopening the tab must bring the same shell back, with nothing typed into it.
  await t.click('Changes', '[role=tab]'); await t.click('Terminal', '[role=tab]'); await t.sleep(700);
  const again = await t.js(rows); await t.shot('07-reopened');
  t.check('the terminal comes back as it was', again.includes('ghost 2') && !/\[\d+;\d+R|\[\?1;2c/.test(again));
};
