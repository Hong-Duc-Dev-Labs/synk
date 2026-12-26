<script lang="ts">
  // Vỏ chung của nút trượt vẽ canvas: cử chỉ, lò xo, trạng thái tháo, đổi chữ. Mỗi kiểu chỉ lo phần vẽ.
  import { onMount, untrack } from 'svelte';
  import { spring, step, clamp, lerp, smooth } from './lo-xo';
  import type { Mode, Painter } from './ve-nut';
  import { xu } from './ve-xu';
  import { tay } from './ve-tay';
  import { khoa } from './ve-khoa';

  let { kind, onfull, onlocked, onshake, label, off = false, blocked = false, done = false, busy = false, shake = false }:
    { kind: 'coin' | 'eraser' | 'zip'; onfull: () => void; onlocked?: () => void; onshake: () => void; label: string;
      off?: boolean; blocked?: boolean; done?: boolean; busy?: boolean; shake?: boolean } = $props();

  const painter: Painter = untrack(() => (kind === 'coin' ? xu() : kind === 'eraser' ? tay() : khoa()));
  let el: HTMLDivElement, cv: HTMLCanvasElement;
  let W = $state(250), H = $state(52);
  let drag = $state(false);

  /* trạng thái chuyển động: cố ý không phản ứng, vòng khung tự đọc */
  let mode: Mode = 'rest';
  const pos = spring(0);          // 0 = đầu rãnh, 1 = đích
  let ins = 0;                    // 0 = vừa tới đích, 1 = đã khớp hẳn
  let inAt = 0, byUser = false, sawBusy = false;
  let sx = 0, grab = 0, moved = false;
  let raf = 0, last = 0;
  let idleText = untrack(() => label);
  let text = '', textWas = '', textAt = 0;
  const still = matchMedia('(prefers-reduced-motion: reduce)');

  /* ---- chữ ---- */
  function wanted(now: number) {
    if (mode === 'in' || mode === 'insert' || mode === 'seat') {
      if (busy) return label;
      if (done) return byUser && !sawBusy && (mode !== 'in' || now - inAt < 900) ? 'Đang tháo…' : label;
      return '';
    }
    return idleText;
  }

  /* ---- khung hình ---- */
  function draw(now: number, dt: number) {
    const g = cv.getContext('2d'); if (!g) return false;
    const dpr = devicePixelRatio || 1;
    const bw = Math.round(W * dpr), bh = Math.round(H * dpr);
    if (cv.width !== bw || cv.height !== bh) { cv.width = bw; cv.height = bh; }
    const next = wanted(now);
    if (next !== text) { textWas = text; text = next; textAt = now; }
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, W, H);
    return painter.paint(g, {
      W, H, dpr, now, dt, font: getComputedStyle(el).fontFamily, mode, x: pos.x, v: pos.v, ins,
      text, textWas, textAge: now - textAt,
      dot: blocked && text === idleText && (mode === 'rest' || mode === 'drag' || mode === 'out'),
      quick: still.matches,
    });
  }

  /* ---- vòng khung: chỉ chạy khi còn thứ phải động ---- */
  function tick(now: number) {
    raf = 0;
    const dt = last ? (now - last) / 1000 : 1 / 60;
    last = now;
    let live = false;
    const quick = still.matches;

    if (mode === 'drag') live = step(pos, dt);
    else if (mode === 'rest') {
      live = step(pos, dt);
      // đụng đầu rãnh thì nảy lại một chút
      if (pos.x < 0) { pos.x = 0; pos.v = Math.abs(pos.v) * 0.28; live = true; }
    } else if (mode === 'seat') {
      step(pos, dt); live = true;
      if (pos.x > 0.985) { pos.x = 1; pos.v = 0; mode = 'insert'; }
    } else if (mode === 'insert') {
      ins = quick ? 1 : Math.min(1, ins + dt / 0.36); live = true;
      if (ins >= 1) { mode = 'in'; inAt = now; }
    } else if (mode === 'out') {
      ins = quick ? 0 : Math.max(0, ins - dt / 0.3); live = true;
      if (ins <= 0) { mode = 'rest'; rest(); }
    } else if (mode === 'in') {
      // gọi tháo mà không thấy chạy (bị chặn, mở hộp hỏi) → xu bật ra
      if (!busy && !done) { if (now - inAt > 700) { mode = 'out'; byUser = false; sawBusy = false; } live = true; }
      else if (done && byUser && !sawBusy && now - inAt < 900) live = true;
    }
    if (now - textAt < 600) live = true;
    if (draw(now, Math.min(dt, 0.05))) live = true;
    if (live || wanted(now) !== text) wake(); else last = 0;
  }
  function wake() { if (!raf) raf = requestAnimationFrame(tick); }

  function rest() { pos.to = 0; pos.k = 260; pos.c = 19; }
  function seat() { pos.to = 1; pos.k = 520; pos.c = 40; mode = 'seat'; }

  /* trạng thái từ app: tháo từ nơi khác, đã ngắt sẵn lúc mở, hoặc nối lại */
  function sync() {
    if (busy) sawBusy = true;
    if (!busy && !done) {
      idleText = label;
    } else if (mode === 'rest' || mode === 'drag' || mode === 'out') {
      drag = false; byUser = false; seat();
    }
    wake();
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    if (done || busy) { onlocked?.(); return; }
    if (mode !== 'rest') return;
    mode = 'drag'; drag = true; moved = false;
    sx = e.clientX; grab = pos.x * painter.span(W, H);
    pos.to = pos.x; pos.k = 1400; pos.c = 72;   // bám tay gần như tức thì nhưng vẫn mềm
    el.setPointerCapture(e.pointerId);
    wake();
  }
  function move(e: PointerEvent) {
    if (mode !== 'drag') return;
    const dx = e.clientX - sx;
    if (Math.abs(dx) > 3) moved = true;
    let p = clamp((grab + dx) / painter.span(W, H));
    if (p > 0.88) p = lerp(p, 1, smooth((p - 0.88) / 0.08)); // gần tới đích thì bị hút vào
    pos.to = p;
    wake();
  }
  function up(e: PointerEvent) {
    if (mode !== 'drag') return;
    drag = false; mode = 'rest';
    const full = e.type !== 'pointercancel' && pos.to > 0.8;
    if (full && !off) { byUser = true; sawBusy = false; seat(); onfull(); }
    else {
      rest();
      if (full) { onfull(); onshake(); }
      else if (!moved && e.type !== 'pointercancel') pos.v = 1.4;   // bấm nhẹ = xu nhích rồi lăn về
    }
    wake();
  }

  $effect(() => { label; done; busy; blocked; W; H; untrack(sync); });

  onMount(() => {
    if (done || busy) { mode = 'in'; ins = 1; pos.x = pos.to = 1; text = label; textAt = 0; }
    else text = label;
    document.fonts.ready.then(wake);
    wake();
    return () => { cancelAnimationFrame(raf); raf = 0; };
  });
</script>

<div class="cs" class:pale={kind === 'eraser'} class:off class:shake class:done class:busy class:drag bind:this={el} bind:clientWidth={W} bind:clientHeight={H}
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}
  role="slider" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={done || busy ? 100 : 0} tabindex="-1">
  <canvas bind:this={cv} aria-hidden="true"></canvas>
</div>

<style>
  .cs{position:relative;width:100%;height:52px;border-radius:999px;overflow:hidden;cursor:grab;user-select:none;touch-action:none;flex:none;font-family:var(--ui);box-shadow:0 3px 8px rgba(0,0,0,.4)}
  :global(.flyout) .cs{height:40px}
  canvas{display:block;position:absolute;inset:0;width:100%;height:100%;pointer-events:none}
  .cs.pale{box-shadow:0 2px 6px rgba(0,0,0,.3)}
  .cs.drag{cursor:grabbing} .cs.busy{cursor:progress} .cs.done{cursor:default} .cs.off{opacity:.5;cursor:not-allowed}
</style>
