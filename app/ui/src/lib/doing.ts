import type { Live } from './store.svelte';
import type { Meta } from './types';
import { label } from './steps';

/** What the time goes to right now. The names are those of the engine's count. */
export type Part = 'think' | 'wait' | 'run' | 'idle' | 'condense' | 'other';
export interface Doing { text: string; about: string; since: number; part: Part }

const cut = (s: string, n = 60) => (s.length > n ? s.slice(0, n - 1).trimEnd() + '…' : s);
const pauses = (c: string) => [...c.matchAll(/sleep(?:\s+-s(?:econds)?)?\s+(\d+)/gi)].some((m) => +m[1] >= 10);

/** What Ghost does or waits for, and since when. */
export function doing(l: Live, away: Meta['away']): Doing {
  const say = (text: string, since: number, part: Part, about = ''): Doing => ({ text, about, since, part });
  if (l.asks.length) return say('Waiting for your answer', l.asked, 'idle');
  if (away?.rest) return say(`Resting until ${new Date(away.rest).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}, then it looks again`, l.at, 'idle', away.need);
  const step = Object.values(l.active).sort((a, b) => a.at - b.at)[0];
  if (step) {
    const { name, at } = step, a = step.args ?? {};
    const until = String(a.until ?? '').trim();
    if (name === 'process' && a.action !== 'stop' && a.action !== 'list') {
      const job = cut(l.processes.find((p) => p.id === a.id)?.about || 'a background command');
      return say(until ? `Waiting for “${cut(until)}” from “${job}”` : a.action === 'wait' ? `Waiting for “${job}” to end` : `Looking at “${job}”`, at, 'wait');
    }
    const about = String(a.about || a.command || '');
    if (name === 'shell') return until ? say(`Waiting for “${cut(until)}”`, at, 'wait', about) : say(`${pauses(String(a.command)) ? 'Waiting' : 'Running'}: ${about}`, at, pauses(String(a.command)) ? 'wait' : 'run');
    if (name === 'agent') return say(`A helper is working: ${a.title ?? ''}`, at, 'run');
    const w = label(name, a, undefined, true);
    return say(`${w.verb} ${w.what}`.trim(), at, 'other');
  }
  if (l.notice) return say(l.notice, l.at, l.notice.startsWith('Condensing') ? 'condense' : 'other');
  if (l.writing) return say('Writing the next step', l.at, 'think');
  return say(l.text ? 'Writing its answer' : l.reasoning ? 'Thinking' : 'Waiting for the model', l.at, 'think');
}
