<script lang="ts">
  // Bento trang Ổ đĩa (08/12, docs/ke-hoach-bento.md): 2 cột · hàng · 1–2 ô.
  // Kéo khe dọc / ngang / giữa 2 ô để đổi cỡ; nhấn giữ ô rồi kéo (> 6 px) để nhấc, thả = chen + các ô khác tự dồn.
  // Alt + mũi tên đổi chỗ ô đang chọn; Ctrl+Z hoàn tác. Cửa sổ hẹp (< 700 px) → 1 cột, tắt khe ngang / dọc.
  import { tick, type Snippet } from 'svelte';
  import { S } from './state.svelte';
  import { E, blocking } from './eject.svelte';
  import { B, setLayout, undo, usePreset } from './bento-state.svelte';
  import { MIN_H, canMove, moveTile, dragRow, dragCol, dragPair, nudge, flat, PRESETS,
    type TileId, type Target, type Layout, type Row } from './bento-core';

  let { tile }: { tile: Snippet<[TileId]> } = $props();

  let root = $state<HTMLDivElement>();
  let rw = $state(0);
  const compact = $derived(rw > 0 && rw < 700);
  let lifted = $state<TileId | null>(null);
  let ind = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  let actGut = $state('');
  const reduced = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;

  /** vùng bấm bên trong ô không được nhấc (nút, thanh trượt, ô nhập, công cụ màn chấm…) */
  const NO_DRAG = 'button,input,select,textarea,a,label,[role=slider],.eject,.lcd-tools,.link,[data-open],.steps,.ej-err';
  const snap = () => $state.snapshot(B.L) as Layout;

  /* ---------- FLIP: các ô trượt về chỗ mới ---------- */
  const rects = () => {
    const m = new Map<string, DOMRect>();
    root?.querySelectorAll<HTMLElement>('[data-tile]').forEach(el => m.set(el.dataset.tile!, el.getBoundingClientRect()));
    return m;
  };
  async function commit(L: Layout | null, from?: Layout) {
    if (!L) return;
    const before = rects();
    setLayout(L, { from });
    await tick();
    if (reduced) return;
    root?.querySelectorAll<HTMLElement>('[data-tile]').forEach(el => {
      const a = before.get(el.dataset.tile!), b = el.getBoundingClientRect();
      if (!a) return;
      const dx = a.left - b.left, dy = a.top - b.top;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
      el.animate([{ transform: `translate(${dx}px,${dy}px)` }, { transform: 'none' }], { duration: 200, easing: 'cubic-bezier(.2,.8,.2,1)' });
    });
  }

  /* ---------- nhấc ô ---------- */
  let tgt: Target | null = null;
  function hit(x: number, y: number, id: TileId) {
    tgt = null; ind = null;
    if (!root) return;
    const R0 = root.getBoundingClientRect();
    const els = document.elementsFromPoint(x, y) as HTMLElement[];
    const tEl = els.map(e => e.closest<HTMLElement>('[data-tile]')).find(Boolean);
    if (tEl) {
      const tid = tEl.dataset.tile as TileId;
      if (tid === id) return;   // đang ở chỗ cũ của chính nó
      const r = tEl.getBoundingClientRect();
      const fx = (x - r.left) / r.width, fy = (y - r.top) / r.height;
      let t: Target = { tile: tid, zone: fx < 0.3 ? 'left' : fx > 0.7 ? 'right' : fy < 0.5 ? 'top' : 'bottom' };
      if ((t.zone === 'left' || t.zone === 'right') && !canMove(B.L, id, t)) t = { tile: tid, zone: fy < 0.5 ? 'top' : 'bottom' };
      if (!canMove(B.L, id, t)) return;
      tgt = t;
      const X = r.left - R0.left, Y = r.top - R0.top;
      ind = t.zone === 'top' ? { x: X, y: Y - 6.5, w: r.width, h: 3 }
        : t.zone === 'bottom' ? { x: X, y: Y + r.height + 3.5, w: r.width, h: 3 }
        : t.zone === 'left' ? { x: X - 6.5, y: Y, w: 3, h: r.height }
        : { x: X + r.width + 3.5, y: Y, w: 3, h: r.height };
      return;
    }
    if (compact) return;
    const cEl = els.map(e => e.closest<HTMLElement>('[data-col]')).find(Boolean);
    if (!cEl) return;
    const col = +cEl.dataset.col! as 0 | 1, t: Target = { col, zone: 'end' };
    if (!canMove(B.L, id, t)) return;
    tgt = t;
    const tiles = cEl.querySelectorAll<HTMLElement>('[data-tile]'), last = tiles[tiles.length - 1].getBoundingClientRect(), c = cEl.getBoundingClientRect();
    ind = { x: c.left - R0.left, y: last.bottom - R0.top + 3.5, w: c.width, h: 3 };
  }

  function down(e: PointerEvent, id: TileId) {
    if (e.button !== 0 || (e.target as HTMLElement).closest(NO_DRAG)) return;
    const el = e.currentTarget as HTMLElement;
    const sx = e.clientX, sy = e.clientY;
    let ghost: HTMLElement | null = null, ox = 0, oy = 0;
    const move = (ev: PointerEvent) => {
      if (!ghost) {
        if (Math.hypot(ev.clientX - sx, ev.clientY - sy) < 6) return;
        const r = el.getBoundingClientRect(); ox = sx - r.left; oy = sy - r.top;
        ghost = document.createElement('div'); ghost.className = 'bghost';
        const cl = el.cloneNode(true) as HTMLElement;
        const src = el.querySelectorAll('canvas'), dst = cl.querySelectorAll('canvas');   // chép hình màn chấm sang bóng
        src.forEach((c, i) => { const d = dst[i]; d.width = c.width; d.height = c.height; d.getContext('2d')?.drawImage(c, 0, 0); });
        ghost.appendChild(cl);
        Object.assign(ghost.style, { width: r.width + 'px', height: r.height + 'px' });
        document.body.appendChild(ghost);
        document.body.classList.add('bdragging');
        getSelection()?.removeAllRanges();
        lifted = id;
      }
      ghost.style.transform = `translate(${ev.clientX - ox}px,${ev.clientY - oy}px)` + (reduced ? '' : ' rotate(1.2deg) scale(1.02)');
      hit(ev.clientX, ev.clientY, id);
    };
    const end = (ok: boolean) => {
      removeEventListener('pointermove', move); removeEventListener('pointerup', up); removeEventListener('pointercancel', cancel); removeEventListener('keydown', esc, true);
      if (!ghost) return;
      ghost.remove(); document.body.classList.remove('bdragging');
      // chặn cú "click" ngay sau khi thả để không mở màn chấm / bấm nút
      const eat = (c: Event) => { c.stopPropagation(); c.preventDefault(); };
      addEventListener('click', eat, { capture: true, once: true });
      setTimeout(() => removeEventListener('click', eat, { capture: true }), 0);
      const t = ok ? tgt : null;
      lifted = null; ind = null; tgt = null;
      if (t) commit(moveTile(B.L, id, t));
    };
    const up = () => end(true), cancel = () => end(false);
    const esc = (k: KeyboardEvent) => { if (k.key === 'Escape') { k.stopPropagation(); end(false); } };
    addEventListener('pointermove', move); addEventListener('pointerup', up); addEventListener('pointercancel', cancel); addEventListener('keydown', esc, true);
  }

  /* ---------- kéo khe ---------- */
  function gutDrag(e: PointerEvent, name: string, calc: (L0: Layout) => (dx: number, dy: number) => Layout) {
    if (e.button !== 0) return;
    e.preventDefault();
    const L0 = snap(), f = calc(L0), sx = e.clientX, sy = e.clientY;
    let last: Layout | null = null;
    actGut = name; document.body.classList.add(name[0] === 'h' ? 'bresize-y' : 'bresize-x');
    const move = (ev: PointerEvent) => { last = f(ev.clientX - sx, ev.clientY - sy); setLayout(last, { live: true }); };
    const up = () => {
      removeEventListener('pointermove', move); removeEventListener('pointerup', up);
      actGut = ''; document.body.classList.remove('bresize-x', 'bresize-y');
      if (last) setLayout(last, { from: L0 });
    };
    addEventListener('pointermove', move); addEventListener('pointerup', up);
  }
  const rowEls = (c: number) => [...(root?.querySelectorAll<HTMLElement>(`[data-col="${c}"] > .brow`) ?? [])];
  /** cao nhỏ nhất thật của hàng: ô có màn chấm thì = cao hiện tại − phần màn chấm co được (xuống 120 px) */
  const rowMins = (els: HTMLElement[]) => els.map(el => Math.max(0, ...[...el.querySelectorAll<HTMLElement>('[data-tile]')].map(t => {
    const w = t.querySelector<HTMLElement>('.lcd-wrap');
    return w ? t.getBoundingClientRect().height - w.getBoundingClientRect().height + 120 : 0;
  })));
  function startRow(e: PointerEvent, c: 0 | 1, i: number) {
    const els = rowEls(c), hs = els.map(el => el.getBoundingClientRect().height), mins = rowMins(els);
    gutDrag(e, `h${c}-${i}`, L0 => (_dx, dy) => dragRow(L0, c, i, hs, dy, mins));
  }
  function startCol(e: PointerEvent) {
    const cs = [...(root?.querySelectorAll<HTMLElement>('[data-col]') ?? [])].map(el => el.getBoundingClientRect().width);
    gutDrag(e, 'v', L0 => dx => dragCol(L0, cs[0] + cs[1], cs[0], dx));
  }
  function startPair(e: PointerEvent, c: 0 | 1, r: number) {
    const ws = [...(rowEls(c)[r]?.querySelectorAll<HTMLElement>('[data-tile]') ?? [])].map(el => el.getBoundingClientRect().width);
    gutDrag(e, `p${c}-${r}`, L0 => dx => dragPair(L0, c, r, ws[0] + ws[1], ws[0], dx));
  }
  /** nhấp đúp khe = về tỉ lệ mặc định của khe đó */
  function resetRow(c: 0 | 1, i: number) {
    const els = rowEls(c), hs = els.map(el => el.getBoundingClientRect().height);
    const m = (hs[i] + hs[i + 1]) / 2;
    commit(dragRow(B.L, c, i, hs, m - hs[i], rowMins(els)));
  }
  function resetCol() { const L = snap(); L.cols = [...PRESETS[0].make().cols]; commit(L); }
  function resetPair(c: 0 | 1, r: number) { const L = snap(); L.rows[c][r].w = [0.5, 0.5]; commit(L); }

  /* ---------- bàn phím ---------- */
  async function key(e: KeyboardEvent, id: TileId) {
    if (!e.altKey) return;
    const dir = ({ ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' } as const)[e.key as 'ArrowUp'];
    if (!dir) return;
    e.preventDefault();
    await commit(nudge(B.L, id, dir));
    root?.querySelector<HTMLElement>(`[data-tile="${id}"]`)?.focus();
  }
  function winKey(e: KeyboardEvent) {
    if (!(e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === 'z')) return;
    const t = e.target as HTMLElement;
    if (t.closest('input,textarea,[contenteditable]') || document.querySelector('.dt-back')) return;
    if (undo()) e.preventDefault();
  }
  // có app giữ ổ → các hàng chỉ số nằm cùng cột với ô tháo ổ thu còn 1 dòng, nhường chỗ cho danh sách app (?gon=0 để so)
  const SENS = ['cpu', 'gpu', 'ram', 'ssd', 'net'];
  const SLIM = 44;
  const canSlim = new URLSearchParams(location.search).get('gon') !== '0';
  const holding = $derived(canSlim && E.phase === 'live' && !!S.drive && blocking().length > 0);
  // Thẻ chỉ số luôn giữ cỡ to (người dùng chốt 26/12); danh sách app giữ ổ tự cuộn trong ô tháo.
  const slim = (_row: Row, _c: 0 | 1) => false;
  const rowFlex = (row: Row) => (row.h > 0 && !compact ? `${row.h} 1 0px` : '0 0 auto');

  /* ---------- 09/12: canh "đường nối" 2 cột ----------
     Mỗi cột: phần trên = các hàng tự cao (h = 0) đứng trước hàng co giãn đầu tiên. Hai phần trên cao khác nhau → mép dưới
     (vd ô Mạng vs thẻ ổ) lệch nhau. Đo mép dưới của hàng cuối phần trên ở mỗi cột, kéo dài hàng của cột ngắn hơn cho khớp. */
  const FIXED = true;
  /* ---------- chế độ thiết kế ---------- */
  let sz = $state<Record<string, [number, number, number, number]>>({});
  let copied = $state(false);
  $effect(() => {
    if (!B.design || !root) return;
    void JSON.stringify(B.L);
    const upd = () => (sz = measure(root));
    const ro = new ResizeObserver(upd);
    root.querySelectorAll('[data-tile]').forEach(el => ro.observe(el));
    upd();
    return () => ro.disconnect();
  });
  async function copyLayout() {
    const txt = JSON.stringify({ synk: 'bento-1.0.24', khung: [1100, 744], L: $state.snapshot(B.L), px: measure(root) }, null, 1);
    try { await navigator.clipboard.writeText(txt); } catch { const t = document.createElement('textarea'); t.value = txt; document.body.appendChild(t); t.select(); document.execCommand('copy'); t.remove(); }
    copied = true; setTimeout(() => (copied = false), 1600);
  }
  let seam = $state<Record<string, number>>({});
  let aligning = false;
  async function align() {
    if (FIXED) { seam = {}; return; }   // khung cố định — các hàng theo đúng trọng số, không canh đường nối
    if (aligning || !root) return;
    aligning = true;
    seam = {}; await tick();
    if (!compact) {
      // cột trái là chuẩn: mỗi khe ngang bên trái kéo khe gần nhất (≤ 80 px) bên phải khớp vào
      // đo theo Ô trong hàng (ô có min-height có thể tràn ra ngoài hàng co giãn)
      const bot = (c: number, r: number) => {
        const row = root!.querySelector<HTMLElement>(`[data-row="${c}-${r}"]`); if (!row) return null;
        const top = row.getBoundingClientRect().top;
        const bottom = Math.max(...[...row.querySelectorAll<HTMLElement>(':scope > .tile')].map(t => t.getBoundingClientRect().bottom));
        return { top, bottom, height: bottom - top };
      };
      // 1) ghép cặp: khe dưới thẻ ổ ↔ khe dưới ô Mạng (bố cục gốc: ổ bên trái ↔ 5 ô chỉ số bên phải);
      //    không có thì mỗi khe trái ↔ khe phải gần nhất (≤ 80 px)
      const rowOf = (c: 0 | 1, id: TileId) => B.L.rows[c].findIndex(r => r.t.includes(id));
      const pairs: [number, number][] = [];
      const h0 = rowOf(0, 'hero'), n1 = rowOf(1, 'net');
      if (h0 >= 0 && h0 < B.L.rows[0].length - 1 && n1 >= 0 && n1 < B.L.rows[1].length - 1) pairs.push([h0, n1]);
      else {
        const used = new Set<number>();
        for (let r0 = 0; r0 < B.L.rows[0].length - 1; r0++) {
          const t = bot(0, r0)?.bottom; if (t == null) continue;
          let best: { r: number; d: number } | null = null;
          for (let r = 0; r < B.L.rows[1].length - 1; r++) {
            if (used.has(r)) continue;
            const rc = bot(1, r); if (!rc) continue;
            const d = t - rc.bottom;
            if (Math.abs(d) < 80 && (!best || Math.abs(d) < Math.abs(best.d))) best = { r, d };
          }
          if (best) { used.add(best.r); pairs.push([r0, best.r]); }
        }
      }
      // 2) chia đều phần chênh cho các hàng phải phía trên khe (co thì dừng ở cao tối thiểu nội dung); lặp vì có hàng chạm đáy
      const out: Record<string, number> = {};
      const freeze = (r1: number) => { for (let k = 0; k <= r1; k++) if (!(`1-${k}` in out)) out[`1-${k}`] = bot(1, k)!.height; };
      for (let it = 0; it < 5 && pairs.length; it++) {
        let moved = false;
        for (const [r0, r1] of pairs) {
          const L0 = bot(0, r0), R0 = bot(1, r1); if (!L0 || !R0) continue;
          const d = L0.bottom - R0.bottom; if (Math.abs(d) <= 0.5) continue;
          freeze(r1);
          for (let k = 0; k <= r1; k++) out[`1-${k}`] = Math.max(40, out[`1-${k}`] + d / (r1 + 1));
          moved = true;
        }
        if (!moved) break;
        seam = { ...out }; await tick();
      }
      // 3) không được làm tràn cột phải
      const col = root.querySelector<HTMLElement>('[data-col="1"]'), last = B.L.rows[1].length - 1;
      if (col && Object.keys(out).length && (bot(1, last)?.bottom ?? 0) > col.getBoundingClientRect().bottom + 1) { seam = {}; await tick(); }
      // (không tự chỉnh khe bên trái: thay đổi bị lưu vào bố cục và cộng dồn mỗi lần mở — chỉ co / giãn ô bên phải)
    }
    aligning = false;
  }
  let qT = 0, again = false;
  /** gom nhiều thay đổi cỡ thành 1 lần canh; đổi cỡ lúc đang canh → canh lại sau */
  function queue() {
    if (aligning) { again = true; return; }
    clearTimeout(qT);
    qT = setTimeout(async () => { await align(); if (again) { again = false; queue(); } }, 140) as unknown as number;
  }
  $effect(() => { void JSON.stringify(B.L); void compact; void rw; queue(); });
  // ô chỉ số bên phải dựng xong sau (font, số liệu đầu) → canh lại vài nhịp sau khi mở
  $effect(() => {
    const t = [600, 1600, 3500].map(ms => setTimeout(queue, ms));
    document.fonts?.ready.then(() => queue());
    return () => t.forEach(clearTimeout);
  });
  $effect(() => {
    // chỉ theo dõi ô cột TRÁI: cột phải do chính bước canh đổi cỡ (theo dõi sẽ thành vòng lặp)
    void JSON.stringify(B.L);
    if (!root) return;
    const ro = new ResizeObserver(() => queue());
    root.querySelectorAll('[data-col="0"] [data-tile]').forEach(el => ro.observe(el));
    return () => { ro.disconnect(); clearTimeout(qT); };
  });
</script>

<svelte:window onkeydown={winKey} />
<script module lang="ts">
  // chế độ thiết kế: đo px từng ô (so với khung .win) để chép kèm bố cục
  export function measure(root: HTMLElement | undefined) {
    const w = document.querySelector('.win')?.getBoundingClientRect();
    const o: Record<string, [number, number, number, number]> = {};
    root?.querySelectorAll<HTMLElement>('[data-tile]').forEach(el => {
      const r = el.getBoundingClientRect();
      o[el.dataset.tile!] = [Math.round(r.left - (w?.left ?? 0)), Math.round(r.top - (w?.top ?? 0)), Math.round(r.width), Math.round(r.height)];
    });
    return o;
  }
</script>

{#snippet rowEl(row: Row, c: 0 | 1, r: number)}
  <div class="brow" class:slim={slim(row, c)} data-row="{c}-{r}" style="flex:{slim(row, c) ? `0 0 ${SLIM}px` : seam[`${c}-${r}`] ? `0 0 ${seam[`${c}-${r}`]}px` : rowFlex(row)}{compact ? '' : `;min-height:${slim(row, c) ? SLIM : Math.max(...row.t.map(t => MIN_H[t]))}px`}">
    {#each row.t as id, k (id)}
      {#if k === 1}<div class="gut p" class:act={actGut === `p${c}-${r}`} role="separator" aria-orientation="vertical" title="Kéo để chia lại 2 ô · nhấp đúp = chia đôi"
        onpointerdown={e => startPair(e, c, r)} ondblclick={() => resetPair(c, r)}></div>{/if}
      <div class="tile" class:lifted={lifted === id} data-tile={id} tabindex="0" role="group" aria-roledescription="ô kéo được"
        style="flex:{row.w ? row.w[k] : 1} 1 0px;min-height:{slim(row, c) ? SLIM : MIN_H[id]}px" onpointerdown={e => down(e, id)} onkeydown={e => key(e, id)}>
        {@render tile(id)}
        {#if B.design}<div class="dz-ov"><b>{id}</b><span>{sz[id]?.[2] ?? ''} × {sz[id]?.[3] ?? ''}</span></div>{/if}
      </div>
    {/each}
  </div>
{/snippet}

<div class="bento" class:design={B.design} class:compact class:dragging={lifted} bind:this={root} bind:clientWidth={rw}>
  {#if compact}
    <div class="bcol" data-col="0">
      {#each flat(B.L) as row (row.t.join())}
        {@const at = B.L.rows[0].includes(row) ? 0 : 1}
        {@render rowEl(row, at, B.L.rows[at].indexOf(row))}
      {/each}
    </div>
  {:else}
    {#each [0, 1] as const as c}
      {#if c === 1}<div class="gut v" class:act={actGut === 'v'} role="separator" aria-orientation="vertical" title="Kéo để đổi bề rộng 2 cột · nhấp đúp = mặc định"
        onpointerdown={startCol} ondblclick={resetCol}></div>{/if}
      <div class="bcol" data-col={c} style="flex:{B.L.cols[c]} 1 0px">
        {#each B.L.rows[c] as row, r (row.t.join())}
          {#if r > 0}<div class="gut h" class:act={actGut === `h${c}-${r - 1}`} role="separator" aria-orientation="horizontal" title="Kéo để đổi chiều cao · nhấp đúp = chia đều 2 hàng"
            onpointerdown={e => startRow(e, c, r - 1)} ondblclick={() => resetRow(c, r - 1)}></div>{/if}
          {@render rowEl(row, c, r)}
        {/each}
      </div>
    {/each}
  {/if}
  {#if B.design}
    <div class="dz-bar">
      <b>Thiết kế</b><span class="dz-t">kéo ô để đổi chỗ · kéo khe để đổi cỡ · nhấp đúp khe = chia đều</span>
      <button onclick={() => undo()} disabled={!B.canUndo}>Hoàn tác</button>
      <button onclick={() => usePreset('def')}>Mặc định</button>
      <button class="pri" onclick={copyLayout}>{copied ? 'Đã chép ✓' : 'Chép bố cục'}</button>
      <button onclick={() => (B.design = false)} aria-label="Thoát chế độ thiết kế">✕</button>
    </div>
  {/if}
  {#if ind}<div class="bind" style="left:{ind.x}px;top:{ind.y}px;width:{ind.w}px;height:{ind.h}px"></div>{/if}
</div>
