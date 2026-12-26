/** Finds the words that changed inside a changed line. */
export type Range = [number, number];
export interface Marks { a: Range[]; b: Range[] }

const cut = (s: string) => s.match(/[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu) ?? [];
const word = /[\p{L}\p{N}_]/u;

/** How much two lines share, from 0 to 1. */
function alike(a: string[], b: string[]): number {
  const n = new Map<string, number>();
  let all = 0, same = 0;
  for (const t of a) if (t.trim()) (n.set(t, (n.get(t) ?? 0) + 1), (all += t.length));
  for (const t of b) if (t.trim()) {
    all += t.length;
    const k = n.get(t) ?? 0;
    if (k) (n.set(t, k - 1), (same += t.length * 2));
  }
  return all ? same / all : 0;
}

/** The parts of both lines that the other doesn't have. Null when they have too little in common, since then everything would be marked. */
export function changed(one: string, two: string): Marks | null {
  if (one === two) return null;
  if (one.length + two.length > 4000) return ends(one, two);
  const a = cut(one), b = cut(two);
  if (alike(a, b) < 0.4) return null;
  if (a.length * b.length > 250_000) return ends(one, two);
  // The longest common run of pieces, from the end, so it can be read from the start.
  const w = b.length + 1, best = new Uint32Array((a.length + 1) * w);
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--)
    best[i * w + j] = a[i] === b[j] ? best[(i + 1) * w + j + 1] + a[i].length : Math.max(best[(i + 1) * w + j], best[i * w + j + 1]);
  const out: Marks = { a: [], b: [] };
  const add = (l: Range[], from: number, to: number) => (l.at(-1)?.[1] === from ? (l.at(-1)![1] = to) : l.push([from, to]));
  let i = 0, j = 0, x = 0, y = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) ((x += a[i++].length), (y += b[j++].length));
    else if (j >= b.length || (i < a.length && best[(i + 1) * w + j] >= best[i * w + j + 1])) (add(out.a, x, x + a[i].length), (x += a[i++].length));
    else (add(out.b, y, y + b[j].length), (y += b[j++].length));
  }
  return { a: join(one, out.a), b: join(two, out.b) };
}

/** For lines too long to compare word by word: everything between the first and the last difference. */
function ends(one: string, two: string): Marks {
  const most = Math.min(one.length, two.length);
  let p = 0, s = 0;
  while (p < most && one[p] === two[p]) p++;
  while (s < most - p && one[one.length - 1 - s] === two[two.length - 1 - s]) s++;
  // Whole words read better than half of one.
  while (p && word.test(one[p - 1]) && (word.test(one[p] ?? '') || word.test(two[p] ?? ''))) p--;
  while (s && word.test(one[one.length - s]) && (word.test(one[one.length - s - 1] ?? '') || word.test(two[two.length - s - 1] ?? ''))) s--;
  const of = (t: string): Range[] => (t.length - s > p ? [[p, t.length - s]] : []);
  return { a: of(one), b: of(two) };
}

/** From this length on, a line is shown in parts. */
export const LONG = 700;
/** The parts of a very long line worth showing: what changed in it, with a little around. */
export function parts(text: string, marks: Range[]): Range[] {
  const around = 120, most = 500;
  if (!marks.length) return [[0, 300]];
  const out: Range[] = [];
  const add = (from: number, to: number) => {
    // Whole words, unless one goes on for too long.
    for (let n = 0; n < 24 && from > 0 && word.test(text[from]) && word.test(text[from - 1]); n++) from--;
    for (let n = 0; n < 24 && to < text.length && word.test(text[to]) && word.test(text[to - 1]); n++) to++;
    // Never through the middle of an emoji.
    if (/[\uDC00-\uDFFF]/.test(text[from] ?? '')) from--;
    if (/[\uDC00-\uDFFF]/.test(text[to] ?? '')) to++;
    const last = out.at(-1);
    if (last && from - last[1] < 80) last[1] = Math.max(last[1], to);
    else out.push([from, to]);
  };
  for (const [a, b] of marks.slice(0, 12)) {
    const from = Math.max(0, a - around), to = Math.min(text.length, b + around);
    if (b - a <= most) add(from, to);
    else (add(from, a + most / 2), add(b - most / 2, to));
  }
  return out;
}

/** Two changed words with only a space or a sign between them read better as one. */
function join(s: string, l: Range[]): Range[] {
  const out: Range[] = [];
  for (const [from, to] of l) {
    const last = out.at(-1);
    if (last && from - last[1] <= 2 && !word.test(s.slice(last[1], from))) last[1] = to;
    else out.push([from, to]);
  }
  // The space around a word isn't what changed, unless there is nothing else.
  for (const r of out) if (s.slice(...r).trim()) {
    while (!s[r[0]].trim()) r[0]++;
    while (!s[r[1] - 1].trim()) r[1]--;
  }
  return out;
}

/** Which removed line became which added one. Both keep their order. */
export function pairs(del: string[], add: string[]): [number, number][] {
  if (!del.length || !add.length) return [];
  if (del.length * add.length > 2500) return del.length === add.length ? del.map((_, i) => [i, i]) : [];
  const a = del.map(cut), b = add.map(cut), w = b.length + 1;
  const fit = a.map((x) => b.map((y) => alike(x, y)));
  const best = new Float64Array((a.length + 1) * w);
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--)
    best[i * w + j] = Math.max(best[(i + 1) * w + j], best[i * w + j + 1], fit[i][j] >= 0.4 ? fit[i][j] + best[(i + 1) * w + j + 1] : 0);
  const out: [number, number][] = [];
  for (let i = 0, j = 0; i < a.length && j < b.length; ) {
    const v = best[i * w + j];
    if (fit[i][j] >= 0.4 && v === fit[i][j] + best[(i + 1) * w + j + 1]) out.push([i++, j++]);
    else if (v === best[(i + 1) * w + j]) i++;
    else j++;
  }
  return out;
}

/** Puts the marks into a line that is already HTML. They never cross a tag, and `&lt;` counts as one letter. */
export function mark(html: string, ranges: Range[]): string {
  let at = 0, k = 0, on = false, out = '';
  for (const [piece] of html.matchAll(/<[^>]*>|&[^;\s]+;|[^<&]|[<&]/gsu)) {
    if (piece.length > 1 && piece[0] === '<') {
      if (on) out += '</mark>';
      on = false;
      out += piece;
      continue;
    }
    while (k < ranges.length && at >= ranges[k][1]) k++;
    const want = k < ranges.length && at >= ranges[k][0];
    if (want !== on) out += want ? '<mark>' : '</mark>';
    on = want;
    out += piece;
    at += piece[0] === '&' && piece.length > 1 ? 1 : piece.length;
  }
  return on ? out + '</mark>' : out;
}
