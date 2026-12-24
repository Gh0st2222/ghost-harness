// Cutting in while Ghost writes, while a command runs, and while it only thinks. Nothing that was done gets lost.
import { existsSync } from 'node:fs';
export default async (t) => {
  const chat = () => t.js("document.querySelector('.chat').textContent");
  await t.size(1360, 860);
  await t.type('[steer] Draw a clock'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('roman numerals. The clock')");
  await t.type('Use a square face'); await t.sleep(80); await t.shot('s1-ready');
  t.check('there is a button for it', await t.js("[...document.querySelectorAll('.bar .now')].length === 1"));
  const from = Date.now(); await t.key('Enter', 2);
  await t.until("document.querySelector('.chat').textContent.includes('You cut in here')");
  t.check(`it reacts at once: ${Date.now() - from} ms`, Date.now() - from < 2500);
  t.check('the text so far stays', (await chat()).includes('The clock gets a round face'));

  // A normal message first waits, then the button in the waiting line sends it through.
  await t.until("document.querySelector('.step.running')"); await t.sleep(2500);
  await t.type('Make it blue'); await t.key('Enter'); await t.until("document.querySelector('.queue')"); await t.shot('s2-waiting');
  t.check('it waits by itself', (await t.js("document.querySelector('.queue').textContent")).includes('Joins at the next step'));
  await t.click('Tell it now', '.queue button'); await t.until("!document.querySelector('.queue')", 3000);
  t.check('the command was not lost', !existsSync(`${t.project}/made.txt`));
  await t.until("document.querySelector('.chat').textContent.includes('Listed') || document.querySelectorAll('.thought, .live').length || true"); await t.sleep(900); await t.shot('s3-aside');
  t.check('the step says so', (await chat()).includes('in the background') && (await chat()).includes('skipped'));

  await t.type('And large'); await t.key('Enter', 2);
  await t.until("document.querySelector('.chat').textContent.includes('A large, square, blue clock.')"); await t.until("document.querySelector('.go[aria-label=Send]')"); await t.sleep(400); await t.shot('s4-done');
  t.check('the turn ends normally', !(await chat()).includes('Stopped after') && !(await chat()).includes('Too late'));
  for (let i = 0; i < 60 && !existsSync(`${t.project}/made.txt`); i++) await t.sleep(200);
  t.check('the command finished in the background', existsSync(`${t.project}/made.txt`));
  await t.until("!document.body.textContent.includes('running in the background')", 5000);
  t.check('what was skipped never ran', !existsSync(`${t.project}/skipped.txt`) && !existsSync(`${t.project}/never.txt`));
};
