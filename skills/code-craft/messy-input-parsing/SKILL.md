---
name: messy-input-parsing
description: Parse logs, config, loose JSON, LLM output or odd text formats with useful errors and recovery. Use when writing a parser or a growing regex. For spreadsheet files use clean-csv-and-excel.
---

# Parsing input that isn't clean

## Look at the data first

Collect real samples, including the ugly ones, and count the variants: line endings, a byte order mark, empty lines, comments, quoting, encodings. Read the end of the file too, since it's often cut off. Ten minutes here decide the approach.

Then look for an existing parser. CSV, URLs, email addresses, HTML, dates, shell command lines and version ranges have libraries, and home-made versions of these are always wrong somewhere.

## Choose the tool

| Input | Approach |
|---|---|
| Fixed separators, no quoting | Split with a maximum: `line.split("=", 1)`, or the value loses everything after the second `=` |
| One line, one pattern | One regex with named groups, anchored at both ends |
| Quotes, escapes, comments | Tokenizer, a loop with an explicit state. Regexes fail as soon as a quote holds an escaped quote |
| Nesting: brackets, expressions, blocks | Tokenizer plus recursive descent, one function per rule. Use precedence climbing for operators |
| Many lines that belong together, such as stack traces in logs | Group first by "does this line start a new record?", then parse records |

Move up a row when a regex needs a second pass to repair the first, or gets a third special case.

## JSON that isn't quite JSON

- Comments and trailing commas: it's JSONC or JSON5, so use a parser for it. Removing `//` with a regex also cuts `"https://..."`.
- One object per line: NDJSON. Parse line by line, and expect the last line to be incomplete.
- Python's `json` accepts and writes `NaN` and `Infinity`, which other parsers reject. Write with `allow_nan=False`.
- Integers above 2^53 change silently in JavaScript. Keep them as strings, or use the `context.source` argument of the `JSON.parse` reviver where it's available.
- With duplicate keys most parsers keep the last one without a word.

**Output from a language model:** ask for structured output through the API if it's offered. Otherwise: take the text between the first `{` or `[` and its matching end, respecting strings, instead of searching for code fences. Parse strictly. If that fails, try JSON5 once. Validate against a schema. If it's still wrong, send the error message back and ask again, at most twice. Don't write a growing list of repairs, because repaired text can be valid and wrong. A cut-off answer means the token limit was hit, so raise it or ask for less.

## Report positions

Keep line and column with every token from the start. It's cheap now and tedious later. A good message names the place, what was found and what was expected:

```
settings.conf:14:9: expected a number after "timeout =", found "30s"
```

Point to where the problem begins. For a missing closing quote or bracket, report the line where it was opened, not the end of the file.

## Decide about errors before writing the loop

- **Settings, source code:** strict. Collect several errors by skipping to the next line or `;` after each, and return no result.
- **Logs, scraped pages, exports from people:** tolerant. Keep going, but count and keep every rejected record with its reason. "98,112 parsed, 40 rejected, see rejected.txt" is a result. Silent skipping isn't. Stop when more than a few percent fail, since the format has probably changed.
- **Security decisions, money:** strict, always. Two programs that repair the same input differently are how filters get bypassed.

Don't guess between meanings. `01/02/2026`, `1.234` and `yes` as a country code need a rule or a question.

Unknown keys in a settings file deserve an error with a suggestion, because `tiemout` would otherwise be ignored in silence.

## Data in pieces

When reading from a stream, a chunk can end anywhere: inside a line, inside a `\r\n`, inside a UTF-8 character. Use the streaming decoder (`TextDecoder` with `{stream: true}`, `codecs.getincrementaldecoder`), keep the unfinished rest, and handle what's left at the end. Test it by feeding the whole sample one byte at a time. The result must be the same.

## Limits

Set them for anything from outside: total size, line length, nesting depth (100 is plenty) and number of records. Recursive descent without a depth limit is crashed by a few thousand opening brackets.

A regex such as `(a+)+$` or `(\s*\w+\s*)*` can take minutes on 40 characters. The sign is a repeated group whose content can match the same text in different ways. Rewrite it so each character has only one way to match, or use an engine without backtracking: Rust's `regex`, Go, RE2, or `RegexOptions.NonBacktracking` in .NET.

`\d` in Python and .NET matches digits of every script, not only 0 to 9. Write `[0-9]`. In Python and .NET `$` also matches before a final newline. Use `\Z` in Python (`re.fullmatch` is better) and `\z` in .NET.

## Check

- Run it over every sample you have, and compare the number of records with an independent count.
- Print and parse again where a writer exists: the result must be equal.
- Cut a valid file at every position, and feed each piece in. You should get an error or a partial result, never a crash or a hang.
- Try an empty file, one that has only a byte order mark, CRLF, no final newline, and a 10 MB line.
