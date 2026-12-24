import { invoke } from '@tauri-apps/api/core';
import { app } from './store.svelte';

const known = new Map<string, { url: string; path: string }>();

/** The agent may have drawn a file again, so nothing is remembered beyond a turn. */
export const forget = () => known.clear();

/** Loads the pictures an answer shows. The text only names them, because the page itself can't read files. */
export function pictures(root: HTMLElement) {
  const load = () => {
    const id = app.meta?.id;
    for (const img of root.querySelectorAll<HTMLImageElement>('img[data-file]:not([data-asked])')) {
      img.dataset.asked = '1';
      const file = img.dataset.file!;
      const show = (p: { url: string; path: string }) => ((img.src = p.url), (img.dataset.path = p.path));
      const old = known.get(id + file);
      if (old) show(old);
      else
        invoke<{ url: string; path: string }>('show_picture', { id, path: file }).then(
          (p) => (known.set(id + file, p), show(p)),
          () => {
            const gone = document.createElement('span');
            gone.className = 'gone';
            gone.textContent = `Picture not found: ${file}`;
            img.replaceWith(gone);
          },
        );
    }
  };
  load();
  const see = new MutationObserver(load);
  see.observe(root, { childList: true, subtree: true });
  return { destroy: () => see.disconnect() };
}
