<script lang="ts">
  import { app } from '../lib/store.svelte';
  import { shells } from '../lib/terms';
  import Icon from './Icon.svelte';
  import Shell from './Shell.svelte';
  const own = app.meta!.id;
  let known = $state.raw(shells.get(own) ?? { ids: [own], at: own });
  let shell = $state<Shell>();
  const set = (ids: string[], at: string) => shells.set(own, (known = { ids, at }));
  const number = (id: string) => +(id.split('#')[1] ?? 1);
  function add() {
    const n = Math.max(0, ...known.ids.map(number)) + 1;
    const id = n === 1 ? own : `${own}#${n}`;
    set([...known.ids, id], id);
  }
  function close(id: string) {
    app.do('close_term', { id });
    const ids = known.ids.filter((x) => x !== id);
    if (!ids.length) return app.showStage(null), void shells.delete(own);
    set(ids, known.at === id ? ids[ids.length - 1] : known.at);
  }
  function give() {
    const text = shell?.text();
    if (text) app.draft = { text: `From my terminal:\n\`\`\`\n${text}\n\`\`\`` };
  }
</script>

<div class="bar" role="group" aria-label="Terminals">
  {#each known.ids as id (id)}
    <span class="one" class:on={id === known.at}><button onclick={() => set(known.ids, id)} aria-pressed={id === known.at}>PowerShell{number(id) > 1 || known.ids.length > 1 ? ` ${number(id)}` : ''}</button><button class="x" aria-label="End this terminal" title="End this terminal" onclick={() => close(id)}><Icon name="close" size={12} /></button></span>
  {/each}
  <button class="icon" title="Another terminal" aria-label="Another terminal" onclick={add}><Icon name="plus" size={14} /></button>
  <span class="grow"></span>
  <button class="icon" title="Put the last lines, or what is marked, into your message" aria-label="Give the output to Ghost" onclick={give}><Icon name="comment" size={14} /></button>
  <button class="icon" title="Clear" aria-label="Clear the terminal" onclick={() => shell?.clear()}><Icon name="trash" size={14} /></button>
  <button class="icon" title="Start it again" aria-label="Start the terminal again" onclick={() => shell?.restart()}><Icon name="reload" size={14} /></button>
</div>
{#key known.at}<Shell id={known.at} bind:this={shell} />{/key}

<style>
  .bar { display: flex; align-items: center; gap: 3px; padding: 6px 9px 5px 10px; flex: none; overflow-x: auto; scrollbar-width: none; } .bar > * { flex: none; } .bar > .grow { flex: 1; }
  .one { display: flex; align-items: center; height: 27px; border-radius: 7px; color: var(--faint); font-size: 0.93em; } .one > :first-child { height: 100%; padding: 0 3px 0 10px; }
  .one:hover { color: var(--text); } .one.on { background: var(--press); color: var(--text); }
  .x { display: grid; place-items: center; width: 21px; height: 21px; margin-right: 3px; border-radius: 5px; opacity: 0; } .one:hover .x, .one:focus-within .x, .on .x { opacity: 1; } .x:hover { background: var(--hover); }
</style>
