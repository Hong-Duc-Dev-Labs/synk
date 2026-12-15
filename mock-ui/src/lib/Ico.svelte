<script lang="ts">
  // Icon nét đơn giản cho từng mục (nét currentColor, 24×24).
  let { k, size = 14 }: { k: string; size?: number } = $props();
</script>
<svg class="ico" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if k === 'cpu'}
    <rect x="6" y="6" width="12" height="12" rx="2"/><rect x="9.5" y="9.5" width="5" height="5" rx="1"/>
    <path d="M9 2.5v3M15 2.5v3M9 18.5v3M15 18.5v3M2.5 9h3M2.5 15h3M18.5 9h3M18.5 15h3"/>
  {:else if k === 'gpu'}
    <rect x="2.5" y="6" width="19" height="11" rx="2"/><circle cx="9" cy="11.5" r="2.6"/><circle cx="16" cy="11.5" r="2.6"/><path d="M5 17v3M9 17v3"/>
  {:else if k === 'ram'}
    <rect x="2.5" y="7" width="19" height="9" rx="1.5"/><path d="M7 10.5v2M11 10.5v2M15 10.5v2M19 10.5v2M5 16v3M9 16v3M13 16v3M17 16v3"/>
  {:else if k === 'ssd'}
    <rect x="3" y="7" width="18" height="10" rx="2.5"/><path d="M6.5 12h6"/><circle cx="17" cy="12" r="1" fill="currentColor"/>
  {:else}
    <path d="M7 4v13M3.5 13.5 7 17l3.5-3.5M17 20V7M13.5 10.5 17 7l3.5 3.5"/>
  {/if}
</svg>
