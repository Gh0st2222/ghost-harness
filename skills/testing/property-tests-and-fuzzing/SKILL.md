---
name: property-tests-and-fuzzing
description: Generate inputs to find bugs that hand-picked cases miss, using Hypothesis, fast-check, proptest or a fuzzer. Use for parsers, encoders, math, sorting and state machines.
---

# Property tests and fuzzing

Good targets have a large space of inputs and a simple truth about the result: parsers, encoders, sorting, date and money calculations, merging, undo, caches, permission rules. Poor ones are thin layers over a database and code whose only description is itself.

Use a property test (Hypothesis, fast-check, proptest) for structured inputs and seconds of run time. Use a coverage-guided fuzzer (`cargo fuzz`, `go test -fuzz`, libFuzzer, Atheris) for code that takes bytes from outside, and for hours.

## Find the property

The hard part is saying something true without writing the code again. Try these in order:

1. **There and back:** `decode(encode(x)) == x`. The strongest and easiest. The reverse, `encode(decode(s)) == s`, holds only for normalised text.
2. **Compare with something simpler:** the slow obvious version, the old one, the standard library, the database.
3. **Doing it twice changes nothing:** format, normalise, deduplicate, sync.
4. **Something is preserved:** a sort keeps the same elements. A split invoice adds up to the total. The output is valid.
5. **Known change of input, known change of output:** a filter with an extra condition returns a subset. Shuffled input gives the same total. Scaled input gives a scaled result.
6. **Hard to compute, easy to check:** a path is connected and not longer than another one you know.
7. **It doesn't crash,** or only with the documented errors. Weak, but it finds a lot in parsers.

`assert result == a * (1 + rate)` next to code with the same formula proves nothing.

## Write it

```python
from hypothesis import given, example, strategies as st

@given(st.integers(min_value=0, max_value=10**12), st.lists(st.integers(1, 100), min_size=1, max_size=20))
@example(100, [1, 1, 1])
def test_split_keeps_every_cent(total, weights):
    parts = split(total, weights)
    assert sum(parts) == total
    assert len(parts) == len(weights)
    assert all(abs(p - total * w / sum(weights)) < 1.001 for p, w in zip(parts, weights))
```

```ts
import * as fc from "fast-check";      // version 5 has no default export
test("parse reads what format writes", () => {
  fc.assert(fc.property(fc.record({ name: fc.string({ unit: "grapheme" }), tags: fc.array(fc.string()) }),
    (doc) => { expect(parse(format(doc))).toEqual(doc); }));
});
```

## Generators decide the value

- Build valid inputs directly. Filtering (`assume`, `.filter`) throws most away and ends in "too many filtered" or a test that checks hardly anything.
- Leave the ranges as wide as the function promises. If you narrow a range because of a failure, you've found a bug or an undocumented limit. Decide which it is and write it down.
- Real text: fast-check's `fc.string()` gives only ASCII by default. Use `{ unit: "grapheme" }` or `"binary"`. `st.text()` covers all of Unicode.
- Make collisions likely where they matter. Two random ids are never equal, so draw keys from a small set (`st.sampled_from("abc")`) to test duplicates.
- Dates: include 29 February and clock changes. Floats: decide explicitly about NaN, infinity and -0.
- See what's generated: `event()` with `--hypothesis-show-statistics`, or `fc.statistics`. If 90% of the lists are empty or no case reaches the interesting branch, the green result means little.

Keep hand-picked cases beside it. They document, and `@example` makes sure they run every time.

## Things with state

For a cache, editor, cart or queue, generate a list of operations, apply them to the real thing and to a simple model (a dictionary, a list), and compare after each step. Hypothesis has `RuleBasedStateMachine`, fast-check has `fc.commands`. This finds bugs that need three steps in a particular order, which nobody writes by hand.

## When it fails

The tool shrinks the input to a small one. Then:

1. Decide who's wrong: the code, the property or the generator. All three happen.
2. Copy the small case into an ordinary test with a name. The saved seed depends on the version of the library.
3. Fix it, and run again with more cases, because the first failure hides others.

If shrinking ends at something large or the failure doesn't repeat, the code isn't deterministic: time, random numbers, or state between runs. In Hypothesis, fixtures of function scope aren't reset between examples. Create fresh state inside the test.

## Run time

100 examples per property is the default in fast-check and Hypothesis, and fine for each commit. For a nightly run raise it (`settings(max_examples=10_000)`, `fc.assert(p, { numRuns: 10_000 })`). Hypothesis fails a test when one example takes over 200 ms. If the first call is slow because of imports, set `deadline=None`.

## Fuzzing bytes

- One target per entrance, no global state, no files, and quick: over 1,000 runs per second.
- Start with a folder of small real samples. From an empty one the fuzzer needs hours to get past the header.
- Build with sanitizers in C and C++. Without them most memory errors stay unseen.
- Treat hangs and huge allocations as bugs too, and set limits: `-timeout=5 -rss_limit_mb=2048`.
- `go test -fuzz=FuzzParse -fuzztime=60s ./pkg`. Failures are stored in `testdata/fuzz` and run with the normal tests from then on. Commit them.
- `cargo fuzz` needs nightly and works best on Linux.

When coverage stops growing for some time, better samples help more than more hours.

## Check

Plant a bug (an off-by-one, a dropped last element) and confirm that the property finds it within the normal number of runs. If it doesn't, the generator or the property is too weak. Report the number of cases run and any restriction you put on the inputs.
