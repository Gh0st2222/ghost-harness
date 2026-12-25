import DOMPurify from 'dompurify';
import hljs from 'highlight.js/lib/common';
import dockerfile from 'highlight.js/lib/languages/dockerfile';
import powershell from 'highlight.js/lib/languages/powershell';
import { Marked } from 'marked';

hljs.registerLanguage('powershell', powershell);
hljs.registerLanguage('dockerfile', dockerfile);

export const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);

export function highlight(code: string, lang?: string): string {
  try {
    if (lang && hljs.getLanguage(lang)) return hljs.highlight(code, { language: lang, ignoreIllegals: true }).value;
  } catch {}
  return esc(code);
}

const kinds: Record<string, string> = { svelte: 'xml', vue: 'xml', astro: 'xml', dockerfile: 'dockerfile', psm1: 'powershell', psd1: 'powershell', mts: 'typescript', cts: 'typescript', jsonc: 'json', lock: 'ini' };
/** The language of a file, when it is one that can be coloured. */
export function language(path: string): string | undefined {
  const end = path.toLowerCase().split(/[\\/.]/).pop()!;
  const l = kinds[end] ?? end;
  return hljs.getLanguage(l) ? l : undefined;
}
/** Each line as HTML of its own, also where a comment or a string goes over several lines. */
export function highlightLines(code: string, lang: string): string[] {
  let open: string[] = [];
  return highlight(code, lang).split('\n').map((line) => {
    const before = open.join('');
    open = [...open];
    for (const [tag] of line.matchAll(/<span[^>]*>|<\/span>/g)) tag === '</span>' ? open.pop() : open.push(tag);
    return before + line + '</span>'.repeat(open.length);
  });
}

const marked = new Marked({
  gfm: true,
  renderer: {
    code({ text, lang }) {
      const l = (lang ?? '').split(/\s/)[0];
      return `<div class="code"><header><span>${esc(l || 'text')}</span><button data-copy type="button">Copy</button></header><pre><code>${highlight(text, l)}</code></pre></div>`;
    },
    // Pictures on the web would tell their server that this was read, so those stay links.
    image({ href, text }) {
      if (/^(https?:)?\/\//i.test(href)) return `<a href="${esc(href)}">${esc(text || href)}</a>`;
      let file = href;
      try { file = decodeURI(href); } catch {}
      return `<img data-file="${esc(file)}" alt="${esc(text)}">`;
    },
  },
  hooks: { postprocess: (html) => html.replace(/<table>/g, '<div class="table"><table>').replace(/<\/table>/g, '</table></div>') },
});

const cache = new Map<string, string>();

/** Model text can quote anything, so it's cleaned before it becomes HTML. */
export function render(text: string, keep = true): string {
  const hit = cache.get(text);
  if (hit) return hit;
  const html = DOMPurify.sanitize(marked.parse(text, { async: false }), { ADD_ATTR: ['data-copy'], FORBID_TAGS: ['style', 'form', 'iframe', 'video', 'audio'], FORBID_ATTR: ['style', 'id'] });
  if (keep) {
    if (cache.size > 600) cache.delete(cache.keys().next().value!);
    cache.set(text, html);
  }
  return html;
}
