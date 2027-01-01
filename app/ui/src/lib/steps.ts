import type { Call, ToolEntry } from './types';

export interface Label { icon: string; verb: string; what: string; code?: boolean }

/** Half-written arguments still say what the step is about. */
export function args(c: Call): any {
  try {
    return JSON.parse(c.args);
  } catch {
    const out: any = {};
    for (const m of c.args.matchAll(/"(\w+)"\s*:\s*"((?:[^"\\]|\\.)*)"/g)) out[m[1]] = m[2];
    return out;
  }
}

const host = (u: string) => {
  try {
    const x = new URL(u);
    return x.protocol === 'file:' ? decodeURIComponent(x.pathname.split('/').pop() ?? u) : x.host + (x.pathname.length > 1 ? x.pathname : '');
  } catch {
    return u;
  }
};

/** What the user would call control 4: its name from the list the agent was looking at. */
export function named(list: string, n: unknown): string {
  const line = list.match(new RegExp(`^\\s*\\[${Number(n)}\\] (.*)$`, 'm'))?.[1];
  return line?.match(/"([^"]+)"/)?.[1] ?? '';
}

/** A path as somebody would say it: from the project on, and only its end when it's long. */
export function near(path: string, project = ''): string {
  const p = path.replaceAll('/', '\\'), root = project.replaceAll('/', '\\').replace(/\\$/, '');
  const at = root && p.toLowerCase().startsWith(root.toLowerCase() + '\\') ? p.slice(root.length + 1) : p;
  const parts = at.split('\\').filter(Boolean);
  return parts.length > 3 ? `…\\${parts.slice(-2).join('\\')}` : at;
}

export function label(name: string, a: any, r?: ToolEntry, running = false, seen = ''): Label {
  const t = (done: string, doing: string) => (running ? doing : done);
  const spot = a.element ? named(seen, a.element) || 'a control' : a.x != null ? `at ${a.x}, ${a.y}` : '';
  switch (name) {
    case 'read': return { icon: 'file', verb: t('Read', 'Reading'), what: a.path ?? '', code: true };
    case 'grep': return { icon: 'search', verb: t('Searched for', 'Searching for'), what: a.pattern ?? '', code: true };
    case 'glob': return { icon: 'search', verb: t('Listed files', 'Listing files'), what: a.pattern ?? '', code: true };
    case 'edit': return { icon: 'pencil', verb: t(r && !r.ok ? "Couldn't edit" : 'Edited', 'Editing'), what: a.path ?? '', code: true };
    case 'write': return { icon: 'pencil', verb: t(r?.view?.created ? 'Created' : 'Wrote', 'Writing'), what: a.path ?? '', code: true };
    case 'shell': return a.about ? { icon: 'terminal', verb: a.about, what: '' } : { icon: 'terminal', verb: t('Ran', 'Running'), what: a.command ?? '', code: true };
    case 'process': return { icon: 'terminal', verb: a.action === 'stop' ? t('Stopped a background command', 'Stopping a background command') : a.action === 'wait' ? t('Waited for a background command', 'Waiting for a background command') : t('Checked a background command', 'Watching a background command'), what: a.action === 'wait' && a.until ? `“${a.until}”` : '' };
    case 'plan': {
      const v = r?.view, line = v?.lines?.[0], s = v?.score;
      if (line) return { icon: 'flag', verb: !line.before ? 'Set a finish line' : line.after ? 'Changed a finish line' : 'Dropped a finish line', what: line.after ? `Done when ${line.after}` : line.stage };
      if (s) return { icon: 'flag', verb: !s.before ? 'Chose a score' : s.after ? 'Changed the score' : 'Dropped the score', what: (s.after ?? s.before).name };
      return { icon: 'list', verb: 'Updated the plan', what: '' };
    }
    case 'ask': return { icon: 'question', verb: t('Asked you', 'Asking you'), what: a.question ?? '' };
    case 'finish': return { icon: 'moon', verb: r && !r.ok ? 'Wanted to finish, but steps were still open' : r?.output.startsWith('Not finished yet') ? 'Looked back at what you asked for' : a.state === 'blocked' ? 'Stopped, because the rest needs you' : t('Finished everything', 'Finishing'), what: '' };
    case 'agent': return { icon: 'split', verb: t('Helper finished', 'Helper working'), what: a.title ?? '' };
    case 'skill': return a.name ? { icon: 'book', verb: t('Read the guide', 'Reading the guide'), what: a.name, code: true } : { icon: 'book', verb: 'Looked for a guide', what: a.search ?? a.category ?? '' };
    case 'fetch': return { icon: 'globe', verb: t('Read', 'Reading'), what: host(a.url ?? '') + (a.find ? ` for “${a.find}”` : '') };
    case 'search': return { icon: 'globe', verb: t('Searched the web for', 'Searching the web for'), what: a.query ?? '' };
    case 'recall': return { icon: 'search', verb: t('Looked back in this chat', 'Looking back in this chat'), what: a.find ? `for “${a.find}”` : '' };
    case 'remember': {
      const [did, doing] = a.action === 'remove' ? [r?.view?.theirs ? 'Removed a note of yours' : 'Removed a note', 'Removing a note'] : a.action === 'change' ? [r?.view?.theirs ? 'Changed a note of yours' : 'Changed a note', 'Changing a note'] : ['Noted', 'Noting'];
      const old = String(r?.view?.before ?? a.old ?? '').replace(/^- /, '').split(' Why: ')[0].replace(/\.$/, '');
      return { icon: 'bookmark', verb: t(r && !r.ok ? "Couldn't note" : did, doing), what: a.action === 'remove' ? old : a.note ?? '' };
    }
    case 'browser': {
      const v: Record<string, [string, string]> = { open: [t('Opened', 'Opening'), host(a.url ?? '')], look: ['Looked at the page', ''], click: ['Clicked', spot], hover: ['Hovered over', spot], type: ['Typed', a.text ?? ''], key: ['Pressed', a.keys ?? ''], scroll: ['Scrolled the page', ''], drag: ['Dragged', spot], back: ['Went back', ''], forward: ['Went forward', ''], reload: ['Reloaded the page', ''], resize: ['Resized the page', `${a.width ?? ''} × ${a.height ?? ''}`], script: ['Ran a script in the page', ''], console: ['Read the page console', ''] };
      const [verb, what] = v[a.action] ?? ['Used the browser', ''];
      return { icon: 'globe', verb, what };
    }
    case 'screen': {
      const v: Record<string, [string, string]> = { apps: ['Listed open windows', ''], attach: [t('Joined a window', 'Asking for a window'), r?.view?.title ?? ''], launch: [t('Opened', 'Opening'), String(a.app ?? '').split(/[\\/]/).pop()!.replace(/\.exe$/i, '')], look: ['Looked at the window', ''], click: ['Clicked', spot], type: ['Typed', a.text ?? ''], set: ['Filled in', a.text ?? ''], key: ['Pressed', a.keys ?? ''], scroll: ['Scrolled', ''], drag: ['Dragged', spot], wait: ['Waited', ''], release: ['Let go of the window', ''] };
      const [verb, what] = v[a.action] ?? ['Used a window', ''];
      return { icon: 'cursor', verb, what };
    }
  }
  const m = name.match(/^mcp__(.+?)__(.+)$/);
  return { icon: 'plug', verb: m ? m[1] : name, what: m ? m[2] : '' };
}
