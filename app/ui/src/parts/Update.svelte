<script lang="ts">
  import { render } from '../lib/md';
  import { app } from '../lib/store.svelte';
  const u = $derived(app.update);
  const f = $derived(u.found);
  const n = $derived(app.sessions.filter((s) => s.running).length);
  const asks = $derived(app.sessions.find((s) => s.running && s.waiting));
  const mb = (b: number) => (b / 1e6).toFixed(1);
  const part = $derived(f ? Math.min(1, u.done / f.size) : 0);
  const grab = (e: HTMLElement) => e.focus();
  const go = (wait: boolean) => app.do('update_go', { wait });
  function link(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest('a');
    if (!a) return;
    e.preventDefault();
    const url = a.getAttribute('href') ?? '';
    if (/^https?:/.test(url)) app.do('open_link', { url });
  }
</script>

{#if f}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={(e) => e.target === e.currentTarget && (app.dialog = null)}>
    <div class="float card" role="dialog" aria-label="New version">
      <h2>Ghost {f.version} is out</h2>
      <p>You have {app.version}. Your sessions, settings and keys stay.</p>
      {#if f.notes.trim()}<div class="notes md select" onclick={link}>{@html render(f.notes)}</div>{/if}
      {#if u.installed && n && !u.doing}<p>Ghost is working. It can come to a safe point, update itself in about a minute and then carry on{app.sessions.some((s) => s.running && s.away) ? ', also while you sleep' : ''}.</p>{/if}
      {#if u.error}<p class="bad" role="alert">{u.error}</p>{/if}
      {#if u.doing === 'loading' || u.doing === 'leaving'}
        <div class="bar" role="progressbar" aria-label="Download" aria-valuenow={Math.round(part * 100)}><i style:transform="scaleX({u.doing === 'leaving' ? 1 : part})"></i></div>
        <div class="acts"><span>{u.doing === 'leaving' ? 'Ghost closes and comes back in a moment' : `${mb(u.done)} of ${mb(f.size)} MB`}</span>{#if u.doing === 'loading'}<button class="btn quiet" onclick={() => app.do('update_cancel')}>Cancel</button>{/if}</div>
      {:else if u.doing === 'waiting'}
        <div class="acts"><span>{#if asks}Downloaded. First answer the question in “{asks.title}”.{:else}Downloaded. Ghost brings {n > 1 ? 'the sessions' : 'its work'} to a safe point first.{/if}</span><button class="btn quiet" onclick={() => app.do('update_cancel')}>Cancel</button></div>
      {:else}
        <div class="acts">
          {#if !u.installed}
            <button class="btn main" use:grab onclick={() => app.do('open_link', { url: f.page })}>Open its page</button>
          {:else if n}
            <button class="btn main" use:grab onclick={() => go(true)}>Update, then carry on</button>
            <button class="btn danger" onclick={() => go(false)}>Stop and update now</button>
          {:else}
            <button class="btn main" use:grab onclick={() => go(false)}>Update now</button>
          {/if}
          <button class="btn quiet" onclick={() => (app.dialog = null)}>Later</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 70; display: grid; place-items: center; background: rgb(0 0 0 / 0.5); padding: 20px; }
  .card { position: static; width: min(560px, 100%); max-height: min(640px, 100%); padding: 20px 22px; display: flex; flex-direction: column; }
  h2 { margin: 0 0 6px; font-size: 1.25em; font-weight: 650; } p { margin: 0 0 14px; color: var(--soft); }
  .notes { overflow-y: auto; min-height: 60px; padding: 12px 14px; margin-bottom: 16px; border: 1px solid var(--line); border-radius: 8px; background: var(--bg); }
  /* Nothing is loaded from the web here, so a picture would only be a broken frame. */
  .notes :global(img) { display: none; }
  .bad { color: var(--del); }
  .bar { height: 3px; border-radius: 2px; background: var(--line-strong); overflow: hidden; margin-bottom: 12px; }
  .bar i { display: block; height: 100%; background: var(--light); transform-origin: left; transition: transform 0.1s linear; }
  .acts { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; } .acts span { flex: 1; color: var(--soft); font-variant-numeric: tabular-nums; }
</style>
