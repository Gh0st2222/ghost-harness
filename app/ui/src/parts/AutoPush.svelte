<script lang="ts">
  import { app, home, many } from '../lib/store.svelte';
  /** The switch that lets commits go to the remote by themselves, and how that stands. `everyone` when the repository is public. */
  let { remote, everyone = false, changed }: { remote: string; everyone?: boolean; changed?: () => void } = $props();
  const m = app.meta!;
  const u = $derived(app.upload(home(m)));
  const running = $derived(app.now.running);
  let busy = $state(false);
  async function set(on: boolean) {
    busy = true;
    const s = await app.do<typeof app.settings>('set_auto_push', { id: m.id, on });
    if (s) ((app.settings = s), changed?.());
    busy = false;
  }
  const time = (at: number) => new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
</script>

<div class="auto">
  <button class="check" role="switch" aria-checked={!!u} disabled={busy} onclick={() => set(!u)}><i class="sw" class:on={!!u}></i><span class="grow"><b>Auto-push</b>
    <small>Ghost commits finished work without asking, and each commit goes to {remote} by itself.{app.settings.push_review ? ' A second reader looks at larger changes first.' : ''}{everyone ? ' Everyone can see it there.' : ''} Nothing there is overwritten, and a commit that seems to hold a password or key stays here.</small></span></button>
  {#if u?.error}
    <p class:bad={u.who !== 'later'} role="status">{u.error}{u.next ? ` The commits go out with the next one, or at ${time(u.next)}.` : ''}{u.who === 'later' ? ' Ghost tries again by itself.' : u.who === 'agent' && running ? ' Ghost knows and will see to it.' : ''}</p>
    <div class="acts">
      {#if u.who === 'agent' && !running}<button class="btn small main" disabled={!app.hasKey} onclick={() => app.send(`${u.next ? 'The app holds back the commits of this project for now.' : "The app couldn't push the commits of this project by itself."} ${u.error} Put that right without losing any work of others or mine. The app then pushes by itself.`, [])}>Let Ghost fix it</button>{/if}
      <button class="btn small" disabled={busy || u.busy} onclick={() => set(true)}>{u.busy ? 'Pushing' : u.next ? 'Push now' : 'Try again'}</button>
    </div>
  {:else if u}<p role="status">{u.reading ? `A second reader looks at ${many(u.reading, 'commit')} first.` : u.busy ? 'Pushing now.' : u.next ? `New commits are read together and go out at ${time(u.next)}.` : u.at ? `Pushed ${many(u.sent, 'commit')} at ${time(u.at)}.` : 'On. The next commit goes out by itself.'}</p>{/if}
</div>

<style>
  .check { display: flex; align-items: flex-start; gap: 11px; width: 100%; text-align: left; } .check .sw { margin-top: 2px; }
  b { font-weight: 550; } small { display: block; margin-top: 2px; color: var(--faint); font-size: 0.93em; text-wrap: pretty; }
  p { margin: 8px 0 0; color: var(--soft); overflow-wrap: anywhere; } p.bad { color: var(--warn); }
  .acts { display: flex; gap: 6px; margin-top: 9px; }
</style>
