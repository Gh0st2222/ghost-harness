// Settings in every theme and size.
export default async (t) => {
  await t.size(1360, 860);
  await t.key(',', 2, 188);
  await t.until("document.querySelector('.card')");
  for (const s of ['Account', 'Agent', 'Appearance', 'Permissions', 'Guides', 'Memory', 'MCP servers', 'Shortcuts']) { await t.click(s, 'nav .row'); await t.sleep(s === 'MCP servers' ? 700 : 100); await t.shot('s-' + s.split(' ')[0].toLowerCase()); }
  await t.key('Escape');
  await t.type('[many] Check everything'); await t.key('Enter'); await t.until("document.querySelector('footer')", 30000); await t.sleep(400);
  await t.click('steps');
  await t.key('k', 2); await t.type('paper'); await t.key('Enter'); await t.shot('p1-chat');
  await t.key(',', 2, 188); await t.click('Appearance', 'nav .row'); await t.shot('p2-settings'); await t.key('Escape');
  await t.key('j', 2); await t.shot('p3-changes');
  await t.size(620, 760); await t.shot('n1-stage'); await t.key('j', 2); await t.shot('n2-chat'); await t.key('b', 2); await t.shot('n3-sessions'); await t.key('b', 2);
  await t.key(',', 2, 188); await t.shot('n4-settings'); await t.key('Escape');
  await t.key('k', 2); await t.type('glass'); await t.key('Enter'); await t.size(1360, 860); await t.shot('g1-chat');
  t.check('no sideways scrolling', await t.js('document.documentElement.scrollWidth <= innerWidth'));
};
