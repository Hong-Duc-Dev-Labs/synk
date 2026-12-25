<script lang="ts">
  // 09/12 — nút nhanh 1 thiết bị (dùng chung khay + thẻ Thiết bị trang chủ):
  // TP35 đổi mẫu EQ · Seiren tắt / bật mic · Viper mức DPI · MX Master Easy-Switch 1-2-3.
  import { D, useStage, setMute, mxSet, type DevId } from './thietbi.svelte';
  import EqPick from './EqPick.svelte';
  import SsdQuick from './SsdQuick.svelte';
  let { id, big = false }: { id: DevId; big?: boolean } = $props();
  const mic = $derived(D.audio.flatMap(a => a[1]).find(e => e.capture));
</script>

<span class="dq" class:big>
        {#if id === 't7s' || id === 't7'}
          <SsdQuick {id} {big} />
        {:else if id === 'tp35' && D.dac}
          <EqPick {big} />
        {:else if id === 'seiren' && mic}
          <button class="q mute" class:off={mic.muted} onclick={() => setMute(mic.id, !mic.muted)} title={mic.muted ? 'Mic đang tắt — bấm để bật' : 'Bấm để tắt tiếng mic'}>
            <svg viewBox="0 0 24 24"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" />{#if mic.muted}<path d="M4 4l16 16" />{/if}</svg>{mic.muted ? 'Tắt' : 'Bật'}</button>
        {:else if id === 'viper' && D.mouse}
          <span class="seg" title="Mức DPI">{#each D.mouse.stages as dpi, i}<button class:on={D.mouse.stage === i + 1} onclick={() => useStage(i)} title="{dpi} DPI">{i + 1}</button>{/each}</span>
        {:else if id === 'mx' && D.mx}
          <span class="seg" title="Easy-Switch — đổi máy đang nối">{#each D.mx.channels as c, i}<button class:on={D.mx.channel === i + 1} disabled={!c.conn} onclick={() => mxSet(`Easy-Switch ${i + 1}`, 'channel', i + 1)} title={c.conn ? `${i + 1} · ${c.name} (${c.conn})` : `${i + 1} · chưa ghép`}>{i + 1}</button>{/each}</span>
        {/if}
</span>

<style>
  .dq{display:inline-flex;flex:none}
  .q{flex:none;height:22px;border-radius:999px;font-size:10px}
  .mute{all:unset;cursor:pointer;display:inline-flex;align-items:center;gap:4px;padding:0 8px 0 6px;height:22px;border-radius:999px;font-size:10px;background:var(--s3);color:var(--t1)}
  .mute.off{background:color-mix(in srgb,var(--bad) 22%,transparent);color:var(--bad)}
  .mute svg{width:12px;height:12px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round}
  .seg{display:inline-flex;gap:1px;padding:2px;border-radius:999px;background:var(--s3);flex:none}
  .seg button{all:unset;cursor:pointer;width:18px;height:18px;border-radius:50%;display:grid;place-items:center;font:400 10px var(--mono);color:var(--t2)}
  .seg button:hover{color:var(--t1)} .seg button:disabled{opacity:.3;cursor:default}
  .seg button.on{background:var(--ok);color:#000;font-weight:500}
  .big .q,.big .mute{height:26px;font-size:11px}
  .big .seg button{width:22px;height:22px;font-size:11px}
</style>
