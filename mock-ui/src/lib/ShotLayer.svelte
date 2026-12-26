<script lang="ts">
  // Overlays for the recent strip. Kept outside .flyout: its backdrop filter would trap fixed children.
  import { R, copyShot, openShot, revealShot, removeShot, openMenu, holdCard, size, mmss, type Shot } from './gan-day.svelte';

  let mw = $state(0), mh = $state(0), vw = $state(0), vh = $state(0);
  const left = $derived(R.menu ? Math.max(6, Math.min(R.menu.x, vw - mw - 6)) : 0);
  const top = $derived(R.menu ? Math.max(6, Math.min(R.menu.y, vh - mh - 6)) : 0);
  const info = (s: Shot) => (s.kind === 'vid' ? `Video ${mmss(s.dur ?? 0)}` : `Ảnh ${s.w} × ${s.h}`) + ` · ${size(s.bytes)}`;

  function run(f: (s: Shot) => unknown) {
    const s = R.menu!.shot;
    R.menu = null;
    f(s);
  }
  function key(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    if (R.menu) R.menu = null;
    else R.view = null;
  }
  const focusFirst = (node: HTMLElement) => { node.querySelector('button')?.focus(); };
</script>

<svelte:window bind:innerWidth={vw} bind:innerHeight={vh} onkeydown={key} />

{#if R.view}
  <div class="sv" role="dialog" aria-label="Xem {R.view.name}">
    <div class="sv-h">
      <span title={R.view.name}>{R.view.name}</span>
      <button onclick={() => (R.view = null)} title="Đóng (Esc)" aria-label="Đóng">✕</button>
    </div>
    <button class="sv-img" onclick={() => copyShot(R.view!)} oncontextmenu={e => openMenu(e, R.view!)} title="Bấm để chép · chuột phải xem thêm">
      <img src={R.view.url} alt={R.view.name} />
      {#if R.view.kind === 'vid'}<span class="sv-play">▶</span>{/if}
    </button>
    <div class="sv-i">{info(R.view)}</div>
    <div class="sv-b">
      <button class="pri" onclick={() => copyShot(R.view!)}>Chép</button>
      <button onclick={() => openShot(R.view!)}>Mở</button>
      <button onclick={() => revealShot(R.view!)}>Tìm file</button>
      <button onclick={() => removeShot(R.view!)}>Xoá</button>
    </div>
  </div>
{/if}

{#if R.card}
  <div class="sc" role="status" onpointerenter={() => holdCard(true)} onpointerleave={() => holdCard(false)}>
    <button class="sc-main" onclick={() => (R.view = R.card!.shot)} oncontextmenu={e => openMenu(e, R.card!.shot)} title="Bấm để xem · chuột phải xem thêm">
      <img src={R.card.shot.url} alt="" />
      <span><b>{R.card.title}</b><small>{info(R.card.shot)}</small></span>
    </button>
    <button class="sc-x" onclick={() => (R.card = null)} title="Ẩn" aria-label="Ẩn thông báo">✕</button>
  </div>
{/if}

{#if R.menu}
  <div class="sm-back" role="none" onpointerdown={() => (R.menu = null)} oncontextmenu={e => { e.preventDefault(); R.menu = null; }}></div>
  <div class="sm" role="menu" style="left:{left}px;top:{top}px" bind:offsetWidth={mw} bind:offsetHeight={mh} use:focusFirst>
    <button role="menuitem" onclick={() => run(copyShot)}>{R.menu.shot.kind === 'vid' ? 'Chép file video' : 'Chép ảnh'}</button>
    <button role="menuitem" onclick={() => run(openShot)}>Mở</button>
    <button role="menuitem" onclick={() => run(revealShot)}>Tìm file trong thư mục</button>
    <hr />
    <button role="menuitem" class="bad" onclick={() => run(removeShot)}>Chuyển vào Thùng rác</button>
  </div>
{/if}

<style>
  .sv { position: fixed; z-index: 30; right: 0; bottom: 0; width: 100%; height: 100%; box-sizing: border-box; display: flex; flex-direction: column; gap: 6px; padding: 10px; background: #101117; border: 1px solid rgba(255,255,255,.1); border-radius: 14px; }
  :global(body.mocktray) .sv { right: 16px; bottom: 16px; width: 296px; height: var(--mock-h); }
  .sv-h { display: flex; align-items: center; gap: 8px; }
  .sv-h span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11px; color: var(--t2); }
  .sv-h button, .sc-x { all: unset; cursor: pointer; width: 20px; height: 20px; border-radius: 6px; display: grid; place-items: center; color: var(--t3); font-size: 11px; }
  .sv-h button:hover, .sc-x:hover { background: var(--s3); color: var(--t1); }
  .sv-img { all: unset; position: relative; flex: 1; min-height: 0; cursor: copy; border-radius: 8px; overflow: hidden; background: #07080b; }
  .sv-img img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .sv-play { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); width: 38px; height: 38px; border-radius: 50%; display: grid; place-items: center; background: rgba(0,0,0,.7); color: #fff; font-size: 14px; }
  .sv-i { font-family: var(--mono); font-size: 10px; color: var(--t3); }
  .sv-b { display: grid; grid-template-columns: repeat(4, 1fr); gap: 4px; }
  .sv-b button { all: unset; cursor: pointer; text-align: center; font-size: 11px; font-weight: 600; padding: 6px 0; border-radius: 999px; background: var(--s2); border: 1px solid var(--line); color: var(--t1); }
  .sv-b button.pri { background: var(--ok); border-color: var(--ok); color: #06140a; }
  .sv-b button:hover { filter: brightness(1.15); }

  .sc { position: fixed; z-index: 40; left: 8px; right: 8px; bottom: 8px; display: flex; align-items: center; gap: 4px; padding: 6px; border-radius: 12px; background: #1a1c25; border: 1px solid #2a2d3a; box-shadow: 0 14px 34px rgba(0,0,0,.55); animation: rise .18s ease-out; }
  /* in the browser mock the tray is a small window, so the card sits above it like a screen corner notice */
  :global(body.mocktray) .sc { left: auto; right: 16px; bottom: min(calc(var(--mock-h) + 28px), calc(100vh - 66px)); width: 296px; box-sizing: border-box; }
  .sc-main { all: unset; flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; cursor: pointer; }
  .sc-main img { width: 62px; height: 39px; object-fit: cover; border-radius: 6px; flex: none; }
  .sc-main span { display: flex; flex-direction: column; min-width: 0; }
  .sc-main b { font-size: 11.5px; color: var(--t1); line-height: 1.3; }
  .sc-main small { font-size: 10px; color: var(--t3); font-family: var(--mono); }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }

  .sm-back { position: fixed; inset: 0; z-index: 50; }
  .sm { position: fixed; z-index: 51; min-width: 178px; display: flex; flex-direction: column; padding: 4px; border-radius: 10px; background: #1a1c25; border: 1px solid #2a2d3a; box-shadow: 0 14px 34px rgba(0,0,0,.6); }
  .sm button { all: unset; cursor: pointer; font-size: 11.5px; color: var(--t1); padding: 6px 10px; border-radius: 7px; }
  .sm button:hover, .sm button:focus-visible { background: var(--s3); }
  .sm button.bad { color: var(--bad); }
  .sm hr { border: 0; border-top: 1px solid var(--line); margin: 3px 4px; }
  @media (prefers-reduced-motion: reduce) { .sc { animation: none; } }
</style>
