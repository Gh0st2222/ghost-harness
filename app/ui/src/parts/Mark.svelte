<script lang="ts">
  let { size = 20, glow = false }: { size?: number; glow?: boolean } = $props();
</script>

<!-- The agent's cursor, which is also the app's mark. -->
<svg class:glow width={size} height={size} viewBox="230 220 610 580" aria-hidden="true">
  <path class="body" d="M250 296 C240 262 268 236 302 248 L724 402 C806 432 842 514 812 590 C802 616 776 616 754 604 C722 586 692 600 688 636 C684 672 656 694 624 684 C590 674 566 696 566 730 C566 760 540 786 512 772 C454 752 414 724 392 664 Z" />
  <ellipse cx="462" cy="452" rx="34" ry="46" transform="rotate(-32 462 452)" />
  <ellipse cx="582" cy="478" rx="34" ry="46" transform="rotate(-32 582 478)" />
</svg>

<style>
  .body { fill: var(--light); }
  ellipse { fill: #10201b; }
  :global([data-theme='paper']) ellipse { fill: #fff; }
  :global([data-theme='blood']) ellipse { fill: #0a0a0a; }
  .glow { filter: drop-shadow(0 0 14px color-mix(in srgb, var(--light) 40%, transparent)); }
</style>
