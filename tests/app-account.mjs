// Accounts: Continue with Google / GitHub in the plans dialog, the plan that follows the account, paying for it from the
// dialog, and signing out again — all against the stand-in gateway.
export default async (t) => {
  const dialog = '[aria-label="Ghost Pro plans"]';
  const acct = `${dialog} .acct`;
  await t.size(1360, 860); await t.until("document.querySelector('.bar')"); await t.sleep(900);
  await t.click('Settings', 'button'); await t.until("document.querySelector('.card main')"); await t.sleep(500);
  await t.click('Subscribe or sign in', '.procard button');
  await t.until(`document.querySelectorAll('${dialog} .plan').length === 4`, 15000);

  // Signed out: the account strip offers both ways in, and the plans are still the plain device-code flow.
  const strip0 = await t.js(`document.querySelector('${acct}')?.innerText ?? ''`);
  t.check('the plans dialog offers Google and GitHub sign-in', strip0.includes('Continue with Google') && strip0.includes('Continue with GitHub') && strip0.includes('Sign in so your plan follows your account'), strip0);
  await t.shot('a1-signin');

  // Continue with Google: the browser part finishes by itself in the stand-in, and the window signs itself in.
  await t.click('Continue with Google', `${acct} button`);
  await t.until(`document.querySelector('${acct}')?.innerText.includes('Finish signing in with Google')`, 8000);
  await t.shot('a2-waiting');
  await t.until(`document.querySelector('${dialog} .banner')?.innerText.includes('Signed in as Ada Lovelace')`, 30000);
  const strip1 = await t.js(`document.querySelector('${acct}')?.innerText ?? ''`);
  t.check('signed in: the strip shows the account and a way out', strip1.includes('Ada Lovelace') && strip1.includes('ada@example.com') && strip1.includes('Sign out'), strip1);
  t.check('signed in without a plan: every plan is still offered', (await t.js(`document.querySelector('${dialog} .banner')?.innerText ?? ''`)).includes('Pick a plan and it stays with your account'));
  t.check('no plan is marked current yet', !(await t.js(`[...document.querySelectorAll('${dialog} .plan')].some(e => e.textContent.includes('Current plan'))`)));

  // Get Pro while signed in: the plan is bought for the account (the stand-in confirms at once) and this computer joins it.
  await t.click('Get Pro', `${dialog} .plan button`);
  await t.until(`document.querySelector('${dialog} .waiting')?.innerText.includes('Waiting for your payment')`, 10000);
  const paying = await t.js(`document.querySelector('${dialog} .waiting')?.innerText ?? ''`);
  t.check('paying for the account waits in the browser and names the plan', paying.includes('Pro — $50 a month') && paying.includes('The plan goes to your account'));
  await t.shot('a3-paying');
  await t.until(`document.querySelector('${dialog} .banner')?.innerText.includes("You're in — the Pro plan is on Ada Lovelace")`, 40000);
  await t.sleep(500);
  const strip2 = await t.js(`document.querySelector('${acct}')?.innerText ?? ''`);
  t.check('the strip shows the plan and its computers', strip2.includes('Pro plan · 1 of 2 computers'), strip2);
  const cur = await t.js(`[...document.querySelectorAll('${dialog} .plan')].map(e => [e.getAttribute('aria-label'), e.querySelector('button').textContent.trim(), e.querySelector('button').disabled])`);
  t.check('the account plan is the current one, and other plans offer changes', JSON.stringify(cur.find((x) => x[0] === 'Pro plan')) === JSON.stringify(['Pro plan', 'Current plan', true]) && JSON.stringify(cur.find((x) => x[0] === 'Max plan')) === JSON.stringify(['Max plan', 'Upgrade to Max', false]), JSON.stringify(cur));
  await t.shot('a4-joined');

  // Signed in and on a plan, the dialog is the same as before: changes go through the billing portal.
  await t.click('Upgrade to Max', `${dialog} .plan button`);
  await t.until(`document.querySelector('${dialog} .banner')?.innerText.includes('The billing portal opens in your browser — choose Max there to switch')`, 10000);
  t.check('upgrades still go to the billing portal', true);

  // The plan card in Settings says whose plan it is, and offers Sign out.
  await t.js(`document.querySelector('[aria-label="Close plans"]').click()`); await t.sleep(600);
  await t.until("document.querySelectorAll('.procard .pbar').length === 3", 15000);
  const card = await t.js("[...document.querySelectorAll('.procard')].map(e => e.innerText).join(' || ')");
  t.check('the plan card shows the plan, its account and Sign out without money', card.includes('Ghost Pro · Pro') && card.includes('Ada Lovelace') && card.includes('Sign out') && !card.includes('$'), card);
  await t.shot('a5-card');

  // Sign out: the account session ends, the computer leaves the plan, and the offer is back.
  await t.click('Sign out', '.procard button');
  await t.until("[...document.querySelectorAll('.procard')].some(e => e.textContent.includes('Subscribe or sign in'))", 15000);
  await t.sleep(500);
  const after = await t.js("[...document.querySelectorAll('.procard')].map(e => e.innerText).join(' || ')");
  t.check('after signing out the computer is off the plan and the offer is back', after.includes('Subscribe or sign in') && !after.includes('Ghost Pro · Pro') && !(await t.js("!!document.querySelector('.procard .pbar')")), after);
  await t.shot('a6-signed-out');

  // Opening the plans again: the account strip is back to the sign-in buttons.
  await t.click('Subscribe or sign in', '.procard button');
  await t.until(`document.querySelectorAll('${dialog} .plan').length === 4`, 15000);
  const strip3 = await t.js(`document.querySelector('${acct}')?.innerText ?? ''`);
  t.check('signed out again, the dialog offers sign-in once more', strip3.includes('Continue with Google') && strip3.includes('Continue with GitHub') && !strip3.includes('Sign out'), strip3);
  await t.js(`document.querySelector('[aria-label="Close plans"]').click()`); await t.sleep(300);
};
