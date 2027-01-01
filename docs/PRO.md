# Ghost Pro

Ghost is free with your own key: OpenCode, Anthropic, OpenAI, Google, Ollama, LM Studio or any compatible server. **Ghost Pro** is the same app with the AI included: one bill, no keys to juggle, DeepSeek V4.1 Flash 1214 on every plan, and clear usage limits you can see at a glance.

**[See the plans and subscribe →](https://pro.gh0sting.dev/)** — the pricing page of the Ghost Pro gateway.

## Free, and the four plans

| | **Free** $0 | **Starter** $20/mo | **Pro** $50/mo · *Most popular* | **Max** $100/mo | **Max X2** $200/mo |
|---|---|---|---|---|---|
| For | Personal projects, with your own models | Evenings and side projects | Every day | Heavy days, across several projects | Overnight runs and the heaviest days |
| Every feature of Ghost | ✓ | ✓ | ✓ | ✓ | ✓ |
| Your own keys and local models | ✓ | ✓ | ✓ | ✓ | ✓ |
| **AI included / month · approx.** | You bring it | **≈ $110+ worth** | **≈ $290+ worth** | **≈ $590+ worth** | **≈ $1,190+ worth** |
| In any 5 hours | No limits from Ghost | 10% of the month | 10% of the month | 10% of the month | 10% of the month |
| In any week (7 days) | No limits from Ghost | 50% of the month | 50% of the month | 50% of the month | 50% of the month |
| Each month (billing period) | No limits from Ghost | 100% | 100% | 100% | 100% |
| Models | Any you like | DeepSeek V4.1 Flash 1214 included | Same | Same | Same |
| Requests at once | No limits from Ghost | 1 | 2 | 4 | 8 |
| Computers | As many as you like | 1 | 2 | 3 | 5 |
| Commercial-use licence | Personal use only | ✓ | ✓ | ✓ | ✓ |

The paid plans differ **only** in how much AI you get and how much can run at once. Every plan includes **DeepSeek V4.1 Flash 1214**, the same model and the same routing, on every plan. The monthly AI included is worth roughly $110+ on Starter, $290+ on Pro, $590+ on Max and $1,190+ on Max X2 — an approximation based on list prices; how far it goes depends on the size and kind of your tasks.

## How the allowance works

- Your plan includes a monthly amount of AI, shown as simple percentages — never as a running bill. In the app, the plan card (Settings → Account) shows three bars — **5 hours**, **week** and **month** — with the percentage used of each limit, the way other AI services show usage. Each turn that ran on Pro ends with a small line: `Included in Ghost Pro`. Money in dollars appears only for services you pay for yourself: Settings shows **Spent on your own services** (your own API keys and local models), and Ghost Pro turns are not counted there.
- **Three limits**, all checked on the gateway before a call is sent, not in the app:
  - in any rolling **5 hours**: up to 20% of the weekly allowance (= 10% of the monthly allowance),
  - in any rolling **7 days**: up to 50% of the monthly allowance,
  - in the **billing period**: up to the full monthly allowance.
- **A call can never overshoot.** Before a call is forwarded, the gateway reserves its worst case and caps its output tokens so the call fits what is left of the tightest limit. Near a limit the last answers get shorter; at the limit the request is refused with a message that says which window is full and when it frees up.
- **When AI pauses,** Ghost itself keeps working: switch the model to one of your own services any time (the free path never changes).
- **Usage does not roll over:** unused allowance is not credited, refunded or moved to the next month.

### A worked example (Starter)

Of your monthly allowance, any 5 hours may use at most **10%** of it (20% of a week's share) and any week at most **50%**. On the 10th the week is **85% used**, the last 5 hours **83% used**, and the month **53% used**. A new call arrives:

| Limit | Used | Left |
|---|---|---|
| 5 hours | 83% | **17%** |
| Week | 85% | 15% |
| Month | 53% | 47% |

The tightest is the 5-hour limit: 17% of it. The gateway reserves the call's worst case and caps its output tokens so the whole call fits in what is left of that limit; the answer comes back shorter than usual. A call that would need more than that (fewer than 256 output tokens fit) is refused before it is sent: the app says the 5-hour limit is full and when it frees up — the oldest usage in the window drops out five hours after it was made. Calls running in parallel count too: each holds its worst case until the gateway settles it on the real bill.

## Paying, cancelling, refunds

- Payments and invoices are handled by our payment provider. **Manage subscription** in the plan card opens the billing portal: change plan, update the card, see invoices, cancel.
- **Upgrades** (for example Pro → Max) apply at once: the new allowance applies to the current month and what you already used counts against it.
- **Downgrades** and **cancellation** take effect at the end of the paid period. Cancelling stops the next renewal; the plan stays active until then.
- **All payments are non-refundable**, the same as Claude and other AI providers. Where consumer law gives a withdrawal right (for example in the EU or UK), you ask for the service to start immediately and the right of withdrawal ends once it has begun.
- **Failed payments and chargebacks pause the plan at once** until the matter is settled.

## Connecting

**Signing in (Google or GitHub).** At the top of the plans dialog, **Continue with Google** or **Continue with GitHub** opens the provider's sign-in page in your browser and signs Ghost in when you come back — nothing to copy. With an account the plan belongs to it: pick a plan while signed in and the checkout opens directly; when the payment goes through, the plan lands on your account and this computer connects itself. Every computer where you sign in to the same account joins the plan the same way, up to the plan's computers (1, 2, 3 or 5). The dialog shows "Signed in as … · Pro plan · 1 of 2 computers", and the plan card in Settings shows the account's email and **Sign out**. Google and GitHub logins with the same verified email are one account. Ghost only receives your name, email and profile picture.

**Paying without an account.** The same dialog works signed out: pick a plan, Ghost shows a code and opens the checkout page in your browser with that plan marked and the code already filled in. Pay there, and Ghost connects itself as you come back. Nothing else to copy.

**First computer.** Settings → Account → Ghost Pro → **Subscribe or sign in** opens the Ghost Pro plans inside Ghost: four cards side by side — Starter, Pro, Max and Max X2 — with the price, what each one includes and what it adds to the plan before it. Pick one: Ghost shows a code and opens the checkout page in your browser with that plan marked and the code already filled in. Pay there, and Ghost connects itself as you come back. Nothing else to copy.

**Changing plans.** With a plan, the same screen opens from **Upgrade** (on Max X2 the button says **Plans**) in the plan card. Pick the plan you want: the billing portal opens in your browser, where you switch to it. A higher plan applies at once and usage carries over; a lower plan takes effect at the end of the period you already paid for. The card updates as soon as the payment provider confirms, and the plan you are on is marked as the current one.

**Another computer.** On a computer that already has Pro: Settings → plan card → **Add a device** gives a code valid for 10 minutes. On the new computer: Settings → Account → Ghost Pro → **I use Pro on another device** → type the code. Each plan covers as many computers as its tier allows (1, 2, 3 or 5).

**Lost every computer?** Contact the owner from the email on your payment receipt; your next computer can be linked to the same subscription.

**Disconnecting.** **Manage subscription** is for billing (change plan, card, invoices, cancel). Signed in with an account, **Sign out** ends the session, frees this computer's place in the plan and stops using the plan here; sign in again to come back. Without an account, **Disconnect** in the Pro service's own panel signs this computer out of Pro without cancelling the subscription, and revoking the device key on the gateway ends it for good.

## Privacy

Pro requests pass through the Ghost Pro gateway to the model provider. The gateway keeps **usage in dollars**: model, token counts, cost, request id and time. It **never stores or logs your prompts, messages, answers or tool output**, and the owner's model key never reaches the app. The free path (your own key or a local model) does not touch the gateway at all.

## Licence

Every Ghost Pro plan includes a commercial-use licence for the person named on the subscription, on the plan's computers: **Free for personal use. Pro for work.** See the [licence](../LICENSE.md) for the full terms and [commercial use](../COMMERCIAL.md) for everything else.

## Questions

- **Why pay when Ghost is free?** The app stays free with your own key. Pro puts the AI on one bill: no key, no top-up, DeepSeek V4.1 Flash 1214 included, with your usage shown as simple percentages.
- **Can I still use OpenCode, OpenAI, Ollama or my own server with Pro?** Yes. Pro is one more service in the list; switch models in the middle of a session whenever you like.
- **Which models do I get?** DeepSeek V4.1 Flash 1214, on every plan. One model, no tiers of models.
- **What happens when my AI runs out?** AI on Pro pauses until the window resets (the message says when). Upgrade for more, or carry on with your own key.
- **Do you keep my prompts?** No. Usage is stored in dollars only.
- **How do I cancel?** Settings → plan card → Manage subscription. Cancelling stops the next renewal; the plan runs to the end of the period.
- **Refunds?** None — same as Claude and other AI providers.
- **How do I use Pro on several computers?** Add a device (above). Up to the plan's device count.

The gateway is run by the owner and shared with PullPatrol Pro. Questions about billing or the plans: open an issue or write from the email on your payment receipt.
