<script lang="ts">
  // Ổ cứng trên thẻ thiết bị: icon ổ đầy theo % (cùng cỡ icon pin) + nhiệt kế đổi màu theo mức báo nóng.
  let { used, temp, full = 90, hot = 60, size = 18 }: { used: number; temp: number; full?: number; hot?: number; size?: number } = $props();
  const u = $derived(Math.max(0, Math.min(100, used)));
  const dc = $derived(u >= full ? 'var(--warn)' : 'var(--ok)');
  const tc = $derived(temp >= hot ? 'var(--bad)' : temp >= hot - 10 ? 'var(--warn)' : 'var(--ok)');
  const h = $derived(Math.max(1.5, Math.min(9, ((temp - 20) / (hot - 20)) * 9)));
</script>
<span class="sst">
  <span class="p" title="Đã dùng {u}% dung lượng">
    <svg width={size * 1.6} height={size} viewBox="0 0 32 20" fill="none" aria-hidden="true" style="color:{dc}">
      <rect x="1" y="3" width="30" height="14" rx="3.5" stroke="currentColor" stroke-width="1.6" opacity=".9"/>
      <rect x="3.2" y="5.2" width={20 * u / 100} height="9.6" rx="2" fill="currentColor" opacity=".85"/>
      <circle cx="26.6" cy="10" r="1.6" fill="currentColor"/>
    </svg>{u}%
  </span>
  <span class="p" title="Nhiệt độ ổ {temp} °C · báo nóng từ {hot} °C">
    <svg width={size * 0.65} height={size} viewBox="0 0 13 20" fill="none" aria-hidden="true" style="color:{tc}">
      <path d="M4 11.6V4a2.5 2.5 0 0 1 5 0v7.6a4.5 4.5 0 1 1-5 0z" stroke="currentColor" stroke-width="1.6"/>
      <circle cx="6.5" cy="15.2" r="2.4" fill="currentColor"/>
      <rect x="5.6" y={14 - h} width="1.8" height={h} fill="currentColor"/>
    </svg>{temp}°C
  </span>
</span>
<style>
  .sst{display:inline-flex;align-items:center;gap:10px;white-space:nowrap}
  .p{display:inline-flex;align-items:center;gap:4px}
</style>
