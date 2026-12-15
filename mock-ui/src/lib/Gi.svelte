<script lang="ts">
  // 08/12 rà soát UI: icon nhỏ dùng chung thay ký tự ✓ ✕ ⤢ + − (nét currentColor, khung 16, thẳng hàng với chữ)
  let { k, size = 12 }: { k: 'check' | 'x' | 'expand' | 'plus' | 'minus' | 'refresh'; size?: number } = $props();
</script>
<svg class="gi" width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if k === 'check'}<path d="M3 8.5l3.2 3L13 4.5"/>
  {:else if k === 'x'}<path d="M4 4l8 8M12 4l-8 8"/>
  {:else if k === 'expand'}<path d="M9.5 2.5h4v4M13.5 2.5L9 7M6.5 13.5h-4v-4M2.5 13.5L7 9"/>
  {:else if k === 'plus'}<path d="M8 3v10M3 8h10"/>
  {:else if k === 'refresh'}<path d="M13.5 8a5.5 5.5 0 1 1-1.8-4.1M13.5 2.5v3.2h-3.2"/>
  {:else}<path d="M3 8h10"/>{/if}
</svg>
