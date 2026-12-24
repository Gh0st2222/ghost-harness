---
name: pandas-dataframes
description: Write correct, fast pandas 3 code - copy-on-write, string dtype, joins, groupby, large data. Use for DataFrame analysis, pandas warnings or code written for pandas 1 or 2.
---

# pandas 3

Checked against pandas 3.1 (December 2026). Run `python -c "import pandas; print(pandas.__version__)"` first. Most examples you remember are for 1 or 2.

## What changed in 3

- **Every selection behaves like a copy.** `df[df.a > 1]["b"] = 0` never changes `df`, and `df["b"].fillna(0, inplace=True)` neither. Write `df.loc[df.a > 1, "b"] = 0` and `df["b"] = df["b"].fillna(0)`. pandas shows a `ChainedAssignmentError` warning in both cases. `SettingWithCopyWarning` no longer exists, and `.copy()` calls against it can go.
- **Text columns have the type `str`,** not `object`. Tests such as `df[c].dtype == object` no longer find them. Use `pd.api.types.is_string_dtype(df[c])` or `select_dtypes("str")`. Missing text is `NaN`, and putting a number into such a column raises an error.
- **Times aren't always nanoseconds.** The unit follows the input, often microseconds. `s.astype("int64") // 10**9` gives wrong seconds. Write `s.dt.as_unit("s").astype("int64")`, or `(s - pd.Timestamp("1970-01-01")) // pd.Timedelta("1s")`.
- Frequency names: `"ME"`, `"QE"`, `"YE"`, `"h"`, `"min"`, `"s"`. `"M"`, `"H"`, `"T"` fail.
- `pd.col("price") * pd.col("qty")` can replace a lambda in `assign` and `loc`.

Removed earlier: `df.append` (use `pd.concat`), `df.ix`, `applymap` (use `df.map`), `fillna(method="ffill")` (use `ffill()`).

To move old code: install 2.3 first, make it run without warnings, then go to 3.

## Joins

The most frequent silent error is a join that multiplies rows. Always state what you expect:

```python
out = orders.merge(customers, on="customer_id", how="left", validate="many_to_one", indicator=True)
print(out["_merge"].value_counts())
assert len(out) == len(orders)
```

- Keys must have the same type. `"17"` and `17` raise an error. An integer column with gaps has become `17.0`.
- `NaN` matches `NaN` in pandas, unlike SQL. Drop empty keys first.
- Nearest in time: `merge_asof`, both sides sorted, with `direction` and `tolerance`.
- Arithmetic between two frames aligns by index. After filtering, sorting or concatenating, `df["x"] = other["x"]` may fill in `NaN` or the wrong rows. Use `reset_index(drop=True)` or a merge.

## groupby

```python
summary = (df.groupby(["region", "month"], as_index=False, dropna=False)
             .agg(orders=("id", "nunique"), revenue=("amount", "sum"), last=("date", "max")))
```

- Rows with an empty key are dropped by default. `dropna=False` keeps them. If your sums don't add up to the total, that's why.
- `size()` counts rows, `count()` only non-empty values.
- For a value per original row (share of the group): `df["amount"] / df.groupby("region")["amount"].transform("sum")`.
- First or largest per group: `df.sort_values("date").drop_duplicates("customer_id", keep="last")`, or `df.loc[df.groupby("customer_id")["amount"].idxmax()]`.
- `apply` with a Python function per group is slow. Usually `agg`, `transform` or two steps do it.
- The mean of group means isn't the overall mean.
- `sum()` of only missing values is 0. Use `min_count=1` if it should stay missing.

## Missing values

`x == np.nan` is always false: `isna()`. An integer column with gaps becomes float. Use `Int64` to keep whole numbers. `df.dropna()` removes each row with any gap, so give `subset=[...]`, and print the number of rows before and after.

## Dates

```python
s = pd.to_datetime(df["when"], format="%d.%m.%Y %H:%M")
df["when"] = s.dt.tz_localize("Europe/Berlin", ambiguous="NaT", nonexistent="NaT").dt.tz_convert("UTC")
```

Give `format`, or `03/04` may be read as March. `tz_localize` states the zone, `tz_convert` changes it. Grouping by day in local time needs the conversion back first. `df.loc["2026-05"]` on a date index includes the whole month. `between` includes both ends.

`resample` and `Grouper` include empty periods, `groupby(df.date.dt.to_period("M"))` doesn't. Rolling windows by time: `rolling("7D")` on a sorted date index. Remember that the last period is often incomplete.

## Speed

From slow to quick: `iterrows`, `apply(axis=1)`, `itertuples`, list comprehension, vectorised operations. The last is often 100 times faster than the first.

| Instead of | Write |
|---|---|
| `apply(lambda r: "high" if r.x > 5 else "low", axis=1)` | `np.where(df.x > 5, "high", "low")` |
| Several conditions | `np.select([c1, c2], ["a", "b"], default="c")`, or `df["x"].case_when([...])` |
| Bands | `pd.cut(df.age, [0, 18, 65, 120], right=False)` |
| Look-up through `apply` | `df["code"].map(mapping)` |
| Growing a frame in a loop | Collect a list of dictionaries, build the frame once |
| Many single inserts of columns | `pd.concat(cols, axis=1)` or `assign` |

Memory: `df.memory_usage(deep=True)`. Convert repeated text to `category` (then use `observed=True` in `groupby`), read only what you need with `usecols`, and store intermediate results as Parquet, which keeps types, unlike CSV.

If the data exceeds about a third of memory, or a step takes minutes, use DuckDB directly on the files:

```python
import duckdb
top = duckdb.sql("SELECT region, sum(amount) AS total FROM 'sales/*.parquet' GROUP BY region").df()
```

DuckDB also reads frames from your variables by name. Polars suits a whole new program. Don't mix three libraries in one script.

## Notebooks

Cells run out of order leave a state nobody can reproduce. Before you report a number, restart and run everything from the top. Move what's used twice into a function in a file.

## Check

- After loading: `df.dtypes`, `len(df)`, `df.isna().sum()`, `df.duplicated("id").sum()`.
- After every join, filter and deduplication: the number of rows, compared with what you expected.
- Compare one total and one group with an independent calculation, by hand or with SQL.
- Look at five random rows of the result (`df.sample(5, random_state=1)`) and trace one back to the source.
- Give numbers with their basis: "median 41 days, of 3,204 closed cases, 118 without a closing date left out".
