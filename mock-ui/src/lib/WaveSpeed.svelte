<script lang="ts">
  // 08/12: tốc độ sóng trên màn chấm (cửa sổ chính + khay dùng chung). Nút icon sóng chạy đúng tốc độ đang chọn →
  // bấm mở bảng nhỏ có thanh trượt 5 nấc. inline = hiện thẳng thanh trượt (trang Cài đặt).
  import { WAVES, WV, setWave } from './state.svelte';
  let { inline = false }: { inline?: boolean } = $props();
  let open = $state(false), root: HTMLElement;
  // nấc 0 → 2,4 s một vòng sóng, nấc 4 → 0,45 s; sóng cao dần theo nấc
  const DUR = [2.4, 1.6, 1.05, 0.7, 0.45];
  const dur = $derived(DUR[WV.lv]), amp = $derived(0.55 + WV.lv * 0.12);
  const w = $derived(WAVES[WV.lv]);
  function outside(e: PointerEvent) { if (open && root && !root.contains(e.target as Node)) open = false; }
  function key(e: KeyboardEvent) { if (open && e.key === 'Escape') { e.stopPropagation(); open = false; } }
</script>

<svelte:window onpointerdown={outside} onkeydown={key} />

{#snippet ico(size: number)}
  <svg class="wv-ico" width={size} height={size} viewBox="0 0 24 24" style="--dur:{dur}s;--amp:{amp}" aria-hidden="true">
    <defs><clipPath id="wvc{size}"><rect x="2" y="2" width="20" height="20" rx="4" /></clipPath></defs>
    <g clip-path="url(#wvc{size})"><g class="wv-amp"><path class="wv-run" d="M-22 12q2.75-7 5.5 0t5.5 0 5.5 0 5.5 0 5.5 0 5.5 0 5.5 0 5.5 0" /></g></g>
  </svg>
{/snippet}

{#snippet panel()}
  <div class="wv-panel" class:inline>
    <div class="wv-head">{@render ico(18)}<b>Tốc độ sóng</b><span class="wv-val">{w.label} · {w.sec} s</span></div>
    <input class="wv-range" type="range" min="0" max={WAVES.length - 1} step="1" value={WV.lv} style="--p:{(WV.lv / (WAVES.length - 1)) * 100}%"
      oninput={e => setWave(+(e.currentTarget as HTMLInputElement).value)} aria-label="Tốc độ sóng" />
    <div class="wv-ticks">{#each WAVES as x, i}<button class:on={i === WV.lv} onclick={() => setWave(i)}>{x.label}</button>{/each}</div>
    <small>Biểu đồ hiện {w.sec} giây gần nhất, trục tự giãn theo dữ liệu → sóng cao, nhịp dày. Áp cho màn chấm và khay.</small>
  </div>
{/snippet}

{#if inline}
  {@render panel()}
{:else}
  <span class="wv" bind:this={root}>
    <button class="wv-btn" class:on={open} onclick={() => (open = !open)} title="Tốc độ sóng: {w.label} ({w.sec} giây) — bấm để chỉnh">{@render ico(14)}</button>
    {#if open}<div class="wv-pop">{@render panel()}</div>{/if}
  </span>
{/if}

<style>
  .wv{position:relative;display:inline-flex}
  .wv-btn{all:unset;cursor:pointer;display:inline-grid;place-items:center;width:22px;height:20px;border-radius:var(--r-ico,6px);border:1px solid var(--line2);background:var(--lcd-bg,rgba(9,10,14,.85));color:var(--t3)}
  .wv-btn:hover,.wv-btn.on{color:var(--t1)}
  .wv-ico{flex:none;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;overflow:hidden}
  .wv-head .wv-ico{color:var(--ok)}
  .wv-amp{transform-origin:12px 12px;transform:scaleY(var(--amp));transition:transform .3s}
  .wv-run{animation:wv-run var(--dur) linear infinite}
  @keyframes wv-run{to{transform:translateX(11px)}}
  @media (prefers-reduced-motion:reduce){.wv-run{animation:none}}
  .wv-pop{position:absolute;right:0;top:calc(100% + 6px);z-index:20}
  .wv-panel{width:260px;box-sizing:border-box;display:flex;flex-direction:column;gap:8px;padding:10px;border-radius:14px;background:var(--s2);border:1px solid var(--line2);box-shadow:0 18px 40px rgba(0,0,0,.5);
    font-family:var(--ui);text-transform:none;letter-spacing:0;color:var(--t1);font-size:var(--fs-sm,11px);line-height:1.45}
  .wv-panel.inline{width:auto;box-shadow:none;background:transparent;border:0;padding:0}
  .wv-head{display:flex;align-items:center;gap:8px}
  .wv-head b{font-size:var(--fs-md,13px);font-weight:600}
  .wv-val{margin-left:auto;font-family:var(--mono);color:var(--t2)}
  .wv-range{-webkit-appearance:none;appearance:none;width:100%;height:20px;margin:0;background:transparent;cursor:pointer}
  .wv-range::-webkit-slider-runnable-track{height:6px;border-radius:999px;background:linear-gradient(90deg,var(--ok) var(--p),var(--s3) var(--p))}
  .wv-range::-webkit-slider-thumb{-webkit-appearance:none;width:16px;height:16px;margin-top:-5px;border-radius:50%;background:#fff;border:0;box-shadow:0 1px 4px rgba(0,0,0,.4);transition:transform .15s}
  .wv-range:active::-webkit-slider-thumb{transform:scale(1.15)}
  .wv-ticks{display:flex;justify-content:space-between;gap:2px}
  .wv-ticks button{all:unset;cursor:pointer;font-size:var(--fs-xs,10px);color:var(--t3);padding:0 2px;border-radius:4px}
  .wv-ticks button.on{color:var(--t1);font-weight:600}
  .wv-panel small{color:var(--t3);font-size:var(--fs-xs,10px);line-height:1.4}
</style>
