// Work in another window. Set GHOST_TARGET to the GhostTarget.exe that tests/screen.sh builds.
export default async (t) => {
  if (!process.env.GHOST_TARGET) return t.check('GHOST_TARGET names the test window', false);
  await t.size(1360, 860);
  await t.type('[window] Fill in the form'); await t.key('Enter');
  await t.until("document.querySelector('.card')"); await t.shot('w1-ask'); await t.click('Allow once');
  await t.until("document.querySelector('.stage .view img')", 25000); await t.sleep(900); await t.shot('w2-window');
  await t.until("document.querySelector('.chat').textContent.includes('filled in the form')", 30000); await t.shot('w3-done');
  await t.click('Take it back'); await t.shot('w4-empty');
};
