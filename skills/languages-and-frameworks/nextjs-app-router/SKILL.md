---
name: nextjs-app-router
description: Build Next.js App Router apps - server and client components, caching, server actions, proxy, async params. Use for Next.js routes, stale pages, hydration or upgrade errors.
---

# Next.js App Router

Checked against Next.js 16.5 (December 2026). Caching has changed in nearly every major version, so most examples you remember are wrong for the version in front of you. Read `package.json` and `next.config.*` first. The installed package holds matching docs in `node_modules/next/dist/docs/`. Search there instead of trusting memory.

## Which caching model?

**`cacheComponents: true` in the config:** nothing is cached unless you say so.

- Cache with `"use cache"` at the top of an async function or component, plus `cacheLife("hours")` and `cacheTag("products")`, both from `next/cache`.
- Everything that isn't cached and waits for data must be inside `<Suspense>`, or you get the "blocking" or "uncached data" error. Put the boundary around the smallest slow part, so that the rest ships as a static shell.
- Inside `"use cache"` you can't call `cookies()` or `headers()`. Read them outside and pass the value as an argument, which makes it part of the key. Arguments must be serialisable.
- `export const dynamic`, `revalidate` and `fetchCache` are errors in this mode. Delete `force-dynamic`, and turn `revalidate = 3600` into `"use cache"` with `cacheLife("hours")`.

**Without it:** pages are rendered at build time unless they use `cookies()`, `headers()`, `searchParams`, an uncached `fetch` with `{ cache: "no-store" }` or `dynamic = "force-dynamic"`. Since 15, `fetch` isn't cached by default, but the page built around it may still be static. This is why "data never updates" appears only in production. Look at the symbols that `next build` prints beside each route: `○` static, `ƒ` dynamic.

After a change, in a server action:

- `updateTag("products")`: the user sees their own change at once
- `revalidateTag("products", "max")`: others get the old version once more while it refreshes. The second argument is required since 16
- `revalidatePath("/products")`: one path

## Server and client components

Components run on the server unless a file starts with `"use client"`. That line marks a border: everything the file imports goes to the browser too. Put it on small leaves (the button, not the page), and pass server components through as `children`.

- Props across the border must be serialisable: no functions except server actions, no class instances.
- Put `import "server-only"` in modules that touch the database or secrets, so that a wrong import fails the build.
- Fetch in the server component that needs the data, straight from the database or service. Calling your own `/api` route from a server component adds a request and loses the session.
- Start independent requests together with `Promise.all`. Awaiting one after another is the most common cause of slow pages. Within one request wrap shared loaders in React's `cache()`.
- Context providers are client components. Make one `providers.tsx` and use it in the layout.

## Async request data

`params`, `searchParams`, `cookies()`, `headers()` and `draftMode()` return promises, and synchronous access is gone in 16:

```tsx
export default async function Page({ params, searchParams }: PageProps<"/blog/[slug]">) {
  const { slug } = await params;
  const { page = "1" } = await searchParams;
  return <Post slug={slug} page={Number(page)} />;
}
```

`PageProps` and `LayoutProps` are global types from `next typegen`. In client components use `useParams()` and `useSearchParams()`, or `use(params)`. `useSearchParams()` needs a `<Suspense>` around it, or the build fails.

## Server actions

An exported function under `"use server"` is a public endpoint that anyone can call with any arguments, even if no button uses it.

1. Check the session and the permission inside each action.
2. Validate the input with a schema. The TypeScript types aren't enforced.
3. Change the data, then update the cache.
4. Return expected problems as values. Thrown errors reach the browser in production only as a generic message.

`redirect()` works by throwing, so call it after the `try` block, not inside. Don't use actions for reading data, since they run one at a time.

`proxy.ts` (called `middleware.ts` before 16) suits redirects, languages and a quick look at a cookie. It isn't a security check: a changed matcher can silently leave routes out. Check access again next to the data.

## Hydration errors

The HTML from the server and the first render in the browser differ. Causes, by frequency:

- `Date.now()`, `Math.random()`, `toLocaleString()` without a fixed locale and zone. Pass the value from the server.
- `typeof window !== "undefined"` or `localStorage` used while rendering. Read it in an effect or with `useSyncExternalStore`.
- Invalid nesting, such as `<div>` in `<p>` or `<a>` in `<a>`.
- A browser extension that changes the page. Try a private window.

`suppressHydrationWarning` is for a single element with a timestamp or a theme attribute, not for a component.

## Smaller traps

- `layout.tsx` isn't rendered again when you move between its pages, so don't check the session only there. `template.tsx` is.
- `error.tsx` must be a client component and doesn't catch errors of the layout beside it. `global-error.tsx` must render `<html>` and `<body>`.
- Every parallel route slot needs a `default.tsx` since 16.
- `next/image`: give `sizes` whenever you use `fill` or a responsive width, or phones load the largest file. Since 16 only quality 75 is allowed unless you list more under `images.qualities`. Remote hosts go into `images.remotePatterns`, as `images.domains` is deprecated.
- `import Link from "next/link"` takes its class directly, with no `<a>` inside. `useRouter` comes from `next/navigation`, not `next/router`.
- `NEXT_PUBLIC_*` values are fixed at build time. One image for staging and production needs them read on the server.
- `next lint` no longer exists. Call ESLint or Biome directly. Turbopack is the default, and a custom `webpack` config makes `next build` fail until you migrate it or pass `--webpack`.

For an upgrade run `npx @next/codemod@canary upgrade latest`, then `npx @next/codemod@canary next-async-request-api .`, and read the diff.

## Check

`next dev` hides caching and most build errors. Always run `next build` and `next start`, then: open the page twice and compare a timestamp, change data and reload as the same and as another user, reload on a deep link, and open it with JavaScript off to see what the server sends. Look at the route list from the build and confirm that each page is static or dynamic as you intended.
