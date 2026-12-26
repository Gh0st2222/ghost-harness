// Which words of a line are marked as changed. Usage: node tests/words.mjs
import assert from 'node:assert/strict';
import { changed, mark, pairs, parts as shown } from '../app/ui/src/lib/words.ts';
const parts = (s, l) => l.map(([a, b]) => s.slice(a, b));
const both = (a, b) => { const m = changed(a, b); return m && [parts(a, m.a), parts(b, m.b)]; };

assert.deepEqual(both('const high = 12;', 'const high = 14;'), [['12'], ['14']]);
assert.deepEqual(both('tides() {', 'tides(day) {'), [[], ['day']]);
assert.deepEqual(both('  return a;', '    return a;'), [['  '], ['    ']], 'indentation');
assert.deepEqual(both('the quick fox jumps', 'the slow red fox jumps'), [['quick'], ['slow red']], 'neighbours become one mark');
assert.equal(both('import a from "b";', '}'), null, 'nothing in common');
assert.equal(both('same', 'same'), null);
assert.deepEqual(both('größe = 1', 'größe = 2'), [['1'], ['2']], 'letters beyond English');

assert.deepEqual(pairs(['let a = 1;', 'let b = 2;'], ['// new comment here', 'let a = 5;', 'let b = 6;']), [[0, 1], [1, 2]], 'an added line in between');
assert.deepEqual(pairs([], ['x']), []);

assert.equal(mark('a &lt; b', [[2, 3]]), 'a <mark>&lt;</mark> b', 'one letter written as several');
assert.equal(mark('<span class="k">const</span> x', [[3, 7]]), '<span class="k">con<mark>st</mark></span><mark> x</mark>', 'never across a tag');
assert.equal(mark('a😀b', [[3, 4]]), 'a😀<mark>b</mark>', 'letters of two units');
assert.equal(mark('abc', []), 'abc');
// Lines that go on for pages: from the first difference to the last, and only that with a little around it is shown.
const page = Array.from({ length: 6000 }, (_, i) => `word${i}`).join(' ');
assert.deepEqual(both(page, page.replace('word3000 ', 'other3000 ')), [['word3000'], ['other3000']], 'a long line');
assert.deepEqual(both(page, page + ' end').at(-1), [' end']);
const seen = shown(page, changed(page, page.replace('word3000 ', 'other3000 ')).a).map(([a, b]) => page.slice(a, b));
assert.ok(seen.length === 1 && seen[0].length < 320 && seen[0].includes(' word3000 ') && /^word\d+ .* word\d+$/.test(seen[0]), 'whole words around the change');
assert.ok(shown(page, [[100, 30000]]).every(([a, b]) => b - a < 460), 'the middle of a long change is left out');
const smile = '😀'.repeat(2000); for (const [a, b] of shown(smile, [[1001, 1003]])) assert.equal(encodeURIComponent(smile.slice(a, b)).length % 12, 0, 'no emoji is cut in two');
// Whatever is marked, the text stays what it was.
const words = ['if', 'x', ' ', ' ', '(', ')', '&lt;', '&amp;', '<span class="h">', '</span>', '"é"', '12'];
let seed = 7; const rnd = (n) => (seed = (seed * 48271) % 2147483647) % n;
for (let i = 0; i < 4000; i++) {
  const s = Array.from({ length: rnd(14) }, () => words[rnd(words.length)]).join(''), a = rnd(9), b = a + rnd(9);
  assert.equal(mark(s, [[a, b], [b + 2, b + 5]]).replace(/<\/?mark>/g, ''), s);
}
const t = performance.now(); pairs(Array(50).fill('const value = compute(a, b, c);'), Array(50).fill('const value = compute(a, b, d);')); changed('x '.repeat(900), 'y x '.repeat(500)); assert.ok(performance.now() - t < 400, 'quick enough');
console.log('words: all right');
