<script lang="ts">
  import { FitAddon } from '@xterm/addon-fit';
  import { Terminal } from '@xterm/xterm';
  import '@xterm/xterm/css/xterm.css';
  import { onMount } from 'svelte';
  import { app } from '../lib/store.svelte';
  import { attach, listening } from '../lib/terms';
  let host: HTMLDivElement;
  const id = app.meta!.id;

  onMount(() => {
    const css = getComputedStyle(document.documentElement);
    const v = (n: string) => css.getPropertyValue(n).trim();
    const paper = app.settings.theme === 'paper';
    const t = new Terminal({
      fontFamily: v('--mono'), fontSize: app.settings.text_size - 1, lineHeight: 1.25, cursorBlink: true, allowTransparency: true, scrollback: 6000,
      theme: { background: '#00000000', foreground: v('--text'), cursor: v('--text'), selectionBackground: paper ? '#1b9a7440' : '#96eccd40', ...(paper ? { white: '#52514d', brightWhite: '#1d1d1b', yellow: '#8a5a00', brightYellow: '#8a5a00', green: '#19714a', brightGreen: '#19714a', cyan: '#0f6a7a', brightCyan: '#0f6a7a', brightBlack: '#6d6b66' } : {}) },
    });
    const fit = new FitAddon();
    t.loadAddon(fit);
    t.open(host);
    fit.fit();
    const start = () => listening.then(() => app.do('open_term', { id, cwd: app.meta!.project, cols: t.cols, rows: t.rows }));
    const { past, off } = attach(id, ({ data, ended }) => {
      if (data) t.write(data);
      if (!ended) return;
      t.write('\r\n\x1b[2mThe terminal has ended. Press Enter to start a new one.\x1b[0m\r\n');
      app.do('close_term', { id });
      const again = t.onKey(() => (again.dispose(), t.clear(), start()));
    });
    // Old output may contain questions from the shell that were answered the first time.
    let live = false;
    for (const b of past) t.write(b);
    t.write('', () => (live = true));
    t.onData((text) => live && app.do('write_term', { id, text }));
    start();
    t.onResize(({ cols, rows }) => app.do('resize_term', { id, cols, rows }));
    t.attachCustomKeyEventHandler((e) => {
      if (e.ctrlKey && e.key === 'c' && t.hasSelection()) {
        if (e.type === 'keydown') navigator.clipboard.writeText(t.getSelection()), t.clearSelection();
        return false;
      }
      return !(e.ctrlKey && ['k', 'b', 'j', 'n', ',', 'v'].includes(e.key));
    });
    const see = new ResizeObserver(() => fit.fit());
    see.observe(host);
    t.focus();
    return () => (see.disconnect(), t.dispose(), off());
  });
</script>

<div class="term" bind:this={host}></div>

<style>
  .term { flex: 1; min-height: 0; padding: 10px 4px 8px 14px; user-select: text; }
  .term :global(.xterm-viewport) { background: transparent !important; }
</style>
