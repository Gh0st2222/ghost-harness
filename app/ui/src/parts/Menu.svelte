<script lang="ts" module>
  export interface Item { name: string; about?: string; icon?: string; on?: boolean; danger?: boolean; pick: () => void }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  /** `own` adds a line below the items, for a value the user types. It gets a function that closes the menu. */
  let { items, children, label, up = false, end = false, cls = '', own }: { items: Item[]; children: Snippet; label: string; up?: boolean; end?: boolean; cls?: string; own?: Snippet<[() => void]> } = $props();
  let at = $state<DOMRect | null>(null);
  let button: HTMLButtonElement;
  let list = $state<HTMLDivElement>();
  const show = () => (at = at ? null : button.getBoundingClientRect());
  $effect(() => {
    if (list) (list.querySelector<HTMLElement>('.on') ?? list.querySelector<HTMLElement>('button'))?.focus();
  });
  function keys(e: KeyboardEvent) {
    const all = [...list!.querySelectorAll<HTMLElement>('button')];
    const i = all.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'ArrowDown') all[(i + 1) % all.length].focus();
    else if (e.key === 'ArrowUp') all[(i + all.length - 1) % all.length].focus();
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
    {#each items as i}
      <button role="menuitem" class="row" class:on={i.on} class:danger={i.danger} onclick={(e) => (e.stopPropagation(), (at = null), i.pick())}>
        {#if i.icon}<Icon name={i.icon} />{/if}
        <span class="grow"><span>{i.name}</span>{#if i.about}<small>{i.about}</small>{/if}</span>
        {#if i.on}<Icon name="check" size={14} />{/if}
      </button>
    {/each}
    {@render own?.(() => (at = null))}
  </div>
{/if}

<style>
  .menu { min-width: 180px; max-width: 290px; overflow-y: auto; }
  small { display: block; color: var(--faint); line-height: 1.35; font-size: 0.9em; }
  .danger { color: var(--danger); }
  .row:focus-visible { outline-offset: -2px; }
</style>
