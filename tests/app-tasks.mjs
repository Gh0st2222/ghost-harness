// The task list is one line until it's opened, changes while the work goes on, and follows what the user adds.
export default async (t) => {
  const list = () => t.js("[...document.querySelectorAll('.bar.open li')].map(l => l.classList[0] + ':' + l.textContent.trim()).join(' | ')");
  const is = async (name, want) => { await t.until(`document.querySelector('.bar.open')?.textContent.includes(${JSON.stringify(want.split(':').pop())})`, 15000); await t.sleep(150); const got = await list(); t.check(`${name}: ${got}`, got === want); };
  await t.size(1360, 860);
  await t.type('[tasks] Draw a clock'); await t.key('Enter');
  await t.until("document.querySelector('.bar .head')?.textContent.includes('Draw the face')"); t.check('it starts as one line with the current step', !(await t.js("!!document.querySelector('.bar.open')")));
  await t.js("document.querySelector('.bar .head button.grow').click()");
  await is('opened, it shows every step', 'doing:Draw the face | todo:Add the hands | todo:Write about it'); await t.shot('k1-list');
  t.check('nothing is marked as new at first', !(await t.js("!!document.querySelector('li.fresh')")) && (await t.js('localStorage.plan')) === 'open');
  await is('steps are added, reworded and dropped', 'done:Draw the face | doing:Find a font for the numbers | todo:Add three hands');
  t.check('changed steps light up', (await t.js("[...document.querySelectorAll('li.fresh')].map(l => l.textContent.trim()).join()")) === 'Find a font for the numbers,Add three hands'); await t.shot('k2-changed');
  await t.type('Also add a date'); await t.key('Enter');
  await is('a message changes it', 'done:Draw the face | done:Find a font for the numbers | doing:Add three hands | todo:Add the date'); await t.shot('k3-asked');
  await t.click('Tasks', '.bar button'); await t.sleep(150); await t.shot('k4-closed');
  t.check('closed, it shows the current step', (await t.js("document.querySelector('.bar .head').textContent")).includes('Add three hands') && (await t.js('localStorage.plan')) === 'closed');
  await t.until("document.querySelector('.chat').textContent.includes('The clock shows the date now.')"); await t.until("document.querySelector('.go[aria-label=Send]')");

  // A finished list doesn't come back with the next work.
  await t.js("document.querySelector('#prompt').focus()"); await t.type('Now a second one'); await t.key('Enter');
  await t.until("document.querySelector('.step.running')"); await t.sleep(300); await t.shot('k5-next');
  t.check('the finished list is gone', !(await t.js("document.querySelector('.bar .head')?.textContent.includes('of 4') || document.body.textContent.includes('Tasks4 of 4')")));
  await t.until("document.querySelector('.bar .head')?.textContent.includes('Draw the second face')"); await t.shot('k6-new');
  t.check('the new list takes its place', (await t.js("document.querySelector('.bar .head').textContent")).includes('0 of 2'));
  await t.until("document.querySelector('.chat').textContent.includes('Both clocks are up.')");
};
