// "Stop when safe" lets the agent finish its piece, and programs that a command left running are listed and can be ended.
export default async (t) => {
  const idle = "document.querySelector('.go[aria-label=Send]') && !document.querySelector('.step.running')";
  const bar = () => t.js("[...document.querySelectorAll('.night')].map(e => e.textContent).join()");
  await t.size(1360, 860); await t.until("document.querySelector('.bar .model')"); await t.sleep(700);
  await t.type('[gentle] Build the wheels'); await t.key('Enter');
  await t.until("[...document.querySelectorAll('.step.running')].some(s => s.textContent.includes('Cut the wheels'))");
  t.check('it is offered while something runs', await t.js("!!document.querySelector('[aria-label=\"Stop when safe\"]')")); await t.shot('g1-offer');
  await t.click('Stop when safe', '.bar button'); await t.until("document.querySelector('.night')"); await t.shot('g2-winding');
  t.check('the bar says so: ' + (await bar()), (await bar()).includes('safe point') && !(await t.js("!!document.querySelector('[aria-label=\"Stop when safe\"]')")));
  await t.until("[...document.querySelectorAll('.step.running')].some(s => s.textContent.includes('Clean the saw'))");
  await t.click('Keep going', '.night button'); await t.sleep(300); t.check('it can be taken back', !(await bar()));
  await t.until("[...document.querySelectorAll('.step.running')].some(s => s.textContent.includes('Cut more'))");
  await t.click('Stop when safe', '.bar button');
  await t.until("document.querySelector('.chat').textContent.includes('Painting comes next.')"); await t.until(idle); await t.sleep(400);
  t.check('it is over', !(await bar())); await t.shot('g3-done');

  await t.click('New session'); await t.sleep(300); await t.type('[leftover] Start it'); await t.key('Enter');
  await t.until("[...document.querySelectorAll('button')].some(b => b.textContent.includes('Allow once'))"); await t.click('Allow once');
  await t.until("document.querySelector('.chat').textContent.includes('The pump runs.')"); await t.until(idle);
  await t.click('running in the background', '.bar button'); await t.until("document.querySelector('div.jobs')"); await t.sleep(400); await t.shot('g4-left');
  const jobs = () => t.js("document.querySelector('div.jobs').textContent");
  t.check('the program is named', /Start the pump\s*left ping(\.exe)? running/i.test(await jobs()));
  await t.click('Give the output to Ghost', 'div.jobs button'); await t.sleep(200);
  t.check('its output goes into the message', (await t.js("document.querySelector('#prompt').value")).includes('Output of “Start the pump”:'));
  await t.click('Stop', 'div.jobs button'); await t.until("!/left ping/i.test(document.querySelector('div.jobs').textContent)", 5000); await t.shot('g5-ended');
};
