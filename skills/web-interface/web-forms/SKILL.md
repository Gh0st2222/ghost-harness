---
name: web-forms
description: Build forms people can finish - labels, validation timing, errors, autofill, saving, double submits. Use for sign-up, checkout, settings or any page with inputs.
---

# Forms people can finish

## Fewer fields first

For each field ask what happens with the answer. If nothing, remove it. Mark the exceptions: write "(optional)" if most are required. Don't ask for anything you can work out: city from the post code, card type from the number, country from the address already given.

One column. Two fields side by side only if they're one answer (expiry date and security code). Field width hints at the length of the answer. Long forms get steps with a saved state, or sections with headings. Steps are worth it from about ten fields, or when answers decide what comes next.

## Markup

```html
<form method="post" action="/account" novalidate>
  <div class="field">
    <label for="email">Email</label>
    <p id="email-hint" class="hint">We send the receipt here.</p>
    <input id="email" name="email" type="email" autocomplete="email" required
           aria-describedby="email-hint email-error" aria-invalid="true">
    <p id="email-error" class="error">Enter an address with an @, like ana@example.com.</p>
  </div>
  <button type="submit">Save changes</button>
</form>
```

- A visible label above every field. A placeholder disappears while typing, so it isn't a label. Hints stand below the label, not in a tooltip.
- `name` on every field, and a real `form` with a submit button, so that Enter works. Other buttons in it need `type="button"`, or they submit.
- Groups of radio buttons or checkboxes: `fieldset` with `legend`.
- Use `novalidate` only if your script checks. Without a script the browser does it.

| Field | Attributes |
|---|---|
| Email | `type="email" autocomplete="email"` |
| Phone | `type="tel" autocomplete="tel"` |
| Code from SMS or app | `inputmode="numeric" autocomplete="one-time-code"`, one field instead of six |
| Amount | `type="text" inputmode="decimal"` |
| Card, post code, ids | `type="text"`, `inputmode="numeric"` only if there are only digits |
| New and existing password | `autocomplete="new-password"`, `current-password` |
| Address | `street-address`, `postal-code`, `address-level2` (town), `country` |
| Name | One field with `autocomplete="name"`, unless you truly need the parts |
| Birthday | Three number fields, or text with a format hint. A calendar is awkward for years long ago |

`type="number"` is only for quantities with up and down arrows. It changes on scrolling, accepts `e`, and returns an empty value for wrong input. Font size at least 16px, or iPhones zoom in.

Up to 5 choices: radio buttons. From about 7: `select`. From about 20: a field with suggestions. A single yes or no: a checkbox. A switch only when it takes effect at once, without saving.

## When to check

1. While typing for the first time: nothing. Nobody wants to read "invalid email" after the first letter.
2. On leaving a field that's been changed: check it. An empty required field isn't an error yet.
3. After an error: check on every key, so that the message goes as soon as it's right.
4. On submit: check all, and set the focus on the first wrong field. With more than about three errors, add a summary at the top with links to the fields.

In CSS `:user-invalid` behaves roughly like 1 to 3. `:invalid` is red from the start.

Don't disable the submit button because something is missing, since nobody can tell why. Let people press it, and then say what's missing.

**Messages** say how to do it right: "The end must be after 3 May" instead of "Invalid date". Keep what was entered. Don't rely on colour alone.

**Be generous:** accept spaces in card numbers and IBANs, `+49` and `0049`, `1,5` and `1.5` according to the language, spaces around an email. Clean it up on the server. No upper limit below 100 characters for names, and no rules on which characters a name may have.

The server checks everything again, and returns errors by field, for example `{ "errors": { "email": "..." } }`, which appear in the same places.

## Submitting

```js
form.addEventListener("submit", async (e) => {
  e.preventDefault();
  if (form.dataset.busy) return;
  form.dataset.busy = "1";
  status.textContent = "Saving…";
  try {
    const res = await fetch(form.action, { method: "POST", body: new FormData(form),
      headers: { "Idempotency-Key": form.dataset.key ??= crypto.randomUUID() } });
    if (res.status === 422) {
      delete form.dataset.key;                 // corrected entries are a new request
      return showErrors((await res.json()).errors);
    }
    if (!res.ok) throw new Error(res.status);
    delete form.dataset.key;
    status.textContent = "Saved";
  } catch {
    status.textContent = "Couldn't save. Your entries are still here. Try again.";
  } finally {
    delete form.dataset.busy;
  }
});
```

- Block the second submit with a flag in the script. A `disabled` button loses the focus and doesn't stop Enter in every case. `aria-disabled="true"` for the look.
- The key lets the server recognise a repeated order. It stays the same when you repeat after a network error, and is replaced once the server has accepted or rejected the entries. Also replace it when the user changes something before trying again.
- `status` is an element with `role="status"` that exists from the beginning.
- After success show the result, not an empty form: "Request 4812 received. We'll answer by Thursday."

## Saving and leaving

Decide on one and make it recognisable: a button to save, or saving by itself with "Saved 14:02". Saving by itself suits settings and texts, not anything with consequences.

- Long texts: keep a draft in `localStorage`, offer it on return, and delete it after sending. No passwords or card data there.
- Warn before leaving only with real changes: `beforeunload` with `preventDefault()`, plus your router's own mechanism.
- Two tabs or two people: send a version along, and show a conflict instead of overwriting.
- The session ran out while someone was writing: sign in again in a small window, and keep the entries.

## Destructive and important actions

A button says what it does: "Delete 3 files". Prefer undo to a question. Where it can't be undone, ask for confirmation, and name the thing. Typing in the name is only for very large damage. Before a purchase show everything with the total, including tax and shipping, before the last click.

## Check

- Fill it in with the keyboard only, including date, selection and submit with Enter.
- Fill it in with the browser's autofill and a password manager.
- Submit empty: focus is on the first error, and a screen reader reads its message.
- Switch the network off, submit, switch it on, submit again: one record.
- Double click and Enter twice quickly: one record.
- On a phone: the right keyboard appears, the field isn't covered by it, nothing zooms.
- Enter `O'Brien-Müller`, an emoji, 300 characters, and an address from another country.
- Press Back after submitting, and reload.
