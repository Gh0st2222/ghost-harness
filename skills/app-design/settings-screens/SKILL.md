---
name: settings-screens
description: Organise settings, preferences, account and profile screens so options are easy to find and safe to change. Use for a settings page that has grown messy or a new preferences window.
---

# Settings

## Fewer first

Every setting is a decision handed to the user. Before adding one, ask: could the program find out itself? Would one good default suit nearly everybody? Is it really a choice for a single document, better placed right there? Settings used by people daily don't belong here but in the interface itself.

Look through existing ones as well. Switches nobody changes, and those only added to avoid a decision, can go. Keep the user's current value working when you remove one.

## Group by what people want

Use subjects in the users' language, such as Account, Appearance, Notifications, Privacy, not the parts of the program. Order by frequency. "Advanced" is for rare and risky things, not for whatever fitted nowhere else.

| Amount | Form |
|---|---|
| Up to about ten | One page with headings |
| Ten to forty | Categories at the side, one page each |
| More | The same, plus search that finds names, descriptions and synonyms |

On phones the categories are the first screen, each with a short note on its present state, such as "Dark" or "Off".

## One setting

- The label names what happens when it's on: "Show previews". Avoid negatives, since "Don't hide previews: off" can't be understood.
- An explanation below only if the label isn't enough. It gives the consequence, not the label in other words.
- A switch takes effect immediately. A checkbox belongs in a form with a save button. Don't mix the two on one page.
- Two to four options as visible choices, more as a list. For looks, show small pictures or a live preview.
- Dependent settings are indented below the one they depend on, and disabled with it.
- Show the default, and offer a way back to it for each page.

## Saving

Apply changes immediately wherever they can be undone easily, and confirm quietly beside the setting. Use an explicit "Save" for things that belong together or cost something, such as an address or a payment method. Then warn before leaving with unsaved changes.

If saving fails, return the control to its real value and say so. A switch that shows "on" while the server thinks "off" is worse than none.

## Dangerous things

Deleting the account, transferring ownership and resetting come last and apart from the rest. Say exactly what will be lost, what remains and whether it can be reversed. Offer an export first. Let people type a name only for what truly can't be undone.

Ending a subscription or refusing tracking must be as easy as starting it.

## Who does it apply to?

In shared products it must be visible whether a setting applies to me, to this device, or to everyone. If an administrator has fixed a value, show it as locked and say by whom, instead of hiding it.

## Check

- Take five wishes in everyday words, such as "stop the emails". From the section names alone, is there exactly one likely place for each?
- Read every label alone. Is it clear what "on" means?
- Change something, reload, sign in elsewhere. Is it as expected?
- Interrupt the connection while switching.
- Link directly to a single setting. Help texts and support will need it.
