<script lang="ts">
  // Nút bố cục trên thanh tiêu đề (chỉ ở trang Ổ đĩa): chọn bố cục mẫu, hoàn tác, về mặc định.
  import { B, usePreset, undo } from './bento-state.svelte';
  import Gi from './Gi.svelte';
  import { PRESETS } from './bento-core';
  let open = $state(false);
  let root = $state<HTMLDivElement | null>(null);
</script>

<!-- 0.8.5: bấm chuột ra ngoài (kể cả nút menu khác) hoặc Esc ở bất kỳ đâu → đóng; trước: 2 menu chồng nhau, Esc không ăn -->
<svelte:window onpointerdown={e => { if (open && root && !root.contains(e.target as Node)) open = false; }}
  onkeydown={e => { if (open && e.key === 'Escape') { e.stopPropagation(); open = false; } }} />
<div class="thm" bind:this={root}>
  <button class="wbtn" class:on={open} title="Bố cục trang (bento) — kéo khe giữa các ô để đổi cỡ, nhấn giữ ô để nhấc" aria-label="Bố cục"
    onclick={e => { e.stopPropagation(); open = !open; }}>
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round">
      <rect x="3" y="3" width="10" height="11" rx="2.5"/><rect x="15" y="3" width="6" height="6" rx="2"/><rect x="15" y="11" width="6" height="10" rx="2"/><rect x="3" y="16" width="10" height="5" rx="2"/>
    </svg>
  </button>
  {#if open}
    <div class="thm-menu bmenu" role="menu" tabindex="-1" onclick={e => e.stopPropagation()} onkeydown={e => e.key === 'Escape' && (open = false)}>
      <div class="bm-h">Bố cục mẫu</div>
      {#each PRESETS as p}
        <button role="menuitemradio" aria-checked={B.preset === p.id} class:on={B.preset === p.id} title={p.tip} onclick={() => { open = false; usePreset(p.id); }}>
          <span class="nm">{p.name}</span>{#if B.preset === p.id}<span class="ck"><Gi k="check" /></span>{/if}
        </button>
      {/each}
      {#if B.preset === 'custom'}<button class="on" role="menuitemradio" aria-checked="true" disabled><span class="nm">Tuỳ chỉnh</span><span class="ck"><Gi k="check" /></span></button>{/if}
      <hr />
      <button role="menuitemcheckbox" aria-checked={B.design} class:on={B.design} onclick={() => { open = false; B.design = !B.design; }} title="Hiện tên + kích thước px từng ô, kéo thả tự do, chép bố cục (JSON) gửi Claude"><span class="nm">Chế độ thiết kế</span>{#if B.design}<span class="ck"><Gi k="check" /></span>{/if}</button>
      <button disabled={!B.canUndo} onclick={() => { open = false; undo(); }}><span class="nm">Hoàn tác</span><span class="kb">Ctrl+Z</span></button>
      <div class="bm-tip">Kéo khe giữa các ô để đổi cỡ · nhấn giữ ô rồi kéo để đổi chỗ · Alt + mũi tên</div>
    </div>
  {/if}
</div>
