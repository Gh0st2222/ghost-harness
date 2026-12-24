---
name: clean-csv-and-excel
description: Load and clean CSV or Excel files from people - encodings, lost zeros, mixed dates, duplicates, totals. Use for importing or tidying messy files. For analysis code use pandas-dataframes.
---

# Loading and cleaning CSV and Excel files

Rule one: never change the original. Read it, write a new file, and be able to account for every row that's missing or different.

## 1. Look at the raw file

Read the first bytes and lines before any library guesses:

```powershell
Format-Hex .\data.csv | Select-Object -First 4
Get-Content .\data.csv -TotalCount 5
```

- **Encoding:** `EF BB BF` is UTF-8 with a mark (`utf-8-sig`). `FF FE` is UTF-16, from Excel's "Unicode text". Try `utf-8` strictly first. If that fails, it's probably `cp1252` in Western Europe and America, `cp1250` in Central Europe, `shift_jis` in Japan. `cp1252` and `latin-1` hardly ever fail, so look at the names with accents. `MÃ¼ller` means it was decoded wrongly.
- **Separator:** `;` is normal where the comma is the decimal sign. Exports ending in `.csv` may use tabs.
- **Extra lines:** a title, an empty line, a second header with units, totals or "Exported on" at the end.
- **Excel:** list the sheets, hidden ones too. Merged cells, colours that carry meaning, filters, several tables on one sheet.

## 2. Load everything as text

Automatic types destroy data that can't be recovered: `00123` becomes 123, a 19-digit id loses its last digits, `1-2` becomes a date, `NA` (Namibia, or a name) becomes empty.

```python
import pandas as pd
df = pd.read_csv(path, dtype="str", keep_default_na=False, encoding="utf-8-sig", sep=";")
raw_rows = len(df)
```

Always pass `sep`. With the wrong one everything ends up in one column. "Expected 5 fields, saw 7" means an unquoted separator or quote inside a value. Look at that line. `on_bad_lines="skip"` hides the loss.

Excel stores types, and here you want them, since a date arrives as a date. But numbers that look like text with zeros in front may come only from a cell format. Check `cell.number_format` in openpyxl. For formulas, `load_workbook(path, data_only=True)` gives the last calculated values, and `None` if Excel never saved the file.

If a file was already opened and saved in Excel, look for damage: gene names or part numbers turned into dates, `1.23E+15`, lost zeros. These can only be repaired from the source.

## 3. Get an overview

For each column: how many are empty, how many different values, the 10 most frequent and 5 rarest, shortest and longest, minimum and maximum. The rarest values show most of the errors.

```python
for c in df:
    v = df[c].str.strip()
    counts = v.value_counts()
    print(f"\n{c}: {(v == '').sum()} empty, {v.nunique()} different, length {v.str.len().min()} to {v.str.len().max()}")
    print(counts.head(10).to_dict(), counts.tail(5).to_dict())
```

## 4. Clean, one rule at a time

Order: spaces, then empty markers, then types, then categories, then duplicates.

- **Spaces:** `.str.replace("\u00a0", " ").str.replace(r"\s+", " ", regex=True).str.strip()`. Zero-width characters (`\u200b`, `\ufeff`) need their own removal. Normalise accents with `.str.normalize("NFC")`.
- **Empty markers:** `""`, `-`, `n/a`, `NULL`, `#N/A`, `0000-00-00`, `9999`. Decide per column, since `0` is a real value in most.
- **Numbers:** find out the decimal sign from the data. `1.234` is a thousand in Germany and one and a bit in the USA. A value such as `1.234,56` decides it. Handle `(500)` as negative, currency signs, and `12%`.
- **Dates:** `03/04/2026` can't be decided by itself. Look for a day above 12 anywhere in the column, or ask for the country. Then parse with one explicit format: `pd.to_datetime(s, format="%d/%m/%Y", errors="coerce")`. Without `format`, single values may be read differently. Numbers around 46000 are Excel days: `pd.to_datetime(n, unit="D", origin="1899-12-30")`.
- **Categories:** compare without case and spaces, then map by hand with a visible table: `{"UK": "United Kingdom", "U.K.": "United Kingdom"}`. For similar names produce suggestions, and let a person confirm.
- **Phone numbers, post codes, ids:** remain text.

After each conversion count the values that failed, and look at them:

```python
num = pd.to_numeric(s.str.replace(".", "").str.replace(",", "."), errors="coerce")
bad = s[num.isna() & (s != "")]
print(len(bad), bad.unique()[:20])
```

Don't fill gaps with 0 or an average, unless the user asked for it.

## 5. Duplicates

Separate three cases: whole rows equal (usually an export error), same key with different content (a decision for the user), and the same person written differently (needs matching). Show examples and counts before removing anything. For "the newest wins", sort first, then `drop_duplicates("id", keep="last")`.

When joining files, compare keys after cleaning, and check for unmatched ones on both sides: `merge(..., how="outer", indicator=True, validate="one_to_one")`.

## 6. Write the result

- CSV that people open in Excel: `encoding="utf-8-sig"`, with the separator of their region, because Excel ignores plain UTF-8 and shows `Ã¼`.
- Better, give them an `.xlsx`, with ids and post codes as text, real dates, a fixed header row and sensible column widths.
- Cells that begin with `=`, `+`, `-` or `@` and come from outside can run as formulas. In `.xlsx` write them as strings. In CSV put `'` in front, if the file goes to people and not to a program.
- Excel has 1,048,576 rows and cuts off the rest.

## Account for it

Totals must match the source, or the difference must be explained:

```
rows read 12,480 = written 12,113 + exact duplicates 352 + total rows 3 + rejected 12
sum of amount  source 1,204,331.20   result 1,204,331.20
```

Put rejected rows with their line number and the reason into a file of their own. In the report name each rule applied and how many values it changed, list your assumptions (date order, decimal sign), and ask about the ones you couldn't settle. Open the result once in the way the user will.
