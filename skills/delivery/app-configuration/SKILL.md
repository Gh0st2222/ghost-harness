---
name: app-configuration
description: Design settings for a service or app - sources, precedence, validation, defaults, user files. Use for env vars, config files, feature settings or a setting that is missing in production.
---

# Settings for a service or app

## Does it need to be a setting?

Only if two installations need different values, or somebody must change it without a new version. Everything else is a constant in the code with a good name. Each setting doubles the states nobody tests. Three kinds that belong in different places:

| Kind | Example | Place |
|---|---|---|
| Differs per environment | Database address, keys, log level, port | Environment variables or a mounted file |
| Preference of the user | Theme, language, folder | A file in their profile, changed in the app |
| Behaviour changed while running | Feature on for 10%, limit per customer | Database or flag service |

## For a service

One module reads, checks and freezes everything at the start. Nothing else touches the environment.

```ts
import * as z from "zod";

const Env = z.object({
  NODE_ENV: z.enum(["development", "test", "production"]),
  DATABASE_URL: z.url(),
  PORT: z.coerce.number().int().min(1).max(65535).default(3000),
  REQUEST_TIMEOUT_MS: z.coerce.number().int().positive().default(10_000),
  SIGNUPS_OPEN: z.stringbool().default(true),
  STRIPE_KEY: z.string().min(1),
});

const parsed = Env.safeParse(process.env);
if (!parsed.success) {
  console.error("Invalid configuration:\n" + z.prettifyError(parsed.error));
  process.exit(1);
}
export const config = Object.freeze(parsed.data);
```

In Python `pydantic-settings`, in .NET `ValidateDataAnnotations().ValidateOnStart()`, in Rust `serde` with `figment` or `config`, in Go a struct plus a check function.

- **Everything from the environment is text.** `Boolean("false")` and `bool("0")` are true. In Zod use `z.stringbool()`, not `z.coerce.boolean()`. An empty variable (`X=`) is set, and not the same as missing. Decide what it means.
- **Report all errors at once,** with the names, never with the values.
- **Defaults** only where they're right in production as well, or harmless. A missing `DATABASE_URL` must stop the start, not quietly lead to `localhost`. A missing key must not fall back to a development key.
- **Switches describe behaviour, not places.** `SEND_EMAILS=false` instead of `if (env === "staging")` in twelve files.
- Units in the name: `TIMEOUT_MS`, `MAX_UPLOAD_MB`.
- Related values as one: `DATABASE_URL` instead of five that may not fit together.
- `.env.example` lists every variable with a comment. A test compares it with the schema, or it's out of date within a month.

At the start log the effective settings, with secrets shown as `set` or `missing`. This one line answers most cases of "works here, not in production".

## Precedence

From strong to weak, and documented: command line, environment, local file, project or user file, built-in defaults. Tell users where a value comes from: `myapp config --show-origin`. When objects are merged, decide on lists: replace is easier to understand than append.

## Files of users

- Place: `%APPDATA%\Vendor\App\config.json` for settings that may follow the user, `%LOCALAPPDATA%` for the rest. On Linux `$XDG_CONFIG_HOME`, on macOS `~/Library/Application Support`. For developer tools a file in the project folder, searched upward.
- Format: TOML or JSON with comments if people edit it by hand, JSON if only the program writes. YAML has pitfalls: `no` becomes false in many parsers, `1.10` becomes 1.1, and indentation breaks things.
- **Save only values that differ from the default.** Otherwise a better default never reaches existing users.
- Store a `version`, and convert older files step by step. Keep unknown keys when saving, since they may come from a newer version.
- A damaged file must not prevent the start. Rename it to `config.broken.json`, start with defaults, and say so.
- Write to a temporary file and replace, so that a crash leaves the old one intact.
- Unknown or misspelled keys: warn with a suggestion ("`tiemout` is unknown, did you mean `timeout`?"). Silence costs users hours.
- Offer a JSON Schema via `$schema`, and editors complete and check by themselves.
- Reload while running only if it's useful. Then check the new file completely, and take over all of it or nothing.

## Front ends

Values in a browser bundle are fixed when it's built, and public. For one build in several environments let the server deliver them: a small `/config.json`, or a `<script>` with data in the HTML. No secrets there.

## Feature switches

Each one has an owner and a date when it goes. Default off, and evaluated in one place per request, so that a user doesn't see half of it. For a percentage, use a hash of user id **and** switch name, or the same 10% get every experiment. After the rollout, remove the switch and the old path.

## "Works here, not in production"

1. Print the effective configuration in both places (without secrets), sort and compare.
2. Is the variable there in the running process, not just in the interface of the platform? Changes often need a restart or new deployment.
3. Read when building or when starting? `NEXT_PUBLIC_*`, `VITE_*` and Docker `ARG` are fixed at the build.
4. Quotation marks, a space or a line break at the end. `docker run --env-file` keeps quotes as part of the value, `node --env-file` and Compose remove them. Print the length.
5. Precedence: a variable set in the system beats the `.env` file in most libraries.
6. Upper and lower case: no difference on Windows, a difference on Linux.
7. `$` in a password gets replaced by the shell or by Compose (write `$$` there).

## Check

- Start with an empty environment: one clear message naming everything that's missing.
- Set each value wrongly once (`PORT=abc`, `SIGNUPS_OPEN=maybe`).
- Search the code for `process.env`, `os.environ` and `Environment.GetEnvironmentVariable` outside the configuration module.
- For user files: start with a missing, an empty, a damaged and an old one, and one with an extra key. After saving, the extra key is still there.
