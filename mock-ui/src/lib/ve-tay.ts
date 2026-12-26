// Kiểu "Cục tẩy": khối tẩy nghiêng theo tay, chữ mất tới đâu tẩy đã qua, vụn sinh ra khi chà,
// tới đích thì vụn rơi và chữ kết quả hiện dần từ trái.
import { spring, step, clamp, lerp, smooth } from './lo-xo';
import type { Frame, Painter } from './ve-nut';

type Crumb = { x: number; y: number; vx: number; vy: number; a: number; va: number; len: number; col: string; life: number };
const COLS = ['#c9808c', '#b96b78', '#9a9690', '#d8959f'];

export function tay(): Painter {
  const tilt = spring(-0.07); tilt.k = 320; tilt.c = 13;
  let crumbs: Crumb[] = [];
  let front = 0;            // chữ bên trái vạch này đã bị tẩy
  let prev = -1, rubbed = 0, seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  const ink = document.createElement('canvas');

  const geo = (W: number, H: number) => {
    const ew = H * 0.86, eh = H * 0.5;
    return { ew, eh, x0: H * 0.18 + ew / 2, x1: W - H * 0.24 - ew / 2 };
  };

  /* chữ vẽ riêng một lớp rồi khoét phần đã tẩy */
  function words(g: CanvasRenderingContext2D, f: Frame, t: string, alpha: number, erase: number, reveal: number) {
    if (!t || alpha <= 0.01) return;
    const { W, H, dpr } = f;
    const bw = Math.round(W * dpr), bh = Math.round(H * dpr);
    if (ink.width !== bw || ink.height !== bh) { ink.width = bw; ink.height = bh; }
    const i = ink.getContext('2d')!;
    i.setTransform(dpr, 0, 0, dpr, 0, 0);
    i.globalCompositeOperation = 'source-over';
    i.clearRect(0, 0, W, H);
    i.font = `600 ${H >= 46 ? 13 : 11}px ${f.font}`;
    i.textAlign = 'center'; i.textBaseline = 'middle';
    i.fillStyle = '#4a4a44';
    const tw = i.measureText(t).width, mid = W / 2;
    i.fillText(t, mid, H / 2 + 0.5);
    if (f.dot) { i.fillStyle = '#e5484d'; i.beginPath(); i.arc(mid - tw / 2 - 8, H / 2, 3, 0, 7); i.fill(); }
    i.globalCompositeOperation = 'destination-out';
    if (erase > 0) {                       // mép tẩy mềm, còn lại vệt chì rất mờ
      const soft = i.createLinearGradient(erase - 14, 0, erase + 3, 0);
      soft.addColorStop(0, 'rgba(0,0,0,.93)'); soft.addColorStop(1, 'rgba(0,0,0,0)');
      i.fillStyle = soft; i.fillRect(0, 0, erase + 3, H);
    }
    if (reveal < 1) {                      // hiện dần từ trái
      const at = lerp(mid - tw / 2 - 12, mid + tw / 2 + 12, reveal);
      const soft = i.createLinearGradient(at - 10, 0, at + 4, 0);
      soft.addColorStop(0, 'rgba(0,0,0,0)'); soft.addColorStop(1, 'rgba(0,0,0,1)');
      i.fillStyle = soft; i.fillRect(at - 10, 0, W, H);
    }
    g.save(); g.globalAlpha = alpha; g.drawImage(ink, 0, 0, W, H); g.restore();
  }

  function spawn(x: number, y: number, dir: number, eh: number) {
    crumbs.push({
      x: x - dir * (4 + rnd() * 9), y: y + (rnd() - 0.35) * eh * 1.1,
      vx: -dir * (8 + rnd() * 34), vy: (rnd() - 0.4) * 30,
      a: rnd() * Math.PI, va: (rnd() - 0.5) * 9, len: 1.6 + rnd() * 2.6,
      col: COLS[(rnd() * COLS.length) | 0], life: 1,
    });
    if (crumbs.length > 90) crumbs.shift();
  }

  function moveCrumbs(f: Frame): boolean {
    const falling = f.mode === 'insert' || f.mode === 'in';
    const fading = falling || f.mode === 'rest' || f.mode === 'out';
    let live = false;
    for (const k of crumbs) {
      if (falling) { k.vy += 210 * f.dt; live = true; }
      const drag = Math.exp(-f.dt * (falling ? 1 : 7));
      k.vx *= drag; k.vy *= drag;
      k.x += k.vx * f.dt; k.y += k.vy * f.dt; k.a += k.va * f.dt * drag;
      if (!falling) k.y = clamp(k.y, 6, f.H - 6);
      if (fading) { k.life -= f.dt * (falling ? 1.4 : 2.2); live = true; }
      if (Math.abs(k.vx) + Math.abs(k.vy) > 1.5) live = true;
    }
    crumbs = crumbs.filter(k => k.life > 0 && k.y < f.H + 6);
    return live && crumbs.length > 0;
  }

  function block(g: CanvasRenderingContext2D, f: Frame, x: number, y: number, ew: number, eh: number) {
    const H = f.H, d = H * 0.11, rad = H * 0.09, lifted = f.mode === 'drag' ? 0 : 1;
    g.save();
    g.translate(x, y); g.rotate(tilt.x);
    const l = -ew / 2, t = -eh / 2 - d / 2;
    // bóng đổ
    g.save();
    g.shadowColor = 'rgba(70,45,45,.34)'; g.shadowBlur = (lifted ? 4 : 8) * f.dpr;
    g.shadowOffsetX = 2 * f.dpr; g.shadowOffsetY = (lifted ? 2.5 : 4.5) * f.dpr;
    g.fillStyle = '#a84d5e'; g.beginPath(); g.roundRect(l + 1, t + d, ew, eh, rad); g.fill();
    g.restore();
    // thân (mặt bên) rồi mặt trên
    g.fillStyle = '#b4566a';
    for (let k = d; k > 0; k -= 0.6) { g.beginPath(); g.roundRect(l + k * 0.45, t + k, ew, eh, rad); g.fill(); }
    const top = g.createLinearGradient(0, t, 0, t + eh);
    top.addColorStop(0, '#f39aa8'); top.addColorStop(0.55, '#e88391'); top.addColorStop(1, '#de7385');
    g.fillStyle = top; g.beginPath(); g.roundRect(l, t, ew, eh, rad); g.fill();
    g.strokeStyle = 'rgba(255,214,220,.85)'; g.lineWidth = 1;
    g.beginPath(); g.moveTo(l + rad, t + 1); g.lineTo(l + ew - rad, t + 1); g.stroke();
    // chữ dập chìm
    g.font = `700 ${eh * 0.46}px ${f.font}`; g.textAlign = 'center'; g.textBaseline = 'middle';
    g.fillStyle = 'rgba(255,200,208,.8)'; g.fillText('S.ynk', 0, t + eh / 2 + 1.4);
    g.fillStyle = '#a5475a'; g.fillText('S.ynk', 0, t + eh / 2 + 0.6);
    g.restore();
  }

  function paint(g: CanvasRenderingContext2D, f: Frame) {
    const { W, H } = f, c = H / 2;
    const { ew, eh, x0, x1 } = geo(W, H);
    const x = x0 + f.x * (x1 - x0);

    // nền giấy
    const bg = g.createLinearGradient(0, 0, 0, H);
    bg.addColorStop(0, '#e9e7df'); bg.addColorStop(0.28, '#f7f6ef'); bg.addColorStop(1, '#f3f2ea');
    g.fillStyle = bg; g.fillRect(0, 0, W, H);
    g.fillStyle = 'rgba(120,112,96,.18)'; g.fillRect(0, H - 3, W, 3);

    // vạch đã tẩy
    if (f.mode === 'drag') front = Math.max(front, x);
    else if (f.mode === 'insert') front = Math.max(front, lerp(x, W + 20, smooth(f.ins)));
    else if (f.mode === 'seat') front = Math.max(front, x);
    else if (f.mode !== 'in') front = f.x < 0.01 ? 0 : Math.min(front, x);   // thả sớm: chữ trở lại theo tẩy

    const done = f.mode === 'in';
    const old = 1 - smooth(f.textAge / 160);
    if (done) {
      words(g, f, f.textWas, old, 0, 1);
      words(g, f, f.text, 1, 0, f.quick ? 1 : smooth((f.textAge - 120) / 420));
    } else if (f.mode === 'insert' || f.mode === 'seat') {
      words(g, f, f.textAge < 250 ? f.textWas || f.text : '', 1, front, 1);
    } else {
      words(g, f, f.text, 1, front, 1);
    }

    // vụn: sinh theo quãng chà
    const moved = prev < 0 ? 0 : x - prev;
    prev = x;
    if (f.mode === 'drag' && !f.quick) {
      rubbed += Math.abs(moved);
      while (rubbed > 6) { rubbed -= 6; spawn(x, c + eh * 0.2, Math.sign(moved) || 1, eh); }
    }
    let live = moveCrumbs(f);
    for (const k of crumbs) {
      g.save(); g.globalAlpha = clamp(k.life); g.translate(k.x, k.y); g.rotate(k.a);
      g.fillStyle = k.col; g.beginPath(); g.roundRect(-k.len / 2, -0.8, k.len, 1.6, 0.8); g.fill(); g.restore();
    }

    // nghiêng theo vận tốc, có rung lắc khi dừng
    const speed = f.v * (x1 - x0);
    tilt.to = -0.07 + (f.quick ? 0 : clamp(speed / 1600, -0.2, 0.2));
    if (step(tilt, f.dt)) live = true;
    block(g, f, x, c, ew, eh);
    return live;
  }

  return { span: (W, H) => { const q = geo(W, H); return q.x1 - q.x0; }, paint };
}
