<script lang="ts">
  // 09/12 — icon nét mảnh tối giản cho tiêu đề thẻ / hàng cài đặt (khung 24, nét 1.7, currentColor).
  // Tên → hình: giữ ít nét, cùng độ dày để đứng cạnh chữ 11–13 px không nặng.
  let { k, size = 14 }: { k: string; size?: number } = $props();
</script>
<svg class="lin" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if k === 'mouse'}<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 3v6"/>
  {:else if k === 'speaker'}<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11"/>
  {:else if k === 'mic'}<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>
  {:else if k === 'dac'}<rect x="3" y="7" width="18" height="10" rx="2.5"/><circle cx="8" cy="12" r="2"/><path d="M13 10.5h4.5M13 13.5h3"/>
  {:else if k === 'chip'}<rect x="7" y="7" width="10" height="10" rx="2"/><path d="M10 3.5v3M14 3.5v3M10 17.5v3M14 17.5v3M3.5 10h3M3.5 14h3M17.5 10h3M17.5 14h3"/>
  {:else if k === 'gauge'}<path d="M4.5 17a8 8 0 1 1 15 0"/><path d="M12 13l4-4"/><circle cx="12" cy="13" r="1.3" fill="currentColor" stroke="none"/>
  {:else if k === 'layers'}<path d="M12 4l8.5 4.5L12 13 3.5 8.5z"/><path d="M3.5 12.5L12 17l8.5-4.5"/>
  {:else if k === 'pulse'}<path d="M3 12h4l2.5-6 5 12 2.5-6h4"/>
  {:else if k === 'filter'}<path d="M4 5h16l-6 7.5V19l-4-2v-4.5z"/>
  {:else if k === 'keyboard'}<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6 10h1M10 10h1M14 10h1M18 10h0M7 14h10"/>
  {:else if k === 'repeat'}<path d="M17 3.5l3 3-3 3"/><path d="M4 11.5v-1a4 4 0 0 1 4-4h12"/><path d="M7 20.5l-3-3 3-3"/><path d="M20 12.5v1a4 4 0 0 1-4 4H4"/>
  {:else if k === 'clock'}<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>
  {:else if k === 'stack'}<rect x="4" y="4" width="16" height="4.5" rx="1.5"/><rect x="4" y="10" width="16" height="4.5" rx="1.5"/><rect x="4" y="16" width="16" height="4" rx="1.5"/>
  {:else if k === 'anchor'}<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><rect x="13" y="13" width="5" height="4" rx="1" fill="currentColor" stroke="none"/>
  {:else if k === 'palette'}<path d="M12 3.5a8.5 8.5 0 1 0 0 17c1.4 0 2-1 1.6-2-.5-1.2.3-2.5 1.7-2.5H18a2.5 2.5 0 0 0 2.5-2.5c0-5.5-3.8-10-8.5-10z"/><circle cx="8" cy="11" r="1" fill="currentColor" stroke="none"/><circle cx="11.5" cy="7.5" r="1" fill="currentColor" stroke="none"/><circle cx="16" cy="9" r="1" fill="currentColor" stroke="none"/>
  {:else if k === 'pointer'}<path d="M5 3.5l13 7.5-5.5 1.5L10 18z"/>
  {:else if k === 'ring'}<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="8" stroke-dasharray="2.5 3"/>
  {:else if k === 'drag'}<path d="M12 3.5v17M3.5 12h17M9 6.5l3-3 3 3M9 17.5l3 3 3-3M6.5 9l-3 3 3 3M17.5 9l3 3-3 3"/>
  {:else if k === 'power'}<path d="M12 3.5v8"/><path d="M7 6.5a7.5 7.5 0 1 0 10 0"/>
  {:else if k === 'gear'}<circle cx="12" cy="12" r="3"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>
  {:else if k === 'command'}<path d="M9 6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3z"/>
  {:else if k === 'translate'}<path d="M3.5 5.5h9M8 3.5v2c0 4-2 7-4.5 8.5M5.5 9c1 2 3 3.5 5.5 4.5"/><path d="M12.5 20.5l4-10 4 10M14 17h5"/>
  {:else if k === 'dots'}<circle cx="6" cy="8" r="1.4"/><circle cx="12" cy="8" r="1.4"/><circle cx="18" cy="8" r="1.4"/><circle cx="6" cy="14" r="1.4"/><circle cx="12" cy="14" r="1.4" fill="currentColor"/><circle cx="18" cy="14" r="1.4"/>
  {:else if k === 'image'}<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><circle cx="9" cy="10" r="1.6"/><path d="M4 17l5-4.5 4 3 3-2.5 4 3.5"/>
  {:else if k === 'folder'}<path d="M3.5 7a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>
  {:else if k === 'trash'}<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13"/>
  {:else if k === 'font'}<path d="M4 19l5.5-14h1L16 19M6 14h7"/><path d="M17 12.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5zM19.5 12v7"/>
  {:else if k === 'backup'}<path d="M4 12a8 8 0 0 1 14-5.3M20 12a8 8 0 0 1-14 5.3"/><path d="M18 3v4h-4M6 21v-4h4"/>
  {:else if k === 'cloud'}<path d="M7 18.5a4.5 4.5 0 0 1-.5-9 6 6 0 0 1 11.5 1.5 3.8 3.8 0 0 1-.5 7.5z"/><path d="M12 11v5M9.5 13.5 12 16l2.5-2.5"/>
  {:else if k === 'info'}<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5M12 7.8v.2"/>
  {:else if k === 'log'}<path d="M6 3.5h9l4 4v13H6z"/><path d="M15 3.5v4h4M9 12h7M9 15.5h7"/>
  {:else if k === 'sparkle'}<path d="M12 3.5l1.8 5.2 5.2 1.8-5.2 1.8L12 17.5l-1.8-5.2L5 10.5l5.2-1.8z"/><path d="M18.5 16.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z"/>
  {:else if k === 'warn'}<path d="M12 4l9 15.5H3z"/><path d="M12 10v4.5M12 17v.2"/>
  {:else if k === 'expand'}<path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7"/>
  {:else if k === 'bolt'}<path d="M13 3L5.5 13.5H11L10 21l8-11h-5.5z"/>
  {:else}<circle cx="12" cy="12" r="8.5"/>{/if}
</svg>
