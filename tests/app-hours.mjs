// Waiting in one call, the line that says what Ghost waits for, and where the time went. Set GHOST_PATIENCE=3.
export default async (t) => {
  if (!process.env.GHOST_PATIENCE) return t.check('GHOST_PATIENCE makes a short stage count', false);
  const line = () => t.js("document.querySelector('.head .quiet.doing')?.textContent ?? ''");
  await t.size(1360, 860);
  await t.type('[hours] Start the server'); await t.key('Enter');
  await t.until("document.querySelector('.head .quiet.doing')?.textContent.includes('Waiting for “is ready”')");
  t.check('the line names the text and the command: ' + (await line()), (await line()).includes('from “Start the tide server”') && /\ds$/.test(await line())); await t.shot('h1-waits');
  await t.until("document.querySelector('.head .quiet.doing')?.textContent.includes('Waiting for “high water”')");
  await t.click('', '.time'); await t.until("document.querySelector('.hours dl')"); await t.sleep(300); await t.shot('h2-while');
  await t.until("document.querySelector('.chat').textContent.includes('The tide server runs.')"); await t.until("document.querySelector('.go[aria-label=Send]')");
  await t.js("document.querySelectorAll('.steps > button').forEach(b => b.click())"); await t.sleep(150);
  t.check('the steps say that it waited', (await t.js("document.querySelector('.chat').textContent")).includes('Waited'));
  await t.click('Close', '.hours button'); await t.sleep(150);
  t.check('it closes', !(await t.js("!!document.querySelector('.hours')")));
  await t.js("document.querySelector('#prompt').focus()"); await t.type('/time'); await t.sleep(200); await t.key('Enter');
  await t.until("document.querySelector('.hours dl')"); await t.click('Whole chat', '.hours button'); await t.sleep(200); await t.shot('h3-done');
  const h = await t.js("window.__TAURI_INTERNALS__.invoke('sessions').then(s => window.__TAURI_INTERNALS__.invoke('hours', { id: s[0].id }))");
  t.check('most of it was waiting: ' + JSON.stringify(h[2]), h[2].wait > 9000 && h[2].wait > h[2].think && h[2].top.some((x) => x[0] === 'Look at the water') && h[2].top.some((x) => x[0] === 'Start the tide server'));
  t.check('the card says so', (await t.js("document.querySelector('.hours').textContent")).includes('Look at the water'));
  await t.size(760, 640); await t.sleep(300); await t.js("document.querySelector('[aria-label^=\"Close the side\"]')?.click()"); await t.sleep(300); await t.shot('h4-narrow');
  t.check('it fits a narrow window', await t.js("document.documentElement.scrollWidth <= innerWidth && document.querySelector('.hours').scrollWidth <= document.querySelector('.hours').clientWidth"));
};
