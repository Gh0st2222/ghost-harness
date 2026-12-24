---
name: unicode-text
description: Handle encodings, emoji, accents, case, sorting and text length correctly. Use for garbled characters, broken truncation, name matching, search or user names in any language.
---

# Text in every language

## Garbled characters: read the symptom

| You see | What happened | Repair |
|---|---|---|
| `Ã©`, `â€™`, `ðŸ˜€` | UTF-8 bytes were read as Windows-1252 | `s.encode("cp1252").decode("utf-8")` |
| `ÃƒÂ©` | The same, twice | Repair twice |
| `�` | Bytes that weren't valid UTF-8 were replaced | Lost. Go back to the original bytes |
| `?` instead of letters | Converted to a character set that lacks them | Lost |
| `ÔÇô`, `├®` | UTF-8 shown by a console in code page 850 or 437 | The data is fine. Set the console to UTF-8 |
| `ï»¿` at the start | A byte order mark read as text | Read as `utf-8-sig` |
| Empty boxes | The font lacks the character | The data is fine |

Find the step where it breaks by looking at bytes, not at printed text: `é` is `C3 A9` in UTF-8 and `E9` in Windows-1252. Fix that step. Repairing the data without fixing the step creates the double case.

Decode once when text enters and encode once when it leaves, always naming the encoding. Python uses UTF-8 by default only from 3.15 on. Before that, `open()` on Windows uses the system code page, so write `encoding="utf-8"`. Windows PowerShell 5.1 reads files without a byte order mark as the system code page and writes UTF-16 with `>`.

## Length has four meanings

For `👩‍👩‍👧` ("family") and `é` written as `e` plus an accent:

| Unit | 👩‍👩‍👧 | é | Used by |
|---|---|---|---|
| Bytes in UTF-8 | 18 | 3 | files, networks, Go and Rust `len`, `varchar(n)` in Oracle and SQL Server with a UTF-8 collation |
| UTF-16 units | 8 | 2 | JavaScript, C#, Java, Windows |
| Code points | 5 | 2 | Python, Postgres, MySQL `utf8mb4` |
| What a person calls a character | 1 | 1 | cursors, truncation, "max 20 characters" |

Decide which one a limit means, and check it with the same unit in the interface, the API and the database.

To cut text, count characters as people see them:

```js
const seg = new Intl.Segmenter(undefined, { granularity: "grapheme" });
const cut = (s, n) => { const g = [...seg.segment(s)]; return g.length <= n ? s : g.slice(0, n - 1).map(x => x.segment).join("") + "…"; };
```

Python needs the `regex` package (`regex.findall(r"\X", s)`), Rust `unicode-segmentation`, Go `rivo/uniseg`. In .NET use `StringInfo.GetTextElementEnumerator`. `s.slice(0, n)` and `[...s].reverse()` split emoji and accents. In CSS, let `text-overflow: ellipsis` do it.

## Comparing

`é` can be one code point or two. They look the same and aren't equal, which shows up as a search that finds nothing or a "duplicate" that isn't one. File names from macOS are often in the two-part form.

- **Store** text as people typed it, normalised to NFC.
- **Compare identifiers** such as user names and email addresses by a second column: `NFKC`, then case folding, then `NFC`. Put the unique index on that column. Show the original.
- **NFKC changes meaning** (`²` becomes `2`, `ﬁ` becomes `fi`), so never apply it to text that will be shown.
- **Case:** in Python use `casefold()`, since `lower()` leaves `ß` and `ss` different. For program identifiers in C# use `OrdinalIgnoreCase`. `ToLower()` on a Turkish system turns `I` into `ı`, and `"FILE"` no longer equals `"file"`. Never uppercase names for display automatically: `ß` becomes `SS`.
- **Search that ignores accents:** decompose to NFD, remove category `Mn`, fold case. That doesn't cover `ø`, `ł`, `đ` or `ß`, which have no decomposition, so add those by hand, or use a collation such as `Intl.Collator(locale, { usage: "search", sensitivity: "base" })` or Postgres `unaccent`. Don't strip marks from Indic scripts, Thai or Arabic, where they carry the vowels.

## Sorting

Code point order puts `Z` before `a` and `Ä` after `z`. For lists that people read, use a collator with their language: `new Intl.Collator("sv", { numeric: true })`. Swedish puts `Ä` after `Z`, German next to `A`. `numeric` sorts `file2` before `file10`. For keys and binary search, use plain code point order, the same on both sides.

## Names and invisible characters

Don't validate names with `[A-Za-z]`. Real names contain spaces, apostrophes, hyphens, single letters and any script. Trim the ends, forbid control characters, limit the length, and accept the rest.

Take out zero-width characters (U+200B, U+2060, U+FEFF) and the direction controls U+202A to U+202E and U+2066 to U+2069 from identifiers and file names, because `invoice\u202Efdp.exe` shows as `invoiceexe.pdf`. Leave U+200D and U+200C in ordinary text: emoji, Persian and Hindi need them.

For user names that others must be able to trust, allow one script per name. Latin `a` and Cyrillic `а` look identical.

In regexes, `\w` and `\b` cover only ASCII in JavaScript, even with the `u` flag. Use `\p{L}\p{M}*` with `u`. Python's `\w` covers letters but not combining marks.

## Databases and output

- MySQL: `utf8` can mean the three-byte version that rejects emoji. Use `utf8mb4` for the table and for the connection.
- SQL Server: `nvarchar` and literals with `N'...'`, or a UTF-8 collation.
- Columns in a terminal: Chinese, Japanese and emoji take two cells. Use `wcwidth` or `unicode-width`, not the length.
- Text of unknown direction in HTML: put `dir="auto"` on the element, or `<bdi>` around a name inside a sentence.

## Check

Send these through every step, including export and import, and compare the bytes at the end:

`Zoë`, `Zoe\u0308`, `Straße`, `İstanbul`, `Łódź`, `O'Brien-Smith`, `李雷`, `محمد`, `हिन्दी`, `👩‍👩‍👧`, `🇨🇭`, and a 300-character string of emoji.
