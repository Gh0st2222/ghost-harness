<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { app } from '../lib/store.svelte';
  import type { AccountPoll, AccountView, AuthStart, Plan, PlanList, ProMe } from '../lib/types';
  import Icon from './Icon.svelte';

  let list = $state<PlanList | null>(null);
  let me = $state<ProMe | null>(null);
  let failed = $state('');
  let loading = $state(true);
  let busy = $state('');
  let note = $state<{ bad: boolean; text: string } | null>(null);
  /** While a computer waits for its first plan: the code shown in the browser and the poll that connects it. */
  let wait = $state<{ key: string; code: string; link: string; device: string } | null>(null);
  /** The signed-in account, when there is one. */
  let account = $state<AccountView | null>(app.acct);
  /** Signing in through the browser: the code polled and the page opened for it. */
  let signIn = $state<{ provider: 'google' | 'github'; code: string; url: string } | null>(null);
  /** Paying for the account from this window: the tier and the checkout page opened for it. */
  let pay = $state<{ key: string; url: string } | null>(null);
  let timer: ReturnType<typeof setInterval> | null = null;
  let signTimer: ReturnType<typeof setInterval> | null = null;
  let payTimer: ReturnType<typeof setInterval> | null = null;
  let deadline = 0;
  const stop = () => {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  };
  const stopSign = () => {
    if (signTimer) {
      clearInterval(signTimer);
      signTimer = null;
    }
  };
  const stopPay = () => {
    if (payTimer) {
      clearInterval(payTimer);
      payTimer = null;
    }
  };
  onDestroy(() => {
    stop();
    stopSign();
    stopPay();
  });

  /** Calls the engine without a toast: the dialog itself says what is going on. */
  async function ask<T>(name: string, args: Record<string, unknown> = {}): Promise<T | undefined> {
    try {
      return await invoke<T>(name, args);
    } catch {
      return undefined;
    }
  }

  /** What the account is called: its GitHub username, or its name, or its e-mail. */
  const who = (v: AccountView) => v.user.username || v.user.name || v.user.email || 'your account';
  const initial = (v: AccountView) => who(v).trim().charAt(0).toUpperCase();
  /** What a month of a plan's AI is worth, approximately: "$110+". */
  const worth = (n: number) => `$${Math.round(n).toLocaleString('en-US')}+`;
  const providerName = (p: 'google' | 'github') => (p === 'google' ? 'Google' : 'GitHub');

  /** Takes in what the gateway says about the account. When it has a plan, this computer has joined it by now. */
  async function absorb(view: AccountView | null) {
    account = view;
    app.acct = view;
    const own = view?.subscriptions.find((s) => s.product === 'ghost' && s.usable);
    if (!own) return;
    if (!me) await app.reload();
    const fresh = await ask<ProMe | null>('pro_status', { force: true });
    if (fresh !== undefined) me = fresh;
  }

  async function load() {
    loading = true;
    failed = '';
    const p = await app.do<PlanList>('pro_plans');
    // The account first: with a plan on it, this computer is linked before the plan is read.
    await app.loadAccount();
    account = app.acct;
    const s = await app.do<ProMe | null>('pro_status', { force: true });
    if (s !== undefined) me = s;
    if (account && !me && account.subscriptions.some((x) => x.product === 'ghost' && x.usable)) {
      await app.reload();
      const fresh = await ask<ProMe | null>('pro_status', { force: true });
      if (fresh !== undefined) me = fresh;
    }
    if (account?.device_error) note = { bad: true, text: account.device_error };
    if (p && p.tiers?.length) list = p;
    else failed = "The plans couldn't be loaded. Check your internet connection.";
    loading = false;
  }
  onMount(load);

  function close() {
    stop();
    stopSign();
    stopPay();
    app.plans = false;
  }

  const tiers = $derived(list?.tiers ?? []);
  const here = $derived(me ? tiers.findIndex((t) => t.key === me!.tier_key) : -1);
  const waitingIndex = $derived(wait ? tiers.findIndex((t) => t.key === wait!.key) : -1);
  const waitingPlan = $derived(waitingIndex >= 0 ? tiers[waitingIndex] : undefined);
  const payingIndex = $derived(pay ? tiers.findIndex((t) => t.key === pay!.key) : -1);
  const payingPlan = $derived(payingIndex >= 0 ? tiers[payingIndex] : undefined);
  /** The plan this account has for Ghost, usable or not. */
  const mine = $derived(account?.subscriptions.find((s) => s.product === 'ghost') ?? null);
  const current = (p: Plan) => (me ? me.tier_key === p.key : !!mine && mine.usable && mine.tier_key === p.key);
  const price = (n: number) => `$${Number.isInteger(n) ? n : n.toFixed(2)}`;
  const times = (a: number, b: number) => {
    const r = Math.round((a / b) * 10) / 10;
    return `${Number.isInteger(r) ? r : r.toFixed(1)}×`;
  };
  const requests = (n: number) => (n === 1 ? '1 request at a time' : `${n} requests at once`);
  const computers = (n: number) => `${n} computer${n === 1 ? '' : 's'}`;
  /** What a plan adds to the one before it, like every other plan page people know. */
  function includes(p: Plan, i: number): string[] {
    if (i === 0) return [requests(p.max_parallel), computers(p.devices), 'DeepSeek V4.1 Flash 1214 included', 'Limits for 5 hours, week and month', 'Commercial-use licence'];
    const prev = tiers[i - 1];
    const out = [`${times(p.worth_usd, prev.worth_usd)} the AI usage of ${prev.name}`];
    if (p.max_parallel !== prev.max_parallel) out.push(requests(p.max_parallel));
    if (p.devices !== prev.devices) out.push(computers(p.devices));
    return out;
  }
  function label(p: Plan): string {
    if (current(p)) return 'Current plan';
    if (busy === p.key) return 'Opening…';
    if (!me) return `Get ${p.name}`;
    return here >= 0 && tiers.findIndex((t) => t.key === p.key) > here ? `Upgrade to ${p.name}` : `Switch to ${p.name}`;
  }
  function paused(): boolean {
    return !!me && me.status !== 'active' && me.status !== 'canceled';
  }

  // ---- the account: Continue with Google / GitHub, and paying for the plan the account keeps

  async function signInWith(provider: 'google' | 'github') {
    if (signIn) return;
    note = null;
    const start = await app.do<AuthStart>('account_start', { provider });
    if (!start?.code) return;
    signIn = { provider, code: start.code, url: start.url };
    void app.do('open_link', { url: start.url });
    const until = Date.now() + (start.expires_in || 900) * 1000;
    stopSign();
    signTimer = setInterval(async () => {
      if (!signIn || signIn.code !== start.code) return stopSign();
      if (Date.now() > until) {
        stopSign();
        signIn = null;
        note = { bad: true, text: 'The sign-in took too long. Try again.' };
        return;
      }
      const r = await ask<AccountPoll>('account_poll', { code: start.code });
      if (r === undefined || r.state === 'pending') return;
      stopSign();
      signIn = null;
      if (r.state === 'failed') {
        note = { bad: true, text: r.message };
        return;
      }
      await absorb(r.view);
      const own = r.view.subscriptions.find((s) => s.product === 'ghost' && s.usable);
      if (r.view.device_error) note = { bad: true, text: r.view.device_error };
      else if (own) note = { bad: false, text: `Signed in as ${who(r.view)}. This computer is on your ${own.tier_name} plan.` };
      else note = { bad: false, text: `Signed in as ${who(r.view)}. Pick a plan and it stays with your account on every computer.` };
    }, Math.max(2, start.interval || 2) * 1000);
  }

  function cancelSignIn() {
    stopSign();
    signIn = null;
  }

  async function signOut() {
    if (busy) return;
    busy = 'signout';
    note = null;
    stopPay();
    pay = null;
    await app.signOutAccount();
    busy = '';
    account = null;
    me = null;
    note = { bad: false, text: 'Signed out. This computer left the plan; sign in again at any time.' };
  }

  /** Signed in, no plan yet: the plan is bought for the account, so it stays with it on every computer. */
  async function payFor(p: Plan) {
    busy = p.key;
    const url = await app.do<string>('account_checkout', { tier: p.key });
    busy = '';
    if (!url) return;
    pay = { key: p.key, url };
    void app.do('open_link', { url });
    const until = Date.now() + 15 * 60_000;
    stopPay();
    payTimer = setInterval(async () => {
      if (!pay) return stopPay();
      if (Date.now() > until) {
        stopPay();
        pay = null;
        note = { bad: true, text: 'The checkout took too long. Pick your plan again to get a new one.' };
        return;
      }
      const v = await ask<AccountView | null>('account_status');
      if (v === undefined) return;
      if (v === null) {
        stopPay();
        pay = null;
        account = null;
        app.acct = null;
        note = { bad: true, text: 'Your sign-in ended. Sign in again to continue.' };
        return;
      }
      account = v;
      app.acct = v;
      const own = v.subscriptions.find((s) => s.product === 'ghost' && s.usable);
      if (!own) return;
      stopPay();
      pay = null;
      await absorb(v);
      if (v.device_error) note = { bad: true, text: v.device_error };
      else note = { bad: false, text: `You're in — the ${p.name} plan is on ${who(v)} and this computer is connected. Ghost now uses it for new sessions and whenever you pick one of its models.` };
    }, 3000);
  }

  function cancelPay() {
    stopPay();
    pay = null;
  }

  async function choose(p: Plan) {
    if (busy || current(p) || wait || pay || signIn) return;
    note = null;
    if (me) {
      // Already on a plan: the billing portal (the membership page) is where a higher or lower plan is chosen.
      busy = p.key;
      const url = await app.do<string>('pro_portal', { tier: p.key });
      busy = '';
      if (!url) return;
      void app.do('open_link', { url });
      const up = here >= 0 && tiers.findIndex((t) => t.key === p.key) > here;
      note = {
        bad: false,
        text: up
          ? `The billing portal opens in your browser — choose ${p.name} there to switch. This card updates as soon as you do.`
          : `The billing portal opens in your browser — choose ${p.name} there. A switch to a lower plan takes effect at the end of the period you already paid for.`,
      };
      return;
    }
    if (account) return payFor(p);
    // No plan yet: the code goes to the browser, the customer pays there, and this window connects itself.
    busy = p.key;
    const d = await app.do<{ device_code: string; user_code: string; verification_uri: string; interval: number; expires_in: number }>('pro_begin');
    busy = '';
    if (!d) return;
    const link = `${d.verification_uri}${d.verification_uri.includes('?') ? '&' : '?'}plan=${encodeURIComponent(p.key)}`;
    wait = { key: p.key, code: d.user_code, link, device: d.device_code };
    void app.do('open_link', { url: link });
    deadline = Date.now() + d.expires_in * 1000;
    stop();
    timer = setInterval(async () => {
      if (!wait) return stop();
      if (Date.now() > deadline) {
        stop();
        wait = null;
        note = { bad: true, text: 'The code expired. Pick your plan again to get a new one.' };
        return;
      }
      const r = await app.do<string | null>('pro_poll', { code: wait.device });
      if (r === undefined) {
        stop();
        wait = null;
        note = { bad: true, text: "Ghost couldn't finish connecting. Pick your plan again to retry." };
        return;
      }
      if (r) {
        stop();
        wait = null;
        await joined(p.name);
      }
    }, Math.max(3, d.interval || 5) * 1000);
  }

  async function joined(name: string) {
    await app.reload();
    const fresh = await app.do<ProMe | null>('pro_status', { force: true });
    if (fresh !== undefined) me = fresh;
    note = { bad: false, text: `You're in — the ${name} plan is connected. Ghost now uses it for new sessions and whenever you pick one of its models.` };
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="float card" class:short={!!wait || !!pay} role="dialog" aria-modal="true" aria-label="Ghost Pro plans">
    <header>
      <h2>{wait || pay ? 'Finish in your browser' : 'Upgrade'}</h2>
      <button class="icon close" aria-label="Close plans" onclick={close} autofocus><Icon name="close" /></button>
    </header>

    <div class="scroll">
      {#if wait}
        <div class="waiting">
          <div class="mark big" aria-hidden="true">{#each [0, 1, 2, 3] as n}<i class:on={n <= waitingIndex}></i>{/each}</div>
          <h1>{waitingPlan?.name ?? 'Your plan'}{waitingPlan ? ` — ${price(waitingPlan.price_usd)} a month` : ''}</h1>
          <p class="lead">Choose it on the page that just opened in your browser. The code is already filled in. This window connects itself the moment you're done.</p>
          <div class="code mono" aria-label="Code">{wait.code}</div>
          <p class="small">The page didn't open? <button class="link" onclick={() => app.do('open_link', { url: wait!.link })}>Open it again</button>. The code works for 15 minutes.</p>
          <p class="small pulse">Waiting for you to finish in the browser…</p>
          <button class="btn" onclick={() => { stop(); wait = null; }}>Cancel</button>
        </div>
      {:else if pay}
        <div class="waiting">
          <div class="mark big" aria-hidden="true">{#each [0, 1, 2, 3] as n}<i class:on={n <= payingIndex}></i>{/each}</div>
          <h1>{payingPlan?.name ?? 'Your plan'}{payingPlan ? ` — ${price(payingPlan.price_usd)} a month` : ''}</h1>
          <p class="lead">Finish the payment on the page that just opened in your browser. The plan goes to your account, and this computer connects to it the moment the payment goes through.</p>
          <p class="small">The page didn't open? <button class="link" onclick={() => app.do('open_link', { url: pay!.url })}>Open it again</button>.</p>
          <p class="small pulse">Waiting for your payment…</p>
          <button class="btn" onclick={cancelPay}>Cancel</button>
        </div>
      {:else}
        <div class="hero">
          <p class="kicker">Ghost Pro</p>
          <h1>Plans that grow with your work</h1>
          <p class="lead">Every plan includes DeepSeek V4.1 Flash 1214, one bill and no keys to juggle. Usage is simply three bars — 5 hours, week and month — and each turn says Included in Ghost Pro. Ghost stays free with your own key.</p>
        </div>

        <div class="acct" class:signed={!!account}>
          {#if signIn}
            <span class="pulse">Finish signing in with {providerName(signIn.provider)} in your browser — this window connects itself.</span>
            <span class="grow"></span>
            <button class="link" onclick={() => app.do('open_link', { url: signIn!.url })}>Open it again</button>
            <button class="link" onclick={cancelSignIn}>Cancel</button>
          {:else if account}
            {@const face = app.pic(account.user.picture)}
            <span class="avatar" aria-hidden="true">{#if face}<img src={face} alt="" />{:else}{initial(account)}{/if}</span>
            <span class="who"><b>{who(account)}</b>{#if account.user.email && account.user.email !== who(account)}<small class="mail">{account.user.email}</small>{/if}</span>
            {#if mine && mine.usable}
              <small class="meta">{mine.tier_name} plan · {mine.devices.length} of {mine.limits.devices} computer{mine.limits.devices === 1 ? '' : 's'}</small>
            {/if}
            <span class="grow"></span>
            <button class="link" onclick={signOut}>Sign out</button>
          {:else}
            <span class="why">Sign in so your plan follows your account — one sign-in, every computer.</span>
            <span class="grow"></span>
            <button class="gbtn" onclick={() => signInWith('google')}><svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92a5.06 5.06 0 0 1-2.2 3.32v2.77h3.57c2.08-1.92 3.27-4.74 3.27-8.1z" /><path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z" /><path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18A11 11 0 0 0 1 12c0 1.78.43 3.45 1.18 4.93l2.85-2.22.81-.62z" /><path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z" /></svg>Continue with Google</button>
            <button class="gbtn" onclick={() => signInWith('github')}><svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true" fill="currentColor"><path d="M12 .5C5.65.5.5 5.65.5 12a11.5 11.5 0 0 0 7.86 10.92c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.37-3.88-1.37-.52-1.33-1.28-1.69-1.28-1.69-1.04-.71.08-.7.08-.7 1.15.08 1.76 1.18 1.76 1.18 1.03 1.76 2.7 1.25 3.35.96.1-.75.4-1.25.73-1.54-2.55-.29-5.24-1.28-5.24-5.68 0-1.26.45-2.28 1.18-3.09-.12-.29-.51-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.78 0c2.2-1.49 3.17-1.18 3.17-1.18.62 1.59.23 2.76.11 3.05.74.81 1.18 1.83 1.18 3.09 0 4.41-2.7 5.38-5.26 5.67.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5z" /></svg>Continue with GitHub</button>
          {/if}
        </div>

        {#if note}
          <p class="banner" class:bad={note.bad} role="status">{note.text}</p>
        {:else if paused()}
          <p class="banner bad" role="status">Your plan is {me!.status.replace('_', ' ')}. <button class="link" onclick={() => app.do<string>('pro_portal', { tier: null }).then((url) => url && app.do('open_link', { url }))}>Check billing</button> to keep it running.</p>
        {/if}

        {#if loading}
          <p class="lead pulse">Loading the plans…</p>
        {:else if failed}
          <div class="none"><p>{failed}</p><button class="btn main" onclick={load}>Try again</button></div>
        {:else}
          <div class="grid">
            {#each tiers as p, i (p.key)}
              <article class="plan" class:popular={p.popular} class:current={current(p)} aria-label="{p.name} plan">
                <div class="pills">
                  {#if current(p)}<span class="pill cur">Current plan</span>{:else if p.popular}<span class="pill">Most popular</span>{/if}
                </div>
                <div class="mark" aria-hidden="true">{#each [0, 1, 2, 3] as n}<i class:on={n <= i}></i>{/each}</div>
                <h3>{p.name}</h3>
                <p class="tag">{p.tagline}</p>
                <div class="price"><b>{price(p.price_usd)}</b><small> USD / month</small></div>
                <p class="worth" title="Approximate worth at list prices. How far it goes depends on the size and kind of your tasks.">about {worth(p.worth_usd)} of AI included</p>
                <p class="fine">Billed monthly · Cancel anytime</p>
                <button class="btn {p.popular || current(p) ? 'main' : ''}" disabled={!!busy || current(p) || !!wait || !!pay || !!signIn} onclick={() => choose(p)}>{label(p)}</button>
                <div class="incl">
                  <small>{i === 0 ? 'Everything in Free, and:' : `Everything in ${tiers[i - 1].name}, and:`}</small>
                  <ul>
                    {#each includes(p, i) as line}
                      <li><Icon name="check" size={13} /><span>{line}</span></li>
                    {/each}
                  </ul>
                </div>
              </article>
            {/each}
          </div>
          <p class="foot">*Usage limits apply: in any 5 hours you can use up to 20% of a week's share, in any week up to 50% of a month's, and each month your full allowance. How far your AI goes depends on the size and kind of your tasks.</p>
          <p class="foot">Prices in US dollars. {list?.no_refund} Manage or cancel any time from Manage subscription in your plan card. Where the law gives you a withdrawal right, the service starts immediately at your request and that right ends once it begins.</p>
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 70; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); padding: 22px; }
  .card { position: relative; z-index: 0; width: min(1080px, 100%); height: min(820px, 100%); display: flex; flex-direction: column; padding: 0; overflow: hidden; border-radius: 14px; }
  .card.short { height: auto; max-height: 100%; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 16px 18px 12px 26px; flex: none; }
  header h2 { font-size: 1.15em; font-weight: 650; letter-spacing: -0.01em; }
  .close { margin-top: -2px; }
  .scroll { flex: 1; min-height: 0; overflow-y: auto; padding: 6px 28px 26px; }
  .hero { text-align: center; max-width: 640px; margin: 10px auto 16px; }
  .kicker { color: var(--light); font-size: 0.78em; font-weight: 700; letter-spacing: 0.14em; text-transform: uppercase; margin-bottom: 8px; }
  h1 { font-size: 2em; font-weight: 600; letter-spacing: -0.025em; line-height: 1.12; margin: 0 0 10px; }
  .lead { color: var(--soft); line-height: 1.55; margin: 0 auto; max-width: 600px; }
  .small { color: var(--soft); font-size: 0.93em; margin: 0; }
  .acct { display: flex; align-items: center; gap: 8px 10px; flex-wrap: wrap; border: 1px solid var(--line); background: var(--raise); border-radius: 11px; padding: 8px 12px; margin: 0 0 14px; font-size: 0.95em; color: var(--soft); }
  .acct .grow { flex: 1; min-width: 0; }
  .acct .why { color: var(--soft); }
  .acct .who b { color: var(--text); font-weight: 600; }
  .acct .who .mail { color: var(--faint); margin-left: 7px; font-size: 0.92em; }
  .acct .meta { color: var(--faint); }
  .avatar { width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center; overflow: hidden; background: var(--light-wash); color: var(--light); font-style: normal; font-weight: 650; font-size: 0.82em; flex: none; }
  .avatar img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .gbtn { display: inline-flex; align-items: center; gap: 8px; height: 34px; padding: 0 13px; border-radius: 9px; border: 1px solid var(--line-strong); background: var(--float); color: var(--text); font-weight: 550; font-size: 0.95em; white-space: nowrap; }
  .gbtn:hover { background: var(--hover); }
  .banner { border: 1px solid var(--light-line); background: var(--light-wash); color: var(--text); border-radius: var(--radius); padding: 9px 13px; margin: 0 0 14px; font-size: 0.95em; }
  .banner.bad { border-color: var(--danger); background: transparent; }
  .grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 14px; align-items: stretch; }
  @media (max-width: 980px) { .grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  @media (max-width: 600px) { .grid { grid-template-columns: 1fr; } }
  .plan { display: flex; flex-direction: column; border: 1px solid var(--line-strong); border-radius: 13px; padding: 16px 16px 18px; background: var(--raise); min-height: 100%; }
  .plan.popular { border-color: var(--light-line); }
  .plan.current { border-color: var(--light); box-shadow: 0 0 0 1px var(--light) inset; background: linear-gradient(180deg, var(--light-wash), transparent 46%), var(--raise); }
  .pills { display: flex; gap: 6px; min-height: 22px; margin-bottom: 12px; }
  .pill { display: inline-block; font-size: 0.74em; font-weight: 650; letter-spacing: 0.04em; text-transform: uppercase; padding: 3px 8px; border-radius: 999px; background: var(--light); color: #0d1a15; }
  .pill.cur { background: transparent; color: var(--light); box-shadow: 0 0 0 1px var(--light-line) inset; }
  .mark { display: inline-flex; align-items: flex-end; gap: 3px; padding: 8px 9px; border-radius: 10px; background: var(--float); border: 1px solid var(--line); width: fit-content; margin-bottom: 12px; }
  .mark i { display: block; width: 5px; border-radius: 2px; background: var(--line-strong); }
  .mark i:nth-child(1) { height: 7px; } .mark i:nth-child(2) { height: 11px; } .mark i:nth-child(3) { height: 15px; } .mark i:nth-child(4) { height: 19px; }
  .mark i.on { background: var(--light); }
  .mark.big { margin: 0 auto 14px; padding: 10px 11px; }
  .mark.big i { width: 6px; } .mark.big i:nth-child(1) { height: 9px; } .mark.big i:nth-child(2) { height: 14px; } .mark.big i:nth-child(3) { height: 19px; } .mark.big i:nth-child(4) { height: 24px; }
  h3 { font-size: 1.25em; font-weight: 650; letter-spacing: -0.01em; margin: 0 0 3px; }
  .tag { color: var(--soft); font-size: 0.93em; min-height: 2.7em; margin: 0 0 10px; line-height: 1.4; }
  .price { display: flex; align-items: baseline; gap: 6px; }
  .price b { font-size: 2em; font-weight: 650; letter-spacing: -0.03em; }
  .price small { color: var(--faint); font-size: 0.86em; }
  .worth { color: var(--light); font-weight: 600; font-size: 0.95em; margin: 0; }
  .fine { color: var(--faint); font-size: 0.84em; margin: 2px 0 14px; }
  .plan .btn { width: 100%; height: 36px; border-radius: 9px; font-size: 0.98em; }
  .plan .btn:disabled { opacity: 0.55; }
  .incl { margin-top: 18px; padding-top: 14px; border-top: 1px solid var(--line); }
  .incl small { display: block; color: var(--text); font-weight: 600; font-size: 0.9em; margin-bottom: 5px; }
  .incl ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .incl li { display: flex; gap: 8px; align-items: flex-start; color: var(--soft); font-size: 0.92em; line-height: 1.35; }
  .incl li :global(svg) { color: var(--light); flex: none; margin-top: 2px; }
  .foot { color: var(--faint); font-size: 0.86em; line-height: 1.5; text-align: center; max-width: 800px; margin: 16px auto 0; }
  .foot + .foot { margin-top: 8px; }
  .waiting { max-width: 520px; margin: 26px auto 20px; text-align: center; display: flex; flex-direction: column; align-items: center; gap: 14px; }
  .waiting h1 { font-size: 1.7em; margin: 0; }
  .waiting .btn { width: auto; padding: 0 18px; }
  .code { font-size: 1.9em; letter-spacing: 0.16em; padding: 12px 28px; border: 1px dashed var(--line-strong); border-radius: 12px; background: var(--raise); user-select: all; }
  .none { display: flex; flex-direction: column; align-items: center; gap: 12px; padding: 30px 0; color: var(--soft); }
  .none .btn { width: auto; padding: 0 16px; }
  .link { text-decoration: underline; text-underline-offset: 3px; color: var(--soft); }
  .link:hover { color: var(--text); }
</style>
