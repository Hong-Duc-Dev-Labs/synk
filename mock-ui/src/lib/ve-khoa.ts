// Kiểu "Khoá kéo": hai vạt vải mở hình giọt, chữ in trên vải tách ra và khép lại theo vạt, tay khoá đung đưa.
import { spring, step, clamp, lerp, smooth } from './lo-xo';
import type { Frame, Painter } from './ve-nut';

export function khoa(): Painter {
  const swing = spring(0); swing.k = 150; swing.c = 5.5;   // cản thấp để đung đưa vài nhịp
  let lastV = 0;
  let cloth: HTMLCanvasElement | null = null, clothKey = '';
  const ink = document.createElement('canvas');

  const geo = (W: number, H: number) => ({ x0: H * 0.34, x1: W - H * 0.62 });

  /* vải dựng sẵn: màu, sợi chéo, nếp nhăn */
  function makeCloth(W: number, H: number, dpr: number) {
    const c = document.createElement('canvas'); c.width = Math.round(W * dpr); c.height = Math.round(H * dpr);
    const g = c.getContext('2d')!; g.scale(dpr, dpr);
    const base = g.createLinearGradient(0, 0, 0, H);
    base.addColorStop(0, '#6f8350'); base.addColorStop(0.5, '#5d7042'); base.addColorStop(1, '#4a5a34');
    g.fillStyle = base; g.fillRect(0, 0, W, H);
    let seed = 11;
    const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
    for (let i = 0; i < (W * H) / 7; i++) {
      g.fillStyle = rnd() > 0.5 ? 'rgba(255,255,230,.05)' : 'rgba(10,20,0,.09)';
      g.fillRect(rnd() * W, rnd() * H, 1.4, 0.7);
    }
    for (let i = 0; i < W / 14; i++) {                     // nếp nhăn: một vệt tối kèm một vệt sáng
      const x = rnd() * W, top = rnd() > 0.5, len = H * (0.18 + rnd() * 0.24), lean = (rnd() - 0.5) * 12;
      for (const [dx, col] of [[0, 'rgba(20,32,6,.26)'], [2.2, 'rgba(220,235,180,.10)']] as const) {
        g.strokeStyle = col; g.lineWidth = 2.2; g.lineCap = 'round';
        g.beginPath(); g.moveTo(x + dx, top ? -1 : H + 1); g.quadraticCurveTo(x + dx + lean, top ? len * 0.6 : H - len * 0.6, x + dx + lean * 0.4, top ? len : H - len); g.stroke();
      }
    }
    return c;
  }

  /* chữ in trên vải, vẽ lên lớp riêng để cắt dải */
  function print(f: Frame, t: string, alpha: number) {
    const { W, H, dpr } = f;
    const i = ink.getContext('2d')!;
    if (!t || alpha <= 0.01) return;
    const s = t.toUpperCase();
    let fs = H * 0.42;
    i.font = `800 ${fs}px ${f.font}`;
    const room = W - H * 1.7, w = i.measureText(s).width;
    if (w > room) { fs *= room / w; i.font = `800 ${fs}px ${f.font}`; }
    i.save(); i.setTransform(dpr, 0, 0, dpr, 0, 0); i.globalAlpha = alpha;
    i.textAlign = 'center'; i.textBaseline = 'middle';
    i.fillStyle = 'rgba(25,36,10,.55)'; i.fillText(s, W / 2, H / 2 + 1.8);
    i.fillStyle = '#e9e4c4'; i.fillText(s, W / 2, H / 2 + 0.6);
    i.restore();
  }

  function teeth(g: CanvasRenderingContext2D, x: number, y: number, a: number, len: number) {
    g.save(); g.translate(x, y); g.rotate(a);
    g.fillStyle = 'rgba(30,30,24,.45)'; g.beginPath(); g.roundRect(-0.9, -len / 2 + 1, 2.1, len, 1); g.fill();
    const m = g.createLinearGradient(0, -len / 2, 0, len / 2);
    m.addColorStop(0, '#f6f6f1'); m.addColorStop(1, '#a2a39d');
    g.fillStyle = m; g.beginPath(); g.roundRect(-1.05, -len / 2, 2.1, len, 1); g.fill();
    g.restore();
  }

  function slider(g: CanvasRenderingContext2D, f: Frame, x: number) {
    const H = f.H, c = H / 2, k = H / 52;
    const metal = (y0: number, y1: number) => {
      const m = g.createLinearGradient(0, y0, 0, y1);
      m.addColorStop(0, '#fbfbf8'); m.addColorStop(0.45, '#b9bab5'); m.addColorStop(1, '#6b6c68');
      return m;
    };
    g.save(); g.translate(x, c); g.scale(k, k);
    g.shadowColor = 'rgba(0,0,0,.45)'; g.shadowBlur = 4 * f.dpr; g.shadowOffsetY = 2.5 * f.dpr;
    g.beginPath(); g.moveTo(-13, -5); g.lineTo(5, -10); g.quadraticCurveTo(10, -10, 10, -5); g.lineTo(10, 5); g.quadraticCurveTo(10, 10, 5, 10); g.lineTo(-13, 5); g.closePath();
    g.fillStyle = metal(-10, 10); g.fill();
    g.shadowColor = 'transparent';
    g.strokeStyle = 'rgba(50,50,45,.75)'; g.lineWidth = 0.8; g.stroke();
    g.strokeStyle = 'rgba(255,255,255,.75)'; g.beginPath(); g.moveTo(-10, -3); g.lineTo(5, -7.5); g.stroke();
    // tay khoá: treo ở chốt, quay theo con lắc
    g.translate(2, 0); g.rotate(swing.x);
    g.shadowColor = 'rgba(0,0,0,.4)'; g.shadowBlur = 3 * f.dpr; g.shadowOffsetY = 2 * f.dpr;
    g.beginPath(); g.roundRect(-3, -3.6, 9, 7.2, 3);
    g.roundRect(4, -5.2, 21, 10.4, 5);
    g.roundRect(15, -2, 7, 4, 2);
    g.fillStyle = metal(-5, 5); g.fill('evenodd');
    g.restore();
  }

  function paint(g: CanvasRenderingContext2D, f: Frame) {
    const { W, H, dpr } = f, c = H / 2;
    const { x0, x1 } = geo(W, H);
    const zx = x0 + f.x * (x1 - x0);
    const closing = f.mode === 'in' ? 1 : f.mode === 'insert' || f.mode === 'out' ? smooth(f.ins) : 0;
    const G = (H / 2 - 3.5) * (1 - closing), L = W * 0.4;
    const gap = (x: number) => (x <= zx ? 0 : G * Math.pow(Math.min(1, (x - zx) / L), 0.6));

    const key = `${W}|${H}|${dpr}`;
    if (key !== clothKey) { cloth = makeCloth(W, H, dpr); clothKey = key; }
    g.drawImage(cloth!, 0, 0, W, H);

    const mouth = () => {
      g.beginPath(); g.moveTo(zx, c);
      for (let x = zx; x < W + 3; x += 3) g.lineTo(x, c - gap(x));
      g.lineTo(W + 3, c - gap(W + 3));
      for (let x = W + 3; x > zx; x -= 3) g.lineTo(x, c + gap(x));
      g.closePath();
    };

    // chữ trên vải: cắt dải dọc, mỗi nửa dời theo vạt của nó
    const bw = Math.round(W * dpr), bh = Math.round(H * dpr);
    if (ink.width !== bw || ink.height !== bh) { ink.width = bw; ink.height = bh; }
    ink.getContext('2d')!.clearRect(0, 0, bw, bh);
    if (f.mode === 'in') { print(f, f.textWas || 'Đang tháo…', 1 - smooth(f.textAge / 180)); print(f, f.text, f.textWas ? smooth((f.textAge - 120) / 260) : 1); }
    else print(f, 'Đang tháo…', 1);
    const half = bh / 2;
    for (let x = 0; x < W; x += 2) {
      const d = gap(x + 1), sx = Math.round(x * dpr), sw = Math.min(bw - sx, Math.ceil(2 * dpr));
      if (sw <= 0) break;
      g.drawImage(ink, sx, 0, sw, half, x, -d, sw / dpr, H / 2);
      g.drawImage(ink, sx, half, sw, half, x, H / 2 + d, sw / dpr, H / 2);
    }

    // đường chỉ may
    g.strokeStyle = 'rgba(233,228,196,.4)'; g.lineWidth = 0.8; g.setLineDash([3, 2.4]);
    for (const side of [-1, 1]) {
      g.beginPath();
      for (let x = 0; x <= W; x += 3) { const y = c + side * Math.max(7, gap(x) + 5); x ? g.lineTo(x, y) : g.moveTo(x, y); }
      g.stroke();
    }
    g.setLineDash([]);

    // lót trong và chữ hướng dẫn
    if (G > 0.5) {
      g.save(); mouth(); g.clip();
      const lining = g.createLinearGradient(0, 0, 0, H);
      lining.addColorStop(0, '#b83a0c'); lining.addColorStop(0.3, '#e5521d'); lining.addColorStop(1, '#ee6229');
      g.fillStyle = lining; g.fillRect(0, 0, W + 4, H);
      g.shadowColor = 'rgba(45,10,0,.75)'; g.shadowBlur = 6 * dpr; g.shadowOffsetY = 3 * dpr;
      g.strokeStyle = '#4a5a34'; g.lineWidth = 3; mouth(); g.stroke();
      g.shadowColor = 'transparent';
      if (f.mode !== 'in') {
        const t = f.mode === 'seat' || f.mode === 'insert' ? f.textWas || f.text : f.text;
        g.font = `600 ${H >= 46 ? 13 : 11}px ${f.font}`; g.textAlign = 'center'; g.textBaseline = 'middle';
        const mid = W / 2 + H * 0.16;
        g.fillStyle = 'rgba(80,20,0,.5)'; g.fillText(t, mid, c + 1.6);
        g.fillStyle = '#fff'; g.fillText(t, mid, c + 0.6);
        if (f.dot) { g.beginPath(); g.arc(mid - g.measureText(t).width / 2 - 8, c, 3, 0, 7); g.fillStyle = '#ffe08a'; g.fill(); }
      }
      g.restore();
    }

    // răng: hai bên miệng khoá, rồi đoạn đã cài ở giữa
    for (const side of [-1, 1]) {
      let px = zx, py = c, rest = 0;
      for (let x = zx + 1; x < W + 4; x += 1) {
        const y = c + side * gap(x), seg = Math.hypot(x - px, y - py);
        rest += seg;
        if (rest >= 3.4 && G > 0.5) { rest = 0; teeth(g, x, y, Math.atan2(y - py, x - px), 5.4); }
        px = x; py = y;
      }
    }
    const end = G > 0.5 ? zx : W + 4;
    g.fillStyle = 'rgba(30,38,14,.6)'; g.fillRect(0, c - 3.6, end, 7.2);
    for (let x = 1, i = 0; x < end; x += 2.5, i++) teeth(g, x, c + (i % 2 ? 0.9 : -0.9), 0, 4.6);

    // con lắc: tăng giảm tốc thì tay khoá văng ngược, tới đích thì buông xuống
    const speed = f.v * (x1 - x0);
    if (!f.quick) swing.v -= clamp((speed - lastV) / 90, -5, 5);
    lastV = speed;
    swing.to = f.mode === 'in' ? 0.55 : 0;
    const live = step(swing, f.dt);
    slider(g, f, lerp(zx, x1, f.mode === 'in' ? 1 : 0));

    // mép nút: tối phía dưới, sáng phía trên
    g.fillStyle = 'rgba(0,0,0,.22)'; g.fillRect(0, H - 2.5, W, 2.5);
    g.fillStyle = 'rgba(255,255,255,.14)'; g.fillRect(0, 0, W, 1.2);
    return live;
  }

  return { span: (W, H) => { const q = geo(W, H); return q.x1 - q.x0; }, paint };
}
