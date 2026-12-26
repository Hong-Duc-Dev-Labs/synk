<script lang="ts">
  // 09/12 — thiết bị trên khay (người dùng chọn cả 4): mỗi thiết bị đang cắm 1 hàng = ảnh + pin dạng icon (đỏ khi yếu)
  // + 1 nút nhanh bên phải: TP35 đổi mẫu EQ · Seiren tắt / bật mic · Viper đổi mức DPI · MX Master đổi Easy-Switch 1-2-3.
  // Bấm ảnh / tên → mở cửa sổ chính đúng thiết bị đó.
  import { onMount } from 'svelte';
  import { D, DEVICES, ensureRead, devStatus, openDev, type DevId } from './thietbi.svelte';
  import { WIDE, UPRIGHT } from './devimg';
  import Pin from './Pin.svelte';
  import SsdStat from './SsdStat.svelte';
  import DevQuick from './DevQuick.svelte';

  let { open }: { open: (pane?: string) => void } = $props();
  onMount(ensureRead);
  const devs = $derived(DEVICES.filter(x => D.found.includes(x.id)));
  function go(id: DevId) { openDev(id); open('dev'); }
</script>

{#if devs.length}
  <div class="tdv">
    {#each devs as x (x.id)}
      {@const st = devStatus(x.id)}
      <div class="r">
        <button class="who" onclick={() => go(x.id)} title="{x.brand} {x.name} — mở trong S.ynk">
          <span class="ph" class:up={UPRIGHT.has(x.id)}><img src={WIDE[x.id]} alt="" draggable="false" /></span>
          <span class="t"><b>{x.name}</b><span class="st" class:low={st.low}>
            {#if st.pct != null}<Pin pct={st.pct} charging={st.charging} size={11} />{/if}
            {#if st.led}<i class="ld" style="--c:{st.led}"></i>{/if}{#if st.ssd}<SsdStat {...st.ssd} size={11} />{:else}{st.t}{/if}</span></span>
        </button>
        <DevQuick id={x.id} />
      </div>
    {/each}
  </div>
{/if}

<style>
  /* lưới bento 2 cột: ảnh trên, tên + pin giữa, nút nhanh dưới; lẻ ô thì ô cuối trải hết hàng và nằm ngang */
  .tdv{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px}
  .r{display:flex;flex-direction:column;align-items:center;gap:4px;min-width:0;padding:6px;border-radius:14px;background:var(--s2);transition:background .15s}
  .r:hover{background:var(--s3)}
  .who{all:unset;cursor:pointer;display:flex;flex-direction:column;align-items:center;gap:2px;align-self:stretch;min-width:0;text-align:center}
  .who:focus-visible{outline:2px solid var(--ok);outline-offset:2px;border-radius:8px}
  .ph{align-self:stretch;height:36px;display:grid;place-items:center}
  .ph img{width:100%;max-width:80px;height:34px;object-fit:contain}
  .ph.up img{height:36px}
  .t{display:flex;flex-direction:column;align-items:center;gap:0;max-width:100%}
  .t b{max-width:100%;font-size:11px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .st:empty{display:none}
  .st{display:inline-flex;align-items:center;gap:4px;font:400 10px var(--mono);color:var(--t3);white-space:nowrap} .st.low{color:var(--warn)}
  .ld{width:6px;height:6px;border-radius:50%;background:var(--c);box-shadow:0 0 5px var(--c)}
  .r :global(.dq){margin-top:auto;max-width:100%}
  .r:last-child:nth-child(odd){grid-column:1/-1;flex-direction:row;justify-content:space-between}
  .r:last-child:nth-child(odd) .who{flex-direction:row;flex:1;align-self:auto;text-align:left;gap:10px}
  .r:last-child:nth-child(odd) .ph{align-self:auto;width:80px;flex:none;height:36px} .r:last-child:nth-child(odd) .ph img{height:34px}
  .r:last-child:nth-child(odd) .t{align-items:flex-start;min-width:0}
  .r:last-child:nth-child(odd) :global(.dq){margin-top:0}
</style>
