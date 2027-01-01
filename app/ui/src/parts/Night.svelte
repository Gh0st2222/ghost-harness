<script lang="ts">
  import { app, money, span } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  const s = $derived(app.meta!.slept!);
  let all = $state(false);
  const many = (n: number, one: string, more = one + 's') => `${n} ${n === 1 ? one : more}`;
  const facts = $derived([
    span(s.to - s.from).replace(/(\d+[hm] .*?) \d+s$/, '$1'),
    s.cost > 0 ? money(s.cost) : '',
    s.commits ? many(s.commits, 'commit') : '',
  ].filter(Boolean));
  const read = () => { const id = app.meta!.id; app.meta!.slept = null; app.do('read_night', { id }); };
  const see = () => app.showStage('changes');
</script>

<section class="slept" aria-label="While you slept">
  <header>
    <b>While you slept</b><span class="grow">{facts.join(' · ')}</span>
    {#if s.files}<button class="link" onclick={see}>{many(s.files, 'file')} <i class="a mono">+{s.added}</i> <i class="d mono">−{s.removed}</i></button>{/if}
    <button class="icon" aria-label="Got it" title="Got it" onclick={read}><Icon name="close" size={14} /></button>
  </header>
  {#if s.need}<p class="need"><b>Ghost needs you</b> {s.need}</p>{/if}
  {#if s.why}<p>It stopped because {s.why}</p>{/if}
  {#if s.done.length}
    <ul>{#each all ? s.done : s.done.slice(-5) as d}<li><Icon name="check" size={13} /><span>{d}</span></li>{/each}</ul>
    {#if s.done.length > 5 && !all}<button class="link" onclick={() => (all = true)}>{s.done.length - 5} more finished</button>{/if}
  {/if}
  {#if s.open.length}<p class="open" title={s.open.join('\n')}>{s.open.length === 1 ? 'Still open:' : `${s.open.length} still open, next:`} {s.open[0]}</p>
  {:else if !s.done.length && !s.need && !s.why}<p>{s.files ? 'Nothing is left open.' : 'Nothing changed.'}</p>{/if}
</section>

<style>
  .slept { margin-bottom: 10px; padding: 11px 16px 13px; border: 1px solid var(--line-strong); border-radius: 12px; background: var(--float); box-shadow: var(--shadow); max-height: 50vh; overflow-y: auto; }
  header { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 12px; } header b { font-weight: 600; } header .grow { color: var(--faint); font-variant-numeric: tabular-nums; }
  ul { list-style: none; margin: 8px 0 0; padding: 0; display: grid; gap: 4px; } li { display: flex; gap: 9px; align-items: baseline; color: var(--soft); min-width: 0; } li span { overflow-wrap: anywhere; } li :global(svg) { color: var(--add); flex: none; position: relative; top: 2px; }
  p { margin: 8px 0 0; color: var(--soft); overflow-wrap: anywhere; } .need { color: var(--text); padding: 8px 11px; border-radius: 8px; background: var(--light-wash); } .need b { font-weight: 600; margin-right: 6px; }
  .link { color: var(--faint); } .link:hover { color: var(--text); } ul + .link { margin-top: 6px; } .a { color: var(--add); font-style: normal; } .d { color: var(--del); font-style: normal; }
</style>
