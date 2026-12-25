// Several services at once: connecting them, and one session that goes from OpenCode to Claude to OpenAI and back.
export default async (t) => {
  const idle = "document.querySelector('.go[aria-label=Send]') && !document.querySelector('.step.running')";
  const pane = () => t.js("document.querySelector('.card main').textContent");
  await t.size(1360, 860); await t.until("document.querySelector('.bar')"); await t.sleep(900);
  await t.click('Settings', 'button'); await t.until("document.querySelector('.card main')"); await t.sleep(500); await t.shot('v1-services');
  t.check('the connected one is listed: ', (await t.js("document.querySelector('.mine').textContent")).includes('OpenCode Go'));

  const connect = async (name, answer) => { await t.click(name, '.kinds button'); await t.until("document.querySelector('form input[type=password]')"); await t.type('test-key'); await t.shot('v2-form'); await t.click('Connect', 'form button'); await t.until(`document.querySelector('.card main').textContent.includes(${JSON.stringify(answer)})`); };
  await connect('Anthropic', 'Claude Opus 5.6 answered. Anthropic is connected.');
  await connect('OpenAI', 'OpenAI is connected.'); await t.sleep(300); await t.shot('v3-connected');
  await t.click('Show all services'); await t.sleep(200); await t.type('gro'); await t.sleep(200);
  t.check('services are found by name', (await t.js("[...document.querySelectorAll('.kinds b')].map(b => b.textContent).join()")).includes('Groq'));
  await t.click('Groq', '.kinds button'); await t.sleep(200); await t.type('wrong'); await t.click('Connect', 'form button'); await t.until("document.querySelector('form .bad')");
  t.check('what fails isn’t connected: ' + (await t.js("document.querySelector('form .bad').textContent")), true); await t.shot('v4-refused');
  await t.click('Groq', '.back'); await t.sleep(200);
  await t.js("(() => { const f = document.querySelector('.head .field'); if (f) { f.focus(); f.select(); } })()"); await t.type('mistral'); await t.sleep(200);
  // It refuses a field, which is then left out.
  await connect('Mistral', 'Mistral is connected.');
  await t.js("(() => { const f = document.querySelector('.head .field'); f.value = ''; f.dispatchEvent(new Event('input', { bubbles: true })); })()"); await t.sleep(200);
  await t.click('Another server', '.kinds button'); await t.sleep(200); await t.shot('v5-own'); await t.type('House');
  await t.js("document.querySelector('form .mono').focus()"); await t.type('http://nas.example.com/v1'); await t.click('It asks for a key', 'form button'); await t.click('Connect', 'form button'); await t.until("document.querySelector('form .bad')");
  t.check('no unencrypted address out there', (await pane()).includes('has to begin with https'));
  await t.js("(() => { const f = document.querySelector('form .mono'); f.focus(); f.select(); })()"); await t.type('http://127.0.0.1:9/v1/chat/completions'); await t.click('Connect', 'form button'); await t.until("document.querySelector('.ok')?.textContent.includes('House')", 6000);
  t.check('an own server works', (await t.js("document.querySelector('.mine').textContent")).includes('http://127.0.0.1:9/v1')); await t.shot('v6-all');

  await t.key('Escape'); await t.js("document.querySelector('[aria-label=\"Close settings\"]')?.click()"); await t.sleep(300);
  const choose = async (q) => { await t.click('Model', '.bar button.model'); await t.until("document.querySelector('.menu .find')"); await t.type(q); await t.sleep(150); await t.shot('v7-menu-' + q); await t.key('Enter'); await t.sleep(250); return t.js("document.querySelector('.bar .model').textContent"); };
  await t.type('[travel] See the notes'); await t.key('Enter'); await t.until("document.querySelector('.chat').textContent.includes('The notes say hello.')"); await t.until(idle);
  await t.click('Model', '.bar button.model'); await t.sleep(300); await t.shot('v7-menu');
  t.check('grouped by service', (await t.js("[...document.querySelectorAll('.menu .gr')].map(e => e.textContent).join()")) === 'OpenCode Go,Anthropic,OpenAI,Mistral,House');
  t.check('long lists are shortened', (await t.js("[...document.querySelectorAll('.menu .row')].filter(e => e.textContent.includes('Mistral ')).length")) === 8); await t.key('Escape');
  t.check('it is Claude now', (await choose('opus')).includes('Claude Opus 5.6'));
  await t.js("document.querySelector('#prompt').focus()"); await t.type('And now write'); await t.key('Enter'); await t.until("document.querySelector('.chat').textContent.includes('Written elsewhere.')"); await t.until(idle);
  t.check('it is GPT now', (await choose('astra')).includes('GPT-6.3')); t.check('its nearest level is shown', (await t.js("document.querySelector('.bar').textContent")).includes('Thorough'));
  await t.js("document.querySelector('#prompt').focus()"); await t.type('And back'); await t.key('Enter'); await t.until("document.querySelector('.chat').textContent.includes('The trip is over.')"); await t.until(idle); await t.shot('v8-chat');
  t.check('a model that isn’t listed can be named', (await choose('openai-new-one')).includes('openai-new-one'));
};
