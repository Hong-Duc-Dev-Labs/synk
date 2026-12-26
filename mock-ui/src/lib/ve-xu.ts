// Kiểu "Đồng xu": xu dập nổi lăn theo tay, tới khe thì xoay nghiêng rồi lọt vào.
import { lerp, smooth, clamp } from './lo-xo';
import type { Frame, Painter } from './ve-nut';

export function xu(): Painter {
  let face: HTMLCanvasElement | null = null, faceKey = '';
  const geo = (W: number, H: number) => ({ r: H * 0.38, x0: H * 0.12 + H * 0.38, slot: W - H * 0.56 });

  /* ---- mặt xu dựng sẵn ---- */
  function makeFace(r: number, dpr: number) {
    const s = Math.ceil(r * 2 * dpr) + 4;
    const c = document.createElement('canvas'); c.width = c.height = s;
    const g = c.getContext('2d')!;
    g.translate(s / 2, s / 2); g.scale(dpr, dpr);
    const disc = (rad: number, fill: string | CanvasGradient) => { g.beginPath(); g.arc(0, 0, rad, 0, Math.PI * 2); g.fillStyle = fill; g.fill(); };
    const body = g.createLinearGradient(-r, -r, r, r);
    body.addColorStop(0, '#fbe6a2'); body.addColorStop(0.5, '#d4a843'); body.addColorStop(1, '#94691f');
    disc(r, body);
    // viền khía
    for (let i = 0; i < 64; i++) {
      const a = (i / 64) * Math.PI * 2;
      g.strokeStyle = i % 2 ? 'rgba(90,62,12,.55)' : 'rgba(255,238,176,.55)'; g.lineWidth = r * 0.045;
      g.beginPath(); g.moveTo(Math.cos(a) * r * 0.9, Math.sin(a) * r * 0.9); g.lineTo(Math.cos(a) * r, Math.sin(a) * r); g.stroke();
    }
    const inner = g.createLinearGradient(r, r, -r, -r);
    inner.addColorStop(0, '#e9c25c'); inner.addColorStop(1, '#b3872c');
    disc(r * 0.86, '#8c6419'); disc(r * 0.83, inner);
    g.strokeStyle = 'rgba(255,240,184,.75)'; g.lineWidth = r * 0.035;
    g.beginPath(); g.arc(0, 0, r * 0.64, 0, Math.PI * 2); g.stroke();
    // vòng hạt quanh mép
    for (let i = 0; i < 30; i++) {
      const a = (i / 30) * Math.PI * 2, x = Math.cos(a) * r * 0.735, y = Math.sin(a) * r * 0.735;
      g.fillStyle = '#7d5815'; g.beginPath(); g.arc(x + r * 0.012, y + r * 0.012, r * 0.032, 0, 7); g.fill();
      g.fillStyle = '#ffe9a6'; g.beginPath(); g.arc(x - r * 0.008, y - r * 0.008, r * 0.022, 0, 7); g.fill();
    }
    // chữ S chấm của logo S.ynk, dập nổi
    const DOTS = [[1, 0], [2, 0], [3, 0], [0, 1], [1, 2], [2, 2], [3, 3], [0, 4], [1, 4], [2, 4]];
    const gap = r * 0.23;
    for (const [cx, cy] of DOTS) {
      const x = (cx - 1.5) * gap, y = (cy - 2) * gap;
      for (const [dx, col] of [[r * 0.03, '#76520f'], [-r * 0.022, '#fff3c2'], [0, '#c99c3a']] as const) {
        g.fillStyle = col; g.beginPath(); g.arc(x + dx, y + dx, r * 0.092, 0, 7); g.fill();
      }
    }
    return c;
  }

  function words(g: CanvasRenderingContext2D, f: Frame, t: string, alpha: number, cx: number) {
    if (!t || alpha <= 0.01) return;
    const { W, H } = f;
    g.save();
    g.globalAlpha = alpha;
    g.font = `600 ${H >= 46 ? 13 : 11}px ${f.font}`;
    g.textAlign = 'center'; g.textBaseline = 'middle';
    const y = H / 2 + 0.5, tw = g.measureText(t).width, mid = W / 2;
    let fill: string | CanvasGradient = '#ffe9ad';
    if (f.mode === 'rest' || f.mode === 'drag' || f.mode === 'out') {
      // phần xu đã lăn qua ám vàng, chuyển mềm ở mép
      const warm = g.createLinearGradient(cx - H, 0, cx + H * 0.2, 0);
      warm.addColorStop(0, '#ffe39a'); warm.addColorStop(1, '#ffffff');
      fill = f.x > 0.02 ? warm : '#ffffff';
    }
    g.fillStyle = 'rgba(8,10,40,.55)'; g.fillText(t, mid, y + 1);
    g.fillStyle = fill; g.fillText(t, mid, y);
    if (f.dot) { g.fillStyle = '#ff5a5a'; g.beginPath(); g.arc(mid - tw / 2 - 8, H / 2, 3, 0, 7); g.fill(); }
    g.restore();
  }

  function paint(g: CanvasRenderingContext2D, f: Frame) {
    const { W, H, dpr } = f;
    const { r, x0, slot } = geo(W, H);
    const key = `${r}|${dpr}`;
    if (key !== faceKey) { face = makeFace(r, dpr); faceKey = key; }
    const c = H / 2;

    // rãnh lõm
    const bg = g.createLinearGradient(0, 0, 0, H);
    bg.addColorStop(0, '#3a4ab0'); bg.addColorStop(1, '#26337f');
    g.fillStyle = bg; g.fillRect(0, 0, W, H);
    const bed = g.createLinearGradient(0, 3, 0, H - 3);
    bed.addColorStop(0, '#1b2466'); bed.addColorStop(0.35, '#283590'); bed.addColorStop(1, '#31409d');
    g.beginPath(); g.roundRect(3.5, 3.5, W - 7, H - 7, c); g.fillStyle = bed; g.fill();
    g.strokeStyle = 'rgba(8,10,45,.55)'; g.lineWidth = 1.5; g.stroke();
    g.beginPath(); g.moveTo(c, H - 2.5); g.lineTo(W - c, H - 2.5); g.strokeStyle = 'rgba(160,176,255,.35)'; g.lineWidth = 1; g.stroke();

    const cx = x0 + f.x * (slot - x0);

    words(g, f, f.textWas, 1 - smooth(f.textAge / 180), cx);
    words(g, f, f.text, smooth((f.textAge - 140) / 260), cx);

    // khe
    const sw = H * 0.13, sh = H * 0.74, glow = f.mode === 'insert' ? Math.sin(clamp(f.ins) * Math.PI) : 0;
    g.save();
    if (glow > 0) { g.shadowColor = '#ffd86a'; g.shadowBlur = 12 * glow; }
    g.beginPath(); g.roundRect(slot - sw / 2 - 1.5, c - sh / 2 - 1.5, sw + 3, sh + 3, sw);
    const lip = g.createLinearGradient(slot - sw, 0, slot + sw, 0);
    lip.addColorStop(0, '#f3d588'); lip.addColorStop(1, '#8a6a22');
    g.fillStyle = lip; g.fill();
    g.restore();
    g.beginPath(); g.roundRect(slot - sw / 2 + 0.5, c - sh / 2 + 0.5, sw - 1, sh - 1, sw); g.fillStyle = '#070a1f'; g.fill();

    if (f.ins < 1) coin(g, f, r, cx, c, x0, slot, sw, sh);
    return false;
  }

  function coin(g: CanvasRenderingContext2D, f: Frame, r: number, cx: number, c: number, x0: number, slot: number, sw: number, sh: number) {
    const turn = smooth(f.ins / 0.55);           // xoay từ mặt sang cạnh
    const sink = smooth((f.ins - 0.55) / 0.45);  // chìm vào khe
    const wide = lerp(1, 0.11, turn);
    const x = lerp(cx, slot, turn);
    const scale = f.mode === 'drag' ? 1.04 : 1;
    const half = r * scale, thick = r * 0.2 * turn;

    if (sink < 0.01) {                          // bóng trên rãnh, không xoay theo xu
      g.save();
      g.translate(x + r * 0.1, c + r * (f.mode === 'drag' ? 0.22 : 0.15)); g.scale(wide, 1);
      const sdw = g.createRadialGradient(0, 0, r * 0.55, 0, 0, r * 1.12);
      sdw.addColorStop(0, 'rgba(4,6,30,.5)'); sdw.addColorStop(1, 'rgba(4,6,30,0)');
      g.fillStyle = sdw; g.beginPath(); g.arc(0, 0, r * 1.12, 0, 7); g.fill();
      g.restore();
    }

    g.save();
    if (sink > 0) { g.beginPath(); g.rect(slot - sw / 2, c - (sh / 2) * (1 - sink), sw, sh * (1 - sink)); g.clip(); }
    // bề dày lộ ra khi xoay nghiêng
    if (turn > 0.02) {
      const rim = g.createLinearGradient(0, c - half, 0, c + half);
      rim.addColorStop(0, '#ffe9a4'); rim.addColorStop(0.5, '#c4962f'); rim.addColorStop(1, '#7c5713');
      g.fillStyle = rim;
      g.beginPath(); g.ellipse(x + thick, c, half * wide, half, 0, 0, 7); g.fill();
      g.fillRect(x, c - half, thick, half * 2);
      g.strokeStyle = 'rgba(92,62,10,.5)'; g.lineWidth = 0.8;
      for (let y = -half + 2; y < half - 1; y += 2.4) {
        const dx = half * wide * Math.sqrt(1 - (y / half) ** 2);
        g.beginPath(); g.moveTo(x + dx - 0.5, c + y); g.lineTo(x + dx + thick, c + y); g.stroke();
      }
    }
    g.translate(x, c); g.scale(wide * scale, scale);
    g.save();
    g.rotate((cx - x0) / r);                    // lăn không trượt
    const s = face!.width / (f.dpr);
    g.drawImage(face!, -s / 2, -s / 2, s, s);
    g.restore();
    // ánh đèn đứng yên từ góc trên trái
    const hi = g.createRadialGradient(-r * 0.4, -r * 0.5, 0, -r * 0.4, -r * 0.5, r * 1.3);
    hi.addColorStop(0, 'rgba(255,255,240,.5)'); hi.addColorStop(0.45, 'rgba(255,250,220,.08)'); hi.addColorStop(1, 'rgba(60,35,0,.22)');
    g.fillStyle = hi; g.beginPath(); g.arc(0, 0, r, 0, 7); g.fill();
    g.strokeStyle = '#6f4d10'; g.lineWidth = 0.8; g.stroke();
    g.restore();
  }

  return { span: (W, H) => { const q = geo(W, H); return q.slot - q.x0; }, paint };
}
