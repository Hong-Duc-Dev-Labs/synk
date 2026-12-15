// Màn chấm sáng (dot-matrix) + biểu đồ đường cong mượt — chép từ demo/index.html (đã duyệt 05/12).
// Không phụ thuộc Svelte: chỉ nhận canvas và dữ liệu.

export const C = { ok: '#5dff7a', warn: '#f5b544', bad: '#ff6b6b', off: '#1b1d26', dim: '#14161d', temp: '#ff9d5c', acc: '#8e8cff', e: '#64d5f0' };
/** màu riêng từng mục (07/12) — đường chính; CAT2 = đường phụ nhạt hơn (nhân E, Encode, tải lên) */
export type Cat = Record<'cpu' | 'gpu' | 'ram' | 'ssd' | 'net', string>;
export const CAT: Cat = { cpu: '#5dff7a', gpu: '#d984f7', ram: '#7c8cff', ssd: '#64d5f0', net: '#ff8fb8' };
export const CAT2: Cat = { cpu: '#b9ffc6', gpu: '#f1cdfc', ram: '#c6ccff', ssd: '#b9eef9', net: '#ffd3e3' };
/** màu vẽ canvas theo chủ đề (theme.ts ghi đè): nền màn chấm, lưới, nhãn trục, khung rê chuột… */
export const T = {
  lcdBg: '#090a0e', smallBg: '#0d0e13', sep: '#262935', idle: '#3a3f50', axis: '#5a5f72', grid: 'rgba(255,255,255,.06)',
  cursor: 'rgba(255,255,255,.22)', tipBg: 'rgba(24,26,33,.96)', tipLine: 'rgba(255,255,255,.10)', tipText: '#eceef4', tipDim: '#9095a8',
  tipBars: false, fill: true, digit: '' as string,
};
export const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
export const push = (arr: number[], v: number) => { arr.push(v); arr.shift(); };
/** mỗi điểm dữ liệu = 0,5 s (Rust gửi event metrics mỗi 500 ms) */
export const TICK_SEC = 0.5;
/** lúc nhận nhịp dữ liệu gần nhất — để biểu đồ trượt mượt giữa 2 nhịp */
/** stepMs: khoảng cách 2 điểm trên biểu đồ (đổi theo Tốc độ cập nhật: 0,5 s / 1 s / 4 s) */
export const clock = { lastTickAt: performance.now(), stepMs: 500 };

export type Lit = Map<string, string>;
export type Series = { data: number[]; min?: number; max: number; color: string; unit?: string; label?: string; fill?: boolean; warnAt?: number };
export type Chart = { from: number; top?: number; bottom?: number; series: Series[]; axes?: boolean; xTicks?: boolean; yTicks?: number; smooth?: boolean; live?: number };

/* ---------- font chấm 5×7 ---------- */
const G: Record<string, string[]> = {
  '0': ['01110', '10001', '10011', '10101', '11001', '10001', '01110'],
  '1': ['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
  '2': ['01110', '10001', '00001', '00010', '00100', '01000', '11111'],
  '3': ['11110', '00001', '00001', '01110', '00001', '00001', '11110'],
  '4': ['00010', '00110', '01010', '10010', '11111', '00010', '00010'],
  '5': ['11111', '10000', '11110', '00001', '00001', '10001', '01110'],
  '6': ['00110', '01000', '10000', '11110', '10001', '10001', '01110'],
  '7': ['11111', '00001', '00010', '00100', '01000', '01000', '01000'],
  '8': ['01110', '10001', '10001', '01110', '10001', '10001', '01110'],
  '9': ['01110', '10001', '10001', '01111', '00001', '00010', '01100'],
  '-': ['00000', '00000', '00000', '11111', '00000', '00000', '00000'],
  'O': ['01110', '10001', '10001', '10001', '10001', '10001', '01110'],
  'K': ['10001', '10010', '10100', '11000', '10100', '10010', '10001'],
  ' ': ['00000', '00000', '00000', '00000', '00000', '00000', '00000'],
};
export function text(lit: Lit, str: string, c0: number, r0: number, scale: number, color: string) {
  let c = c0;
  for (const ch of str) {
    const g = G[ch] || G[' '];
    for (let y = 0; y < 7; y++) for (let x = 0; x < 5; x++) if (g[y][x] === '1')
      for (let sy = 0; sy < scale; sy++) for (let sx = 0; sx < scale; sx++) lit.set((c + x * scale + sx) + ',' + (r0 + y * scale + sy), color);
    c += 6 * scale;
  }
  return c;
}
export const textW = (str: string, scale: number) => str.length * 6 * scale - scale;
/** 09/12: chữ số co giãn theo chiều cao bất kỳ (lấp khung) — nét đều s chấm, chấm dư dồn vào các hàng/cột "thân" của chữ */
function fitDims(h: number) {
  const s = Math.max(1, Math.floor(h / 7)), rh = Array(7).fill(s), cw = Array(5).fill(s);
  [1, 5, 2, 4, 0, 6, 3].slice(0, h - 7 * s).forEach(i => rh[i]++);
  const w = Math.max(5 * s, Math.round(h * 5 / 7));
  [1, 3, 2, 0, 4].slice(0, Math.min(5, w - 5 * s)).forEach(i => cw[i]++);
  return { s, rh, cw, w: cw.reduce((a, b) => a + b, 0) };
}
export const textFitW = (str: string, h: number) => { const d = fitDims(h); return str.length * (d.w + d.s) - d.s; };
export function textFit(lit: Lit, str: string, c0: number, r0: number, h: number, color: string) {
  const d = fitDims(h); let c = c0;
  for (const ch of str) {
    const g = G[ch] || G[' '];
    let y = r0;
    for (let gy = 0; gy < 7; gy++) {
      let x = c;
      for (let gx = 0; gx < 5; gx++) {
        if (g[gy][gx] === '1') for (let a = 0; a < d.cw[gx]; a++) for (let b = 0; b < d.rh[gy]; b++) lit.set((x + a) + ',' + (y + b), color);
        x += d.cw[gx];
      }
      y += d.rh[gy];
    }
    c += d.w + d.s;
  }
  return c;
}
export const levelColor = (f: number) => (f > 0.72 ? C.warn : C.ok);
export const CHECK = ['00000000001', '00000000011', '00000000110', '10000001100', '11000011000', '01100110000', '00111100000', '00011000000'];
const hexA = (hex: string, a: number) => { const n = parseInt(hex.slice(1), 16); return `rgba(${n >> 16 & 255},${n >> 8 & 255},${n & 255},${a})`; };
const MONO = '"JetBrains Mono", "Cascadia Mono", Consolas, monospace';

/* ---------- rê chuột trên canvas ---------- */
type HCanvas = HTMLCanvasElement & { _hv?: { x: number; y: number } | null; _redraw?: () => void };
export function trackHover(cv: HCanvas) {
  if (cv._hv !== undefined) return; cv._hv = null;
  cv.addEventListener('mousemove', e => { const r = cv.getBoundingClientRect(); cv._hv = { x: e.clientX - r.left, y: e.clientY - r.top }; cv._redraw && cv._redraw(); });
  cv.addEventListener('mouseleave', () => { cv._hv = null; cv._redraw && cv._redraw(); });
}

/* ---------- màn chấm: lit = Map "c,r" → màu ---------- */
export type LcdHelper = ReturnType<typeof lcdHelper>;
export function lcdHelper(canvas: HCanvas, pitch: number) {
  const ctx = canvas.getContext('2d')!; let W = 0, H = 0, cols = 0, rows = 0;
  const off = document.createElement('canvas'); let offKey = '';
  const fit = () => { const r = canvas.getBoundingClientRect(), d = devicePixelRatio || 1; canvas.width = r.width * d; canvas.height = r.height * d; ctx.setTransform(d, 0, 0, d, 0, 0); W = r.width; H = r.height; cols = Math.max(0, Math.floor((W - 8) / pitch)); rows = Math.max(0, Math.floor((H - 8) / pitch)); };
  fit(); const ro = new ResizeObserver(fit); ro.observe(canvas);
  trackHover(canvas);
  return {
    ctx, canvas, pitch, destroy: () => ro.disconnect(),
    get cols() { return cols; }, get rows() { return rows; }, get W() { return W; }, get H() { return H; },
    colX(c: number) { return (W - cols * pitch) / 2 + pitch / 2 + c * pitch; },
    // chart: vùng từ cột chart.from vẽ đường cong thay vì chấm
    draw(lit: Lit, chart?: Chart | null) {
      ctx.clearRect(0, 0, W, H);
      const ox = (W - cols * pitch) / 2 + pitch / 2, oy = (H - rows * pitch) / 2 + pitch / 2, rad = pitch * 0.31, cut = chart ? chart.from : 1e9;
      // 07/12 (giảm CPU/GPU): lớp chấm tắt vẽ sẵn vào canvas phụ, chỉ vẽ lại khi đổi cỡ / đổi chỗ cắt / đổi màu
      const d = devicePixelRatio || 1, key = `${canvas.width}x${canvas.height}|${cols}x${rows}|${Math.min(cols, cut)}|${C.off}`;
      if (key !== offKey) {
        offKey = key; off.width = canvas.width; off.height = canvas.height;
        const o = off.getContext('2d')!; o.setTransform(d, 0, 0, d, 0, 0); o.fillStyle = C.off; o.beginPath();
        for (let r = 0; r < rows; r++) for (let c = 0; c < Math.min(cols, cut); c++) { const x = ox + c * pitch, y = oy + r * pitch; o.moveTo(x + rad, y); o.arc(x, y, rad, 0, 7); }
        o.fill();
      }
      ctx.save(); ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.drawImage(off, 0, 0); ctx.restore();
      if (chart) { const x0 = ox + cut * pitch - pitch / 2; smoothChart(ctx, { x: x0, y: chart.top || 4, w: W - x0 - 6, h: H - (chart.top || 4) - (chart.bottom || 4) }, { ...chart, scroll: true, hover: canvas._hv, tag: canvas.id }); }
      ctx.shadowBlur = 0;   // 07/12: chấm sáng phẳng, không glow
      // chấm sáng (to hơn chấm tắt một chút → che kín chấm tắt bên dưới), gom theo màu: mỗi màu 1 lần tô
      const byCol = new Map<string, number[]>();
      for (const [k, col] of lit) {
        const i = k.indexOf(','); const c = +k.slice(0, i), r = +k.slice(i + 1); if (c < 0 || r < 0 || c >= cols || r >= rows) continue;
        let a = byCol.get(col); if (!a) byCol.set(col, (a = [])); a.push(ox + c * pitch, oy + r * pitch);
      }
      const R = rad * 1.12;
      for (const [col, a] of byCol) { ctx.fillStyle = col; ctx.beginPath(); for (let j = 0; j < a.length; j += 2) { ctx.moveTo(a[j] + R, a[j + 1]); ctx.arc(a[j], a[j + 1], R, 0, 7); } ctx.fill(); }
    },
  };
}

/* ---------- biểu đồ nhịp kiểu Prism (07/12): nét mảnh, không glow, 4 vạch ngang, nhãn trục có đơn vị ---------- */
function smoothPts(data: number[]) {   // làm mượt 5 điểm (1-2-3-2-1) cho đường mềm như ảnh mẫu Prism
  const n = data.length, at = (i: number) => data[Math.max(0, Math.min(n - 1, i))];
  return data.map((_, i) => (at(i - 2) + 2 * at(i - 1) + 3 * at(i) + 2 * at(i + 1) + at(i + 2)) / 9);
}
/** nét gấp khúc thẳng (kiểu Task Manager): giữ nguyên từng đỉnh nhọn */
function linePath(ctx: CanvasRenderingContext2D, P: number[][]) {
  P.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)));
}
function monoPath(ctx: CanvasRenderingContext2D, P: number[][]) {   // Fritsch–Carlson: mượt mà không vọt quá đỉnh thật
  const n = P.length; if (n < 2) return;
  const dx: number[] = [], dy: number[] = [], m: number[] = [], t: number[] = [];
  for (let i = 0; i < n - 1; i++) { dx[i] = P[i + 1][0] - P[i][0]; dy[i] = P[i + 1][1] - P[i][1]; m[i] = dy[i] / dx[i]; }
  t[0] = m[0]; t[n - 1] = m[n - 2];
  for (let i = 1; i < n - 1; i++) t[i] = m[i - 1] * m[i] <= 0 ? 0 : 3 * (dx[i - 1] + dx[i]) / ((2 * dx[i] + dx[i - 1]) / m[i - 1] + (dx[i] + 2 * dx[i - 1]) / m[i]);
  ctx.moveTo(P[0][0], P[0][1]);
  for (let i = 0; i < n - 1; i++) { const h = dx[i] / 3; ctx.bezierCurveTo(P[i][0] + h, P[i][1] + t[i] * h, P[i + 1][0] - h, P[i + 1][1] - t[i + 1] * h, P[i + 1][0], P[i + 1][1]); }
}

/** thang tròn số: 1 · 2 · 2,5 · 5 × 10ⁿ (như niceMax của Prism) */
export function niceMax(v: number, floor = 1) {
  const x = Math.max(v * 1.05, floor), p = 10 ** Math.floor(Math.log10(x));
  for (const k of [1, 2, 2.5, 5, 10]) if (k * p >= x) return k * p;
  return 10 * p;
}
/** thang giữ ổn định: chỉ nới khi đỉnh vượt, chỉ thu khi đỉnh thấp hẳn (< 40 %) — biểu đồ không nhảy mỗi nhịp */
const maxCache = new Map<string, number>();
export function stableMax(key: string, data: number[], floor = 1) {
  const peak = Math.max(0, ...data), want = niceMax(peak, floor), cur = maxCache.get(key);
  const v = cur == null || peak * 1.05 > cur || want < cur * 0.4 ? want : cur;
  maxCache.set(key, v); return v;
}
/** nhãn trục Y có đơn vị: 200 MB · 100 % · 1 Gb · 80° */
function fmtAxis(v: number, unit = '') {
  const n = (x: number) => (Math.abs(x) >= 10 || x === 0 ? String(Math.round(x)) : x.toFixed(1).replace('.', ',').replace(',0', ''));
  if (unit === '%') return n(v) + ' %';
  if (unit === '°C') return n(v) + '°';
  if (unit === 'MB/s') return v >= 1024 ? n(v / 1024) + ' GB' : n(v) + ' MB';
  if (unit === 'Mb/s') return v >= 1000 ? n(v / 1000) + ' Gb' : n(v) + ' Mb';
  return n(v);
}

type R = { x: number; y: number; w: number; h: number };
/** 08/12 "sóng cao": thang Y bám theo dữ liệu đang hiện (đáy ↔ đỉnh + lề 18 %, tối thiểu 8 % thang đầy đủ),
 *  trượt dần tới thang mới (không nhảy mỗi nhịp). Các đường cùng đơn vị + cùng thang dùng chung 1 khoảng. */
const liveRange = new Map<string, [number, number]>();
function fitLive(series: Series[], n: number, tag: string): Series[] {
  const vis = series.map(s => ({ ...s, data: s.data.slice(-(n + 1)) }));
  const groups = new Map<string, Series[]>();
  vis.forEach(s => { const g = `${tag}|${s.unit}|${s.min || 0}|${s.max}`; groups.set(g, [...(groups.get(g) || []), s]); });
  for (const [g, list] of groups) {
    const mn0 = list[0].min || 0, mx0 = list[0].max, all = list.flatMap(s => s.data);
    let lo = Math.min(...all), hi = Math.max(...all);
    const span = Math.max(hi - lo, (mx0 - mn0) * 0.08), mid = (lo + hi) / 2;
    lo = mid - span / 2 - span * 0.18; hi = mid + span / 2 + span * 0.18;
    if (lo < mn0) { hi += mn0 - lo; lo = mn0; }
    if (hi > mx0) { lo = Math.max(mn0, lo - (hi - mx0)); hi = mx0; }
    const prev = liveRange.get(g), k = 0.18;
    const r: [number, number] = prev ? [prev[0] + (lo - prev[0]) * k, prev[1] + (hi - prev[1]) * k] : [lo, hi];
    liveRange.set(g, r);
    list.forEach(s => { s.min = r[0]; s.max = r[1]; s.warnAt = s.warnAt ? clamp((s.warnAt * (mx0 - mn0) + mn0 - r[0]) / (r[1] - r[0]), 0, 1.0001) : s.warnAt; });
  }
  return vis;
}
export function smoothChart(ctx: CanvasRenderingContext2D, R: R, o: { series: Series[]; axes?: boolean; xTicks?: boolean; yTicks?: number; smooth?: boolean; scroll?: boolean; hover?: { x: number; y: number } | null; bg?: string; live?: number; tag?: string }) {
  if (o.live) o = { ...o, series: fitLive(o.series, o.live, o.tag || '') };
  const S0 = o.series[0], axes = o.axes !== false && R.h >= 64, fs = R.h >= 120 ? 10 : 9.5;
  ctx.save(); ctx.font = `${fs}px ${MONO}`; ctx.textBaseline = 'middle';
  const ticks = [0.25, 0.5, 0.75, 1], mn0 = S0.min || 0, span0 = S0.max - mn0,
    // 0.8.5: % / °C có thang ≥ 4 → nhãn số nguyên (hết "8,4 %" lẫn "14 %" khi thang bám dữ liệu)
    lab = (k: number) => { const v = mn0 + k * span0; return fmtAxis((S0.unit === '%' || S0.unit === '°C') && span0 >= 4 ? Math.round(v) : v, S0.unit); };
  const padL = axes ? Math.ceil(Math.max(...ticks.map(k => ctx.measureText(lab(k)).width))) + 8 : 0;
  const X = R.x + padL, Y = R.y + 4, W = R.w - padL - 6, H = R.h - 8;
  if (W <= 4 || H <= 4) { ctx.restore(); return; }
  const len = Math.max(...o.series.map(s => s.data.length));
  const sh = o.scroll ? clamp((performance.now() - clock.lastTickAt) / clock.stepMs, 0, 1) : 0;
  const xAt = (i: number) => X + (len <= 1 ? W : (i - sh) / (len - 1) * W);
  // 4 vạch ngang mảnh + nhãn có đơn vị (không vạch dọc, không nhãn thời gian — giống Prism)
  ctx.strokeStyle = T.grid; ctx.lineWidth = 1;
  for (const k of ticks) {
    const y = Math.round(Y + H - k * H) + 0.5;
    ctx.beginPath(); ctx.moveTo(X, y); ctx.lineTo(X + W, y); ctx.stroke();
    if (axes) { ctx.fillStyle = T.axis; ctx.textAlign = 'right'; ctx.fillText(lab(k), X - 8, y); }
  }
  ctx.save(); ctx.beginPath(); ctx.rect(X, R.y, W, R.h); ctx.clip();
  const pts = o.series.map(s => {
    const mn = s.min || 0, d = o.smooth === false || o.live ? s.data : smoothPts(s.data), off = len - d.length;
    return d.map((v, i) => [xAt(i + off), Y + H - clamp((v - mn) / (s.max - mn), 0, 1) * H]);
  });
  const path = o.smooth === false ? linePath : monoPath;
  o.series.forEach((s, si) => {
    const P = pts[si]; if (P.length < 2) return;
    if (s.fill !== false && T.fill) {
      const g = ctx.createLinearGradient(0, Y, 0, Y + H); g.addColorStop(0, hexA(s.color, si ? 0.14 : 0.38)); g.addColorStop(1, hexA(s.color, 0));
      ctx.beginPath(); path(ctx, P); ctx.lineTo(P[P.length - 1][0], Y + H + 4); ctx.lineTo(P[0][0], Y + H + 4); ctx.closePath(); ctx.fillStyle = g; ctx.fill();
    }
    let stroke: string | CanvasGradient = s.color;
    if (s.warnAt && s.warnAt > 0 && s.warnAt < 1) { const g = ctx.createLinearGradient(0, Y, 0, Y + H), w = 1 - s.warnAt; g.addColorStop(0, C.warn); g.addColorStop(w, C.warn); g.addColorStop(Math.min(1, w + 0.001), s.color); g.addColorStop(1, s.color); stroke = g; }
    ctx.beginPath(); path(ctx, P); ctx.strokeStyle = stroke; ctx.lineWidth = o.smooth === false ? 1.25 : si ? 1.5 : 1.75; ctx.lineJoin = o.smooth === false ? 'miter' : 'round'; ctx.lineCap = 'round'; ctx.stroke();
  });
  ctx.restore();
  // chấm cuối: tròn đặc + viền màu nền 2 px (không glow)
  if (R.h >= 40 && o.smooth !== false) {
    const P = pts[0]; if (P.length) {
      const [lx, ly] = P[P.length - 1];
      ctx.beginPath(); ctx.arc(Math.min(lx, X + W), ly, 4, 0, 7); ctx.fillStyle = S0.color; ctx.fill();
      ctx.lineWidth = 2; ctx.strokeStyle = o.bg || T.lcdBg; ctx.stroke();
    }
  }
  // rê chuột: đường dọc + chấm + nhãn nổi phẳng
  const hv = o.hover;
  if (hv && hv.x >= X && hv.x <= X + W && hv.y >= R.y && hv.y <= R.y + R.h && R.h >= 40) {
    const i = clamp(Math.round((hv.x - X) / W * (len - 1) + sh), 0, len - 1), x = xAt(i);
    ctx.strokeStyle = T.cursor; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(Math.round(x) + 0.5, Y); ctx.lineTo(Math.round(x) + 0.5, Y + H); ctx.stroke();
    const rows: [string | null, string][] = [];
    o.series.forEach((s, si) => {
      const off = len - s.data.length, j = i - off; if (j < 0) return; const p = pts[si][j];
      ctx.beginPath(); ctx.arc(p[0], p[1], 3.5, 0, 7); ctx.fillStyle = s.color; ctx.fill(); ctx.lineWidth = 2; ctx.strokeStyle = o.bg || T.lcdBg; ctx.stroke();
      const v = s.data[j];
      rows.push([s.color, `${v < 10 && s.unit !== '%' && s.unit !== '°C' ? v.toFixed(1).replace('.', ',') : Math.round(v)} ${s.unit || ''}`.trim() + (s.label ? `  ${s.label}` : '')]);
    });
    const ago = Math.round((len - 1 - i) * clock.stepMs / 1000); rows.push([null, ago ? `${ago} giây trước` : 'bây giờ']);
    ctx.font = `600 ${fs + 1}px ${MONO}`;
    const big = T.tipBars, lh = big ? 18 : 15, bw = Math.max(...rows.map(r => ctx.measureText(r[1]).width)) + (big ? 30 : 24), bh = rows.length * lh + (big ? 14 : 10);
    let bx = x + 10; const by = Math.max(R.y + 2, Math.min(hv.y - bh / 2, R.y + R.h - bh - 2)); if (bx + bw > R.x + R.w - 2) bx = x - 10 - bw;
    ctx.fillStyle = T.tipBg; ctx.strokeStyle = T.tipLine; ctx.lineWidth = 1; ctx.beginPath(); ctx.roundRect(bx, by, bw, bh, big ? 12 : 8); ctx.fill(); ctx.stroke();
    rows.forEach(([col, txt], k) => {
      const ty = by + (big ? 16 : 12) + k * lh; ctx.textAlign = 'left';
      ctx.fillStyle = col || T.axis; ctx.beginPath();
      if (big && col) ctx.roundRect(bx + 10, ty - 6, 3, 12, 1.5); else ctx.arc(bx + 11, ty, col ? 3 : 2, 0, 7);   // Prism Mono: vạch màu đứng
      ctx.fill();
      ctx.fillStyle = col ? T.tipText : T.tipDim; ctx.fillText(txt, bx + (big ? 22 : 19), ty);
    });
  }
  ctx.restore();
}

/** biểu đồ trong bảng chi tiết: bars = mức dùng (vùng), line = nhiệt độ (cam, thang riêng; null = không có cảm biến) */
export function areaGraph(cv: HCanvas | null, o: { bars: number[]; max?: number; unit?: string; line?: number[] | null; lineRange?: [number, number]; color?: string; bg?: string; sharp?: boolean }) {
  if (!cv) return;
  const r = cv.getBoundingClientRect(); if (!r.width) return; trackHover(cv); cv._redraw = () => areaGraph(cv, o);
  const d = devicePixelRatio || 1, W = r.width, H = r.height;
  if (cv.width !== Math.round(W * d) || cv.height !== Math.round(H * d)) { cv.width = Math.round(W * d); cv.height = Math.round(H * d); }
  const ctx = cv.getContext('2d')!; ctx.setTransform(d, 0, 0, d, 0, 0); ctx.clearRect(0, 0, W, H);
  const col = o.color || C.ok, series: Series[] = [{ data: o.bars, max: o.max || 100, color: col, unit: o.unit || '', warnAt: o.color ? 0 : 0.72 }];
  if (o.line) { const [a, b] = o.lineRange || [30, 100]; series.push({ data: o.line, min: a, max: b, color: C.temp, unit: '°C' }); }
  const top = H >= 90 ? 28 : 2;   // khung lớn: chừa hàng trên cho nhãn + chú thích (không đè nhãn trục)
  smoothChart(ctx, { x: 4, y: top, w: W - 4, h: H - top - 2 }, { series, axes: H >= 90, hover: cv._hv, smooth: !o.sharp, bg: o.bg || (H >= 90 ? T.lcdBg : T.smallBg) });
}

/** biểu đồ vùng chồng (phân bổ RAM): các lớp cộng dồn từ dưới lên, cùng kiểu nét / vạch / nhãn / rê chuột với smoothChart */
export type Layer = { data: number[]; color: string; label: string };
export function stackChart(cv: HCanvas | null, o: { layers: Layer[]; max: number; unit: string; bg?: string }) {
  if (!cv) return;
  const r = cv.getBoundingClientRect(); if (!r.width) return; trackHover(cv); cv._redraw = () => stackChart(cv, o);
  const d = devicePixelRatio || 1, Wc = r.width, Hc = r.height;
  if (cv.width !== Math.round(Wc * d) || cv.height !== Math.round(Hc * d)) { cv.width = Math.round(Wc * d); cv.height = Math.round(Hc * d); }
  const ctx = cv.getContext('2d')!; ctx.setTransform(d, 0, 0, d, 0, 0); ctx.clearRect(0, 0, Wc, Hc);
  const fs = 10, lab = (k: number) => `${Math.round(k * o.max)} ${o.unit}`, ticks = [0.25, 0.5, 0.75, 1];
  ctx.save(); ctx.font = `${fs}px ${MONO}`; ctx.textBaseline = 'middle';
  const padL = Math.ceil(Math.max(...ticks.map(k => ctx.measureText(lab(k)).width))) + 8;
  const X = 4 + padL, Y = 6, W = Wc - X - 6, H = Hc - 12;
  if (W <= 4 || H <= 4) { ctx.restore(); return; }
  ctx.strokeStyle = T.grid; ctx.lineWidth = 1;
  for (const k of ticks) {
    const y = Math.round(Y + H - k * H) + 0.5;
    ctx.beginPath(); ctx.moveTo(X, y); ctx.lineTo(X + W, y); ctx.stroke();
    ctx.fillStyle = T.axis; ctx.textAlign = 'right'; ctx.fillText(lab(k), X - 8, y);
  }
  const len = Math.max(...o.layers.map(l => l.data.length));
  const sh = clamp((performance.now() - clock.lastTickAt) / clock.stepMs, 0, 1);
  const xAt = (i: number) => X + (len <= 1 ? W : (i - sh) / (len - 1) * W);
  const yAt = (v: number) => Y + H - clamp(v / o.max, 0, 1) * H;
  const sm = o.layers.map(l => smoothPts(l.data));
  const cum: number[][] = []; sm.forEach((a, k) => cum.push(a.map((v, i) => v + (k ? cum[k - 1][i] : 0))));
  ctx.save(); ctx.beginPath(); ctx.rect(X, 0, W, Hc); ctx.clip();
  for (let k = o.layers.length - 1; k >= 0; k--) {   // lớp trên vẽ trước, lớp dưới đè lên → ranh giới sắc nét
    const top = cum[k].map((v, i) => [xAt(i), yAt(v)]), col = o.layers[k].color;
    const g = ctx.createLinearGradient(0, Y, 0, Y + H); g.addColorStop(0, hexA(col, 0.42)); g.addColorStop(1, hexA(col, 0.1));
    ctx.beginPath(); monoPath(ctx, top); ctx.lineTo(top[top.length - 1][0], Y + H + 4); ctx.lineTo(top[0][0], Y + H + 4); ctx.closePath();
    ctx.fillStyle = o.bg || T.lcdBg; ctx.fill(); ctx.fillStyle = g; ctx.fill();
    ctx.beginPath(); monoPath(ctx, top); ctx.strokeStyle = col; ctx.lineWidth = 1.75; ctx.lineJoin = 'round'; ctx.lineCap = 'round'; ctx.stroke();
  }
  ctx.restore();
  o.layers.forEach((l, k) => {   // chấm cuối từng lớp
    const i = len - 1; ctx.beginPath(); ctx.arc(Math.min(xAt(i), X + W), yAt(cum[k][i]), 3.5, 0, 7); ctx.fillStyle = l.color; ctx.fill();
    ctx.lineWidth = 2; ctx.strokeStyle = o.bg || T.lcdBg; ctx.stroke();
  });
  const hv = cv._hv;
  if (hv && hv.x >= X && hv.x <= X + W) {
    const i = clamp(Math.round((hv.x - X) / W * (len - 1) + sh), 0, len - 1), x = xAt(i);
    ctx.strokeStyle = T.cursor; ctx.lineWidth = 1; ctx.beginPath(); ctx.moveTo(Math.round(x) + 0.5, Y); ctx.lineTo(Math.round(x) + 0.5, Y + H); ctx.stroke();
    const rows: [string | null, string][] = [];
    for (let k = o.layers.length - 1; k >= 0; k--) {
      const l = o.layers[k];
      ctx.beginPath(); ctx.arc(x, yAt(cum[k][i]), 3.5, 0, 7); ctx.fillStyle = l.color; ctx.fill(); ctx.lineWidth = 2; ctx.strokeStyle = o.bg || T.lcdBg; ctx.stroke();
      rows.push([l.color, `${l.data[i].toFixed(1).replace('.', ',')} ${o.unit}  ${l.label}`]);
    }
    const ago = Math.round((len - 1 - i) * clock.stepMs / 1000); rows.push([null, ago ? `${ago} giây trước` : 'bây giờ']);
    ctx.font = `600 ${fs + 1}px ${MONO}`;
    const big = T.tipBars, lh = big ? 18 : 15, bw = Math.max(...rows.map(r => ctx.measureText(r[1]).width)) + (big ? 30 : 24), bh = rows.length * lh + (big ? 14 : 10);
    let bx = x + 10; const by = Math.max(2, Math.min(hv.y - bh / 2, Hc - bh - 2)); if (bx + bw > Wc - 2) bx = x - 10 - bw;
    ctx.fillStyle = T.tipBg; ctx.strokeStyle = T.tipLine; ctx.lineWidth = 1; ctx.beginPath(); ctx.roundRect(bx, by, bw, bh, big ? 12 : 8); ctx.fill(); ctx.stroke();
    rows.forEach(([col, txt], k) => {
      const ty = by + (big ? 16 : 12) + k * lh; ctx.textAlign = 'left'; ctx.fillStyle = col || T.axis; ctx.beginPath();
      if (big && col) ctx.roundRect(bx + 10, ty - 6, 3, 12, 1.5); else ctx.arc(bx + 11, ty, col ? 3 : 2, 0, 7);
      ctx.fill(); ctx.fillStyle = col ? T.tipText : T.tipDim; ctx.fillText(txt, bx + (big ? 22 : 19), ty);
    });
  }
  ctx.restore();
}

/** dải chấm (thanh phân bổ RAM) */
export function drawLit(cv: HTMLCanvasElement | null, lit: Lit, pitch: number, rowsWanted?: number) {
  if (!cv) return;
  const r = cv.getBoundingClientRect(); if (!r.width) return; const d = devicePixelRatio || 1;
  cv.width = Math.round(r.width * d); cv.height = Math.round(r.height * d);
  const ctx = cv.getContext('2d')!; ctx.setTransform(d, 0, 0, d, 0, 0);
  const cols = Math.floor(r.width / pitch), rows = rowsWanted || Math.floor(r.height / pitch), ox = (r.width - cols * pitch) / 2 + pitch / 2, oy = (r.height - rows * pitch) / 2 + pitch / 2, rad = pitch * 0.33;
  for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
    const col = lit.get(x + ',' + y);
    ctx.fillStyle = col || C.off; ctx.beginPath(); ctx.arc(ox + x * pitch, oy + y * pitch, rad, 0, 7); ctx.fill();
  }
}
