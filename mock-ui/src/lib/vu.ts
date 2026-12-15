// 0.7.1: mức âm trực tiếp cho thanh đo (tiếng máy · micro). Rust trả đỉnh 0..1 kể từ lần hỏi trước (rec_levels).
// meter = true: bật luồng đo riêng (bảng "Bắt đầu" của lớp phủ); lúc đang quay thì vòng quay tự cập nhật mức âm.
import { isTauri } from './state.svelte';

/** đỉnh 0..1 → 0..1 theo dB (−48 dB = 0) cho thanh đo trông tự nhiên */
const norm = (p: number) => (p <= 0 ? 0 : Math.max(0, Math.min(1, (20 * Math.log10(p) + 48) / 48)));

export function levels(cb: (sys: number, mic: number) => void, meter: boolean) {
  let s = 0, m = 0, alive = true, inv: ((c: string, a?: any) => Promise<any>) | null = null;
  if (isTauri) import('@tauri-apps/api/core').then(({ invoke }) => { inv = invoke; if (meter && alive) invoke('rec_meter', { on: true }); });
  const t = setInterval(async () => {
    let r: [number, number] = [0, 0];
    if (inv) { try { r = await inv('rec_levels'); } catch { /* bỏ qua nhịp lỗi */ } }
    else if (!isTauri) r = [Math.random() ** 2 * 0.7, Math.random() ** 3 * 0.5]; // trình duyệt: số giả
    s = Math.max(norm(r[0]), s * 0.8); m = Math.max(norm(r[1]), m * 0.8); // lên ngay, xuống từ từ
    if (alive) cb(s, m);
  }, 70);
  return () => { alive = false; clearInterval(t); if (inv && meter) inv('rec_meter', { on: false }); };
}
