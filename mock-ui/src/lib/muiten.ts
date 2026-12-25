// Hình mũi tên của khung chụp: thẳng · cong · hai đầu · gấp khúc. Trả về đường gấp nhỏ, nơi vẽ chỉ việc nối điểm.
export type P = [number, number];
export type ArrowStyle = 'line' | 'curve' | 'both' | 'elbow';
export const ARROWS: { id: ArrowStyle; tip: string; d: string }[] = [
  { id: 'line', tip: 'Mũi tên thẳng', d: 'M5 19L19 5M19 5h-7M19 5v7' },
  { id: 'curve', tip: 'Mũi tên cong: kéo vòng theo hướng muốn uốn', d: 'M4 18C5 9 11 6 19 8M19 8l-5-4M19 8l-5 4.500' },
  { id: 'both', tip: 'Mũi tên hai đầu', d: 'M5 19L19 5M19 5h-6M19 5v6M5 19h6M5 19v-6' },
  { id: 'elbow', tip: 'Mũi tên gấp khúc', d: 'M5 6h9a3 3 0 0 1 3 3v10M17 19l-4-4M17 19l4-4' },
];
/** độ cong theo đường tay kéo (lệch xa nhất so với đường thẳng a→b); kéo gần thẳng thì cong nhẹ lên trên */
export function bendOf(path: P[], a: P, b: P): number {
  const dx = b[0] - a[0], dy = b[1] - a[1], len = Math.hypot(dx, dy);
  if (len < 1) return 0;
  let best = 0;
  for (const p of path) { const d = ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx) / len; if (Math.abs(d) > Math.abs(best)) best = d; }
  if (Math.abs(best) < len * 0.08) return len * 0.22 * (dx < 0 ? -1 : 1);
  return Math.max(-len * 0.6, Math.min(len * 0.6, best));
}
export function arrowLine(a: P, b: P, st: ArrowStyle, bend = 0): P[] {
  if (st === 'curve') {
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, nx = (b[1] - a[1]) / len, ny = -(b[0] - a[0]) / len;
    const c: P = [(a[0] + b[0]) / 2 + nx * bend * 2, (a[1] + b[1]) / 2 + ny * bend * 2];
    return Array.from({ length: 33 }, (_, i) => { const t = i / 32, u = 1 - t; return [u * u * a[0] + 2 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2 * u * t * c[1] + t * t * b[1]] as P; });
  }
  if (st === 'elbow') {
    const w = Math.abs(b[0] - a[0]), h = Math.abs(b[1] - a[1]), r = Math.min(18, w / 2, h / 2);
    if (r < 3) return [a, b];
    const c: P = [b[0], a[1]], sx = Math.sign(b[0] - a[0]), sy = Math.sign(b[1] - a[1]);
    const arc = Array.from({ length: 9 }, (_, i) => { const t = i / 8, u = 1 - t; return [u * u * (c[0] - sx * r) + 2 * u * t * c[0] + t * t * c[0], u * u * c[1] + 2 * u * t * c[1] + t * t * (c[1] + sy * r)] as P; });
    return [a, ...arc, b];
  }
  return [a, b];
}
/** cắt bớt `d` ở cuối đường để nét không thò ra ngoài đầu nhọn; kèm góc của đầu mũi tên */
export function trimEnd(pts: P[], d: number): { pts: P[]; ang: number } {
  const tip = pts[pts.length - 1], out = pts.slice();
  while (out.length > 1) {
    const q = out[out.length - 2], e = out[out.length - 1];
    if (Math.hypot(tip[0] - q[0], tip[1] - q[1]) <= d && out.length > 2) { out.pop(); continue; }
    const L = Math.hypot(e[0] - q[0], e[1] - q[1]) || 1, k = Math.max(0, Math.hypot(tip[0] - q[0], tip[1] - q[1]) - d) / L;
    out[out.length - 1] = [q[0] + (e[0] - q[0]) * Math.min(1, k), q[1] + (e[1] - q[1]) * Math.min(1, k)];
    return { pts: out, ang: Math.atan2(tip[1] - q[1], tip[0] - q[0]) };
  }
  return { pts: out, ang: 0 };
}
