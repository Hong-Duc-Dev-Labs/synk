<script lang="ts">
  // thanh đo âm lượng nhỏ: các cột sáng dần theo mức (xanh → vàng → đỏ ở đỉnh)
  let { level = 0, bars = 7, off = false }: { level?: number; bars?: number; off?: boolean } = $props();
</script>

<span class="vu" class:off aria-hidden="true">
  {#each Array(bars) as _, i}
    <i class:lit={!off && level > (i + 0.5) / bars} class:hi={i >= bars - 2} class:top={i === bars - 1} style="height:{35 + (i / (bars - 1)) * 65}%"></i>
  {/each}
</span>

<style>
  .vu{display:inline-flex;align-items:flex-end;gap:2px;height:14px;flex:none}
  .vu i{width:3px;border-radius:1.5px;background:currentColor;opacity:.18;transition:opacity .08s}
  .vu i.lit{opacity:1;color:#7ee787}
  .vu i.lit.hi{color:#f2cc60}
  .vu i.lit.top{color:#ff6b6b}
  .vu.off i{opacity:.1}
</style>
