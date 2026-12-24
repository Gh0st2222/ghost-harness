// The connection fails while the user sleeps: Ghost waits and goes on. What needs an OK is left and named. Takes 40 seconds. Set GHOST_GRACE=2.
export default async (t) => {
  if (!process.env.GHOST_GRACE) return t.check('GHOST_GRACE says how many seconds a question waits', false);
  await t.size(1360, 860);
  await t.until("document.querySelector('.bar .model')"); await t.sleep(700);
  const start = async (text) => { await t.click('I’m sleeping', '.bar button'); await t.sleep(150); await t.click('No spending limit', '.menu button'); await t.sleep(200); await t.type(text); await t.key('Enter'); await t.until("document.querySelector('.night')?.textContent.includes('waits until')"); };
  await start('[outage] Publish it');
  t.check('it says until when it waits: ' + (await t.js("document.querySelector('.night').textContent")), true); await t.shot('o1-waits');
  await t.click('New session'); await t.sleep(400); await start('[outage] Another one');
  await t.click('I’m back', '.night button'); await t.until("document.querySelector('.go[aria-label=Send]')", 3000); await t.sleep(300);
  t.check('back while it waits, it stops', !(await t.js("!!document.querySelector('.night')")) && !(await t.js("document.querySelector('.chat').textContent.includes('went on by itself')")));
  await t.click('Publish it', 'nav button');
  await t.until("document.querySelector('.chat').textContent.includes('Everything but the push is done.')", 45000); await t.until("document.querySelector('.go[aria-label=Send]')"); await t.sleep(300); await t.shot('o2-report');
  t.check('the push was left', (await t.js("document.querySelector('.chat').textContent")).includes('needed you'));
  t.check('it is over', !(await t.js("!!document.querySelector('.night')")));
};
