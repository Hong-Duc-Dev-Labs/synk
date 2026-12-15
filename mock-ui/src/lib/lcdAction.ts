// use:lcd={{pitch, frame}} — gắn màn chấm vào canvas.
// 07/12: giới hạn 30 hình/giây (trước là theo tần số màn hình, 60–144) và dừng hẳn khi cửa sổ ẩn → giảm CPU/GPU.
import { lcdHelper, type LcdHelper } from './lcd';
const FRAME_MS = 1000 / 30;
export function lcd(canvas: HTMLCanvasElement, o: { pitch: number; frame: (L: LcdHelper) => void }) {
  const L = lcdHelper(canvas, o.pitch); let opts = o, raf = 0, last = 0;
  const loop = (t: number) => {
    raf = requestAnimationFrame(loop);
    if (document.hidden || t - last < FRAME_MS - 2) return;
    last = t; opts.frame(L);
  };
  raf = requestAnimationFrame(loop);
  return { update(n: typeof o) { opts = n; }, destroy() { cancelAnimationFrame(raf); L.destroy(); } };
}
