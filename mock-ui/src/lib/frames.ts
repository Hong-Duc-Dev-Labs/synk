// Nội dung màn chấm sáng (cửa sổ chính + khay) — chép logic frameView/frameMain/frameTray từ demo.
import { C, CAT, CAT2, T, CHECK, clamp, levelColor, stableMax, text, textW, textFit, textFitW, type Chart, type LcdHelper, type Lit, type Series } from './lcd';
import { D, H, S, wavePts, type View } from './state.svelte';
import { E } from './eject.svelte';

/* nhiệt: ngưỡng vàng / đỏ theo từng loại */
export const TH: Record<string, [number, number]> = { cpu: [80, 90], gpu: [78, 85], ram: [55, 65], ssd: [55, 70], net: [60, 75] };
export const tcls = (kind: string, t: number | null) => { if (t == null) return 'na'; const [w, b] = TH[kind]; return t >= b ? 'bad' : t >= w ? 'warn' : 'ok'; };
export const tColor = (c: string) => ({ ok: 'var(--ok)', warn: 'var(--warn)', bad: 'var(--bad)', na: 'var(--t3)' } as Record<string, string>)[c];
export const tTitle = (kind: string, t: number | null) => t == null ? 'Máy này chưa đọc được nhiệt độ mục này' : `Nhiệt độ · vàng từ ${TH[kind][0]}°C, đỏ từ ${TH[kind][1]}°C`;
/** thanh chỉ số: màu của mục, quá 85 % thì đỏ */
export const meterColor = (f: number, base: string = C.ok) => (f > 0.85 ? C.bad : base);

const numScale = (cols: number, rows: number) => (cols >= 72 && rows >= 17 ? 2 : 1);
const trayScale = (cols: number, rows: number) => (rows >= 17 && cols >= 52 ? 2 : 1);
function numLayout(cols: number, rows: number, digits = 3, scFix = 0) {
  const sc = scFix || numScale(cols, rows), numCols = textW('0'.repeat(digits), sc) + (sc === 2 ? 4 : 2);
  return { sc, numCols, r0: Math.floor((rows - 7 * sc) / 2) + (sc === 2 ? 1 : 0), gx0: numCols + (sc === 2 ? 5 : 3) };
}
/** 09/12: màn chính — số to lấp khung: chừa 4 hàng trên (nhãn), 2 hàng dưới, 2 cột trái; không chiếm quá ~42 % bề ngang */
function bigLayout(cols: number, rows: number, digits: number) {
  let h = rows - 6;
  while (h > 7 && textFitW('0'.repeat(digits), h) > cols * 0.42) h--;
  const w = textFitW('0'.repeat(digits), h);
  return { h, r0: 4, numCols: w + 4, gx0: w + 7 };
}
/** 08/12 (0.8.5): khay — số lấp chiều cao màn chấm (chừa 1 hàng trên/dưới), tối đa ~40 % bề ngang; màn quá thấp → null (dùng chữ cỡ 1) */
function trayBig(cols: number, rows: number, digits: number) {
  let h = rows - 2;
  if (h < 9) return null;
  while (h > 7 && textFitW('0'.repeat(digits), h) > cols * 0.4) h--;
  const w = textFitW('0'.repeat(digits), h);
  return { h, r0: Math.floor((rows - h) / 2), numCols: w + 2, gx0: w + 4 };
}
const VIEW_DIGITS: Record<string, number> = { cpu: 2, gpu: 2, ram: 2, net: 3 };
const VIEW_VAL: Record<string, () => number> = { cpu: () => S.cpu, gpu: () => S.gpu, ram: () => S.ram, net: () => S.netD };
const pctColor = (x: number, base: string) => (x > 85 ? C.bad : T.digit || base);

export type Mark = [number, string];

/** mục cpu/gpu/ram/net; tray = màn nhỏ của khay (không có hàng nhãn dưới) */
export function frameView(lit: Lit, cols: number, rows: number, v: View, tray: boolean, marks: Mark[]): Chart | null {
  const digits = Math.max(VIEW_DIGITS[v], String(Math.round(VIEW_VAL[v]())).length);
  const nl = numLayout(cols, rows, digits, tray ? trayScale(cols, rows) : 0), bl = tray ? trayBig(cols, rows, digits) : bigLayout(cols, rows, digits);
  const numCols = bl ? bl.numCols : nl.numCols, gx0 = bl ? bl.gx0 : nl.gx0;
  const big = (x: number, col: string) => bl ? textFit(lit, String(Math.round(x)).padStart(digits, ' '), 2, bl.r0, bl.h, col) : text(lit, String(Math.round(x)), 2, nl.r0, nl.sc, col);
  for (let r = 2; r < rows - 1; r += 2) lit.set((numCols + 2) + ',' + r, T.sep);
  const box = { from: gx0, top: tray ? 3 : 22, bottom: tray ? 3 : 6, live: wavePts(), ...(tray ? { axes: false } : {}) };
  if (v === 'cpu') {
    big(S.cpu, pctColor(S.cpu, CAT.cpu));
    const series: Series[] = [{ data: H.cpuP, max: 100, color: CAT.cpu, unit: '%', label: S.hybrid ? 'nhân P' : 'CPU', warnAt: 0.65 }];
    if (S.hybrid) series.push({ data: H.cpuE, max: 100, color: CAT2.cpu, unit: '%', label: 'nhân E', fill: false });
    if (S.cpuT != null) series.push({ data: H.cpuT, min: 30, max: 100, color: C.temp, unit: '°C', label: 'nhiệt', fill: false });
    return { ...box, series };
  }
  if (v === 'gpu') {
    big(S.gpu, pctColor(S.gpu, CAT.gpu));
    const series: Series[] = [{ data: H.gpu, max: 100, color: CAT.gpu, unit: '%', label: 'GPU', warnAt: 0.65 },
      { data: D.eng[2].h, max: 100, color: CAT2.gpu, unit: '%', label: 'Encode', fill: false }];
    if (S.gpuT != null) series.push({ data: H.gpuT, min: 30, max: 100, color: C.temp, unit: '°C', label: 'nhiệt', fill: false });
    return { ...box, series };
  }
  if (v === 'ram') {
    // 07/12: đồ thị lên xuống như các mục khác (bảng phân bổ Dùng / Chờ ghi / Cache nằm trong bảng chi tiết)
    big(S.ram, pctColor(S.ram, CAT.ram));
    const series: Series[] = [{ data: H.ram, max: 100, color: CAT.ram, unit: '%', label: 'RAM', warnAt: 0.85 }];
    if (S.ramT != null) series.push({ data: H.ramT, min: 20, max: 90, color: C.temp, unit: '°C', label: 'nhiệt', fill: false });
    return { ...box, series };
  }
  // mạng: xuống (tím) thang theo đỉnh gần đây, lên (xanh) thang riêng → không vẽ số trục Y
  big(S.netD, T.digit || CAT.net);
  return { ...box, axes: false, series: [
    { data: H.net, max: stableMax('net' + (tray ? 't' : ''), H.net, 10), color: CAT.net, unit: 'Mb/s', label: 'xuống' },
    { data: H.netU, max: stableMax('netU' + (tray ? 't' : ''), H.netU, 2), color: CAT2.net, unit: 'Mb/s', label: 'lên' }] };
}

/** thang tốc độ ghi: tự giãn theo đỉnh (T7 ghi tới ~1000 MB/s), tối thiểu 200 */
const speedMax = (k: string) => stableMax(k, H.ssd, 20);   // thang tròn số kiểu Prism, tối thiểu 20 MB/s

export function frameMain(L: LcdHelper, marks: Mark[]) {
  const lit: Lit = new Map(), { cols, rows } = L;
  if (!cols || !rows) return;
  if (S.view !== 'ssd') { L.draw(lit, frameView(lit, cols, rows, S.view, false, marks)); return; }
  if (E.phase === 'done') { frameDone(L); return; }
  if (!S.drive) {   // chưa cắm ổ USB: vạch ngang mờ
    const s = numScale(cols, rows); text(lit, '---', Math.floor((cols - textW('---', s)) / 2), Math.floor((rows - 7 * s) / 2), s, T.idle); L.draw(lit); return;
  }
  // 08/12: số luôn sáng (kể cả 0) như khay; vùng số chỉ rộng bằng số chữ số (tối thiểu 2) → biểu đồ rộng hơn
  const str = String(Math.round(S.speed)).padStart(2, ' ');
  const { numCols, gx0, r0, h } = bigLayout(cols, rows, str.length);
  const col = S.speed > 140 ? C.warn : T.digit || CAT.ssd;
  textFit(lit, str, 2, r0, h, col);
  for (let r = 2; r < rows - 1; r += 2) lit.set((numCols + 2) + ',' + r, T.sep);
  const mx = speedMax('ssd');
  L.draw(lit, { from: gx0, top: 22, bottom: 6, live: wavePts(), series: [{ data: H.ssd, max: mx, color: CAT.ssd, unit: 'MB/s', label: 'ghi', warnAt: 140 / mx }] });
}

export function frameTray(L: LcdHelper) {
  const lit: Lit = new Map(), { cols, rows } = L;
  if (!cols || !rows) return;
  if (S.trayView !== 'ssd') { L.draw(lit, frameView(lit, cols, rows, S.trayView, true, [])); return; }
  const sc = trayScale(cols, rows);
  if (E.phase === 'done') { text(lit, 'OK', Math.floor((cols - textW('OK', sc)) / 2), Math.floor((rows - 7 * sc) / 2), sc, C.ok); L.draw(lit); return; }
  if (!S.drive) { text(lit, '---', Math.floor((cols - textW('---', sc)) / 2), Math.floor((rows - 7 * sc) / 2), sc, T.idle); L.draw(lit); return; }
  const str = String(Math.round(S.speed)).padStart(2, ' ');
  const tb = trayBig(cols, rows, str.length);
  let gx0: number;
  if (tb) { textFit(lit, str, 1, tb.r0, tb.h, T.digit || CAT.ssd); gx0 = tb.gx0; }
  else { text(lit, str, 1, Math.floor((rows - 7 * sc) / 2), sc, T.digit || CAT.ssd); gx0 = textW('0'.repeat(str.length), sc) + 1 + (sc === 2 ? 4 : 2); }
  const mx = speedMax('ssdT');
  L.draw(lit, { from: gx0, top: 3, bottom: 3, axes: false, live: wavePts(), series: [{ data: H.ssd, max: mx, color: CAT.ssd, unit: 'MB/s', label: 'ghi', warnAt: 140 / mx }] });
}

/** dấu ✓ OK (dùng ở giai đoạn 3 khi tháo xong) */
export function frameDone(L: LcdHelper) {
  // 09/12: to nhất vừa màn (trước: cỡ số 1–2, nhỏ) + canh trái như số tốc độ (người dùng: "dịch về bên trái và to hơn")
  const { cols, rows } = L, lit: Lit = new Map();
  const fits = (k: number) => 8 * k <= rows - 2 && CHECK[0].length * k + 3 * k + textW('OK', k) <= cols - 2;
  let s = 1; while (fits(s + 1)) s++;
  const cw = CHECK[0].length * s, gap = 3 * s, x0 = 1, y0 = Math.floor((rows - 8 * s) / 2);
  CHECK.forEach((row, y) => [...row].forEach((v, x) => { if (v === '1') for (let a = 0; a < s; a++) for (let b = 0; b < s; b++) lit.set((x0 + x * s + a) + ',' + (y0 + y * s + b), C.ok); }));
  text(lit, 'OK', x0 + cw + gap, Math.floor((rows - 7 * s) / 2), s, C.ok);
  L.draw(lit);
}
export { clamp, levelColor };
