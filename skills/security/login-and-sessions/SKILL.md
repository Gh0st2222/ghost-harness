---
name: login-and-sessions
description: Build sign-in safely - password hashing, sessions, tokens, OAuth, passkeys, resets, rate limits. Use for login, sign-up, "remember me" or password reset. For who may do what use permission-checks.
---

# Sign-in and sessions

First question: does the framework or an established library already do this (Django, Rails, ASP.NET Identity, Better Auth, Auth.js, a hosted provider)? Use it, and spend your effort on configuring it. Write your own only for small needs or when asked to. Passkeys, "Sign in with Google" or an emailed link avoid storing passwords altogether.

## Passwords

Hash with Argon2id. OWASP's minimum: 19 MiB memory, 2 iterations, parallelism 1. Libraries choose similar or stronger values by default: `argon2-cffi` in Python, `argon2` or `@node-rs/argon2` in Node, `argon2` in Rust. Where only bcrypt is available, use cost 10 or more, and know that it ignores everything after 72 bytes. PBKDF2-SHA256 needs 600,000 rounds. Never SHA-256, MD5 or anything you combined yourself. Aim for 50 to 500 ms on the server, and limit how many run at once.

```python
from argon2 import PasswordHasher
from argon2.exceptions import VerifyMismatchError
ph = PasswordHasher()
DUMMY = ph.hash("not a real password")

def sign_in(user, password):
    try:
        ph.verify(user.password_hash if user else DUMMY, password)
    except VerifyMismatchError:
        return None
    if not user:
        return None
    if ph.check_needs_rehash(user.password_hash):
        save_hash(user, ph.hash(password))
    return user
```

The dummy hash keeps the response time equal for unknown addresses.

Rules for choosing: at least 8 characters with a second factor, 15 without, up to at least 64. All characters allowed, including spaces. No forced mixture of symbols and no regular change. Refuse leaked passwords through the Have I Been Pwned range interface, which receives only the first five characters of the hash. Allow pasting.

## Sessions

For a website use a random session id in a cookie and a table on the server. Don't use a JWT in `localStorage`: any script can read it, and it can't be revoked.

- Id: 32 random bytes from the system's secure source. Store its SHA-256 in the table, so that a stolen database contains no usable sessions.
- Cookie: `Set-Cookie: __Host-session=...; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=1209600`.
- Create a **new id at sign-in** and at any gain of rights. Otherwise an attacker can plant an id beforehand.
- Two limits: idle (for example 14 days, 30 minutes for sensitive programs) and absolute (for example 90 days).
- Signing out deletes the row, not only the cookie. Changing the password ends all other sessions. Show users the list.
- Ask for the password again before changing the email, password, second factor or payout.

`SameSite=Lax` stops foreign sites from sending the cookie with `POST`. Also check that `Origin` is your own on all changing requests, and never change anything on `GET`. Sites on other subdomains count as the same site.

JWTs suit short-lived calls between services. If you must check them: fix the algorithm in the code, and check signature, `exp`, `iss` and `aud`. Decoding isn't checking. For apps with refresh tokens: access token for 5 to 15 minutes, a new refresh token on each use, and if an old one appears again, revoke the whole family.

## Sign in with another provider

- Authorization code flow with PKCE, for all types of client. The implicit flow is obsolete.
- `state` tied to the browser session, and checked. `nonce` for OpenID Connect.
- Fixed, complete redirect addresses, without wildcards.
- Identify the user by provider plus `sub`, not by email, since that can change.
- Link to an existing account by email only if the provider says `email_verified` **and** you trust it for that. Otherwise let the user sign in to the existing account first. Else anyone who creates that address elsewhere takes over the account.
- After sign-in, redirect only to paths of your own. `?next=//evil.com` begins with a slash too.
- Desktop apps: system browser plus `http://127.0.0.1:<port>`, no embedded browser and no secret in the program.

## Passkeys

Use a library (`@simplewebauthn/server`, `webauthn` for Python, `webauthn-rs`). The server creates the challenge, uses it once, and checks origin and domain. The domain (`rpID`) can't be changed later without losing all passkeys. Allow several per account, and offer them in the field with `autocomplete="username webauthn"`. The weakest way back into the account decides its real security.

## Reset and confirmation

1. Same answer for every address: "If there's an account, we've sent a link." Send in the background, so that the time is equal too.
2. Token of 32 random bytes, stored as a hash, valid once, for 15 to 60 minutes. A new one cancels the old.
3. Build the link from the configured address, not from the `Host` header.
4. The page with the link sets `Referrer-Policy: no-referrer`. Use the token only on `POST`, because mail scanners open links.
5. Afterwards end all sessions, notify the owner, and keep the second factor in place.

For a change of email, confirm the new address before it applies, and inform the old one.

## Guessing

Count failures per account and per address, separately. Slow down after about 5, and don't lock the account for good, or anyone can lock out others. Large attacks use one try per account from many addresses, so watch the overall failure rate as well. Limit codes of 6 digits to 5 tries, then make them invalid. The same limits belong on sign-up, reset and code entry.

Second factor: passkey or authenticator app before SMS. Accept each code only once, and give out recovery codes stored as hashes. After the password alone the session isn't signed in, only "waiting for the second step", and no other page may accept it.

## What the user sees

One message for wrong name and wrong password. Labels, `autocomplete="current-password"` and `new-password`, a button to show the password, and the entered email kept after an error. After the session ends, return to the page they were on.

## Check

- Copy the cookie, sign out, and send the old cookie: 401.
- Session id before and after sign-in differ.
- Change the password in one browser. The other one is signed out.
- Use a reset link twice, and after its time. Both are refused.
- Compare the answer and time for a known and an unknown address over 20 tries.
- Search logs and error reports for passwords, tokens and cookies.
- Call three protected routes without a cookie, directly and not through the page.
