---
name: secrets-handling
description: Keep API keys and passwords out of code, logs, builds and git, and respond to a leaked one. Use for .env files, credentials, key storage in apps or a committed key.
---

# Keys and passwords in projects

## If one has leaked

Order matters. Removing it from the code comes last, since copies already exist.

1. **Revoke or rotate it at the provider now.** Bots find keys in public repositories within minutes. If the running system needs it, create the new one first, deploy it, then switch off the old. When abuse is likely, revoke at once and accept the outage. This is the user's action or needs their go-ahead. Tell them straight away, with the link to the page.
2. **Look at what it could do and what was done with it:** the provider's usage log, bills, new users or keys created with it, access to data.
3. **Search for other copies:** history, branches, forks, CI logs, build output, container images, chat, tickets.
4. **Clean up:** remove it from the current code and read it from the environment. Rewriting the history (`git filter-repo --replace-text`) changes every commit id and forces everyone to clone again. After rotation it's usually unnecessary. Suggest it, and don't do it unasked. On GitHub old commits stay reachable by their id and through forks and pull requests anyway.
5. **Close the gap:** the scan described below.

Never repeat the value in your answer, a commit message, a ticket or a test. Name it by its type and last four characters.

## What counts as secret

| Secret | Not secret |
|---|---|
| Database addresses with password, private keys, signing keys, webhook secrets | Public keys, client ids |
| Stripe `sk_`, service role keys, AI provider keys | Stripe `pk_`, Supabase publishable key, Firebase web configuration (which are safe only if the access rules are) |
| Session cookies, refresh tokens, `.npmrc` with a token | Sentry DSN |

**Everything delivered to users is public:** browser code, mobile apps, desktop programs. A key in an `.exe` or a bundle is found with a text search. Variables beginning with `VITE_`, `NEXT_PUBLIC_`, `PUBLIC_` or `EXPO_PUBLIC_` are written into the bundle. If the program needs a paid service, send the request through your own server, which checks the user and limits the use, or let users enter their own key.

## In development

- `.env` in `.gitignore` **before** the first commit, plus `.env.example` with names and harmless values. If a file is already tracked, `.gitignore` does nothing: `git rm --cached .env`.
- Different keys for development and production, with the fewest rights and a spending limit.
- Read them in one place at the start, and stop with the name of the missing one, not with its value.
- No default in the code such as `SECRET || "dev-secret"`. In production it works unnoticed, and everyone knows it.
- For teams, a password manager with a command line (`op run --env-file=.env -- npm start`) is better than files sent by chat.

On the command line, arguments are visible to other processes and stay in the history. Pass secrets through standard input or the environment. PowerShell stores its history in the file named by `(Get-PSReadLineOption).HistorySavePath`.

## On a user's computer

Use the system's store, not a JSON file:

| | |
|---|---|
| Windows | Credential Manager, or DPAPI (`ProtectedData.Protect`, scope `CurrentUser`) |
| macOS, Linux | Keychain, Secret Service |
| Any, from code | `keyring` (Python, Rust), `safeStorage` in Electron, with the async methods in current versions |

These protect against other users and copied disks, not against programs running as the same user. Say so honestly. Encrypting with a key that's in the same program adds nothing.

Show only the end of a stored key in the interface, use a password field for entering it, and leave it out of exports, crash reports and copies to other devices.

## On servers and CI

- Best of all is no lasting secret: OIDC from GitHub Actions to the cloud or to npm and PyPI, and roles for machines.
- Otherwise the platform's secret store. Environment variables are acceptable, but they appear in crash reports and are inherited by child processes. Files mounted at run time are a little better.
- In Docker never `ARG` or `ENV` for secrets, since `docker history` shows them. Use `RUN --mount=type=secret,id=npm`.
- CI masks exact values in logs, not encoded or shortened ones. Don't print the environment or use `set -x`.
- Workflows for pull requests from forks mustn't receive secrets. `pull_request_target` together with a checkout of the foreign code gives them away, which is why `actions/checkout` refuses it now unless `allow-unsafe-pr-checkout` is set. Don't set it.

## Out of logs

Remove `authorization`, `cookie`, `password`, `token` and `*_key` in the logger itself, for example with `redact` in pino, not at every call. Watch complete request dumps, URLs with `?token=`, errors of HTTP clients that contain the request, and database addresses in error messages. In code, wrap secrets in a type whose text form is hidden: `SecretStr` in Pydantic, `secrecy` in Rust.

## Rotation

Make it possible from the beginning: accept two keys at the same time, the new one for signing and both for checking. Store an identifier with everything signed or encrypted. A key nobody dares to change is a risk of its own. Compare secrets in constant time: `crypto.timingSafeEqual`, `hmac.compare_digest`.

## Find what's there

```powershell
gitleaks git --redact .          # the whole history
gitleaks dir --redact .          # files as they are
git log --all --oneline -- .env '*.pem' '*.pfx'
git ls-files | Select-String '\.env($|\.)|\.pem$|\.pfx$|\.key$|id_rsa'
```

If gitleaks isn't installed, search for typical beginnings: `sk_live_`, `ghp_`, `github_pat_`, `AKIA`, `xox`, `-----BEGIN`, `eyJhbGciOi`. For the build result search the output folder too. Turn on push protection on GitHub, and add the scan before each commit or to CI. A key in a test file or example may be real. Check with the user before calling it harmless, and never try it out against the service.

## Check

- A fresh clone starts with `.env.example` copied, or says exactly what's missing.
- The scan finds nothing, or only entries that have been explained.
- Search the finished bundle, installer or image for the first characters of each key.
- Provoke an error with a secret in the request, and read the log.
