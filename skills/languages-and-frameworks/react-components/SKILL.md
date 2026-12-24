---
name: react-components
description: Write React 19 components - state, effects, refs, forms, Suspense, the compiler. Use for React components or hooks, extra renders or effect loops. For App Router files use nextjs-app-router.
---

# React components

Checked against React 19.3 (September 2026). Read `package.json` for the version, the framework, and whether `babel-plugin-react-compiler` or `reactCompiler: true` is present.

## Where state lives

Ask in this order, and stop at the first yes:

1. Can it be calculated from props or other state? Then calculate it while rendering. Don't store it.
2. Does the URL describe it (filter, tab, page, selected id)? Put it in the URL.
3. Does it come from a server? Then it's a cache. Use the project's data library or framework loader, not `useState` plus `useEffect`.
4. Does only one component need it? `useState` there.
5. Do siblings need it? Move it to their closest common parent.
6. Do distant parts need it? Context for things that change rarely, the project's store for the rest.

Several booleans that exclude each other (`isLoading`, `isError`, `isDone`) are one `status` value.

## Effects

An effect connects to something outside React: a subscription, a timer, a browser API, a widget that isn't React. Most others are mistakes:

| Effect that… | Instead |
|---|---|
| computes state from props | Compute during render |
| resets state when a prop changes | `<Editor key={docId} />` |
| reacts to a click via state | Do it in the event handler |
| tells the parent about a change | Call `onChange` in the handler that changed it |
| fetches data | Loader, data library, or `use` with Suspense |
| subscribes to a store | `useSyncExternalStore` |

If you do need one:

- Return a cleanup. In development React runs effects twice to expose missing ones. Fix the cleanup instead of adding a `hasRun` ref.
- List all dependencies. An object or function created during render changes every time and causes an endless loop. Move it into the effect or outside the component.
- To read the latest value without re-running, use `useEffectEvent` (19.2). It may only be called from effects, and isn't listed as a dependency.
- Fetching by hand needs an `AbortController` in the cleanup, or an old answer overwrites a new one.

## What changed in 19

- `ref` is an ordinary prop. `forwardRef` isn't needed any more. A ref callback may return a cleanup function, so an arrow that implicitly returns a value is a type error: write `ref={el => { map.set(id, el); }}`.
- `<Context value={x}>` replaces `<Context.Provider>`.
- `use(promise)` and `use(context)` may be called inside conditions. The promise must come from outside, or be cached. One created during render suspends forever.
- `<title>`, `<meta>` and `<link>` can be rendered anywhere and move to the head.
- `defaultProps` and `propTypes` on function components are ignored. Use default parameters and TypeScript.
- `useRef()` needs an argument: `useRef<HTMLDivElement>(null)`.
- `<ViewTransition>` (19.3) animates what changes inside `startTransition`, and `<Activity mode="hidden">` (19.2) hides a part and keeps its state.

Forms:

```tsx
const [state, action, pending] = useActionState(async (prev: State, form: FormData) => {
  const result = await save(form);
  return result.ok ? { error: null } : { error: result.message };
}, { error: null });

<form action={action}>
  <input name="title" defaultValue={title} required />
  <button disabled={pending}>Save</button>
  {state.error && <p role="alert">{state.error}</p>}
</form>
```

After an action succeeds, React resets uncontrolled fields. If the user must keep typing after an error, return the values and pass them as `defaultValue`. `useFormStatus` works only in a component inside the form, not in the one that renders it. `useOptimistic` shows the expected result, and falls back by itself if the action fails.

## Rendering

- With the React Compiler, don't write `useMemo`, `useCallback` or `memo` for speed. Without it, add them only where the profiler shows a need, and then for the whole chain, since one unstable prop undoes a `memo`.
- Before memoising, move state down into the part that uses it, or pass the expensive part as `children`.
- Keys: stable ids. An index is wrong as soon as items can move, be deleted or hold state. `Math.random()` remounts everything on each render.
- Never define a component inside another one. It's a new type on each render, so its state and focus are lost. An input that loses focus after each letter is this bug.
- `{count && <List />}` shows `0`. Write `{count > 0 && ...}`.
- State updates are applied later. Several in a row need `setN(n => n + 1)`. Arrays and objects must be replaced, not changed.
- An input changing from `undefined` to a value switches from uncontrolled to controlled. Start with `""`.
- Slow list while typing: `useDeferredValue(query)`, or `startTransition` around the slow update.
- Put an error boundary around each independent part. It doesn't catch errors from event handlers or timers.

## Component design

- Prefer `children` and slots to props such as `headerText`, `headerIcon` and `showHeader`.
- Controlled or uncontrolled, not half of each: `value` with `onChange`, or `defaultValue`.
- Pass native attributes on: `function Button({ className, ...props }: ComponentProps<"button">)`.
- Extract a hook when logic is reused or can be named, not to make a file shorter.
- `React.FC`, class components and `import React from "react"` for JSX are old habits.

## Check

Run `eslint` with `eslint-plugin-react-hooks` 7, whose recommended set includes the compiler's rules. Don't disable `exhaustive-deps`. A warning there is nearly always a real bug.

Then use the page: type fast, switch between two items quickly, submit twice, go back, and watch the console in development for key, hydration and act warnings. For speed, record in the React DevTools profiler and look at why each component rendered.
