<script lang="ts">
  // Nút trượt kiểu trò chơi: "Ăn chấm" nuốt luôn dòng chữ, "Rắn" dài ra sau mỗi quả, "Chạy tới cờ" đội gạch ra xu.
  // Hình vẽ riêng (chỉ gợi không khí game cũ), không dùng nhân vật hay ảnh của hãng nào.
  // p = 0…1 là quãng đã kéo; thả sớm thì quay về 0, đang tháo / đã ngắt thì ở 1.
  import { onMount } from 'svelte';
  let { kind, onfull, onlocked, onshake, label, off = false, blocked = false, done = false, busy = false, shake = false }:
    { kind: 'chomp' | 'snake' | 'jump'; onfull: () => void; onlocked?: () => void; onshake: () => void; label: string;
      off?: boolean; blocked?: boolean; done?: boolean; busy?: boolean; shake?: boolean } = $props();
  let box: HTMLDivElement, cv: HTMLCanvasElement;
  let UI = 'system-ui', p = 0, sx = 0, W = 260, H = 52, now = $state(0);
  let drag = $state(false);

  /** rắn xuất phát xa mép hơn để thấy được thân */
  const x0 = () => H * (kind === 'snake' ? 1.45 : 0.6);
  const span = () => W - x0() - H * 0.7;
  const hx = () => x0() + p * span();
  function down(e: PointerEvent) {
    if (done || busy) { onlocked?.(); return; }
    drag = true; sx = e.clientX - p * span(); box.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) { if (drag) p = Math.max(0, Math.min(1, (e.clientX - sx) / span())); }
  function up(e: PointerEvent) {
    if (!drag) return; drag = false;
    if (e.type !== 'pointercancel' && p > 0.8) { onfull(); if (off) onshake(); }
    else if (p < 0.03) p = 0.12;   // bấm nhẹ = nhích một cái cho biết là kéo được
  }

  const HERO = [
    '..kkkkkk..', '.kggggggk.', '.kgwkgwkk.', '.kgkkgkkk.', '.kggggggk.', '.kgrrrrgk.', '.kkkkkkkk.',
  ];
  const INK: Record<string, string> = { k: '#14181f', g: '#c9d2dc', w: '#ffffff', r: '#32c879' };

  function draw(g: CanvasRenderingContext2D, t: number) {
    const end = done || busy, c = H / 2, x = hx(), fs = H >= 46 ? 13 : 11;
    const words = (fill: string, font: string, cx: number, cy: number, shadow?: string) => {
      g.font = `700 ${fs}px ${font}`; g.textAlign = 'center'; g.textBaseline = 'middle';
      const s = (blocked && !end ? '● ' : '') + label;
      if (shadow) { g.fillStyle = shadow; g.fillText(s, cx + 1, cy + 1.5); }
      g.fillStyle = fill; g.fillText(s, cx, cy);
    };
    /** chữ chỉ còn lại phía trước nhân vật = đã bị ăn phía sau */
    const eaten = (from: number, paint: () => void) => {
      if (end) return paint();
      g.save(); g.beginPath(); g.rect(from, 0, W - from, H); g.clip(); paint(); g.restore();
    };
    const dot = (cx: number, cy: number, r: number, fill: string) => { g.fillStyle = fill; g.beginPath(); g.arc(cx, cy, r, 0, 7); g.fill(); };

    if (kind === 'chomp') {
      const r = H * 0.3;
      g.fillStyle = '#070a1f'; g.fillRect(0, 0, W, H);
      g.strokeStyle = '#2f45e8'; g.lineWidth = 2;
      for (const k of [2.5, 6.5]) { g.beginPath(); g.roundRect(k, k, W - k * 2, H - k * 2, H); g.stroke(); }
      for (let i = H * 1.1; i < W - H; i += 15) if (end ? false : i > x + r) dot(i, H * 0.78, 2, '#ffd9a8');
      eaten(x + r * 0.4, () => words('#fff', UI, W / 2, H * 0.44));
      if (!end) dot(W - H * 0.55, c, H * 0.14 + Math.sin(t / 160) * 1.5, '#ffd9a8');
      // con bọ đuổi theo, quá nửa đường thì hoảng và tụt lại
      const scared = p > 0.55 || end, bx = x - H * (scared ? 1.3 : 0.86), k = H * 0.15;
      if (bx > -k && p > 0.04) {
        g.strokeStyle = scared ? '#6f86ff' : '#ff6a8b'; g.lineWidth = 2;
        for (const d of [-1, 0, 1]) for (const v of [-1, 1]) {
          g.beginPath(); g.moveTo(bx + d * k * 0.7, c); g.lineTo(bx + d * k * 1.2 + Math.sin(t / 70 + d * 2 + v) * 2, c + v * k * 1.5); g.stroke();
        }
        g.fillStyle = scared ? '#6f86ff' : '#ff6a8b'; g.beginPath(); g.ellipse(bx, c, k * 1.25, k, 0, 0, 7); g.fill();
        for (const v of [-0.4, 0.4]) { dot(bx + k * 0.65, c + v * k, k * 0.3, '#fff'); dot(bx + k * 0.75, c + v * k, k * 0.14, '#101433'); }
      }
      // nhân vật: con chip xanh S.ynk há miệng
      const m = end ? 0 : Math.abs(Math.sin(t / (drag ? 55 : 190))) * r * 0.55 + 1;
      g.fillStyle = '#ffd83d';
      for (const d of [-0.5, 0, 0.5]) { g.fillRect(x + d * r - 1.5, c - r - 3, 3, 4); g.fillRect(x + d * r - 1.5, c + r - 1, 3, 4); }
      g.fillStyle = '#32c879'; g.beginPath(); g.roundRect(x - r, c - r, r * 2, r * 2, r * 0.45); g.fill();
      g.fillStyle = '#070a1f'; g.beginPath(); g.moveTo(x - r * 0.15, c + 1); g.lineTo(x + r + 1, c + 1 - m); g.lineTo(x + r + 1, c + 1 + m); g.fill();
      dot(x + r * 0.12, c - r * 0.45, r * 0.2, '#fff'); dot(x + r * 0.2, c - r * 0.45, r * 0.1, '#101433');
    } else if (kind === 'snake') {
      const u = Math.max(5, Math.round(H / 8));
      g.fillStyle = '#a4c400'; g.fillRect(0, 0, W, H);
      g.fillStyle = 'rgba(20,50,10,.07)';
      for (let i = 0; i < W; i += u) for (let j = 0; j < H; j += u) g.fillRect(i, j, u - 1, u - 1);
      g.strokeStyle = '#1d3310'; g.lineWidth = 2; g.beginPath(); g.roundRect(3, 3, W - 6, H - 6, H); g.stroke();
      const apples = [0.2, 0.4, 0.6, 0.8].map(k => x0() + k * span());
      /** đầu rắn cúi xuống đớp quả táo đang đi qua */
      const dip = (at: number) => end ? 0 : Math.max(0, ...apples.map(a => 1 - Math.abs(at - a) / (H * 0.45))) * H * 0.22;
      const got = end ? 4 : apples.filter(a => x >= a).length;
      eaten(x + u, () => words('#16290b', '"JetBrains Mono", monospace', W / 2 + (end ? 0 : H * 0.42), c - 0.5));
      for (const a of apples) if (a > x + u && !end) {
        const ay = H * 0.78, q = u * 0.48;
        dot(a - q * 0.7, ay, q, '#c8321e'); dot(a + q * 0.7, ay, q, '#c8321e'); dot(a, ay + q * 0.5, q, '#c8321e');
        g.fillStyle = '#1d5c14'; g.fillRect(a, ay - q * 2.1, q * 1.3, q * 0.8);
      }
      const len = 7 + got * 2, step = u - 1;
      for (let i = len - 1; i >= 0; i--) {
        const bx = x - i * step, by = c + dip(bx) + Math.sin(bx / 9 - (drag ? 0 : t / 260)) * u * 0.75 * Math.min(1, i / 2);
        if (bx < -u) continue;
        g.fillStyle = '#16290b'; g.fillRect(Math.round(bx - u / 2), Math.round(by - u / 2), u - 1, u - 1);
      }
      const y = c + dip(x);
      g.fillStyle = '#16290b'; g.beginPath(); g.roundRect(x - u * 0.8, y - u * 0.9, u * 1.8, u * 1.8, u * 0.6); g.fill();
      g.fillStyle = '#a4c400'; g.fillRect(x + u * 0.2, y - u * 0.55, u * 0.35, u * 0.35); g.fillRect(x + u * 0.2, y + u * 0.2, u * 0.35, u * 0.35);
      if (!end && Math.floor(t / 320) % 2) { g.fillStyle = '#16290b'; g.fillRect(x + u, y - 1, u * 0.7, 2); }
    } else {
      const ground = H - Math.round(H * 0.17), u = Math.max(2, Math.floor(H * 0.045 * 2) / 2);
      const sky = g.createLinearGradient(0, 0, 0, H); sky.addColorStop(0, '#4a86f0'); sky.addColorStop(1, '#8fc3ff');
      g.fillStyle = sky; g.fillRect(0, 0, W, H);
      g.fillStyle = 'rgba(255,255,255,.85)';
      for (const [k, y] of [[0.3, 0.2], [0.72, 0.14]]) { const cx = (k * W - p * 26 + W) % W; for (const [dx, r] of [[-7, 4], [0, 6], [8, 4]]) dot(cx + dx, H * y, r * (H / 52), 'rgba(255,255,255,.8)'); }
      g.fillStyle = '#c8602c'; g.fillRect(0, ground, W, H - ground);
      g.fillStyle = '#5a2410'; g.fillRect(0, ground, W, 1.5);
      for (let i = -((p * 60) % 12); i < W; i += 12) g.fillRect(i, ground, 1, H - ground);
      words('#fff', UI, W / 2, H * 0.43, 'rgba(10,30,80,.65)');
      // cột cờ: tới đích thì cờ tụt xuống
      const fx = W - H * 0.42, fy = H * 0.14 + (end ? 1 : Math.max(0, (p - 0.8) / 0.2)) * (ground - H * 0.45);
      g.fillStyle = '#eef3f7'; g.fillRect(fx, H * 0.12, 2, ground - H * 0.12); dot(fx + 1, H * 0.12, 2.5, '#ffd83d');
      g.fillStyle = '#32c879'; g.beginPath(); g.moveTo(fx, fy); g.lineTo(fx - H * 0.28, fy + H * 0.09); g.lineTo(fx, fy + H * 0.18); g.fill();
      // gạch dấu hỏi: đi ngang qua thì nhân vật nhảy, gạch nảy, xu bay lên
      let jump = 0;
      for (const k of [0.16, 0.7]) {
        const bx = x0() + k * span(), near = end ? 0 : Math.max(0, 1 - Math.abs(x - bx) / (H * 0.5));
        jump = Math.max(jump, Math.sin(near * Math.PI / 2));
        const hit = end || x > bx, s = H * 0.24, by = H * 0.1 - near * 4;
        g.fillStyle = hit ? '#9a7350' : '#ffb62e'; g.fillRect(bx - s / 2, by, s, s);
        g.strokeStyle = '#5a2410'; g.lineWidth = 1.2; g.strokeRect(bx - s / 2, by, s, s);
        if (!hit) { g.fillStyle = '#5a2410'; g.font = `900 ${s * 0.85}px monospace`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText('?', bx, by + s / 2 + 0.5); }
        if (!end && x > bx && x < bx + H) { const q = (x - bx) / H; dot(bx + s, by + s * (1 - q), H * 0.07 * (1 - q * 0.5), '#ffd83d'); }
      }
      // nhân vật: chiếc ổ cứng có mặt và chân
      const w = HERO[0].length * u, h = HERO.length * u, hop = jump * H * 0.3 + (end ? Math.abs(Math.sin(t / 220)) * 3 : 0);
      const ox = x - w / 2, oy = ground - h - u * 2 - hop;
      HERO.forEach((row, j) => [...row].forEach((ch, i) => { if (ch !== '.') { g.fillStyle = INK[ch]; g.fillRect(ox + i * u, oy + j * u, u + 0.4, u + 0.4); } }));
      const leg = drag && jump < 0.1 ? Math.floor(t / 90) % 2 : 0;
      g.fillStyle = '#14181f';
      g.fillRect(ox + u * (leg ? 1 : 2), oy + h, u * 2, u * 2); g.fillRect(ox + u * (leg ? 7 : 6), oy + h, u * 2, u * 2);
    }
  }

  onMount(() => {
    const g = cv.getContext('2d')!;
    UI = getComputedStyle(box).fontFamily || UI;
    let raf = 0, last = performance.now();
    const frame = (t: number) => {
      raf = requestAnimationFrame(frame);
      const dt = Math.min(64, t - last); last = t; now = t;
      const d = devicePixelRatio || 1;
      W = box.clientWidth || W; H = box.clientHeight || H;
      if (cv.width !== Math.round(W * d) || cv.height !== Math.round(H * d)) { cv.width = Math.round(W * d); cv.height = Math.round(H * d); }
      if (!drag) p += ((done || busy ? 1 : 0) - p) * Math.min(1, dt / 90);
      g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, W, H);
      draw(g, t);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  });
</script>

<div class="gm" class:off class:shake class:done class:busy class:drag bind:this={box} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}
  role="slider" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={done || busy ? 100 : 0} data-t={now > 0} tabindex="-1">
  <canvas bind:this={cv}></canvas>
</div>

<style>
  .gm{font-family:var(--ui);position:relative;width:100%;height:52px;border-radius:999px;overflow:hidden;cursor:grab;user-select:none;touch-action:none;flex:none;box-shadow:inset 0 0 0 1px rgba(255,255,255,.08),0 2px 6px rgba(0,0,0,.35)}
  :global(.flyout) .gm{height:40px}
  canvas{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}
  .gm.drag{cursor:grabbing} .gm.busy{cursor:progress} .gm.done{cursor:default} .gm.off{opacity:.5;cursor:not-allowed}
  .gm.shake{animation:gmshake .42s}
  @keyframes gmshake{20%{transform:translateX(-7px)}40%{transform:translateX(6px)}60%{transform:translateX(-4px)}80%{transform:translateX(2px)}}
</style>
