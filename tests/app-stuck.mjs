// Only the user can help while they sleep: Ghost says what it needs, rests, and looks again. Set GHOST_GRACE=2 and GHOST_NAP=4.
export default async (t) => {
  if (!process.env.GHOST_NAP) return t.check('GHOST_NAP says how many seconds it rests', false);
  const all = () => t.js("document.querySelector('.chat').textContent");
  const night = () => t.js("document.querySelector('.night')?.textContent ?? ''");
  await t.size(1360, 860);
  await t.until("document.querySelector('.bar .model')"); await t.sleep(700);
  await t.click('I’m sleeping', '.bar button'); await t.sleep(150); await t.click('No spending limit', '.menu button'); await t.sleep(200);
  await t.type('[stuck] Paint the clock'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('I need the colour of the clock from you.')");
  await t.until("document.querySelector('.night')?.textContent.includes('Ghost needs you')");
  t.check('the line says what it needs: ' + (await night()), (await night()).includes('Tell me the colour of the clock')); await t.shot('k1-needs');
  t.check('and that it rests', (await t.js("document.querySelector('.head .quiet.doing').textContent")).includes('Resting until') && !(await all()).includes('Starting'));
  await t.until("document.querySelector('.chat').textContent.includes('Still no colour.')");
  await t.until("document.querySelector('.chat').textContent.includes('I found the paint: it is green.')");
  await t.until("document.querySelector('.go[aria-label=Send]')"); await t.sleep(300); await t.shot('k2-found');
  t.check('it ends when the work is done', !(await night()) && !(await all()).includes('went on without'));
};
