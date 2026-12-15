<script lang="ts">
  // 09/12 — icon pin: ruột đầy theo %, màu theo mức (≤ 15 đỏ, ≤ 35 vàng, còn lại xanh), tia sét khi đang sạc.
  let { pct, charging = false, size = 22 }: { pct: number; charging?: boolean; size?: number } = $props();
  const p = $derived(Math.max(0, Math.min(100, pct)));
  const col = $derived(charging ? 'var(--ok)' : p <= 15 ? 'var(--bad)' : p <= 35 ? 'var(--warn)' : 'var(--ok)');
</script>
<svg class="pin" width={size * 1.6} height={size} viewBox="0 0 32 20" fill="none" aria-hidden="true" style="color:{col}">
  <rect x="1" y="3" width="26" height="14" rx="3.5" stroke="currentColor" stroke-width="1.6" opacity=".9"/>
  <rect x="28" y="7.5" width="2.4" height="5" rx="1" fill="currentColor" opacity=".9"/>
  <rect x="3.2" y="5.2" width={21.6 * p / 100} height="9.6" rx="2" fill="currentColor" opacity={charging ? 0.35 : 0.85}/>
  {#if charging}<path d="M15.5 4.5L10.5 11h4l-1 4.5 5.5-6.5h-4z" fill="var(--t1)"/>{/if}
</svg>
