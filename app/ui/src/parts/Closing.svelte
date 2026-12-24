<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { app } from '../lib/store.svelte';
  const n = $derived(app.sessions.filter((s) => s.running).length);
  const what = $derived([n > 1 ? `${n} sessions are not finished` : n ? 'A session is not finished' : '', app.jobs > 1 ? `${app.jobs} background commands are running` : app.jobs ? 'A background command is running' : ''].filter(Boolean).join(', and ').replace(/, and A/, ', and a'));
  const title = $derived(n ? 'Ghost is still working' : app.jobs > 1 ? 'Commands are still running' : 'A command is still running');
  const grab = (e: HTMLElement) => e.focus();
</script>

<div class="veil">
  <div class="float card" role="alertdialog" aria-label={title}>
    <h2>{title}</h2>
    <p>{what}. Closing the app ends {n ? 'the work where it is' : app.jobs > 1 ? 'them' : 'it'}. The conversation is saved either way.</p>
    <div>
      <button class="btn main" use:grab onclick={() => ((app.dialog = null), getCurrentWindow().minimize())}>Minimize and keep going</button>
      <button class="btn danger" onclick={() => app.do('quit')}>Stop and close</button>
      <button class="btn quiet" onclick={() => (app.dialog = null)}>Cancel</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 70; display: grid; place-items: center; background: rgb(0 0 0 / 0.5); padding: 20px; }
  .card { position: static; max-width: 500px; padding: 20px 22px; }
  h2 { margin: 0 0 6px; font-size: 1.25em; font-weight: 650; } p { margin: 0 0 18px; color: var(--soft); }
  div div div { display: flex; gap: 8px; flex-wrap: wrap; }
</style>
