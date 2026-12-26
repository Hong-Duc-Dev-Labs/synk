// Lõi chuyển động chung của các nút trượt: lò xo giữ vận tốc, tính theo thời gian thật của từng khung.
// Chỉ là phép cộng nhân để bản Rust chép lại y hệt.

export type Spring = { x: number; v: number; to: number; k: number; c: number };

export const spring = (x = 0): Spring => ({ x, v: 0, to: x, k: 260, c: 24 });

/** Tiến `dt` giây, chia bước 1/240 để khung rớt cũng không nổ số. Trả `true` khi còn đang chuyển động. */
export function step(s: Spring, dt: number): boolean {
  for (let left = Math.min(dt, 0.064); left > 1e-5; left -= 1 / 240) {
    const h = Math.min(left, 1 / 240);
    s.v += (s.k * (s.to - s.x) - s.c * s.v) * h;
    s.x += s.v * h;
  }
  if (Math.abs(s.to - s.x) < 0.0006 && Math.abs(s.v) < 0.004) { s.x = s.to; s.v = 0; return false; }
  return true;
}

export const clamp = (v: number, a = 0, b = 1) => Math.max(a, Math.min(b, v));
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const smooth = (t: number) => { const x = clamp(t); return x * x * (3 - 2 * x); };
