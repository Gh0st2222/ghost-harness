---
name: landing-pages
description: Write and lay out a page that sells or explains one product - message, order, proof, call to action. Use for home, product, launch or waitlist pages.
---

# A page that explains one product

## Words before layout

Write the text in a plain document first. If it doesn't convince without a design, no design will help. Get these answers from the user, the README, the product itself or its reviews:

1. Who is it for, and what are they doing today instead? A spreadsheet, a competitor, nothing.
2. What's better afterwards? With a number, if there's one.
3. How does it work, in three steps?
4. Why should they believe it?
5. What holds them back? Price, effort, trust, switching.
6. What's the one action they should take?

If you don't know an answer, ask, or mark the gap clearly in the text. **Never invent customers, quotes, numbers, logos, awards or guarantees.** A missing proof is shown by leaving the section out, or by `[quote from a customer]` in the draft.

## The first screen

Within five seconds a stranger knows what it is, for whom, and what to do next.

- **Headline:** what one gets, in everyday words, 4 to 10 of them. Test: could a competitor put the same sentence on their page? Then it says nothing. "Send invoices from your calendar" instead of "Reimagine your workflow".
- **Below it,** one or two sentences: what it is (category!), for whom, how.
- **One main action,** named after its result: "Start a free project". A second, quieter one: "See an example". Beside it the answer to the first worry: "No card needed", if it's true.
- **The product itself:** a real screenshot with realistic content, large enough to read, or something to try. Not a stock photo, abstract shapes or a floating laptop. For developers the code example or the install command.

If the product's name isn't known, the category must stand in the first two lines. Many beautiful pages fail here.

## Order below

Choose only what you have something to say for:

1. Proof in a line: known users, a number, a quote. Real ones only
2. The problem, in the reader's words, short
3. Two to four benefits, each with a picture of exactly this function. Unequal importance, so unequal size
4. How it works
5. Detailed proof: a case with numbers, a quote with name and position
6. Comparison with the present way or with alternatives, fair and up to date
7. Price, or at least its order of magnitude. If it's missing, people assume the worst
8. Questions: the real objections, not "What is X?"
9. The action again, with one sentence

A small tool needs only 1, 3, 4 and 9. Each section gets one statement, and the heading states it. Someone who reads only the headings understands the offer: "Exports to every accountant's format", not "Powerful integrations".

## Text

- "You" more often than "we".
- Concrete nouns and numbers: "Finds duplicates in 2 million rows in 8 seconds" instead of "lightning fast".
- Function plus consequence: "Works offline, so you can record on site."
- No words such as revolutionary, seamless, powerful, next-generation, effortless.
- Short paragraphs, but complete sentences. Not three words with full stops.
- The same term for the same thing throughout.

## Layout

The look comes from the brand and the subject, not from the template with a centred hero, three cards with icons and a purple gradient.

- One strong idea carries the page: the product in use, a drawing that explains the principle, very large type, a colour nobody else in the field uses.
- Change the rhythm: wide picture, narrow text, dense comparison. Six sections with the same structure tire the eye.
- The main colour belongs to the action. If five things have it, none stands out.
- Navigation with at most 5 items. For a campaign page none at all, only logo and action.
- On phones the headline, sentence and button are visible without scrolling. Shorten the headline's size, not its content.
- Movement only where it explains something. All content is visible without it.

## Forms and waiting lists

Ask only for the email. Say what happens next and how often you'll write. After sending: confirmation in the same place, with the next step. Consent to marketing isn't ticked beforehand. For visitors in the EU, tracking starts only after consent. A counter without cookies avoids the banner.

No false urgency, no countdown that starts again, no hidden costs, no "No, I like losing money" as the refusal.

## Technical essentials

- `<title>` with product and benefit, about 55 characters, and `description` about 150.
- `og:title`, `og:description`, `og:image` with an absolute address, 1200 × 630, and `twitter:card` with `summary_large_image`.
- One `h1`. Structured data (`Product`, `SoftwareApplication`, `FAQPage`) only for what's visible on the page.
- The largest picture of the first screen: right size, `fetchpriority="high"`, not `lazy`. The page is static HTML. Scripts only where something is operated.
- Favicon, a working 404 page, imprint and privacy notice where the law requires them. Mention that to the user, since you can't write the legal text for them.
- Count the main action as an event, or nobody will know whether the page works.

## Several versions

If the user wants alternatives, change the *statement* (time saved, fewer errors, control), not the colour of the button. For an A/B test you need, as a rough guide, several hundred completed actions per version. With 50 visitors a day five conversations bring more.

## Check

1. Five-second test: take a screenshot of the first screen at 1440 and 390 pixels. Cover the logo. Can you still say what it is and for whom?
2. Read only headings and buttons.
3. Ask of every claim "Who says so?" Proof next to it, or weaken it, or remove it. Go through every number and name with the user.
4. Click all links and buttons. Send the form once, and see where it arrives.
5. Look at the link preview with the real `og:image` file.
6. Read the text aloud. Whatever you'd never say to a customer gets rewritten.
7. Leave out one section, and see whether anyone misses it.
