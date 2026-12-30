<script lang="ts">
  import { app, tokens } from '../lib/store.svelte';
  import type { Model } from '../lib/types';
  import Icon from './Icon.svelte';
  import Menu, { type Item } from './Menu.svelte';
  let { value, pick, up = false, end = false, cls = 'pick model' }: { value: string; pick: (id: string) => void; up?: boolean; end?: boolean; cls?: string } = $props();
  const now = $derived(app.model(value));
  const from = (m: Model) => m.id.slice(0, m.id.indexOf(':'));
  const pro = (m: Model) => m.id.startsWith('ghostpro:');
  const about = (m: Model) =>
    pro(m)
      ? [m.vision ? '' : 'No pictures', 'included in Ghost Pro', `${tokens(m.context)} context`].filter(Boolean).join(', ')
      : [m.vision ? '' : 'No pictures', `${tokens(m.context)} context`, m.priced ? (m.price_in || m.price_out ? `$${m.price_in} in, $${m.price_out} out` : 'Free') : ''].filter(Boolean).join(', ');
  const several = $derived(new Set(app.models.map(from)).size > 1);
  const items = $derived.by(() => {
    let last = '';
    // All of a service together, those first that are usually wanted.
    const order = [...new Set(app.models.map(from))];
    const list = [...app.models].sort((a, b) => order.indexOf(from(a)) - order.indexOf(from(b)) || +b.featured - +a.featured);
    return list.map((m): Item => {
      const s = from(m);
      const head = several && s !== last ? app.service(s) : undefined;
      last = s;
      return { name: m.name, about: about(m), title: m.description, words: m.id, head, rare: !m.featured && m.id !== value, on: m.id === value, pick: () => pick(m.id) };
    });
  });
  /** A model that is too new for the lists, or that a server doesn't name. */
  const more = (q: string): Item[] => (/^[\w./:@-]{3,}$/.test(q) ? app.services.filter((s) => s.connected).map((s) => ({ name: `Use “${q}”`, about: `from ${s.name}`, pick: () => pick(`${s.id}:${q}`) })) : []);
</script>

<Menu {up} {end} {cls} label="Model" {items} find={app.models.length > 7 ? 'Find a model' : ''} {more}><span class="cut">{now?.name ?? (value.split(':').slice(1).join(':') || 'Model')}</span><Icon name="down" size={12} /></Menu>
