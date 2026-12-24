"""Looks for typical faults in an .xlsx file. Needs: pip install openpyxl

  python check-workbook.py model.xlsx
"""
import re, sys
from collections import Counter
from openpyxl import load_workbook
from openpyxl.formula.translate import Translator, TranslatorError
from openpyxl.utils import get_column_letter as col
from openpyxl.worksheet.formula import ArrayFormula

NEW = "FILTER SORT SORTBY UNIQUE SEQUENCE RANDARRAY XLOOKUP XMATCH LET LAMBDA TEXTSPLIT TEXTBEFORE TEXTAFTER VSTACK HSTACK TAKE DROP CHOOSECOLS CHOOSEROWS TOCOL TOROW WRAPROWS WRAPCOLS EXPAND TEXTJOIN CONCAT IFS SWITCH MAXIFS MINIFS".split()
ERRORS = ("#REF!", "#NAME?", "#DIV/0!", "#N/A", "#VALUE!", "#NUM!", "#NULL!", "#SPILL!", "#CALC!")


def text_of(v):
    return v.text if isinstance(v, ArrayFormula) else v


def moved(formula, origin, target):
    try:
        return Translator(formula, origin=origin).translate_formula(target)
    except TranslatorError:
        return None


def main(path):
    wb, values = load_workbook(path), load_workbook(path, data_only=True)
    found, formulas, uncached = [], 0, 0
    names = {n.casefold() for n in wb.sheetnames}
    for ws in wb.worksheets:
        vs = values[ws.title]
        for row in ws.iter_rows():
            for c in row:
                v, where = text_of(c.value), f"{ws.title}!{c.coordinate}"
                if isinstance(v, str) and v.startswith("="):
                    formulas += 1
                    result = vs[c.coordinate].value
                    if result is None:
                        uncached += 1
                    elif result in ERRORS:
                        found.append(f"{where}: shows {result}")
                    if any(e in v for e in ERRORS):
                        found.append(f"{where}: error inside the formula {v[:60]}")
                    bare = re.sub(r'"[^"]*"', '""', v)
                    for f in NEW:
                        if re.search(rf"(?<![\w.]){f}\(", bare):
                            found.append(f"{where}: {f} without _xlfn. prefix, Excel shows #NAME?")
                    for a, b in re.findall(r"'((?:[^']|'')+)'!|(?<![\w'.\]#])([A-Za-z_]\w*)!", bare):
                        sheet = (a or b).replace("''", "'")
                        if sheet.casefold() not in names and "[" not in sheet:
                            found.append(f"{where}: sheet '{sheet}' doesn't exist")
                    fixed = [n for n in re.findall(r"(?<![\w.$!:])\d+(?:\.\d+)?(?![\w.:(!%])", re.sub(r"'[^']*'!", "", bare)) if float(n) not in (0, 1, 2, 12, 100)]
                    if fixed:
                        found.append(f"{where}: number typed into the formula: {', '.join(fixed)}")
                elif isinstance(v, str) and re.fullmatch(r"\s*-?[\d.,]+\s*%?", v) and any(ch.isdigit() for ch in v):
                    found.append(f"{where}: number stored as text '{v}'")
        # a formula that differs from its neighbours, or a number typed over one
        for r in range(2, ws.max_row):
            for k in range(1, ws.max_column + 1):
                up, me, down = (text_of(ws.cell(r + d, k).value) for d in (-1, 0, 1))
                if not all(isinstance(x, str) and x.startswith("=") for x in (up, down)):
                    continue
                here = f"{col(k)}{r}"
                expected = moved(up, f"{col(k)}{r - 1}", here)
                if expected and expected == moved(down, f"{col(k)}{r + 1}", here) != me:
                    found.append(f"{ws.title}!{here}: differs from the formulas above and below: {str(me)[:40]}")
    print(f"{len(wb.worksheets)} sheets, {formulas} formulas, {uncached} without a stored result")
    if uncached:
        print("  (normal straight after writing by script; open and save once in Excel, then check again)")
    kinds = Counter(re.sub(r"'.*?'|\d+", "", f.split(": ", 1)[1])[:30] for f in found)
    for f in found[:60]:
        print("! " + f)
    if len(found) > 60:
        print(f"... {len(found)} in all: {dict(kinds)}")
    print("problems:", len(found))
    sys.exit(1 if found else 0)


main(sys.argv[1])
