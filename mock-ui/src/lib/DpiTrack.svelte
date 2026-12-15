<script lang="ts">
  // 09/12 — thanh kéo DPI thang log (100–35000) có vạch mốc như Synapse; kéo = xem trước, thả = ghi (onset).
  let { value, color = 'var(--ok)', onset, preview = $bindable() }: { value: number; color?: string; onset: (v: number) => void; preview?: number } = $props();
  const L0 = Math.log(100), L1 = Math.log(35000);
  const toPos = (v: number) => ((Math.log(v) - L0) / (L1 - L0)) * 1000;
  const toVal = (p: number) => { const v = Math.exp(L0 + (p / 1000) * (L1 - L0)); return Math.max(100, Math.min(35000, Math.round(v / 50) * 50)); };
  let live = $state<number | null>(null);
  const shown = $derived(live ?? value);
  const TICKS = [100, 400, 800, 1600, 3200, 6400, 12800, 35000];
  $effect(() => { preview = shown; });
</script>
<div class="dt" style="--c:{color}">
  <input type="range" min="0" max="1000" step="1" value={toPos(shown)}
    oninput={e => (live = toVal(+(e.target as HTMLInputElement).value))}
    onchange={() => { if (live != null && live !== value) onset(live); live = null; }} aria-label="DPI" />
  <div class="tk">{#each TICKS as t}<span style="left:{toPos(t) / 10}%">{t >= 1000 ? t / 1000 + 'k' : t}</span>{/each}</div>
</div>
<style>
  .dt{position:relative;flex:1;min-width:0;padding-bottom:13px}
  input{width:100%;margin:0;accent-color:var(--c);cursor:pointer}
  .tk{position:absolute;left:7px;right:7px;bottom:0;height:12px}
  .tk span{position:absolute;transform:translateX(-50%);font:400 9.5px var(--mono);color:var(--t3);white-space:nowrap}
</style>
