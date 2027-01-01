// The road map of a large goal: its stages stay while the task lists change, and their time counts.
export default async (t) => {
  const bar = () => t.js("document.querySelector('.bar.open')?.textContent.replace(/\\s+/g, ' ') ?? ''");
  const road = () => t.js("[...document.querySelectorAll('.road > li:not(.in)')].map(l => l.classList[0] + ':' + l.querySelector('.grow')?.textContent).join(' | ')");
  const idle = () => t.until("document.querySelector('.go[aria-label=Send]')");
  const meta = () => t.js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => window.__TAURI_INTERNALS__.invoke('open_session', { id: s[0].id })).then(s => s.meta)");
  await t.size(1360, 860);
  // The list is one line until it's opened.
  await t.js("localStorage.plan = 'open'; location.reload()"); await t.sleep(600); await t.until("document.querySelector('#prompt')");
  await t.type('[road] Build a clock in stages'); await t.key('Enter');
  await t.until("document.querySelector('.road .in li.doing')"); await t.sleep(200); await t.shot('r1-first');
  t.check('the stages are shown: ' + (await road()), (await road()) === 'doing:Keep the time | todo:Draw the face | todo:Ring at noon | todo:Ship it');
  t.check('with the tasks inside the one in progress', (await bar()).includes('0 of 4 stages') && (await t.js("[...document.querySelector('.road').children].findIndex(l => l.classList.contains('in'))")) === 1);
  await t.until("document.querySelector('.road')?.textContent.includes('Find a font')"); await t.shot('r2-second');
  t.check('the next stage takes over', (await road()).startsWith('done:Keep the time | doing:Draw a round face') && !(await bar()).includes('Count seconds'));
  const first = (await meta()).stages[0]; t.check(`time was counted: ${first.ms} ms`, first.ms > 2500 && first.ms < 60000 && first.since === 0);
  await t.until("document.querySelector('.chat').textContent.includes('The bell comes next.')"); await idle(); await t.sleep(300);
  const m = await meta(); t.check(`the clock stands still: ${m.stages[1].ms} ms`, m.stages[1].ms > 2500 && m.stages.every((s) => !s.since));
  t.check('the road stays when Ghost stops', (await bar()).includes('1 of 4 stages')); await t.shot('r3-stopped');
  t.check(`a service that names $0 still costs: $${m.total.cost}`, m.total.cost > 0);
  await t.js("document.querySelector('#prompt').focus()"); await t.type('Go on'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('The clock is shipped.')"); await idle(); await t.sleep(300);
  t.check('and goes when all is done', !(await t.js("!!document.querySelector('.road')")));

  // A long road: what is done takes one line, and a stage that drags on is marked.
  const stages = Array.from({ length: 16 }, (_, i) => ({ text: `Part ${i + 1} of the clock`, status: i < 9 ? 'done' : i === 9 ? 'doing' : 'todo', ms: i < 9 ? 5400000 : i === 9 ? 61200000 : 0, since: 0, late: i === 9 ? 3 : 0 }));
  await t.js(`window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'ghost', payload: { session: ${JSON.stringify(m.id)}, kind: 'plan', steps: [{ text: 'Fix the last spring', status: 'doing' }], stages: ${JSON.stringify(stages)} } })`);
  await t.until("document.querySelector('.road')"); await t.sleep(300); await t.shot('r4-long');
  t.check('finished stages are folded: ' + (await bar()).slice(0, 120), (await bar()).includes('9 stages done13h 30m') && !(await bar()).includes('Part 3 of'));
  t.check('the long one is marked', (await t.js("document.querySelector('.road .late')?.textContent")) === '17h 0m');
  await t.click('9 stages done', '.road button'); await t.shot('r5-open'); t.check('and can be opened', (await bar()).includes('Part 3 of the clock1h 30m'));
};
