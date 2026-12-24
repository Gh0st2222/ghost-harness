---
name: formula-spreadsheets
description: Build Excel workbooks with live formulas, inputs, checks and formatting using openpyxl or XlsxWriter. Use for budgets, trackers, models and reports as .xlsx.
---

# Excel workbooks that keep calculating

The user wants to change a number and see the result. So everything derived is a formula. Values computed in Python and written as numbers are only right for pure data exports.

## Tool

- **XlsxWriter** for a new file: more formatting, charts, conditional formats, new functions handled properly. It can't read.
- **openpyxl** for changing an existing file. It loses things on saving: shapes, some charts and pictures, slicers, parts of the formatting. Save under a new name, and compare. Macros only with `keep_vba=True`, and the extension `.xlsm`.
- **pandas** `to_excel` for simple data tables, with XlsxWriter as its engine for formatting afterwards.

Neither of them calculates. The file contains formulas without results until Excel opens it. Previews (Explorer, mail, phone, Python with `data_only=True`) then show 0 or nothing. If that matters, give the computed value along: `ws.write_formula("B5", "=B3*B4", fmt, value)`.

## Structure

1. **Inputs:** every assumption once, with name, unit, source and date. Blue font, light yellow background.
2. **Data:** raw values, one row per record, one header row, no merged cells, no totals between them.
3. **Calculation:** one step per row or column, the same formula across the whole range.
4. **Result:** at the front if someone reads it, with the few numbers that count.
5. **Checks:** tests with a clear OK or ERROR.

Small task: one sheet, inputs at the top, table below. Don't make five sheets for a budget with ten rows.

Time goes across, items go down. The same month has the same column on every sheet.

## Formulas

- No number typed inside a formula. `=B5*(1+Inputs!$B$3)`, not `=B5*1.19`.
- Get `$` right: a formula must be right after copying across and down. Test by copying it yourself to the last cell.
- Names for central inputs: `workbook.define_name("tax_rate", "=Inputs!$B$3")`.
- **Language:** in the file always English names and commas, even for a German Excel: `=SUM(A1,B1)`. `=SUMME(A1;B1)` gives a damaged file or `#NAME?`.
- **Newer functions** need a prefix in the file: `_xlfn.XLOOKUP(...)`, `_xlfn.LET`, `_xlfn._xlws.FILTER`, `_xlfn._xlws.SORT`. XlsxWriter does this with `Workbook(name, {"use_future_functions": True})`. With openpyxl write it yourself. Without it there's `#NAME?` until someone edits the cell.
- **Results that spill** over several cells: `ws.write_dynamic_array_formula("A2", "=SORT(UNIQUE(Data!A2:A500))")`. XlsxWriter does this by itself for functions it knows, such as `FILTER`, but not for `=A2:A9*2`. A plain formula from openpyxl gets an `@` in Excel and shows only one value.
- `XLOOKUP`, `FILTER` and `LET` need Excel 2021 or 365. For unknown recipients: `INDEX` with `MATCH`, `SUMIFS`, `COUNTIFS`.
- `IFERROR` around everything hides faults. Catch only the expected case: `=IF(B5=0,"",C5/B5)`.
- Avoid `OFFSET`, `INDIRECT`, `TODAY` in large models. They recalculate at every change, and nobody can trace them.
- Totals over an entire column of a table: `=SUM(Sales[Amount])`. A table (`add_table`) grows with new rows, a fixed range doesn't.
- Compare amounts with rounding: `=ABS(A1-B1)<0.005`.

## Example

```python
import xlsxwriter

wb = xlsxwriter.Workbook("offer.xlsx", {"use_future_functions": True})
F = lambda **k: wb.add_format({"font_name": "Calibri", "font_size": 11, **k})
head = F(bold=True, bottom=1, text_wrap=True, valign="bottom"); inp = F(font_color="#0000FF", bg_color="#FFF9DB")
money, pct = "#,##0.00;[Red]-#,##0.00", "0.0%"

i = wb.add_worksheet("Inputs"); i.set_column("A:A", 28); i.set_column("B:C", 14)
i.write_row("A1", ["Assumption", "Value", "Source"], head)
i.write("A2", "VAT"); i.write("B2", .19, F(font_color="#0000FF", bg_color="#FFF9DB", num_format=pct)); i.write("C2", "Law, 2026")
wb.define_name("vat", "=Inputs!$B$2")
i.data_validation("B2", {"validate": "decimal", "criteria": "between", "minimum": 0, "maximum": 1,
                         "error_title": "VAT", "error_message": "Enter a share between 0% and 100%."})

s = wb.add_worksheet("Offer"); s.freeze_panes(1, 1); s.set_column("A:A", 32); s.set_column("B:D", 13)
s.write_row("A1", ["Item", "Quantity", "Price", "Net"], head)
items = [("Design", 12, 95), ("Development", 40, 110), ("Hosting, 12 months", 12, 25)]
for r, (name, q, p) in enumerate(items, 2):
    s.write(f"A{r}", name); s.write(f"B{r}", q, inp); s.write(f"C{r}", p, F(font_color="#0000FF", bg_color="#FFF9DB", num_format=money))
    s.write_formula(f"D{r}", f"=B{r}*C{r}", F(num_format=money), q * p)
last = len(items) + 1; net = sum(q * p for _, q, p in items)
s.write(f"A{last+1}", "Net", F(bold=True, top=1)); s.write_formula(f"D{last+1}", f"=SUM(D2:D{last})", F(bold=True, top=1, num_format=money), net)
s.write(f"A{last+2}", "VAT");   s.write_formula(f"D{last+2}", f"=ROUND(D{last+1}*vat,2)", F(num_format=money), round(net * .19, 2))
s.write(f"A{last+3}", "Total", F(bold=True)); s.write_formula(f"D{last+3}", f"=D{last+1}+D{last+2}", F(bold=True, num_format=money), round(net * 1.19, 2))
s.fit_to_pages(1, 0); s.repeat_rows(0); s.set_paper(9); s.activate()
wb.close()
```

Without `wb.close()` there's no file. If the file is open in Excel, writing fails with `PermissionError`.

## Formatting

- Set number format, column width, frozen header and filter. `#####` means the column is too narrow.
- Percent stored as 0.19 with format `0.0%`, dates as real dates with `yyyy-mm-dd` or a local format, never as text. Numbers as numbers: article numbers and post codes with leading zeros as text, on purpose.
- Large amounts in thousands: `#,##0,` with "in thousand €" in the heading.
- Units in the header, not in the cell.
- Colours sparingly: inputs, headings, checks. Totals with a line above and bold.
- Conditional formatting for deviations only.
- Protection without a password against accidental overwriting: `protect()` with unlocked input cells.
- Set up printing: landscape, one page wide, header repeated.
- Charts as real Excel charts (`add_chart`) that point to the cells, not as pictures.

Text beginning with `=`, `+`, `-` or `@` from other people's data becomes a formula. Write it with `write_string`.

## Checks inside the file

```
Total of regions = total of months    =IF(ABS(E20-H8)<0.005,"OK","ERROR")
All rows assigned                     =IF(COUNTBLANK(Data!C2:C500)=0,"OK","ERROR")
Shares add up to 100%                 =IF(ABS(SUM(B5:B9)-1)<0.0001,"OK","ERROR")
```

And an overall one next to the result: `=IF(COUNTIF(Checks!B:B,"ERROR")=0,"All checks OK","SEE CHECKS")`.

## Check

1. `python scripts/check-workbook.py file.xlsx` in this folder finds broken references, missing prefixes, numbers in formulas, numbers as text, and cells that deviate from their neighbours.
2. **Calculate for real:** with Excel, if it's installed. Otherwise with LibreOffice (`soffice --headless --convert-to xlsx --outdir calc file.xlsx`) or the Python package `formulas`, and then read with `data_only=True`. If neither is there, tell the user that results haven't been recalculated.
3. Compute three results independently in Python from the raw data, and compare.
4. Change each input once: do the results change in the right direction by the right amount? Set one to 0, and one to empty.
5. Look at it as a picture or in Excel: widths, line breaks, first view when opened, print preview.
