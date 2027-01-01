// "I'm sleeping": the agent goes on by itself until it calls finish. Switching it on or off doesn't touch what runs. Set GHOST_GRACE=2 and GHOST_PATIENCE=1.
export default async (t) => {
  if (!process.env.GHOST_GRACE) return t.check('GHOST_GRACE says how many seconds a question waits', false);
  const on = async (name = 'Spend up to $3') => { await t.click('I’m sleeping', '.bar button'); await t.sleep(150); await t.click(name, '.menu button'); await t.sleep(200); };
  const night = () => t.js("document.querySelector('.night')?.textContent ?? ''");
  const all = () => t.js("document.querySelector('.chat').textContent");
  const idle = "document.querySelector('.go[aria-label=Send]') && !document.querySelector('.step.running')";
  await t.size(1360, 860);
  // The name of the model comes a moment later and moves the button.
  await t.until("document.querySelector('.bar .model')"); await t.sleep(700);
  await t.click('I’m sleeping', '.bar button'); await t.sleep(200); t.check('the goal is asked first', (await t.js("document.activeElement.id")) === 'goal'); await t.type('Until the clock runs'); await t.shot('n1-menu'); await t.click('Spend up to $3', '.menu button'); await t.sleep(200);
  t.check('it can be chosen before the first message: ' + (await night()), (await night()).includes('up to $3') && (await night()).includes('keeps working until the clock runs')); await t.shot('n2-home');
  await t.type('[night] Build a clock'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('Which wood')"); await t.shot('n3-question');
  await t.until("document.querySelector('.chat').textContent.includes('went on by itself')");
  t.check('it goes on after stopping early', (await all()).includes('I stop early.'));
  await t.until("[...document.querySelectorAll('.step.running')].some(s => s.textContent.includes('first half'))"); await t.shot('n4-round');
  t.check('the note counts: ' + (await night()), (await night()).includes('sent on once') && (await night()).includes('of $3'));
  await t.click('I’m back', '.night button'); await t.sleep(400);
  t.check('off in the middle, and it still works', !(await night()) && (await t.js("!!document.querySelector('.step.running')")));
  await t.until("[...document.querySelectorAll('.step.running')].some(s => s.textContent.includes('second half'))");
  await t.click('I’m sleeping', '.bar button'); await t.sleep(200);
  const put = async (s) => { await t.js("document.querySelector('#amount').focus(); document.querySelector('#amount').select()"); await t.type(s); await t.sleep(80); };
  await put('abc'); t.check('nonsense is no amount', await t.js("document.querySelector('.own button').disabled"));
  await t.js("document.querySelector('#goal').focus()"); await t.type('the clock is tested');
  await put('2,50'); await t.shot('n7-own'); await t.key('Enter'); await t.sleep(200);
  t.check('on in the middle, and it still works', (await night()).includes('of $2.50') && (await night()).includes('until the clock is tested') && !(await t.js("!!document.querySelector('.menu')")) && (await t.js("!!document.querySelector('.step.running')")));
  await t.until("document.querySelector('.chat').textContent.includes('I chose oak.')"); await t.until(idle); await t.sleep(300); await t.shot('n5-report');
  t.check('it ends by itself with a report', !(await night()));
  await t.until("document.querySelector('section.slept')");
  t.check('a card says what the night brought: ' + (await t.js("document.querySelector('section.slept').textContent")), (await t.js("document.querySelector('section.slept').textContent")).includes('While you slept'));
  await t.shot('n8-card'); await t.click('Got it', 'section.slept button'); await t.sleep(200);
  t.check('and goes when it was read', !(await t.js("!!document.querySelector('section.slept')")));
  t.check('nothing was called refused by the user', !(await all()).includes('you refused'));

  // Switched on when nothing runs, it starts by itself, and stops when it gets nowhere.
  await t.click('New session'); await t.sleep(300); await t.type('[idle] Anything?'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('There is nothing to do.')"); await t.until(idle);
  await on('No spending limit');
  await t.until("document.querySelector('.chat').textContent.includes('stopped three times in a row')"); await t.sleep(300); await t.shot('n6-nowhere');
  t.check('it gives up when nothing happens', !(await night()) && (await t.js(idle)));

  // A stage without an end doesn't end the night.
  await t.click('New session'); await t.sleep(300); await t.type('[endless] Make dials'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('One dial is all.')"); await t.until(idle);
  await on('No spending limit');
  await t.until("document.querySelector('.chat').textContent.includes('The dials are finished.')", 30000); await t.until(idle); await t.sleep(300);
  t.check('a stage without an end can be closed', !(await night()) && !(await all()).includes('stopped working by itself'));

  // The limit counts in the middle of the work.
  await t.click('New session'); await t.sleep(300); await t.type('[poor] Work'); await t.key('Enter');
  await t.until("document.querySelector('.step.running')");
  await t.js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => window.__TAURI_INTERNALS__.invoke('set_away', { id: s.find(x => x.running).id, limit: 0.0000001 }))");
  await t.until("document.querySelector('.chat').textContent.includes('reached your limit')");
  t.check('it stops at the limit', !(await night()));

  // Stopping it also ends the night.
  await t.click('New session'); await t.sleep(300); await t.type('[busy] Wait'); await t.key('Enter');
  await t.until("document.querySelector('.step.running')"); await on(); t.check('on', !!(await night()));
  await t.click('Stop', '.go'); await t.until("document.querySelector('.go[aria-label=Send]')"); await t.sleep(500);
  t.check('stopping ends it', !(await night()) && !(await t.js("!!document.querySelector('.step.running')")));
};
