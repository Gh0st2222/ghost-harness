// Talking to Ghost while it thinks and while a command runs. Its thought is never broken off, and nothing that was done gets lost.
import { existsSync } from 'node:fs';
export default async (t) => {
  const chat = () => t.js("document.querySelector('.chat').textContent");
  await t.size(1360, 860);
  await t.type('[steer] Draw a clock'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('A long thought.')");
  await t.type('Use a square face'); await t.sleep(80); await t.shot('s1-ready');
  await t.key('Enter'); await t.until("document.querySelector('.queue')");
  t.check('it is still thinking', !(await chat()).includes('The clock gets a round face'));
  t.check('the line says when it is read', (await t.js("document.querySelector('.queue').textContent")).includes('before its next step')); await t.shot('s1-told');
  await t.until("!document.querySelector('.queue')");
  t.check('the thought and the message are complete', (await chat()).includes('That is all.'));
  t.check('what it had decided for a file was kept', existsSync(`${t.project}/kept.txt`));
  t.check('the command waited for the message', !existsSync(`${t.project}/held.txt`) && !existsSync(`${t.project}/held2.txt`));

  // A long command doesn't hold a message up.
  await t.until("document.querySelector('.step.running')"); await t.sleep(2500);
  await t.type('Make it blue'); await t.key('Enter'); await t.until("document.querySelector('.queue')"); await t.shot('s2-waiting');
  const from = Date.now(); await t.until("!document.querySelector('.queue')");
  t.check(`it is read while the command runs: ${Date.now() - from} ms`, Date.now() - from < 7500);
  t.check('the command was not lost', !existsSync(`${t.project}/made.txt`));
  await t.until("document.querySelector('.chat').textContent.includes('Listed') || document.querySelectorAll('.thought, .live').length || true"); await t.sleep(900); await t.shot('s3-aside');
  t.check('the step says so', (await chat()).includes('in the background') && (await chat()).includes('skipped'));

  await t.type('And large'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('A large, square, blue clock.')"); await t.until("document.querySelector('.go[aria-label=Send]')"); await t.sleep(400); await t.shot('s4-done');
  t.check('the turn ends normally', !(await chat()).includes('Stopped after') && (await chat()).includes('A square, blue clock.'));
  for (let i = 0; i < 60 && !existsSync(`${t.project}/made.txt`); i++) await t.sleep(200);
  t.check('the command finished in the background', existsSync(`${t.project}/made.txt`));
  await t.until("!document.body.textContent.includes('running in the background')", 5000);
  t.check('what was skipped never ran', !existsSync(`${t.project}/skipped.txt`));
};
