// Notifications, as Windows itself has them. No banner is shown, and everything is taken back at the end.
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
export default async (t) => {
  const invoke = (name, args = {}) => t.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(name)}, ${JSON.stringify(args)})`);
  const say = (did) => invoke('plugin:event|emit', { event: 'notice-click', payload: did });
  await t.js("window.__TAURI_INTERNALS__.invoke('boot').then(b => window.__TAURI_INTERNALS__.invoke('save_settings', { settings: { ...b.settings, notify: true } }))");
  // An installed Ghost has the same name, so only what belongs to this session is looked at.
  let session = '';
  writeFileSync(`${t.dir}/list.ps1`, `param($session)
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$x = @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('app.ghost.harness') | ForEach-Object { $_.Content.GetXml() } | Where-Object { $_.Contains($session) })
[Console]::OutputEncoding = [Text.Encoding]::UTF8
ConvertTo-Json -InputObject $x -Compress`);
  const list = () => JSON.parse(execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', `${t.dir}/list.ps1`, session], { encoding: 'utf8' }) || '[]');
  const wait = async (what, ok) => { for (let i = 0; i < 30; i++) { const l = list(); if (ok(l)) return l; await t.sleep(300); } t.check('waiting for ' + what + ': ' + JSON.stringify(list()), false); return []; };
  const does = (xml, name) => xml.match(new RegExp(`<action content="${name}"[^>]*arguments="([^"]+)"`))?.[1];
  await t.size(1360, 860);
  try {
    await t.click('Auto'); await t.click('Ask', '[role=menuitem]');
    await t.type('[question] Make it pretty'); await t.key('Enter'); await t.until("document.querySelector('.card .opt')");
    session = (await invoke('sessions'))[0].id;
    let [q] = await wait('the question', (l) => l.length === 1);
    t.check('a question comes with its answers', q?.includes('Ghost has a question') && !!does(q, 'Harbour'));
    await say(does(q, 'Harbour')); await t.until("document.querySelector('.card .diff')"); t.check('a click on one answers it', true);
    let [edit] = await wait('the change to a file', (l) => l.length === 1 && !l[0].includes('a question'));
    t.check('a change to a file can only be looked at', !edit?.includes('<action'));
    await t.click('Allow once'); await t.until("document.querySelector('.card pre')");
    let [cmd] = await wait('the command', (l) => l.length === 1 && l[0].includes('Allow once'));
    t.check('a short command can be allowed: ' + cmd?.match(/<text>([^<]*)/)?.[1], !!does(cmd ?? '', 'Refuse'));
    await t.js("document.querySelector('[aria-label=\"New session\"], .acts .row').click()"); await t.sleep(300);
    await say(does(cmd, 'Allow once'));
    let [end] = await wait('the end', (l) => l.length === 1 && l[0].includes('Done: '));
    t.check('the end says what came out', /Done: .+<\/text><text>[^<]{5,}/.test(end ?? '') && end.includes('changed</text>'));
    t.check('the other session is still shown', !(await t.js("document.querySelector('.chat')?.textContent ?? ''")).includes('ship instrument'));
    await say('open|' + session); await t.until("(document.querySelector('.chat')?.textContent ?? '').includes('ship instrument')"); t.check('a click opens the session', true);
    await say('allow|' + session + '|ask_gone'); t.check('an old button does no harm', true);
  } finally {
    await say('clear'); await t.sleep(500); if (session) t.check('nothing is left behind', !list().length);
  }
};
