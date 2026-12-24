---
name: svelte-5-components
description: Write Svelte 5 with runes, snippets and SvelteKit, and convert Svelte 4 code. Use for any .svelte file, $state or $effect problems, stores or load functions.
---

# Svelte 5 and SvelteKit

Checked against Svelte 5.63 and SvelteKit 3.7 (December 2026). Look at both versions in `package.json`. A component that uses any rune is in runes mode, where the old syntax is an error. Keep to the style of the file you edit, unless asked to convert.

## Old to new

| Svelte 4 | Svelte 5 |
|---|---|
| `let count = 0` | `let count = $state(0)` |
| `export let title = "x"` | `let { title = "x" } = $props()` |
| `$: double = count * 2` | `const double = $derived(count * 2)` |
| `$: { several lines }` | `$derived.by(() => { ... })`, or `$effect` for side effects |
| `on:click={f}`, `on:click\|preventDefault` | `onclick={f}`, and call `e.preventDefault()` in `f` |
| `createEventDispatcher` | Callback props: `let { onsave } = $props()` |
| `<slot />`, `<slot name="footer" />` | `{@render children?.()}`, `{@render footer?.()}` |
| `<div slot="footer">` | `{#snippet footer()}...{/snippet}` |
| `export let value` with `bind:` | `let { value = $bindable() } = $props()` |
| `$$restProps`, `$$props.class` | `let { class: cls, ...rest } = $props()` |
| `beforeUpdate`, `afterUpdate` | `$effect.pre`, `$effect` |
| `new App({ target })` | `mount(App, { target })` |
| `<svelte:component this={X}>` | `<X />` |
| `class:active={on}` | `class={["card", { active: on }]}` |
| Stores for shared state | `$state` in a `.svelte.ts` file |

`npx sv migrate svelte-5` converts a project. Then search for `run(` and `createBubbler` from `svelte/legacy`, which mark places it couldn't convert properly.

## Reactivity rules that surprise

- `$state` objects and arrays are proxies, so `items.push(x)` and `user.name = "a"` update the page. Class instances, `Map`, `Set`, `Date` and `URL` aren't. Import `SvelteMap`, `SvelteSet` and `SvelteDate` from `svelte/reactivity`, or put `$state` on class fields.
- Destructuring reads once: `let { name } = user` doesn't follow changes. `$props()` is the exception.
- A value passed to a plain function is only its current value. Pass a function: `useThing(() => id)`.
- Large data that you replace as a whole: `$state.raw`.
- For libraries, `structuredClone` or `console.log` use `$state.snapshot(x)`. For debugging use `$inspect(x)`.
- Props are read-only unless `$bindable`. Changing an object that came as a prop warns with `ownership_invalid_mutation`.
- `$derived` can be assigned to since 5.25, which suits optimistic values: it holds until the source changes.

**`$effect` is for the outside world**: canvas, charts, timers, `document.title`. It runs after the DOM is updated, only in the browser, and tracks only what it reads synchronously. Values read after an `await` or in a `setTimeout` aren't tracked. Setting state in an effect that also reads it loops until `effect_update_depth_exceeded`. If you're writing `$effect(() => { b = a * 2 })`, use `$derived`. Read without tracking via `untrack(() => x)`. Return a function to clean up.

For code tied to an element, prefer attachments (5.29) to actions: `<div {@attach (node) => { ...; return cleanup }}>`. They re-run when the state they read changes.

## Shared state

```ts
// cart.svelte.ts
class Cart {
  items = $state<Item[]>([]);
  total = $derived(this.items.reduce((s, i) => s + i.price, 0));
  add = (item: Item) => { this.items.push(item); };
}
export const createCart = () => new Cart();
```

- You can't export a `$state` variable that gets reassigned. Export an object, a class or functions. The file name must contain `.svelte.`.
- With server rendering, a module-level instance is shared by all visitors, and one user's data reaches another. Create it in the root layout and pass it with `createContext` (5.40) or `setContext`.

## SvelteKit

Which file does what:

- `+page.server.ts` `load`: database, secrets, cookies. Data must be serialisable.
- `+page.ts` `load`: runs on the server and again in the browser. For public APIs.
- `actions` in `+page.server.ts`: form posts, with `use:enhance` for no reload. `fail(400, { values, errors })` returns input to the form.
- `+server.ts`: endpoints for other clients.

Traps: independent requests in `load` need `Promise.all`; `await parent()` makes them sequential. `load` re-runs only for what it used, such as `params.id` or `url.searchParams.get("q")`. Check the session in `hooks.server.ts` and again in each action and endpoint, because a layout's `load` doesn't protect the pages' data. `redirect()` and `error()` throw by themselves, so don't put them inside a `try` that catches everything.

Changes in version 3, which older examples get wrong:

- Configuration moved from `svelte.config.js` into `sveltekit({ ... })` in `vite.config.js`.
- `$lib` became `#lib`, declared under `imports` in `package.json`, and imports need the extension: `#lib/foo.js`.
- `$app/stores` is gone: `import { page } from "$app/state"` and `page.url`, without `$`.
- `$app/environment` is `$app/env`. `$env/...` is deprecated in favour of variables declared in `src/env.ts` and imported from `$app/env/private` or `$app/env/public`.
- `base` from `$app/paths` is gone: `resolve("/blog/[slug]", { slug })` and `asset("logo.png")`.
- `error(404, { message, code })` is now `error(404, "message", { code })`. `json()` is deprecated in favour of `Response.json()`.
- `invalidateAll()` is deprecated in favour of `refreshAll()`.

`npx sv migrate sveltekit-3` handles many of these. For a project still on version 2, keep its forms.

`await` in components and remote functions (`query`, `form`, `command` from `$app/server`) are still experimental and need flags. Use them only where the project already has.

## Check

`npx svelte-check --tsconfig ./tsconfig.json` finds type and accessibility problems that `vite build` ignores. Then load the page with a hard reload and by clicking a link, since each takes a different path through `load`. Watch the console for `hydration_mismatch` and `state_referenced_locally`. The latter means you read state once where you wanted it live.
