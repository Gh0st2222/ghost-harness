// Questions, approvals, folded steps, waiting messages, rewind, and work in another window.
export default async (t) => {
  await t.size(1360, 860);
  await t.click('Auto'); await t.shot('a1-menu'); await t.click('Ask', '[role=menuitem]');
  await t.type('[question] Make it pretty'); await t.key('Enter');
  await t.until("document.querySelector('.card .opt')"); await t.shot('a2-question');
  await t.click('Harbour');
  await t.until("document.querySelector('.card .diff')"); await t.shot('a3-edit'); await t.click('Allow once');
  await t.until("document.querySelector('.card pre')"); await t.shot('a4-command'); await t.click('Allow once');
  await t.until("document.querySelector('footer .files')");
  t.check('the answer is shown', (await t.js("document.querySelector('.chat').textContent")).includes('ship instrument'));
  await t.js("document.querySelector('.user .icon').click()"); await t.sleep(150); await t.shot('a5-rewind'); await t.until("[...document.querySelectorAll('.back button')].some(e => e.textContent.startsWith('Restore'))"); await t.shot('a5b-rewind'); await t.click('Restore 2 files too');
  await t.until("document.querySelector('#prompt').value.includes('[question]')");
  t.check('the file is back', (await (await import('node:fs')).promises.readFile(t.project + '/notes.txt', 'utf8')).startsWith('hello from notes'));
  await t.key('n', 2); await t.type('[many] Check everything'); await t.key('Enter');
  await t.until("[...document.querySelectorAll('.tail')].some(e => e.textContent.includes('line 5'))"); 
  await t.type('Also look at the colours'); await t.key('Enter'); await t.shot('a6-running');
  await t.until("[...document.querySelectorAll('footer')].length && !document.querySelector('.go[aria-label=Stop]')", 30000); await t.shot('a7-folded');
  await t.key('k', 2); await t.type('th'); await t.shot('a8-palette'); await t.key('Escape');
};
