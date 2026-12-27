// MCP servers: a .cmd in a folder with a space, one over HTTP, and two that can't work.
import { spawn } from 'node:child_process';
export default async (t) => {
  const box = 'C:/Ghost Harness/tests/fixtures/tide box';
  const web = spawn('node', [box + '/server.mjs', '9488'], { stdio: 'ignore' }); process.on('exit', () => web.kill());
  await t.size(1360, 860);
  await t.key(',', 2, 188); await t.until("document.body.textContent.includes('MCP servers')", 3000); await t.click('MCP servers', 'nav .row');
  const cfg = { mcpServers: { 'tide box': { command: box + '/tide', env: { TIDE: '14:20' } }, web: { url: 'http://127.0.0.1:9488', headers: { 'x-tide': 'yes' } }, missing: { command: 'no-such-program' }, broken: { command: 'node', args: ['-e', "console.error('needs a login'); process.exit(1)"] } } };
  await t.js("document.querySelector('main textarea').focus(), document.querySelector('main textarea').select()"); await t.type(JSON.stringify(cfg, null, 2)); await t.click('Save and connect');
  await t.until("document.querySelectorAll('main .opt').length === 4", 15000); await t.shot('m1-status');
  const s = await t.js("document.querySelector('main').textContent");
  t.check('both good servers connect, with every page of tools', s.includes('Connected, 3 tools') && s.includes('Connected, 1 tools') === false && s.includes('Connected, 1 tool'));
  t.check('a missing program is named', s.includes("no-such-program isn't installed")); t.check('the reason of a failure is shown', s.includes('needs a login'));
  await t.key('Escape'); await t.type('[servers] When is high water?'); await t.key('Enter');
  await t.until("document.querySelector('.card')", 30000); await t.shot('m2-ask'); await t.click('Always allow this tool');
  await t.until("document.querySelector('footer')", 30000); await t.shot('m2-chat');
  t.check('a crashed server comes back', (await t.js("document.querySelector('.chat').textContent")).includes('Both servers answered'));
  const { readFileSync } = await import('node:fs');
  const saved = () => JSON.parse(readFileSync(t.dir + '/home/settings.json', 'utf8')).allowed_tools;
  t.check('the permission is stored', JSON.stringify(saved()) === '{"tide box":["ring"]}');
  await t.key(',', 2, 188); await t.click('Permissions', 'nav .row'); await t.shot('m3-rights');
  t.check('the permission is listed', (await t.js("document.querySelector('main').textContent")).includes('ring'));
  await t.click('MCP servers', 'nav .row');
  cfg.mcpServers['tide box'].env.TIDE = '15:00';
  await t.js("document.querySelector('main textarea').focus(), document.querySelector('main textarea').select()"); await t.type(JSON.stringify(cfg, null, 2)); await t.click('Save and connect');
  await t.until("document.querySelectorAll('main .opt').length === 4", 15000);
  t.check('a changed server has to ask again', JSON.stringify(saved()) === '{}');
};
