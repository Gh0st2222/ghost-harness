// Background commands: Ghost is woken when one ends, and the user can watch, stop and move them.
export default async (t) => {
  const has = (s, ms) => t.until(`document.querySelector('.chat').textContent.includes(${JSON.stringify(s)})`, ms);
  const tab = () => t.js("document.querySelector('div.jobs')?.textContent ?? ''");
  const idle = () => t.until("document.querySelector('.go[aria-label=Send]')");
  await t.size(1360, 860);
  await t.type('[jobs] Build a clock'); await t.key('Enter');
  await has('It is building.'); await idle();
  await t.click('running in the background', '.bar button'); await t.until("document.querySelector('div.jobs .at')", 6000);
  t.check('the tab shows name, state and address', /Build the clock\s*running/.test(await tab()) && (await tab()).includes('http://localhost:5173/') && (await tab()).includes('Open here'));
  await t.shot('j1-running');
  await has('The build is done.', 12000); await idle(); await t.sleep(300); await t.shot('j2-woken');
  t.check('Ghost was woken and the chat says why', (await t.js("document.querySelector('.chat').textContent")).includes('“Build the clock” finished'));
  t.check('the end is shown', /Build the clock\s*finished/.test(await tab()) && (await tab()).includes('all built') && !(await tab()).includes('Open here'));

  await t.js("document.querySelector('#prompt').focus()");
  await t.type('Watch the tide'); await t.key('Enter');
  await t.until("document.querySelector('.step.running')"); await t.sleep(1500);
  t.check('quick commands show no button', await t.js("getComputedStyle(document.querySelector('.aside')).visibility === 'hidden'"));
  await t.until("getComputedStyle(document.querySelector('.aside')).visibility === 'visible'", 6000); await t.sleep(300); await t.shot('j3-move');
  await t.click('Move to background'); await has('I went on.'); await idle();
  t.check('the tab turns to the new command', (await t.js("document.querySelector('div.jobs .row.on').textContent")).includes('Watch the tide'));

  await t.click('Close', '.ctl button'); await t.until("document.querySelector('[role=alertdialog]')"); await t.shot('j4-closing');
  const card = await t.js("document.querySelector('[role=alertdialog]').textContent");
  t.check('the title fits', card.startsWith('A command is still running'));
  t.check('closing names what would end: ' + card.slice(0, 90), card.includes('A background command is running. Closing the app ends it.'));
  await t.click('Cancel');
  await t.click('Stop', 'div.jobs button'); await t.until("/Watch the tide\\s*stopped/.test(document.querySelector('div.jobs').textContent)", 5000);
  await t.sleep(1200); t.check('stopping it does not wake Ghost', await t.js("!!document.querySelector('.go[aria-label=Send]')"));

  await t.js("document.querySelector('#prompt').focus()");
  await t.type('What now?'); await t.key('Enter'); await has('I saw both.', 25000); await idle(); await t.sleep(300); await t.shot('j5-failed');
  t.check('a failure is marked', /Find the harbour\s*exit code 3/.test(await tab()));
  await t.click('Clear finished'); await t.until("document.querySelector('div.jobs p')", 4000); await t.shot('j6-empty');
};
