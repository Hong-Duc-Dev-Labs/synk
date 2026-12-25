<script lang="ts">
  // 09/12 — thiết bị trên khay (người dùng chọn cả 4): mỗi thiết bị đang cắm 1 hàng = ảnh + pin dạng icon (đỏ khi yếu)
  // + 1 nút nhanh bên phải: TP35 đổi mẫu EQ · Seiren tắt / bật mic · Viper đổi mức DPI · MX Master đổi Easy-Switch 1-2-3.
  // Bấm ảnh / tên → mở cửa sổ chính đúng thiết bị đó.
  import { onMount } from 'svelte';
  import { D, DEVICES, ensureRead, devStatus, openDev, type DevId } from './thietbi.svelte';
  import { IMG, CARD } from './devimg';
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
          <span class="ph"><img src={CARD[x.id]} alt="" draggable="false" /></span>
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
  .tdv{display:flex;flex-direction:column;gap:2px;padding:4px;border-radius:14px;background:var(--s2)}
  .r{display:flex;align-items:center;gap:6px;padding:2px 4px 2px 2px;border-radius:10px}
  .r:hover{background:var(--s3)}
  .who{all:unset;cursor:pointer;display:flex;align-items:center;gap:8px;flex:1;min-width:0}
  .ph{width:26px;height:26px;flex:none;display:grid;place-items:center;border-radius:7px;background:var(--s3)}
  .r:hover .ph{background:var(--s1)}
  .ph img{width:22px;height:21px;object-fit:contain}
  .t{display:flex;align-items:baseline;gap:6px;min-width:0}
  .t b{font-size:11px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .st{display:inline-flex;align-items:center;gap:4px;font:400 10px var(--mono);color:var(--t3);white-space:nowrap;flex:none} .st.low{color:var(--warn)}
  .ld{width:6px;height:6px;border-radius:50%;background:var(--c);box-shadow:0 0 5px var(--c)}
  @container fly (max-width:270px){ .st{display:none} }
</style>
