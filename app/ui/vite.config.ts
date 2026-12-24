import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

export default defineConfig({
  // These older spellings still work, and the newer ones only change how they're written.
  plugins: [svelte({ onwarn: (w, log) => { if (!/^(class_directive|action|const_tag)_deprecated$/.test(w.code)) log?.(w); } })],
  clearScreen: false,
  // WebView2 is evergreen, so nothing needs to be translated for old browsers.
  build: { target: 'chrome120', chunkSizeWarningLimit: 1500, assetsInlineLimit: 0 },
});
