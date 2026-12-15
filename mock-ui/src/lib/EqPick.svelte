<script lang="ts">
  // 09/12 — chọn mẫu EQ TP35 bằng menu của S.ynk (thay <select> mặc định của Windows: vuông, xanh, lệch tông).
  // Cùng kiểu menu Chủ đề / Bố cục (themes.css .thm-menu): nền s2, bo 14, mục bo 9, nhóm Game · Phim · Nhạc · Cơ bản.
  // Menu đặt position:fixed theo nút → không bị cắt bởi ô bento (overflow:hidden); tự lật lên khi gần đáy cửa sổ.
  import { tick } from 'svelte';
  import { D, usePreset, PRESET_INFO, PRESET_GROUPS } from './thietbi.svelte';
  let { big = false }: { big?: boolean } = $props();
  let open = $state(false);
  let btn = $state<HTMLButtonElement>();
  let menu = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0, up: false });
  const cur = $derived(D.dac?.preset ?? '');

  async function toggle() {
    if (open) { open = false; return; }
    const r = btn!.getBoundingClientRect();
    pos = { x: r.left, y: r.bottom + 6, up: false };
    open = true; await tick();
    const h = menu?.offsetHeight ?? 0, w = menu?.offsetWidth ?? 0;
    const up = r.bottom + 6 + h > innerHeight - 8 && r.top - 6 - h > 8;
    pos = { x: Math.min(r.left, innerWidth - w - 8), y: up ? r.top - 6 - h : Math.min(r.bottom + 6, innerHeight - h - 8), up };
    menu?.querySelector<HTMLElement>('button.on')?.scrollIntoView({ block: 'nearest' });
  }
  function pick(n: string) { open = false; if (n !== cur) usePreset(n); }
  function outside(e: PointerEvent) { if (open && !menu?.contains(e.target as Node) && !btn?.contains(e.target as Node)) open = false; }
</script>

<svelte:window onpointerdown={outside} onkeydown={e => open && e.key === 'Escape' && (open = false)} onresize={() => (open = false)} />

<button class="eqb" class:big class:on={open} bind:this={btn} onclick={toggle} title={PRESET_INFO.find(p => p.name === cur)?.why ?? 'Đổi mẫu EQ'}>
  <svg class="ic" viewBox="0 0 24 24"><path d="M4 18V12M4 8V6M12 18v-2M12 12V6M20 18v-4M20 10V6M2 12h4M10 16h4M18 14h4" /></svg>
  <span class="t">{cur || 'EQ'}</span>
  <svg class="car" viewBox="0 0 24 24"><path d="M7 10l5 5 5-5" /></svg>
</button>

{#if open}
  <div class="thm-menu eqm" class:up={pos.up} bind:this={menu} role="menu" style="left:{pos.x}px;top:{pos.y}px">
    {#each PRESET_GROUPS as g}
      <div class="bm-h">{g.name}</div>
      {#each PRESET_INFO.filter(p => p.g === g.k) as p (p.name)}
        <button class:on={p.name === cur} role="menuitemradio" aria-checked={p.name === cur} onclick={() => pick(p.name)} title={p.why}>
          <span class="nm">{p.name}</span>
          {#if p.name === cur}<svg class="ck" viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{/if}
        </button>
      {/each}
    {/each}
  </div>
{/if}

<style>
  .eqb{all:unset;box-sizing:border-box;cursor:pointer;display:inline-flex;align-items:center;gap:6px;height:24px;max-width:150px;padding:0 6px 0 9px;border-radius:999px;background:var(--s3);border:1px solid var(--line2);color:var(--t1);font-size:11px;transition:background .12s,border-color .12s}
  .eqb:hover,.eqb.on{background:var(--s1);border-color:color-mix(in srgb,var(--ok) 45%,transparent)}
  .eqb.big{height:28px;font-size:11px}
  .eqb .t{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .eqb svg{flex:none;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .eqb .ic{width:13px;height:13px;color:var(--ok)}
  .eqb .car{width:14px;height:14px;color:var(--t3);transition:transform .15s}
  .eqb.on .car{transform:rotate(180deg)}
  .eqm{position:fixed !important;right:auto !important;z-index:200;min-width:190px;max-height:min(420px,calc(100vh - 16px));overflow-y:auto;animation:eqin .12s ease-out}
  .eqm.up{animation-name:equp}
  @keyframes eqin{from{opacity:0;transform:translateY(-4px)}}
  @keyframes equp{from{opacity:0;transform:translateY(4px)}}
  .eqm .bm-h{padding:8px 9px 3px;color:var(--t3);font-size:10px;font-weight:600;letter-spacing:.8px;text-transform:uppercase}
  .eqm .bm-h:first-child{padding-top:3px}
  .eqm button{justify-content:space-between;font-size:11px !important;font-weight:400 !important;padding:6px 9px !important}
  .eqm button.on{background:color-mix(in srgb,var(--ok) 14%,transparent);color:var(--t1);font-weight:600 !important}
  .eqm .ck{width:14px;height:14px;fill:none;stroke:var(--ok);stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
</style>
