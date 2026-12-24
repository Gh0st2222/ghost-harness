---
name: ai-chat-interfaces
description: Design interfaces for AI assistants - chat, streaming answers, sources, tool activity, approvals, mistakes. Use for a chatbot, copilot panel, agent view or prompt box in any product.
---

# Interfaces for AI assistants

## Is chat the right form?

A text box fits open questions and work that develops in conversation. It's poor for known tasks, where the user must first guess what's possible. Consider a button at the place of work ("Shorten this"), a form that produces a draft, or suggestions beside the document. Often the best answer is the normal interface with the assistant next to it, sharing the same selection.

## The start

An empty box with "Ask me anything" helps nobody. Show three or four concrete examples from the user's own situation, which can be edited before sending. Say what it knows, what it can do, and what it can't.

The input grows with the text, takes files and pasted pictures, and keeps drafts. Enter sends and Shift with Enter makes a new line, as people are used to. Show what's attached as context, and let it be removed.

## While it works

- React at once, even if the answer takes a while. Say what's happening in plain words: "Reading 3 files".
- Stream text in a calm flow. Unfinished tables, code or links shouldn't flicker as raw characters.
- Follow the text only while the user is at the end. As soon as they scroll up, stay there and offer a way back down.
- "Stop" is always in the same place and keeps what already exists.
- For long tasks show steps with their state. Collapse finished ones to a line that can be opened.

## The answer

Give answers the width and typography of a good text page, not of a speech bubble. The user's messages can be compact. Code, tables and drafts get their own area with copy, and larger results open beside the conversation so they can be edited.

Sources stand directly at the claim they support and lead to the exact place. Don't show sources that weren't used.

Under an answer: copy, try again, and a way to say what was wrong. Editing an earlier question makes a branch, and nothing gets lost.

## Actions with consequences

Reading may happen without asking. For changes that affect others or are hard to undo, show what will happen in concrete terms (recipient, text, amount) and let the user approve, change or decline. Combine small approvals, because someone asked twenty times stops reading. Afterwards show what was done, with undo where possible.

## Being wrong

It will make mistakes, so design for checking rather than adding a line of small print. Mark which parts are quoted and which are inferred, make differences visible as before and after, and let single parts be accepted. Keep technical failure, refusal and "I don't know" apart. Each needs its own way on.

Say plainly that it's a machine. Don't pretend to feelings or typing pauses.

## Check

- Try very short, very long and pasted input, and a question it can't answer.
- Stop in the middle, reload, continue on another device.
- Interrupt the connection during an answer.
- Can a screen reader follow without reading out every word twice?
- Is it always clear what the assistant sees, and what it's about to do?
