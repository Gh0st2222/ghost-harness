// Ghost Pro: the plans dialog (four plans, what each adds), subscribing from it, the plan card with percentages, upgrading through the portal, and the turn's receipt — all against the stand-in gateway.
export default async (t) => {
  const idle = "document.querySelector('.go[aria-label=Send]') && !document.querySelector('.step.running')";
  const dialog = '[aria-label="Ghost Pro plans"]';
  await t.size(1360, 860); await t.until("document.querySelector('.bar')"); await t.sleep(900);
  const promo = await t.js("document.querySelector('.work > .promo')?.innerText ?? ''");
  const promoButtons = await t.js("[...document.querySelectorAll('.work > .promo button')].map(b => b.textContent.trim())");
  t.check('the Ghost Pro line sits at the top of the work area with only See plans — no close button', promo.includes('Ghost Pro — DeepSeek V4.1 Flash 1214 included, about $110+ of AI a month, from $20.') && JSON.stringify(promoButtons) === JSON.stringify(['See plans']), JSON.stringify({ promo, promoButtons }));
  t.check('the Ghost Pro line sits right under the title bar, above the panes', await t.js("!!document.querySelector('.work > .promo + .panes')"));
  await t.shot('p0-home');
  await t.click('Settings', 'button'); await t.until("document.querySelector('.card main')"); await t.sleep(500);

  const card0 = await t.js("document.querySelector('.procard')?.textContent ?? ''");
  t.check('Pro is offered first', card0.includes('Ghost Pro') && card0.includes('Subscribe or sign in'));
  await t.shot('p1-offer');

  // The plans dialog: four plans side by side, each with what it adds to the one before it.
  await t.click('Subscribe or sign in', '.procard button');
  await t.until(`document.querySelectorAll('${dialog} .plan').length === 4`, 15000);
  const plans = await t.js(`[...document.querySelectorAll('${dialog} .plan')].map(e => e.textContent).join(' || ')`);
  t.check('four plans with their prices', ['Starter', 'Pro', 'Max', 'Max X2'].every((n) => plans.includes(n)) && ['$20', '$50', '$100', '$200'].every((p) => plans.includes(p)));
  t.check('Pro is marked most popular and every plan offers Get', plans.includes('Most popular') && plans.includes('Get Starter') && plans.includes('Get Pro') && plans.includes('Get Max') && plans.includes('Get Max X2'));
  t.check('each plan lists what it adds', plans.includes('Everything in Free, and:') && plans.includes('DeepSeek V4.1 Flash 1214 included') && plans.includes('Commercial-use licence') && plans.includes('1 request at a time') && plans.includes('Everything in Starter, and:') && plans.includes('2.6× the AI usage of Starter') && plans.includes('Everything in Pro, and:') && plans.includes('2× the AI usage of Pro') && plans.includes('2 requests at once') && plans.includes('Everything in Max, and:') && plans.includes('8 requests at once') && plans.includes('5 computers'));
  t.check('the plans dialog shows no usage money', !plans.includes('left this month') && !plans.includes('of $30') && !plans.includes('% used'));
  await t.shot('p2-plans');

  // Subscribe from the Pro card: the dialog waits with the code, the stand-in gateway answers the poll, and Ghost connects itself.
  await t.click('Get Pro', `${dialog} .plan button`);
  await t.until(`document.querySelector('${dialog} .code')?.textContent === 'ABCD-EFGH'`, 10000);
  const waiting = await t.js(`document.querySelector('${dialog} .waiting')?.innerText ?? ''`);
  t.check('the waiting panel names the plan and shows the code', waiting.includes('Pro — $50 a month') && waiting.includes('ABCD-EFGH') && waiting.includes('Waiting for you to finish'));
  await t.shot('p3-waiting');
  await t.until(`document.querySelector('${dialog} .banner')?.innerText.includes("You're in")`, 30000);
  await t.sleep(700);
  const after = await t.js(`[...document.querySelectorAll('${dialog} .plan')].map(e => e.innerText).join(' || ')`);
  t.check('after paying, exactly one plan is marked as the current one', after.includes('Current plan') && after.split('Current plan').length === 2);
  const cur = await t.js(`[...document.querySelectorAll('${dialog} .plan')].map(e => [e.getAttribute('aria-label'), e.querySelector('button').textContent.trim(), e.querySelector('button').disabled])`);
  t.check('the current plan cannot be picked again', JSON.stringify(cur.find((x) => x[0] === 'Pro plan')) === JSON.stringify(['Pro plan', 'Current plan', true]) && JSON.stringify(cur.find((x) => x[0] === 'Max plan')) === JSON.stringify(['Max plan', 'Upgrade to Max', false]), JSON.stringify(cur));
  await t.shot('p4-joined');

  await t.js(`document.querySelector('[aria-label="Close plans"]').click()`); await t.sleep(400);
  t.check('the Ghost Pro line goes away once the plan is connected', !(await t.js("!!document.querySelector('.work > .promo')")));

  // The plan card: usage as percentages, no money, current limits, and the plans one click away.
  await t.until("document.querySelectorAll('.procard .pbar').length === 3", 15000);
  const card = await t.js("[...document.querySelectorAll('.procard')].map(e => e.textContent).join(' || ')");
  t.check('plan card shows tier and usage as percentages, without money', card.includes('Ghost Pro · Pro') && card.includes('% used') && !card.includes('$') && !card.includes('left this month'));
  const bars = await t.js("[...document.querySelectorAll('.procard .pbar')].map(e => e.textContent).join('|')");
  t.check('three bars are shown as percentages', bars.includes('5 hours') && bars.includes('Week') && bars.includes('Month') && bars.includes('3% used') && bars.includes('4% used'));
  t.check('renew date and limits are shown', card.includes('Renews') && card.includes('2 requests at once') && card.includes('2 computers'));
  t.check('no money counter while only Pro was used', !(await t.js("document.body.innerText.includes('Spent on your own services')")));

  // Upgrade and downgrade from the plans dialog open the billing portal (the stand-in only returns a URL).
  await t.click('Upgrade', '.procard button');
  await t.until(`document.querySelectorAll('${dialog} .plan').length === 4`);
  await t.click('Upgrade to Max', `${dialog} .plan button`);
  await t.until(`document.querySelector('${dialog} .banner')?.innerText.includes('The billing portal opens in your browser — choose Max there to switch')`, 10000);
  const upNote = await t.js(`document.querySelector('${dialog} .banner')?.innerText ?? ''`);
  t.check('an upgrade opens the billing portal to switch to Max', upNote.includes('choose Max there to switch') && upNote.includes('updates as soon as you do'), upNote);
  await t.shot('p5-upgrade');
  await t.click('Switch to Starter', `${dialog} .plan button`);
  await t.until(`document.querySelector('${dialog} .banner')?.innerText.includes('takes effect at the end of the period')`, 10000);
  t.check('a downgrade opens the billing portal to switch to Starter and says it waits for the period end', (await t.js(`document.querySelector('${dialog} .banner')?.innerText ?? ''`)).includes('A switch to a lower plan takes effect at the end of the period you already paid for.'));
  await t.js(`document.querySelector('[aria-label="Close plans"]').click()`); await t.sleep(400);

  await t.click('Add a device', '.procard button');
  await t.until("document.querySelector('.procard .ok')?.textContent.includes('On the other computer')", 10000);
  t.check('Add a device shows a pairing code', /[A-Z2-9]{4}-[A-Z2-9]{4}/.test(await t.js("document.querySelector('.procard .ok')?.textContent ?? ''")));
  await t.shot('p6-pair-code');

  await t.js("document.querySelector('[aria-label=\"Close settings\"]')?.click()"); await t.sleep(300);

  // The model picker shows the included Pro models, without prices: the plan covers them.
  await t.click('Model', '.bar button.model'); await t.sleep(400);
  await t.js("document.querySelector('.menu input.find')?.focus()"); await t.type('ghostpro'); await t.sleep(300); await t.shot('p7-models');
  const menu = await t.js("document.querySelector('.menu')?.textContent ?? ''");
  t.check('the picker shows the included Pro model without money', menu.includes('DeepSeek V4.1 Flash 1214') && menu.includes('included in Ghost Pro') && !menu.includes('$') && !menu.includes('GLM'));
  await t.click('DeepSeek V4.1 Flash 1214', '.menu .row'); await t.sleep(400);

  await t.js("document.querySelector('#prompt').focus()"); await t.type('Hello Pro'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('Hello from Ghost Pro.')", 20000); await t.until(idle);
  const foot = await t.js("[...document.querySelectorAll('.chat footer')].map(e => e.textContent).join(' || ')");
  t.check('the turn shows its Pro receipt without money', foot.includes('Included in Ghost Pro') && !foot.includes('$') && !foot.includes('left this month'));
  t.check('the Pro session shows no money counter', !(await t.js("document.querySelector('.bar .use')?.textContent.includes('$') ?? false")));
  await t.shot('p8-receipt');
};
