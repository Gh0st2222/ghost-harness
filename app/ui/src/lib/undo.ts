import type { Changes } from './types';

const list = (p: string[]) => (p.length > 4 ? `${p.slice(0, 3).join(', ')} and ${p.length - 3} more` : p.join(', '));

/** What the list of changes can't show or take back, in plain sentences. */
export function gaps(d: Changes): string[] {
  const out: string[] = [];
  if (d.why) out.push(`${d.files.length ? 'Some changes' : 'Changes'} can’t be shown or undone here, because ${d.why[0] === 'G' ? d.why : d.why[0].toLowerCase() + d.why.slice(1)}.${d.lost.length ? ` This affects ${list(d.lost)}.` : ''}`);
  if (d.unrecorded.length) out.push(`Changed, but not covered by undo: ${list(d.unrecorded)}.`);
  return out;
}
