<script lang="ts">
  // Nút bảng màu trên thanh tiêu đề → menu 4 chủ đề (ô màu xem trước). Đổi = tải lại cả cửa sổ chính + khay.
  import { THEMES, currentTheme, setTheme, type ThemeId } from './theme';
  import Gi from './Gi.svelte';
  const cur = currentTheme();
  const ids = Object.keys(THEMES) as ThemeId[];
  let open = $state(false);
  let root = $state<HTMLDivElement | null>(null);
</script>

<!-- 0.8.5: bấm chuột ra ngoài (kể cả nút menu khác) hoặc Esc ở bất kỳ đâu → đóng; trước: 2 menu chồng nhau, Esc không ăn -->
<svelte:window onpointerdown={e => { if (open && root && !root.contains(e.target as Node)) open = false; }}
  onkeydown={e => { if (open && e.key === 'Escape') { e.stopPropagation(); open = false; } }} />
<div class="thm" bind:this={root}>
  <button class="wbtn" class:on={open} title="Chủ đề màu" onclick={e => { e.stopPropagation(); open = !open; }}>
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
      <path d="M12 3a9 9 0 1 0 0 18c1.1 0 1.8-.8 1.8-1.7 0-.5-.2-.9-.5-1.2-.3-.3-.5-.7-.5-1.2 0-.9.8-1.7 1.8-1.7H17a4 4 0 0 0 4-4C21 6.6 17 3 12 3z"/>
      <circle cx="7.5" cy="11" r="1.1" fill="currentColor"/><circle cx="10.5" cy="7.2" r="1.1" fill="currentColor"/><circle cx="15" cy="7.5" r="1.1" fill="currentColor"/>
    </svg>
  </button>
  {#if open}
    <div class="thm-menu" role="menu" tabindex="-1" onclick={e => e.stopPropagation()} onkeydown={e => e.key === 'Escape' && (open = false)}>
      {#each ids as id}
        <button role="menuitemradio" aria-checked={id === cur} class:on={id === cur} title={THEMES[id].hint} onclick={() => { open = false; if (id !== cur) setTheme(id); }}>
          <span class="sw">{#each THEMES[id].sw as c}<i style="background:{c}"></i>{/each}</span>
          <span class="nm">{THEMES[id].name}</span>
          {#if id === cur}<span class="ck"><Gi k="check" /></span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
