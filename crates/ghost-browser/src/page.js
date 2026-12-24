(() => {
  // Runs inside the page: writes what a person would see as text and numbers what can be used.
  const refs = [];
  const lines = [];
  let line = '', length = 0, hidden = 0;
  const LIMIT = 16000;
  const push = (s) => { if (length > LIMIT) { hidden++; return; } lines.push(s); length += s.length + 1; };
  const flush = () => { const t = line.replace(/\s+/g, ' ').trim(); if (t) push(t.length > 700 ? t.slice(0, 700) + '...' : t); line = ''; };
  const clean = (s, n = 120) => (s || '').replace(/\s+/g, ' ').trim().slice(0, n);
  const labelOf = (el) => {
    const by = el.getAttribute('aria-labelledby');
    const named = by && by.split(/\s+/).map((i) => el.getRootNode().getElementById?.(i)?.innerText).filter(Boolean).join(' ');
    return clean(el.getAttribute('aria-label') || named || (el.labels && [...el.labels].map((l) => l.innerText).join(' ')) || (['INPUT', 'SELECT', 'TEXTAREA'].includes(el.tagName) ? '' : el.innerText) || el.placeholder || el.title || el.alt || el.querySelector?.('img[alt]')?.alt || el.querySelector?.('svg title')?.textContent || el.name || el.id);
  };
  const kindOf = (el) => {
    const role = el.getAttribute('role');
    if (role && /^(button|link|checkbox|radio|tab|menuitem|menuitemcheckbox|option|switch|combobox|textbox|searchbox|slider|treeitem)$/.test(role)) return role;
    switch (el.tagName) {
      case 'A': return el.href ? 'link' : null;
      case 'BUTTON': case 'SUMMARY': return 'button';
      case 'SELECT': return 'dropdown';
      case 'TEXTAREA': return 'field';
      case 'INPUT': return el.type === 'hidden' ? null : /^(checkbox|radio|file|range|color)$/.test(el.type) ? el.type : /^(button|submit|reset|image)$/.test(el.type) ? 'button' : 'field';
    }
    if (el.isContentEditable && !el.parentElement?.isContentEditable) return 'field';
    if (el.onclick || el.hasAttribute('onclick') || (el.tabIndex >= 0 && el.hasAttribute('tabindex') && getComputedStyle(el).cursor === 'pointer')) return 'clickable';
    return null;
  };
  const walk = (node) => {
    if (node.nodeType === 3) { line += node.data; return; }
    if (node.nodeType !== 1) return;
    const tag = node.tagName;
    if (/^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|HEAD)$/.test(tag)) return;
    const css = getComputedStyle(node);
    if (css.display === 'none' || css.visibility === 'hidden' && !node.children.length || css.opacity === '0' && tag !== 'INPUT') return;
    const kind = kindOf(node);
    if (kind) {
      const box = node.getBoundingClientRect();
      if (box.width > 0 && box.height > 0) {
        flush();
        refs.push(node);
        const state = [];
        if (node.disabled || node.getAttribute('aria-disabled') === 'true') state.push('disabled');
        if (node.checked || node.getAttribute('aria-checked') === 'true') state.push('on');
        if (node.getAttribute('aria-selected') === 'true') state.push('selected');
        if (node.getAttribute('aria-expanded')) state.push(node.getAttribute('aria-expanded') === 'true' ? 'expanded' : 'collapsed');
        if (node.getRootNode().activeElement === node) state.push('focused');
        if (box.bottom < 0 || box.top > innerHeight) state.push('off screen');
        let s = `[${refs.length}] ${kind}`;
        const name = labelOf(node);
        if (name) s += ` "${name}"`;
        if (kind === 'dropdown') s += ` = "${clean(node.selectedOptions?.[0]?.text)}" of ${clean([...node.options].slice(0, 25).map((o) => o.text).join(' | '), 300)}`;
        else if (node.type === 'password') s += node.value ? ' (filled)' : '';
        else if (node.value && /^(field|range|textbox|searchbox|combobox)$/.test(kind)) s += ` = "${clean(node.value, 200)}"`;
        if (tag === 'A') { const h = node.getAttribute('href') || ''; if (h && !h.startsWith('javascript:')) s += ` -> ${clean(h, 100)}`; }
        if (state.length) s += ` (${state.join(', ')})`;
        push(s);
        // Fields and buttons are fully described. Cards that contain more are not.
        if (kind !== 'clickable' || !node.querySelector('a,button,input,select,textarea')) return;
      }
    }
    const heading = /^H([1-6])$/.exec(tag);
    const block = css.display !== 'inline' && css.display !== 'contents';
    if (block) flush();
    if (heading) line += '#'.repeat(+heading[1]) + ' ';
    if (tag === 'LI') line += '- ';
    if (tag === 'IMG' && node.alt) line += ` (image: ${clean(node.alt)}) `;
    if (tag === 'IFRAME') {
      try { if (node.contentDocument?.body) walk(node.contentDocument.body); } catch { push('(a frame from another site)'); }
    }
    for (const c of (node.shadowRoot ? node.shadowRoot.childNodes : node.childNodes)) walk(c);
    if (tag === 'TD' || tag === 'TH') line += ' | ';
    if (block) flush();
  };
  walk(document.body || document.documentElement);
  flush();
  window.__ghost = refs;
  if (hidden) lines.push(`(${hidden} more lines not shown)`);
  const high = Math.max(document.documentElement.scrollHeight, document.body?.scrollHeight || 0);
  return { title: document.title, url: location.href, text: lines.join('\n'), at: Math.round(scrollY), view: innerHeight, high };
})()
