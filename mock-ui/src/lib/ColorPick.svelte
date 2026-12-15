<script lang="ts">
  // 0.9 B1 — chế độ Màu của lớp phủ Chụp: kính lúp 11×11 điểm ảnh, mã màu theo định dạng đang chọn (Tab đổi), bấm = chép + lưu lịch sử.
  // Thước: Shift + kéo = đo khung W × H và đường chéo; D = dò cạnh (rê chuột → khoảng cách tới mép 4 phía, như Screen Ruler).
  // Toạ độ: pos = điểm ảnh thật (ảnh toàn màn), vẽ ra px CSS = pos / K. Mũi tên dịch 1 px (Shift = 10).
  import { onMount } from 'svelte';
  import { COL, FMT_NAME, fmt, hex, ink, nextFmt, pushHist, copyText, type RGB } from './colors.svelte';

  let { base, w, h, onclose }: { base: HTMLCanvasElement; w: number; h: number; onclose: () => void } = $props();

  const N = 11, CELL = 14, LS = N * CELL;   // kính lúp 154 px
  let data: Uint8ClampedArray | null = null;
  let ready = $state(false);   // data là mảng thường (không theo dõi) → cờ này báo đã đọc xong
  let loupe = $state<HTMLCanvasElement>();   // tạo lại sau mỗi lần đo → $effect vẽ lại
  let vw = $state(innerWidth), vh = $state(innerHeight);
  const K = $derived(w / vw);                                   // điểm ảnh / px CSS
  let pos = $state<[number, number]>([0, 0]);
  let edge = $state(false);
  let meas = $state<{ a: [number, number]; b: [number, number]; live: boolean } | null>(null);
  let toast = $state(''), toastT = 0;

  onMount(() => { pos = [Math.round(w / 2), Math.round(h / 2)]; data = base.getContext('2d', { willReadFrequently: true })!.getImageData(0, 0, w, h).data; ready = true; drawLoupe(); });

  const at = (x: number, y: number): RGB => {
    if (!data) return [0, 0, 0];
    const i = (Math.max(0, Math.min(h - 1, y)) * w + Math.max(0, Math.min(w - 1, x))) * 4;
    return [data[i], data[i + 1], data[i + 2]];
  };
  const col = $derived<RGB>(ready ? at(pos[0], pos[1]) : [0, 0, 0]);

  /** dò cạnh: đi từ điểm chuột ra 4 phía tới khi màu lệch > ngưỡng */
  const TOL = 28;
  const diff = (a: RGB, b: RGB) => Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]), Math.abs(a[2] - b[2]));
  function ray(dx: number, dy: number) {
    const c0 = at(pos[0], pos[1]);
    let x = pos[0], y = pos[1], n = 0;
    while (n < 6000) { const nx = x + dx, ny = y + dy; if (nx < 0 || ny < 0 || nx >= w || ny >= h || diff(at(nx, ny), c0) > TOL) break; x = nx; y = ny; n++; }
    return n;
  }
  const rays = $derived.by(() => { if (!edge || !ready || meas) return null; return { l: ray(-1, 0), r: ray(1, 0), t: ray(0, -1), b: ray(0, 1) }; });

  function drawLoupe() {
    if (!loupe) return;
    const c = loupe.getContext('2d')!, half = (N - 1) / 2;
    c.imageSmoothingEnabled = false;
    c.fillStyle = '#000'; c.fillRect(0, 0, LS, LS);
    c.drawImage(base, pos[0] - half, pos[1] - half, N, N, 0, 0, LS, LS);
    c.strokeStyle = 'rgba(0,0,0,.18)'; c.lineWidth = 1;
    for (let i = 1; i < N; i++) { c.beginPath(); c.moveTo(i * CELL + .5, 0); c.lineTo(i * CELL + .5, LS); c.moveTo(0, i * CELL + .5); c.lineTo(LS, i * CELL + .5); c.stroke(); }
    const o = half * CELL;
    c.strokeStyle = '#000'; c.lineWidth = 3; c.strokeRect(o + .5, o + .5, CELL - 1, CELL - 1);
    c.strokeStyle = '#fff'; c.lineWidth = 1.5; c.strokeRect(o + .5, o + .5, CELL - 1, CELL - 1);
  }
  $effect(() => { pos; loupe; ready; drawLoupe(); });

  const toImg = (e: PointerEvent): [number, number] => [Math.max(0, Math.min(w - 1, Math.floor(e.clientX * K))), Math.max(0, Math.min(h - 1, Math.floor(e.clientY * K)))];
  function move(e: PointerEvent) { pos = toImg(e); if (meas?.live) meas = { ...meas, b: pos }; }
  function down(e: PointerEvent) {
    pos = toImg(e);
    if (e.shiftKey) { meas = { a: pos, b: pos, live: true }; (e.target as Element).setPointerCapture(e.pointerId); return; }
    pick();
  }
  function up() { if (meas?.live) meas = meas.a[0] === meas.b[0] && meas.a[1] === meas.b[1] ? null : { ...meas, live: false }; }
  function say(t: string) { toast = t; clearTimeout(toastT); toastT = setTimeout(() => (toast = ''), 1400) as unknown as number; }
  async function pick() {
    const t = fmt(col);
    pushHist(hex(col));
    await copyText(t);
    say('Đã chép ' + t);
  }
  async function copyMeas() {
    let t = '';
    if (meas) { const W = Math.abs(meas.b[0] - meas.a[0]), H = Math.abs(meas.b[1] - meas.a[1]); t = `${W} × ${H}`; }
    else if (rays) t = `${rays.l + rays.r + 1} × ${rays.t + rays.b + 1}`;
    if (!t) return;
    await copyText(t); say('Đã chép ' + t + ' px');
  }
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === 'Escape') { e.preventDefault(); if (meas) meas = null; else if (edge) edge = false; else onclose(); return; }
    if (e.key === 'Tab') { e.preventDefault(); nextFmt(); return; }
    if (e.key === 'd' || e.key === 'D') { edge = !edge; meas = null; return; }
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); pick(); return; }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'c') { e.preventDefault(); if (meas || edge) copyMeas(); else pick(); return; }
    if (e.key.startsWith('Arrow')) {
      e.preventDefault(); const d = e.shiftKey ? 10 : 1;
      const [x, y] = pos;
      pos = [Math.max(0, Math.min(w - 1, x + (e.key === 'ArrowLeft' ? -d : e.key === 'ArrowRight' ? d : 0))), Math.max(0, Math.min(h - 1, y + (e.key === 'ArrowUp' ? -d : e.key === 'ArrowDown' ? d : 0)))];
    }
  }

  /* vị trí kính lúp: lệch xuống-phải con trỏ, lật khi sát mép */
  const cx = $derived(pos[0] / K + .5 / K), cy = $derived(pos[1] / K + .5 / K);
  const BOXW = LS + 16, BOXH = LS + 78;
  const lx = $derived(cx + 24 + BOXW > vw ? cx - 24 - BOXW : cx + 24);
  const ly = $derived(cy + 24 + BOXH > vh ? cy - 24 - BOXH : cy + 24);
  const mBox = $derived.by(() => {
    if (!meas) return null;
    const x1 = Math.min(meas.a[0], meas.b[0]), y1 = Math.min(meas.a[1], meas.b[1]), W = Math.abs(meas.b[0] - meas.a[0]), H = Math.abs(meas.b[1] - meas.a[1]);
    return { x: x1 / K, y: y1 / K, w: W / K, h: H / K, W, H, L: Math.round(Math.hypot(W, H)) };
  });
</script>

<svelte:window onkeydown={key} bind:innerWidth={vw} bind:innerHeight={vh} />

<div class="cpk" onpointermove={move} onpointerdown={down} onpointerup={up} role="application" aria-label="Hút màu và đo pixel">
  <svg class="cpk-svg" viewBox="0 0 {vw} {vh}" width={vw} height={vh}>
    {#if mBox}
      <rect x={mBox.x} y={mBox.y} width={mBox.w} height={mBox.h} class="m-box" />
      <line x1={meas!.a[0] / K} y1={meas!.a[1] / K} x2={meas!.b[0] / K} y2={meas!.b[1] / K} class="m-diag" />
    {/if}
    {#if rays}
      <line x1={(pos[0] - rays.l) / K} y1={cy} x2={(pos[0] + rays.r + 1) / K} y2={cy} class="m-ray" />
      <line x1={cx} y1={(pos[1] - rays.t) / K} x2={cx} y2={(pos[1] + rays.b + 1) / K} class="m-ray" />
      {#each [[(pos[0] - rays.l) / K, cy, 'v'], [(pos[0] + rays.r + 1) / K, cy, 'v'], [cx, (pos[1] - rays.t) / K, 'h'], [cx, (pos[1] + rays.b + 1) / K, 'h']] as [x, y, o]}
        {#if o === 'v'}<line x1={+x} y1={+y - 6} x2={+x} y2={+y + 6} class="m-cap" />{:else}<line x1={+x - 6} y1={+y} x2={+x + 6} y2={+y} class="m-cap" />{/if}
      {/each}
    {/if}
  </svg>

  {#if mBox}
    <div class="m-tag" style="left:{mBox.x + mBox.w / 2}px;top:{mBox.y + mBox.h + 8}px"><b>{mBox.W} × {mBox.H}</b><span>chéo {mBox.L} px · Ctrl+C chép</span></div>
  {/if}
  {#if rays}
    <div class="m-tag up" style="left:{cx}px;top:{(pos[1] - rays.t) / K - 8}px"><b>{rays.l + rays.r + 1} × {rays.t + rays.b + 1}</b><span>← {rays.l} · {rays.r} → · ↑ {rays.t} · {rays.b} ↓</span></div>
  {/if}

  {#if !meas?.live}
    <div class="cpk-loupe" style="left:{lx}px;top:{ly}px">
      <canvas bind:this={loupe} width={LS} height={LS}></canvas>
      <div class="cpk-val" style="background:{hex(col)};color:{ink(col)}"><b>{fmt(col)}</b><span>{FMT_NAME[COL.fmt]} · Tab đổi</span></div>
      <div class="cpk-xy">x {pos[0]} · y {pos[1]}{#if K !== 1} <i>(điểm ảnh thật)</i>{/if}</div>
    </div>
  {/if}

  {#if COL.hist.length}
    <div class="cpk-hist" onpointerdown={e => e.stopPropagation()} role="none">
      {#each COL.hist.slice(0, 10) as c (c)}<button style="background:{c}" title="{c} — bấm để chép lại" onclick={async () => { await copyText(c); say('Đã chép ' + c); }} aria-label={c}></button>{/each}
    </div>
  {/if}

  <div class="cpk-hint" onpointerdown={e => e.stopPropagation()} role="none">
    <b>Bấm</b> chép màu · <b>Tab</b> đổi dạng ({FMT_NAME[COL.fmt]}) · <b>Shift + kéo</b> đo · <b>D</b> dò cạnh{#if edge}&nbsp;<em>đang bật</em>{/if} · <b>← ↑ → ↓</b> 1 px · <b>Esc</b> {meas || edge ? 'bỏ đo' : 'đóng'}
  </div>
  {#if toast}<div class="cpk-toast">{toast}</div>{/if}
</div>
