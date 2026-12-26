<script lang="ts">
  let { name, s = 16 }: { name: string; s?: number } = $props();
  const P: Record<string, string> = {
    folder: 'M2.5 6a2 2 0 0 1 2-2H9l2.5 2.8h8a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2Z',
    open: 'M2 17V6a2 2 0 0 1 2-2h5l2.5 3h7.4a2 2 0 0 1 2 2M2.4 18.2l2.2-6.1a1.5 1.5 0 0 1 1.5-1h15a.9.9 0 0 1 .8 1.2l-2.4 6.4A2 2 0 0 1 17.6 20H4a1.6 1.6 0 0 1-1.6-1.8Z',
    file: 'M6 2.5h8l5.5 5.6V20q0 1.5-1.5 1.5H6q-1.5 0-1.5-1.5V4Q4.5 2.5 6 2.5ZM14 3v5.5h5M8 13h8M8 17h5',
    disk: 'M2 14l3.4-9A2 2 0 0 1 7 4h10a2 2 0 0 1 1.7 1L22 14M4 12h16q2 0 2 2v4q0 2-2 2H4q-2 0-2-2v-4q0-2 2-2ZM6 16h.2M10 16h.2',
    left: 'M19.5 12h-15M11 5.5 4.5 12l6.5 6.5',
    right: 'M4.5 12h15M13 5.5l6.5 6.5-6.5 6.5',
    up: 'M12 20V4M5.5 10.5 12 4l6.5 6.5',
    next: 'M9 6l6 6-6 6',
    down: 'M6 9l6 6 6-6',
    x: 'M6 6l12 12M6 18 18 6',
    plus: 'M5 12h14M12 5v14',
    minus: 'M5 12h14',
    refresh: 'M20 10a8.2 8.2 0 1 0-.8 6M20 4v6h-6',
    map: 'M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2ZM12 3v18M12 11h9',
    list: 'M4 6h.5M4 12h.5M4 18h.5M9 6h11M9 12h11M9 18h11',
    report: 'M5 20v-7M10 20V5M15 20V9M20 20v-4',
    panel: 'M5 3.5h14q2 0 2 2v13q0 2-2 2H5q-2 0-2-2v-13q0-2 2-2ZM14.5 4v16',
    copy: 'M9 9h11v12H9ZM5 15H3V3h11v2',
    enter: 'M3 10V4h6M15 4h6v6M3 14v6h6M21 14v6h-6',
    search: 'M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 1 1 15 0ZM16 16l5 5',
    filter: 'M3 5h18l-7 8v6l-4-2v-4Z',
    home: 'M3 10 12 3l9 7v10H15v-6H9v6H3Z',
    download: 'M12 3v12M7 10l5 5 5-5M3 16v4h18v-4',
    info: 'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 11v6M12 7v.2',
    layers: 'M12 2 2 7l10 5 10-5-10-5ZM2 12l10 5 10-5M2 17l10 5 10-5',
    trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13',
    diag: 'M5 19 19 5M6 5h13v13',
  };
</script>

<svg width={s} height={s} viewBox="0 0 24 24" aria-hidden="true">
  {#if name === 'solid'}
    <path d="M2 6Q2 4 4 4H9L11.6 6.6H20Q22 6.6 22 8.6V18Q22 20 20 20H4Q2 20 2 18Z" fill="currentColor" />
  {:else}
    <path d={P[name]} fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
  {/if}
</svg>

<style>svg{display:block;flex:none}</style>
