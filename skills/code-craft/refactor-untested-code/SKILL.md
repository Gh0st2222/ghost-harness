---
name: refactor-untested-code
description: Restructure code that has no tests without changing what it does, using recorded output and small steps. Use to clean up or refactor legacy code. To move code into more files, use split-large-files.
---

# Refactoring code that has no tests

The aim is the same behaviour with a better shape, including behaviour that looks wrong. Callers may depend on it. Write suspicious things down for the user and leave them as they are.

## 1. Record what the code does now

You don't need to understand the code to pin it. Capture its real output for many inputs and compare after each step.

1. **Find the edge of the part you'll change:** the function or command whose inputs and outputs you can observe from outside. Prefer one level above the code you'll restructure, or the recording breaks as soon as you change a signature.
2. **Collect inputs that occur in reality:** saved requests, database rows, files, log lines. Add empty, missing, zero, negative, very long and duplicate values.
3. **Save the outputs to a file**, as sorted, indented JSON so that a difference can be read. Include exceptions (type and message) and the calls made to the outside, such as SQL text, HTTP bodies and written files.
4. **Check that the recording reaches the code.** Run it with coverage on and look at the lines you plan to touch. Add inputs until each branch there is hit. A branch that nothing reaches goes to the user as a question: dead, or just rare?
5. **Check that it notices.** Change a constant or flip a condition in the old code and see the comparison fail. Undo it.

Mask times, generated ids and unordered collections, but only those fields. A mask such as "ignore all digits" hides real changes.

For a pure function there's a cheaper way: keep the old version under another name in the test folder, call both with thousands of generated inputs, and compare. Delete the old copy at the end.

```python
@given(st.lists(st.tuples(st.text(), st.floats(allow_nan=False)), max_size=20))
def test_same_as_before(items):
    assert outcome(new_total, items) == outcome(old_total, items)

def outcome(f, *args):
    try:
        return "ok", f(*copy.deepcopy(args))
    except Exception as e:
        return type(e).__name__, str(e)
```

The `deepcopy` matters. If the old version changes its argument, the new one would otherwise receive different input, and comparing afterwards wouldn't show it. Also compare the arguments after the call when callers might rely on that change.

## 2. Make it possible to run

If the code can't be called without a server, a clock or a window, make the smallest edit that lets you in, by hand and one at a time:

- Pull out the calculation: move the lines between "read" and "write" into a function that takes values and returns values.
- Add a parameter with the old behaviour as its default: `def report(rows, now=None): now = now or datetime.now()`. Existing callers don't change.
- For a class that does work in its constructor, put the logic you need into a free or static function and call that from the class.

Don't add interfaces, a dependency injection container or a mocking library just for this step.

## 3. Change it in steps that can't go wrong

Each step is one kind of move, followed by the comparison. Use the language server's rename and extract where available, because they also catch the callers you'd miss.

A useful order:

1. Delete what is provably dead.
2. Rename things that mislead.
3. Extract blocks into functions, without changing the lines inside.
4. Turn nested conditions into early returns.
5. Group parameters that always travel together.
6. Only now change the structure: move code between classes, replace a type switch, merge duplicates.

Before merging two similar blocks, compare them character by character. The one difference you overlook is usually the reason both exist.

Commit moves separately from edits if the user wants commits. A reviewer can check "moved, unchanged" in seconds.

Some rewrites look equivalent and aren't:

- `a || b` becomes `a ?? b`, or `if x:` becomes `if x is not None`: they differ for `0`, `""` and empty lists.
- A loop becomes `map` or a comprehension: a `break`, or a side effect that ran before an exception, is gone.
- Conditions are reordered: the second one may have been safe only because of the first.
- A repeated call is stored in a variable: the function may return something new each time.
- Several `if` become `else if`: more than one could have applied.
- Sequential awaits become parallel: order of writes, load and the first error reported all change.
- Integer and decimal arithmetic is regrouped: rounding happens at another point.

## 4. Know when to stop

Stop when the change the user wants has become easy, or when the named problem is gone. Untouched ugly code beside it isn't part of the task.

Go back instead of on when a step stays broken for more than a few minutes. Undo to the last good comparison and take half the step.

If you couldn't record the behaviour, because it needs hardware, a paid service or production data, say so before starting. Limit yourself to mechanical moves, and list what the user should try by hand.

## Report

State how many inputs were compared, that the outputs are identical, and which branches were never reached. Then list the oddities you kept on purpose, each with file and line. Decide with the user which of the recordings stay as tests: keep the few that describe wanted behaviour.
