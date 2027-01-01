// Turns the typefaces of today's window (.woff2) into plain font files, which is what Windows loads. Nothing in them changes.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { brotliDecompressSync } from 'node:zlib';

const here = dirname(fileURLToPath(import.meta.url));
const TAGS = 'cmap head hhea hmtx maxp name OS/2 post cvt_ fpgm glyf loca prep CFF_ VORG EBDT EBLC gasp hdmx kern LTSH PCLT VDMX vhea vmtx BASE GDEF GPOS GSUB EBSC JSTF MATH CBDT CBLC COLR CPAL SVG_ sbix acnt avar bdat bloc bsln cvar fdsc feat fmtx fvar gvar hsty just lcar mort morx opbd prop trak Zapf Silf Glat Gloc Feat Sill'.split(' ').map((t) => t.replace('_', ' '));

class Reader {
  constructor(b, at = 0) { this.b = b; this.at = at; }
  u8() { return this.b[this.at++]; }
  u16() { return (this.u8() << 8) | this.u8(); }
  i16() { return (this.u16() << 16) >> 16; }
  u32() { return this.u16() * 65536 + this.u16(); }
  take(n) { return this.b.subarray(this.at, (this.at += n)); }
  base128() { let n = 0; for (let i = 0; i < 5; i++) { const c = this.u8(); n = n * 128 + (c & 127); if (!(c & 128)) return n; } throw new Error('bad length'); }
  short() { const c = this.u8(); return c === 253 ? this.u16() : c === 255 ? this.u8() + 253 : c === 254 ? this.u8() + 506 : c; }
}
class Writer {
  constructor() { this.l = []; }
  u8(n) { this.l.push(n & 255); }
  u16(n) { this.u8(n >> 8); this.u8(n); }
  u32(n) { this.u16(Math.floor(n / 65536)); this.u16(n); }
  bytes(b) { for (const x of b) this.l.push(x); }
  get buffer() { return Buffer.from(this.l); }
}

/** Glyphs are stored by kind of value, which packs better. This puts each one back together. */
function glyphs(data) {
  const r = new Reader(data);
  r.u16();
  const options = r.u16(), count = r.u16();
  r.u16();
  const sizes = Array.from({ length: 7 }, () => r.u32());
  const part = sizes.map((n) => new Reader(r.take(n)));
  const [contours, points, flags, glyph, composite, box, code] = part;
  const overlap = options & 1 ? r.take((count + 7) >> 3) : null;
  const boxed = box.take(((count + 31) >> 5) << 2);
  const out = [], left = [];
  for (let g = 0; g < count; g++) {
    const w = new Writer(), n = contours.i16(), own = boxed[g >> 3] & (128 >> (g & 7));
    if (!n) { out.push(Buffer.alloc(0)); left.push(0); continue; }
    if (n < 0) {
      const from = composite.at;
      let f, instructions = false;
      do { f = composite.u16(); composite.u16(); instructions ||= !!(f & 0x100); composite.take((f & 1 ? 4 : 2) + (f & 8 ? 2 : f & 0x40 ? 4 : f & 0x80 ? 8 : 0)); } while (f & 0x20);
      const b = [box.i16(), box.i16(), box.i16(), box.i16()];
      w.u16(0xffff); b.forEach((x) => w.u16(x)); w.bytes(composite.b.subarray(from, composite.at));
      if (instructions) { const k = glyph.short(); w.u16(k); w.bytes(code.take(k)); }
      left.push(b[0]); out.push(w.buffer); continue;
    }
    const ends = []; let total = 0;
    for (let i = 0; i < n; i++) ends.push((total += points.short()) - 1);
    const sign = (f, x) => (f & 1 ? x : -x);
    const steps = []; let x = 0, y = 0, x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9;
    for (let i = 0; i < total; i++) {
      const raw = flags.u8(), f = raw & 127; let dx, dy;
      if (f < 10) { dx = 0; dy = sign(f, ((f & 14) << 7) + glyph.u8()); }
      else if (f < 20) { dx = sign(f, (((f - 10) & 14) << 7) + glyph.u8()); dy = 0; }
      else if (f < 84) { const a = f - 20, b = glyph.u8(); dx = sign(f, 1 + (a & 0x30) + (b >> 4)); dy = sign(f >> 1, 1 + ((a & 0x0c) << 2) + (b & 15)); }
      else if (f < 120) { const a = f - 84; dx = sign(f, 1 + (Math.floor(a / 12) << 8) + glyph.u8()); dy = sign(f >> 1, 1 + (((a % 12) >> 2) << 8) + glyph.u8()); }
      else if (f < 124) { const a = glyph.u8(), b = glyph.u8(); dx = sign(f, (a << 4) + (b >> 4)); dy = sign(f >> 1, ((b & 15) << 8) + glyph.u8()); }
      else { dx = sign(f, glyph.u16()); dy = sign(f >> 1, glyph.u16()); }
      x += dx; y += dy;
      x0 = Math.min(x0, x); y0 = Math.min(y0, y); x1 = Math.max(x1, x); y1 = Math.max(y1, y);
      steps.push([dx, dy, !(raw >> 7)]);
    }
    const b = own ? [box.i16(), box.i16(), box.i16(), box.i16()] : [x0, y0, x1, y1];
    w.u16(n); b.forEach((v) => w.u16(v)); ends.forEach((e) => w.u16(e));
    const k = glyph.short(); w.u16(k); w.bytes(code.take(k));
    const lap = overlap && overlap[g >> 3] & (128 >> (g & 7)) ? 0x40 : 0;
    steps.forEach(([, , on], i) => w.u8((on ? 1 : 0) | (i ? 0 : lap)));
    steps.forEach((s) => w.u16(s[0])); steps.forEach((s) => w.u16(s[1]));
    left.push(b[0]); out.push(w.buffer);
  }
  return { out, left };
}

function convert(file) {
  const r = new Reader(readFileSync(file));
  if (r.u32() !== 0x774f4632) throw new Error('not a woff2 file');
  const flavor = r.u32(); r.u32(); const n = r.u16(); r.u16(); r.u32(); const packed = r.u32(); r.at = 48;
  const list = [];
  for (let i = 0; i < n; i++) {
    const f = r.u8(), tag = (f & 63) === 63 ? r.take(4).toString('latin1') : TAGS[f & 63], size = r.base128(), v = f >> 6;
    const changed = tag === 'glyf' || tag === 'loca' ? v !== 3 : v !== 0;
    list.push({ tag, changed, length: changed ? r.base128() : size });
  }
  const all = new Reader(brotliDecompressSync(r.take(packed)));
  const t = {}, changed = {};
  for (const x of list) (t[x.tag] = Buffer.from(all.take(x.length))), (changed[x.tag] = x.changed);
  let left = [];
  if (changed.glyf) {
    const g = glyphs(t.glyf), at = new Writer(); let sum = 0;
    left = g.left;
    const body = g.out.map((b) => { at.u32(sum); const p = Buffer.concat([b, Buffer.alloc((4 - (b.length % 4)) % 4)]); sum += p.length; return p; });
    at.u32(sum);
    (t.glyf = Buffer.concat(body)), (t.loca = at.buffer);
    t.head.writeInt16BE(1, 50);
  }
  if (changed.hmtx) {
    const h = new Reader(t.hmtx), f = h.u8(), count = t.maxp.readUInt16BE(4), wide = t.hhea.readUInt16BE(34), w = new Writer();
    const step = Array.from({ length: wide }, () => h.u16());
    const a = Array.from({ length: wide }, (_, i) => (f & 1 ? left[i] : h.i16())), b = Array.from({ length: count - wide }, (_, i) => (f & 2 ? left[wide + i] : h.i16()));
    step.forEach((s, i) => (w.u16(s), w.u16(a[i]))); b.forEach((x) => w.u16(x));
    t.hmtx = w.buffer;
  }
  const sum = (b) => { let s = 0; const p = Buffer.concat([b, Buffer.alloc((4 - (b.length % 4)) % 4)]); for (let i = 0; i < p.length; i += 4) s = (s + p.readUInt32BE(i)) >>> 0; return s; };
  const tags = Object.keys(t).sort(), head = new Writer(), e = Math.floor(Math.log2(tags.length));
  head.u32(flavor); head.u16(tags.length); head.u16(16 << e); head.u16(e); head.u16(tags.length * 16 - (16 << e));
  t.head.writeUInt32BE(0, 8);
  let at = 12 + 16 * tags.length; const body = [];
  for (const k of tags) { head.bytes(Buffer.from(k, 'latin1')); head.u32(sum(t[k])); head.u32(at); head.u32(t[k].length); const p = Buffer.concat([t[k], Buffer.alloc((4 - (t[k].length % 4)) % 4)]); body.push(k === 'head' ? (t.place = at, p) : p); at += p.length; }
  const font = Buffer.concat([head.buffer, ...body]);
  font.writeUInt32BE((0xb1b0afba - sum(font)) >>> 0, t.place + 8);
  return font;
}

const from = process.argv[2] ?? join(here, '../app/ui/node_modules'), to = process.argv[3] ?? join(here, 'fonts');
mkdirSync(to, { recursive: true });
for (const [name, file] of [
  ['anton', '@fontsource/anton/files/anton-latin-400-normal'],
  ['plex-mono', '@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-400-normal'],
  ['plex-mono-bold', '@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-600-normal'],
  ['hanken', '@fontsource-variable/hanken-grotesk/files/hanken-grotesk-latin-wght-normal'],
]) writeFileSync(join(to, `${name}.ttf`), convert(join(from, `${file}.woff2`)));
console.log('The typefaces are ready.');
