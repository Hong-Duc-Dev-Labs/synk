<script lang="ts">
  // "Gần đây": click = copy, right click = menu, eye = large preview.
  import { onMount } from 'svelte';
  import { R, loadShots, copyShot, openMenu, mmss, hm } from './gan-day.svelte';
  let { all }: { all: () => void } = $props();
  onMount(loadShots);
</script>

<div class="rc">
  <div class="rc-h">
    <span>Gần đây</span>
    <button onclick={all} title="Mở thư viện trong cửa sổ chính">Tất cả {R.list.length} ›</button>
  </div>
  {#if R.list.length}
    <div class="rc-g">
      {#each R.list.slice(0, 6) as s (s.id)}
        <div class="rc-it" class:done={R.copied === s.id}>
          <button class="rc-th" onclick={() => copyShot(s)} oncontextmenu={e => openMenu(e, s)}
            title="{hm(s.time)} · bấm để chép · chuột phải xem thêm" aria-label="Chép {s.name}">
            <img src={s.url} alt="" />
            {#if s.kind === 'vid'}<span class="rc-dur">▶ {mmss(s.dur ?? 0)}</span>{/if}
          </button>
          <button class="rc-eye" onclick={() => (R.view = s)} oncontextmenu={e => openMenu(e, s)} title="Xem" aria-label="Xem {s.name}">
            <svg viewBox="0 0 24 24"><path d="M2 12s3.6-6.5 10-6.5S22 12 22 12s-3.6 6.5-10 6.5S2 12 2 12z" /><circle cx="12" cy="12" r="2.6" /></svg>
          </button>
          {#if R.copied === s.id}<span class="rc-ok">✓ Đã chép</span>{/if}
        </div>
      {/each}
    </div>
  {:else}
    <div class="rc-none">Chưa có ảnh hay video</div>
  {/if}
</div>

<style>
  .rc { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .rc-h { display: flex; justify-content: space-between; align-items: center; font-size: 9.5px; letter-spacing: .6px; text-transform: uppercase; color: var(--t3); }
  .rc-h button { all: unset; cursor: pointer; text-transform: none; letter-spacing: 0; font-size: 10px; }
  .rc-h button:hover, .rc-h button:focus-visible { color: var(--t1); }
  .rc-g { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 4px; }
  .rc-it { position: relative; min-width: 0; }
  .rc-it:nth-child(n+5) { display: none; }
  .rc-th { all: unset; box-sizing: border-box; display: block; width: 100%; aspect-ratio: 16 / 10; border-radius: 8px; overflow: hidden; cursor: copy; border: 1px solid var(--line); background: var(--s2); position: relative; }
  .rc-th:hover, .rc-th:focus-visible { border-color: var(--acc); }
  .rc-th img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .rc-dur { position: absolute; left: 3px; bottom: 3px; font-family: var(--mono); font-size: 8.5px; line-height: 12px; padding: 0 4px; border-radius: 4px; background: rgba(0,0,0,.72); color: #fff; }
  .rc-eye { all: unset; position: absolute; right: 3px; top: 3px; width: 18px; height: 18px; border-radius: 5px; display: grid; place-items: center; cursor: pointer; background: rgba(0,0,0,.72); color: #fff; opacity: 0; transition: opacity .12s; }
  .rc-it:hover .rc-eye, .rc-eye:focus-visible { opacity: 1; }
  .rc-eye svg { width: 12px; height: 12px; fill: none; stroke: currentColor; stroke-width: 2; }
  .rc-ok { position: absolute; inset: 0; display: grid; place-items: center; border-radius: 8px; background: rgba(6,20,10,.82); color: var(--ok); font-size: 10px; font-weight: 600; pointer-events: none; }
  .rc-none { font-size: 10.5px; color: var(--t3); padding: 6px 0; }
  @container fly (min-width: 400px) {
    .rc-g { grid-template-columns: repeat(6, minmax(0, 1fr)); }
    .rc-it:nth-child(n+5) { display: block; }
  }
</style>
