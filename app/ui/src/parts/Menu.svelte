<script lang="ts" module>
  export interface Item { name: string; about?: string; icon?: string; on?: boolean; danger?: boolean; pick: () => void; title?: string;
    /** Begins a group with this name. */ head?: string; /** Only found by searching. */ rare?: boolean; /** Also found by these. */ words?: string }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  /** `find` puts a search field on top, and `more` adds items for what was typed. `top` and `own` add something above and below the items, for values the user types. `own` gets a function that closes the menu. */
  let { items, children, label, up = false, end = false, cls = '', top, own, find = '', more }: { items: Item[]; children: Snippet; label: string; up?: boolean; end?: boolean; cls?: string; top?: Snippet; own?: Snippet<[() => void]>; find?: string; more?: (q: string) => Item[] } = $props();
  let at = $state<DOMRect | null>(null);
  let button: HTMLButtonElement;
  let list = $state<HTMLDivElement>();
  let query = $state('');
  const show = () => ((query = ''), (at = at ? null : button.getBoundingClientRect()));
  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return items.filter((i) => !i.rare);
    let head = '', said = '';
    const hits = items.flatMap((i) => {
      head = i.head ?? head;
      const text = `${head} ${i.name} ${i.words ?? ''}`.toLowerCase();
      if (!words.every((w) => text.includes(w))) return [];
      const it = { ...i, head: head !== said ? head : undefined };
      said = head;
      return [it];
    }).slice(0, 60);
    return hits.length ? hits : (more?.(query.trim()) ?? []);
  });
  $effect(() => {
    if (list) {
      list.querySelector('.on')?.scrollIntoView({ block: 'nearest' });
      (list.querySelector<HTMLElement>('input[data-first]') ?? list.querySelector<HTMLElement>('.on, button'))?.focus();
    }
  });
  function keys(e: KeyboardEvent) {
    const all = [...list!.querySelectorAll<HTMLElement>('button')];
    const i = all.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'ArrowDown') all[(i + 1) % all.length].focus();
    else if (e.key === 'ArrowUp') all[i < 0 ? all.length - 1 : (i + all.length - 1) % all.length].focus();
    else if (e.key === 'Escape') ((at = null), button.focus());
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onpointerdown={(e) => { if (at && !list?.contains(e.target as Node) && !button.contains(e.target as Node)) at = null; }} onblur={() => (at = null)} />
<button bind:this={button} class={cls} class:open={at} onclick={(e) => (e.stopPropagation(), show())} aria-label={label} title={label} aria-haspopup="menu" aria-expanded={!!at}>{@render children()}</button>
{#if at}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="float menu" role="menu" bind:this={list} onkeydown={keys}
    style:left={end ? undefined : Math.min(at.left, innerWidth - 300) + 'px'} style:right={end ? innerWidth - at.right + 'px' : undefined}
    style:top={up ? undefined : at.bottom + 5 + 'px'} style:bottom={up ? innerHeight - at.top + 6 + 'px' : undefined}
    style:max-height={Math.min(innerHeight * 0.6, (up ? at.top : innerHeight - at.bottom) - 14) + 'px'}>
    {@render top?.()}
    {#if find}<input class="field find" data-first bind:value={query} placeholder={find} aria-label={find} spellcheck="false" autocomplete="off"
      onkeydown={(e) => { if (e.key === 'Enter' && shown[0]) ((at = null), shown[0].pick()); }} />{/if}
    {#each shown as i}
      {#if i.head}<div class="gr">{i.head}</div>{/if}
      <button role="menuitem" class="row" title={i.title || undefined} class:on={i.on} class:danger={i.danger} onclick={(e) => (e.stopPropagation(), (at = null), i.pick())}>
        {#if i.icon}<Icon name={i.icon} />{/if}
        <span class="grow"><span>{i.name}</span>{#if i.about}<small>{i.about}</small>{/if}</span>
        {#if i.on}<Icon name="check" size={14} />{/if}
      </button>
    {:else}<p>Nothing matches.</p>{/each}
    {@render own?.(() => (at = null))}
  </div>
{/if}

<style>
  .menu { min-width: 180px; max-width: 290px; overflow-y: auto; }
  small { display: block; color: var(--faint); line-height: 1.35; font-size: 0.9em; }
  .find { position: sticky; top: 0; z-index: 1; width: 100%; margin-bottom: 4px; background: var(--raise); }
  .gr { padding: 9px 9px 3px; color: var(--faint); font-weight: 600; font-size: 0.93em; } p { margin: 0; padding: 7px 9px; color: var(--faint); }
  .danger { color: var(--danger); }
  .row:focus-visible { outline-offset: -2px; }
</style>
