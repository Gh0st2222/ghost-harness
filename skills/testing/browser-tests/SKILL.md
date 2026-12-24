---
name: browser-tests
description: Write Playwright end-to-end tests that stay stable - locators, sign-in state, network control, traces. Use for tests that drive a real web page or replacing Cypress or Selenium.
---

# Browser tests with Playwright

Checked against Playwright 1.66 (December 2026). Use the runner `@playwright/test`, not the bare library with another runner. If the project has Cypress and it works, stay with it unless asked to move.

## What belongs here

The few paths that would hurt most if broken: sign up, sign in, the main task, paying. Around 5 to 30 tests for a normal product. Rules and variations go to faster tests below.

Each test stands alone: it creates its own data, preferably through the API, and doesn't need another test to run first.

## Finding elements

In this order:

1. `page.getByRole("button", { name: "Save" })`
2. `page.getByLabel("Email")` for fields
3. `page.getByText(...)` for content
4. `page.getByTestId(...)` when there's no stable text
5. CSS, only for things without meaning. Never `div:nth-child(3) > span`, never XPath.

If a role doesn't find it, the page often has an accessibility fault: a `div` as a button, a field without a label. Fix the page.

Strings match parts and ignore case, so `name: "Save"` also finds "Save as". Use `exact: true`. When several match, narrow by region instead of taking `.first()`:

```ts
const row = page.getByRole("row").filter({ hasText: "INV-1042" });
await row.getByRole("button", { name: "Delete" }).click();
```

Write tests against the real page. Open it, or run `npx playwright codegen <url>`, instead of guessing texts from the source.

## Waiting

Actions wait until the element is visible, stable and enabled. Assertions repeat until they're true. So there are few reasons to wait by hand:

| Don't | Do |
|---|---|
| `page.waitForTimeout(2000)` | `await expect(page.getByText("Saved")).toBeVisible()` |
| `waitForLoadState("networkidle")` | Wait for the content you need. Polling and analytics keep the network busy |
| `expect(await el.textContent()).toBe("3")` | `await expect(el).toHaveText("3")`. The first checks only once |
| `if (await el.isVisible())` | Know the state. `isVisible` answers immediately, so the branch is random |
| `click({ force: true })` | Find out what covers it. The user can't click there either |
| `waitForSelector`, `page.$`, `page.click("...")` | Locators |

For the result of a click, start listening first:

```ts
const saved = page.waitForResponse(r => r.url().includes("/api/orders") && r.request().method() === "POST");
await page.getByRole("button", { name: "Order" }).click();
expect((await saved).status()).toBe(201);
```

Every Playwright call needs `await`. The lint rule `@typescript-eslint/no-floating-promises` finds the missing ones, which are the most frequent cause of odd failures.

A click that does nothing right after loading means that the page isn't hydrated yet. Wait for a sign of that which the page itself gives, such as the button becoming enabled.

## Sign-in

Sign in once in a setup project and reuse the state:

```ts
// auth.setup.ts
setup("sign in", async ({ page }) => {
  await page.goto("/login");
  await page.getByLabel("Email").fill(process.env.E2E_USER!);
  await page.getByLabel("Password").fill(process.env.E2E_PASSWORD!);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByRole("button", { name: "Account" })).toBeVisible();
  await page.context().storageState({ path: "playwright/.auth/user.json" });
});
```

Ignore that file in git. If tests change server-side state of the account, use one account per worker (`testInfo.parallelIndex`), or they disturb each other.

## Configuration

```ts
export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  use: { baseURL: "http://localhost:4173", trace: "on-first-retry", screenshot: "only-on-failure" },
  webServer: { command: "npm run build && npm run preview", url: "http://localhost:4173", reuseExistingServer: !process.env.CI },
  projects: [
    { name: "setup", testMatch: /.*\.setup\.ts/ },
    { name: "chromium", use: { ...devices["Desktop Chrome"], storageState: "playwright/.auth/user.json" }, dependencies: ["setup"] },
  ],
});
```

Test the production build, not the development server. Add WebKit and a phone size for the main path.

## Network

Use your own back end with test data. Replace only services you don't control, with `page.route("**/api.stripe.com/**", r => r.fulfill({ json: {...} }))`. Register the route before `goto`. Use `route.abort()` and status 500 to test the error states, which nobody sees by hand. If requests bypass `page.route`, a service worker is answering: set `serviceWorkers: "block"`.

For time-dependent pages use `page.clock.install({ time })`.

## When a test fails

1. Open the trace first: `npx playwright show-trace trace.zip`. It has the page before and after each step, the console and the network. Guessing from the error message wastes rounds.
2. Locally use `npx playwright test --ui`, or `--debug` for one test.
3. "strict mode violation" lists all matches: narrow the locator.
4. "element is not stable" or "intercepts pointer events" names what's in the way, usually an animation, a cookie banner or a toast.
5. Passes locally and fails on CI: compare viewport, time zone (`use: { timezoneId, locale }`), fonts and number of workers.

On CI install with `npx playwright install --with-deps chromium`, and upload `playwright-report` even when the job fails.

## Check

Run the new tests with `--repeat-each 10 --retries 0`. Then break the feature in the product and see them fail for the right reason. A test that takes more than about 20 seconds usually prepares through the interface what an API call could do.
