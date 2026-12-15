<script lang="ts">
  // Hàng 3 ô Hiện tại / Trung bình / Cao nhất (kiểu ô "Now · Average · Peak" của Prism), tính trên 30 s lịch sử
  import { S } from './state.svelte';
  let { data, unit }: { data: number[]; unit: string } = $props();
  const f = (v: number) => (v < 10 && unit !== '%' ? v.toFixed(1).replace('.', ',') : Math.round(v).toString());
  const st = $derived.by(() => { S.tick; const n = data.length || 1; return { now: data[data.length - 1] ?? 0, avg: data.reduce((a, b) => a + b, 0) / n, peak: Math.max(0, ...data) }; });
</script>
<div class="sstats">
  <div class="sstat"><div class="k">Hiện tại</div><div class="v">{f(st.now)}<small>{unit}</small></div></div>
  <div class="sstat"><div class="k">Trung bình</div><div class="v">{f(st.avg)}<small>{unit}</small></div></div>
  <div class="sstat"><div class="k">Cao nhất</div><div class="v">{f(st.peak)}<small>{unit}</small></div></div>
</div>
