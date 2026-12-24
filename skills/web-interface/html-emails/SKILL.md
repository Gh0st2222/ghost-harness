---
name: html-emails
description: Design and code HTML emails that hold up in different mail programs, in light and dark mode. Use for newsletters, receipts, account mails, templates or a layout that breaks in one mail program.
---

# HTML emails

Mail programs aren't browsers. Some remove styles, some block pictures, and classic Outlook on Windows draws mails with Word. Design something simple that gets nicer where the program allows it.

## Plan the message

One mail, one purpose, one button. Before designing, write three lines: the sender, the subject with the news at the front, and the preview text that continues it instead of repeating it. Many people decide on those alone.

Order by importance, because people skim: what is it about, what should I do, details, small print. In receipts and account mails the facts come before any advertising.

## A layout that survives

- One narrow column. Side-by-side blocks only if they may also stand one below the other.
- Structure with simple tables and styles written directly on the elements. Modern layout techniques fail in part of the programs.
- Prefer a tool such as MJML that generates the markup. Edit the source, never the result.
- Rounded corners, shadows, gradients and web fonts are extras. The mail must look right without them.
- Text at a comfortable size. Phones enlarge small text by themselves and break the layout.
- The button is made of text and colour, not a picture, and large enough for a thumb.

## Pictures

Assume that they're blocked at first. No important text inside pictures, a useful alternative text for each, and a background colour behind them. Use common formats, state the display width, and link to files on a public address. An animation has to make sense at its first frame.

## Dark mode

Programs behave differently: some change nothing, some invert light areas, some recolour everything. You control only a few of them, so choose colours that survive. Avoid pure black and white, give a dark logo a light outline or plate, and don't let meaning depend on a certain background.

## Sending

Very long mails get cut off by some programs, with the unsubscribe link at the hidden end. Keep the markup small. Send a plain text version along. Marketing mails need consent, a visible way to unsubscribe and the sender's address. The large mail providers also have technical requirements for bulk senders, so check the current ones before the first campaign.

## Check

- Read it with pictures blocked and with all styles removed. Does it still work?
- View it narrow, wide, light and dark.
- Send it to real accounts of the programs the recipients use. A browser preview says nothing about Outlook. If that isn't possible, tell the user which programs nobody has looked at.
- Fill in the longest name, no items and many items.
- Click every link in the received mail, including the one to unsubscribe.
