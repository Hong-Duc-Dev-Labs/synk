// GĐ 2: trang mẫu màn chấm + biểu đồ với DỮ LIỆU CỐ ĐỊNH (công thức, không ngẫu nhiên) — cùng công thức chép trong
// app-rs/crates/synk-ui/examples/mau.rs (--man lcd) → so từng điểm ảnh bản Svelte ↔ bản GPUI.
// Mở: http://localhost:<cổng>/mau-lcd.html?theme=b  (chup.py chụp tự động: tên mau-lcd-<chủ đề>)
import './fonts/fonts.css';
import { applyTheme } from './lib/theme';
import { C, CAT, CAT2, T, clock, lcdHelper, text, textFit, stackChart, type Lit } from './lib/lcd';

applyTheme();
document.body.style.background = T.lcdBg;
const app = document.getElementById('app')!;
app.style.cssText = 'display:flex;flex-direction:column;gap:10px;padding:10px;width:580px';

/** dữ liệu cố định: n điểm, sóng sin chồng (giống nhịp CPU) */
export const wave = (n: number, base: number, amp: number, f1: number, f2: number) =>
  Array.from({ length: n }, (_, i) => base + amp * Math.sin(i * f1) + amp * 0.35 * Math.sin(i * f2 + 1.3));

const mk = (w: number, h: number) => {
  const cv = document.createElement('canvas');
  cv.style.cssText = `display:block;width:${w}px;height:${h}px;background:${T.lcdBg}`;
  app.appendChild(cv);
  return cv;
};

const frames = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
// canvas không kéo font về như chữ DOM → nạp sẵn cả 2 độ đậm mono (thiếu bản đậm thì Chrome rơi về Cascadia Mono)
Promise.all(['10px', '600 11px'].map(f => document.fonts.load(`${f} "JetBrains Mono"`))).then(() => document.fonts.ready).then(async () => {
  // 1) màn chấm lớn: số lấp khung + chữ nhỏ + biểu đồ 2 đường từ cột 34
  const a = lcdHelper(mk(560, 170), 7);
  await frames();   // ResizeObserver của lcdHelper đặt lại cỡ canvas (xoá hình) → vẽ sau khi nó chạy
  const lit: Lit = new Map();
  text(lit, 'CPU', 1, 0, 1, C.acc);
  textFit(lit, '66', 1, 3, 18, CAT.cpu);
  text(lit, '-12', 1, 22, 1, C.warn);
  clock.lastTickAt = performance.now();
  a.draw(lit, {
    from: 34, top: 6, bottom: 6, axes: true,
    series: [
      { data: wave(60, 62, 14, 0.21, 0.67), max: 100, color: CAT.cpu, unit: '%', warnAt: 0.72 },
      { data: wave(60, 40, 9, 0.17, 0.51), max: 100, color: CAT2.cpu, unit: '%' },
    ],
  });
  // 2) biểu đồ chồng (phân bổ RAM) + rê chuột (nhãn nổi bên phải con trỏ)
  clock.lastTickAt = performance.now();
  const sc = mk(560, 150) as HTMLCanvasElement & { _hv?: { x: number; y: number } | null };
  sc._hv = { x: 200, y: 40 };
  stackChart(sc, {
    max: 32, unit: 'GB', layers: [
      { data: wave(60, 9, 1.5, 0.13, 0.41), color: CAT.ram, label: 'Ứng dụng' },
      { data: wave(60, 5, 1, 0.19, 0.37), color: CAT.gpu, label: 'Hệ thống' },
      { data: wave(60, 3, 0.6, 0.23, 0.29), color: C.e, label: 'Bộ đệm' },
    ],
  });
  // 3) thang bám dữ liệu (live = 22 điểm, như frames.ts) + rê chuột gần mép phải (nhãn lật sang trái)
  const b = lcdHelper(mk(560, 170), 7);
  await frames();
  const lit3: Lit = new Map();
  text(lit3, 'SSD', 1, 0, 1, C.acc);
  textFit(lit3, '38', 1, 3, 14, CAT.ssd);
  (b.canvas as any)._hv = { x: 500, y: 90 };
  clock.lastTickAt = performance.now();
  b.draw(lit3, {
    from: 34, top: 22, bottom: 6, live: 22,
    series: [
      { data: wave(60, 30, 20, 0.31, 0.83), max: 200, color: CAT.ssd, unit: 'MB/s', label: 'ghi', warnAt: 0.2 },
      { data: wave(60, 18, 8, 0.27, 0.6), max: 200, color: CAT2.ssd, unit: 'MB/s', label: 'đọc' },
    ],
  });
  document.title = 'SHOT_READY';
});
