---
name: typescript-types
description: Type TypeScript strictly without any or casts, and set up tsconfig for current versions. Use for type errors, generics, tsconfig, module resolution or validating outside data.
---

# TypeScript types and settings

Checked against TypeScript 7.1 (December 2026). Look at the installed version first: `npx tsc -v`. TypeScript 7 is the compiler rewritten in Go. The type system is that of 6, but old options are gone.

## Settings

A tsconfig that works for new code:

```jsonc
{
  "compilerOptions": {
    "target": "es2023",
    "module": "nodenext",              // Node or a library
    // "module": "preserve",           // when Vite or another bundler builds it
    "types": ["node"],
    "rootDir": "./src",
    "outDir": "./dist",
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "verbatimModuleSyntax": true,
    "erasableSyntaxOnly": true,        // when Node or a bundler only strips the types
    "skipLibCheck": true
  },
  "include": ["src"]
}
```

What changed in 6, and became an error in 7:

- `types` is now `[]` by default. `Cannot find name 'process'` or `'describe'` means: add `"node"` or your test runner to `types`.
- `rootDir` is now the folder of the tsconfig. If output lands in `dist/src/index.js`, set `rootDir`.
- `strict` is on by default.
- Removed: `baseUrl`, `moduleResolution: "node"` and `"classic"`, `target: "es5"`, `outFile`, `module: "amd"`, `"umd"` and `"none"`, `esModuleInterop: false`. For path aliases write the prefix into `paths`: `"@app/*": ["./src/app/*"]`.
- `import x from "./a.json" assert {...}` is now `with { type: "json" }`.

With `nodenext`, relative imports need the extension of the output: `./util.js` for `util.ts`. If you want to write `./util.ts`, set `rewriteRelativeImportExtensions`.

7.0 had no API for other programs, and 7.1's is different from the old one. Tools that import `typescript`, such as typescript-eslint, may still need version 6 beside it. The official way is two aliases in `devDependencies`: `"typescript": "npm:@typescript/typescript6@^6.0.2"` for the tools and `"@typescript/native": "npm:typescript@^7.0.2"` for `tsc`.

## Data from outside

`JSON.parse`, `fetch().json()`, `localStorage`, `process.env`, form data and database rows have no type until you check them. `as User` is a claim, not a check. Parse at the edge with the schema library the project has, and derive the type from the schema:

```ts
const User = z.object({ id: z.string(), email: z.email(), age: z.number().optional() });
type User = z.infer<typeof User>;
const user = User.parse(await res.json());
```

Zod 4 differs from 3: `z.email()`, `z.uuid()` and `z.url()` replace `z.string().email()`; `z.strictObject` and `z.looseObject` replace `.strict()` and `.passthrough()`; `z.record` needs two arguments; `{ error: "..." }` replaces `message`; `z.enum(MyEnum)` replaces `nativeEnum`; `z.treeifyError(err)` replaces `.format()`; read `err.issues`, not `err.errors`.

## Getting rid of `any` and `as`

| Situation | Instead |
|---|---|
| Unknown input | `unknown`, then narrow |
| Object literal should match a type but keep its exact values | `satisfies`: `const routes = {...} satisfies Record<string, Route>` |
| Fixed list and its type | `const roles = ["admin", "user"] as const; type Role = typeof roles[number]` |
| Variants of an object | Union with a `kind` field, not many optional fields |
| Filter out missing values | `items.filter(x => x !== undefined)` is understood since 5.5 |
| Own check | `function isUser(x: unknown): x is User`. The compiler believes it, so test it |
| Element may be missing | Handle it. `!` only with a comment that says why |
| Ids of different things mixed up | Brand: `type UserId = string & { readonly __brand: "UserId" }` |

To make sure a union is handled completely, end the `switch` with `default: x satisfies never; throw new Error(...)`.

When a type error resists, don't cast at the place where it shows. Hover up the chain until the first type that's wider than you expected, usually an array literal, a `let`, a returned object without annotation or an untyped dependency. Fix it there.

## Generics

- A type parameter that occurs only once in a signature does nothing. Use the constraint directly.
- Let callers infer. If they must write `f<A, B>()`, reorder so inference works, or use `NoInfer<T>` for the parameter that shouldn't count.
- `const T` keeps literals: `function route<const T extends string>(path: T)`.
- `Omit` and `Pick` on a union collapse it. Distribute it: `T extends unknown ? Omit<T, K> : never`.
- Three nested conditional types are the limit of what others can maintain. A code generator or plain overloads are often better.
- `Object.keys(x)` returns `string[]` on purpose, since the object may have more keys at run time.

## Habits to drop

- `enum`: Node's type stripping rejects it, as it does parameter properties and namespaces with code. Use a const object or a union of strings.
- `interface IUser`, `Function`, `Object`, `{}` as a type for "any object". `{}` accepts every non-null value, so use `Record<string, unknown>`.
- `import { type A }` for types only: write `import type { A }`, or the empty import stays and runs the module.
- `private` in new classes: `#field` is truly private. Follow the project.
- `// @ts-ignore`: use `// @ts-expect-error reason`, which reports itself when it becomes unnecessary.
- `ts-node`: Node 24 and later run `.ts` files directly, without checking types. For CI you still need `tsc --noEmit`.

## Check

Run `npx tsc --noEmit -p .` for each tsconfig, as the root one often lists only references (then `npx tsc -b`). Vite, esbuild, SWC and Node remove types without checking, so a build that passes says nothing about types.

Then search the change for `as `, `any`, `!.` and `@ts-`. For a complex type, add a test that fails to compile when it goes wrong: a `// @ts-expect-error` line above a wrong call.
