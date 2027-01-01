<script lang="ts">
  import { app, base } from '../lib/store.svelte';
  import type { DiskItem, DiskReport } from '../lib/types';
  /** What takes space in the projects and in Ghost's own folder, and what of it can go. */
  let drives = $state<{ name: string; free: number; total: number }[]>([]);
  let own = $state<{ id: string; name: string; about: string; bytes: number; clear: boolean }[] | null>(null);
  let projects = $state<DiskReport[]>([]);
  let left = $state(0);
  let sure = $state('');
  let busy = $state('');
  let open = $state('');
  let gone = false;
  const GB = 1024 ** 3;
  const size = (n: number) => (n >= GB ? `${(n / GB).toFixed(1)} GB` : n >= 1024 ** 2 ? `${Math.round(n / 1024 ** 2)} MB` : n ? 'under 1 MB' : 'nothing');
  const day = (ts: number) => { const d = Math.floor((Date.now() - ts) / 86400000); return d < 1 ? 'today' : d < 2 ? 'yesterday' : `${d} days ago`; };
  const can = (p: DiskReport) => p.leftovers.filter((i) => !i.kept).reduce((n, i) => n + i.bytes, 0);
  const near = (p: DiskReport, i: DiskItem) => i.path.slice(p.path.length).replace(/^\\/, '');
  async function look() {
    const r = await app.do<{ drives: typeof drives; own: NonNullable<typeof own> }>('disk');
    if (r) ((drives = r.drives), (own = r.own));
  }
  async function all() {
    void look();
    const list = (await app.do<string[]>('disk_projects')) ?? [];
    left = list.length;
    // One after the other, so the disk stays free for other things.
    for (const path of list) {
      if (gone) return;
      const r = await app.do<DiskReport>('disk_project', { path });
      if (r && (can(r) > 0 || r.large.length)) projects = [...projects, r].sort((a, b) => can(b) - can(a));
      left--;
    }
  }
  $effect(() => {
    void all();
    return () => (gone = true);
  });
  async function clear(path: string, project?: DiskReport) {
    sure = '';
    busy = path;
    const freed = await app.do<number>('disk_clear', { path });
    if (freed != null) app.say(`${size(freed)} are free again.`);
    if (project) {
      const r = await app.do<DiskReport>('disk_project', { path: project.path });
      if (r) projects = projects.map((p) => (p.path === r.path ? r : p));
    }
    await look();
    busy = '';
  }
</script>

{#snippet go(id: string, bytes: number, project?: DiskReport)}
  {#if busy === id}<small class="grow right">Deleting…</small>
  {:else if sure === id}<button class="btn small danger" disabled={!!busy} onclick={() => clear(id, project)}>Delete {size(bytes)}</button><button class="btn small quiet" onclick={() => (sure = '')}>Keep</button>
  {:else}<button class="btn small" disabled={!!busy} onclick={() => (sure = id)}>Clear</button>{/if}
{/snippet}

{#each drives as d (d.name)}
  <div class="drive" class:tight={d.free < 15 * GB}><div><b>{d.name}</b><span>{size(d.free)} free of {size(d.total)}</span></div><div class="track"><i style:width="{Math.round((1 - d.free / d.total) * 100)}%"></i></div></div>
{/each}

<h2>In your projects</h2>
<p>Programs leave their build output behind. It can be made again, so it is safe to clear: only the next build takes longer.</p>
{#each projects as p (p.path)}
  <div class="opt top"><span class="grow"><b>{base(p.path)}</b><small class="cut" title={p.path}>{p.path}</small></span><span class="num">{size(can(p))}</span></div>
  {#each p.leftovers as i (i.path)}
    <div class="opt sub"><span class="grow"><span class="mono">{near(p, i)}</span><small>{i.what}, last used {day(i.used)}{i.kept ? '. Git keeps files of it, so Ghost leaves it alone' : ''}</small></span><span class="num">{size(i.bytes)}</span>{#if !i.kept}{@render go(i.path, i.bytes, p)}{/if}</div>
  {/each}
  {#if p.large.length}
    <button class="opt sub more" aria-expanded={open === p.path} onclick={() => (open = open === p.path ? '' : p.path)}><span class="grow"><small>{p.large.length === 1 ? 'One large file' : `${p.large.length} large files`} of {size(p.large.reduce((n, i) => n + i.bytes, 0))}, such as disks of virtual machines. Ghost never touches these. {open === p.path ? 'Hide' : 'Show'}</small></span></button>
    {#if open === p.path}{#each p.large as i (i.path)}<div class="opt sub"><span class="grow"><span class="mono">{near(p, i)}</span><small>Last changed {day(i.used)}</small></span><span class="num">{size(i.bytes)}</span><button class="btn small quiet" onclick={() => app.do('open_path', { path: i.path })}>Show in folder</button></div>{/each}{/if}
  {/if}
{/each}
{#if left}<p class="quiet" role="status">Looking through {left === 1 ? 'one project' : `${left} projects`}…</p>{:else if !projects.length}<p class="quiet">Nothing large in your projects.</p>{/if}

<h2>Ghost itself</h2>
{#each own ?? [] as o (o.id)}<div class="opt"><span class="grow"><b>{o.name}</b><small>{o.about}</small></span><span class="num">{size(o.bytes)}</span>{#if o.clear && o.bytes > 1024 ** 2}{@render go('own:' + o.id, o.bytes)}{/if}</div>{/each}

<style>
  .drive { margin: 0 0 12px; } .drive div:first-child { display: flex; gap: 10px; align-items: baseline; } .drive span { color: var(--soft); font-variant-numeric: tabular-nums; }
  .track { height: 6px; border-radius: 3px; background: var(--press); margin-top: 5px; overflow: hidden; } .track i { display: block; height: 100%; background: var(--soft); border-radius: 3px; } .tight .track i { background: var(--warn); } .tight span { color: var(--warn); }
  b { font-weight: 600; } .top { border-bottom: 0; padding-bottom: 2px; } .top .num { font-weight: 600; }
  .sub { padding-left: 14px; } .more small:hover { color: var(--text); }
  .num { color: var(--soft); font-variant-numeric: tabular-nums; flex: none; white-space: nowrap; } .right { text-align: right; flex: none; }
  .quiet { color: var(--faint); margin-top: 10px; }
</style>
