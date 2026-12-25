import { listen } from '@tauri-apps/api/event';

type Out = { data?: Uint8Array; ended?: boolean };
/** Recent terminal output by session, so a terminal looks the same after its pane was closed. */
const history = new Map<string, Uint8Array[]>();
const open = new Map<string, (o: Out) => void>();

/** The terminals of each session, and the one in view. */
export const shells = new Map<string, { ids: string[]; at: string }>();

/** A shell may only start after this. It waits for an answer to its first message, so losing that one would hang it. */
export const listening = listen<any>('terminal', ({ payload: p }) => {
  if (p.ended) {
    history.delete(p.id);
    open.get(p.id)?.({ ended: true });
    return;
  }
  const data = Uint8Array.from(atob(p.data), (c) => c.charCodeAt(0));
  const l = history.get(p.id) ?? [];
  l.push(data);
  if (l.length > 900) l.splice(0, 300);
  history.set(p.id, l);
  open.get(p.id)?.({ data });
});

/** Hands over what was printed so far, then calls `on` for everything new. Returns a function that detaches. */
export function attach(id: string, on: (o: Out) => void): { past: Uint8Array[]; off: () => void } {
  open.set(id, on);
  return { past: [...(history.get(id) ?? [])], off: () => void (open.get(id) === on && open.delete(id)) };
}
