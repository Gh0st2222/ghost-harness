// Ghost's own screen: what it starts opens there, can be used without asking, and is shown in the Window tab. Set GHOST_TARGET as for app-window.mjs.
import { execFileSync } from 'node:child_process';
export default async (t) => {
  if (!process.env.GHOST_TARGET) return t.check('GHOST_TARGET names the test window', false);
  // Only windows on the user's own desktop have a handle here.
  const mine = () => execFileSync('powershell', ['-NoProfile', '-Command', "(Get-CimInstance Win32_Process -Filter \"Name='GhostTarget.exe'\" | Where-Object CommandLine -match '[12]\\.log' | ForEach-Object { [int64](Get-Process -Id $_.ProcessId).MainWindowHandle }) -join ','; exit 0"], { encoding: 'utf8', windowsHide: true }).trim();
  const chips = () => t.js("[...document.querySelectorAll('.stage .all button')].map(b => b.textContent.trim()).join(' | ')");
  const shown = () => t.js("document.querySelector('.stage .view .head b')?.textContent ?? ''");
  await t.size(1360, 860);
  await t.type('[desk] Try the form'); await t.key('Enter');
  await t.until("document.querySelector('.stage .view img')", 25000); await t.sleep(500); await t.shot('d1-form');
  t.check('the pane opens by itself with the window: ' + (await shown()), (await shown()) === 'Ghost test target');
  await t.until("document.querySelector('.card')", 30000); t.check('no window had to be allowed, only a command that opens a page', (await t.js("document.querySelector('.card').textContent")).includes('https://example.com')); await t.click('Allow once');
  await t.until("document.querySelector('.chat').textContent.includes('Both windows are open.')", 30000); await t.until("document.querySelectorAll('.stage .all button').length === 2"); await t.sleep(600); await t.shot('d2-two');
  t.check('both can be chosen: ' + (await chips()), (await chips()).includes('Ghost test target') && (await chips()).includes('Ghost test cover'));
  t.check('none is on the desktop of the user: ' + mine(), /^0(,0)+$/.test(mine()));
  await t.click('Ghost test target', '.stage .all button'); await t.until("document.querySelector('.stage .view img')", 6000); await t.sleep(300); await t.shot('d3-chosen');
  t.check('the chosen one is shown', (await shown()) === 'Ghost test target');
  await t.click('I want to use it'); await t.sleep(200);
  t.check('it can be asked for', (await t.js("document.querySelector('#prompt').value")) === 'Open Ghost test target on my screen, so I can use it myself.');
  await t.click('Close it'); await t.until("!document.querySelector('.stage .all')", 6000); await t.sleep(300);
  t.check('it closes, and the other one is shown', (await shown()) === 'Ghost test cover'); await t.shot('d4-closed');
  await t.click('Close it'); await t.until("document.querySelector('.stage .empty')", 6000); await t.shot('d5-empty');
};
