// Bento trang Ổ đĩa — lõi thuần (không Svelte, không DOM) để test bằng node.
// Mô hình (docs/ke-hoach-bento.md): trang = 2 cột · cột = các hàng · hàng = 1 hoặc 2 ô cạnh nhau.
// h = 0 → hàng "tự cao" theo nội dung; h > 0 → trọng số chia phần cao còn lại của cột (flex-grow).

// 'apps' = thẻ Thiết bị (3 thẻ ngang) · 'drives' = Trượt để dọn & tháo + app giữ ổ · 'sysdisk' = Ổ hệ thống C · 'mixer' = nguồn âm thanh
export type TileId = 'hero' | 'apps' | 'tools' | 'cpu' | 'gpu' | 'ram' | 'ssd' | 'net' | 'drives' | 'sysdisk' | 'mixer';
export type Row = { t: TileId[]; h: number; w?: [number, number] };
export type Layout = { cols: [number, number]; rows: [Row[], Row[]] };
export type Zone = 'top' | 'bottom' | 'left' | 'right' | 'end';
export type Target = { tile?: TileId; col?: 0 | 1; zone: Zone };

// 1.0.23: 'tools' = hàng tiện ích (Quản lý font · Dọn dẹp · Hiện phím · Chụp màn · Premiere) tách khỏi thẻ Thiết bị thành ô riêng
export const ALL: TileId[] = ['hero', 'apps', 'tools', 'cpu', 'gpu', 'ram', 'ssd', 'net', 'drives', 'sysdisk', 'mixer'];
/** cao nhỏ nhất của ô (px) — dùng cả khi kẹp kéo khe lẫn min-height CSS */
export const MIN_H: Record<TileId, number> = { hero: 160, apps: 120, tools: 70, cpu: 96, gpu: 96, ram: 96, ssd: 96, net: 96, drives: 150, sysdisk: 110, mixer: 110 };
export const MIN_COL = 260;   // bề rộng cột nhỏ nhất (px)
export const MIN_TILE_W = 120; // bề rộng ô nhỏ nhất khi ghép đôi (px)

const R = (t: TileId[], h = 0, w?: [number, number]): Row => (w ? { t, h, w } : { t, h });

/** khung cố định 1100×744 → trọng số hàng = số px trong UI test.svg (hero 235 · thiết bị 180 · ổ C 118; phải 112 · 112 · 112 · 267) */
export const PRESETS: { id: string; name: string; tip: string; make: () => Layout }[] = [
  { id: 'def', name: 'Mặc định', tip: 'Như mẫu UI test: màn chấm · thiết bị · tiện ích · ổ C + mixer bên trái, chỉ số + tháo ổ bên phải', make: () => ({
    cols: [0.69, 0.31],
    // bố cục mặc định (khung 1100×744 → hero 730×243 · thiết bị 215 · tiện ích 70 ·
    // ổ đĩa 432×110 + mixer 288×110 | 4 ô chỉ số 159×96 · mạng 328×96 · tháo ổ 328×350)
    rows: [[R(['hero'], 1.5264), R(['apps'], 1.3451), R(['tools'], 0.4389), R(['sysdisk', 'mixer'], 0.6897, [0.6, 0.4])],
      [R(['cpu', 'gpu'], 0.6019), R(['ram', 'ssd'], 0.6019), R(['net'], 0.6019), R(['drives'], 2.1944)]] }) },
  { id: 'big', name: 'Màn chấm to', tip: 'Màn chấm sáng cao hơn, mixer sang cột phải', make: () => ({
    cols: [0.72, 0.28],
    rows: [[R(['hero'], 300), R(['apps'], 170), R(['tools']), R(['sysdisk'], 118)],
      [R(['cpu', 'gpu'], 112), R(['ram', 'ssd'], 112), R(['net'], 112), R(['mixer'], 140), R(['drives'], 200)]] }) },
  { id: 'mon', name: 'Theo dõi', tip: 'Ô chỉ số to, chia đôi màn hình', make: () => ({
    cols: [0.5, 0.5],
    rows: [[R(['hero'], 230), R(['apps'], 180), R(['tools']), R(['sysdisk'], 118)],
      [R(['cpu', 'gpu'], 130), R(['ram', 'ssd'], 130), R(['net', 'mixer'], 130), R(['drives'], 200)]] }) },
  { id: 'ej', name: 'Tháo nhanh', tip: 'Tháo ổ + app giữ ổ lên đầu cột trái', make: () => ({
    cols: [0.66, 0.34],
    rows: [[R(['drives'], 250), R(['apps'], 180), R(['tools']), R(['sysdisk', 'mixer'], 118, [0.6, 0.4])],
      [R(['cpu', 'gpu'], 112), R(['ram', 'ssd'], 112), R(['net'], 112), R(['hero'], 267)]] }) },
];

export const clone = (L: Layout): Layout => JSON.parse(JSON.stringify(L));

/** tìm ô: [cột, hàng, vị trí trong hàng] */
export function find(L: Layout, id: TileId): [0 | 1, number, number] | null {
  for (const c of [0, 1] as const) for (let r = 0; r < L.rows[c].length; r++) {
    const i = L.rows[c][r].t.indexOf(id); if (i >= 0) return [c, r, i];
  }
  return null;
}

/** trọng số các hàng có h > 0 trong mỗi cột → trung bình 1 (để chen hàng mới h = 1 là hợp) */
export function normalize(L: Layout): Layout {
  for (const rows of L.rows) {
    if (rows.length && !rows.some(r => r.h > 0)) rows[rows.length - 1].h = 1;   // không để hở đáy cột
    const ws = rows.filter(r => r.h > 0); if (!ws.length) continue;
    const m = ws.reduce((a, r) => a + r.h, 0) / ws.length;
    for (const r of ws) r.h = +(r.h / m).toFixed(4);
  }
  for (const rows of L.rows) for (const r of rows) {
    if (r.t.length < 2) delete r.w;
    else if (r.w) { const s = r.w[0] + r.w[1]; r.w = [+(r.w[0] / s).toFixed(4), +(r.w[1] / s).toFixed(4)]; }
  }
  const s = L.cols[0] + L.cols[1]; L.cols = [+(L.cols[0] / s).toFixed(4), +(L.cols[1] / s).toFixed(4)];
  return L;
}

/** có nhấc được id sang chỗ đích không (không để cột rỗng, không ghép 3 ô) */
export function canMove(L: Layout, id: TileId, to: Target): boolean {
  const at = find(L, id); if (!at) return false;
  if (to.tile === id) return false;
  const [c] = at;
  const tc = to.tile ? find(L, to.tile)?.[0] : to.col;
  if (tc == null) return false;
  const alone = L.rows[c].length === 1 && L.rows[c][0].t.length === 1;
  if (alone && tc !== c) return false;
  if ((to.zone === 'left' || to.zone === 'right') && to.tile) {
    const tt = find(L, to.tile)!; const row = L.rows[tt[0]][tt[1]];
    if (row.t.length >= 2 && !row.t.includes(id)) return false;
  }
  return true;
}

/** nhấc id ra và chen vào chỗ đích; trả bố cục mới (không sửa bản cũ). Không hợp lệ → trả null */
export function moveTile(L0: Layout, id: TileId, to: Target): Layout | null {
  if (!canMove(L0, id, to)) return null;
  const L = clone(L0);
  const [c, r, i] = find(L, id)!;
  const src = L.rows[c][r];
  const keepH = src.h;
  src.t.splice(i, 1); delete src.w;
  if (!src.t.length) L.rows[c].splice(r, 1);
  if (to.zone === 'end') {
    L.rows[to.col!].push(R([id], keepH));   // giữ cỡ ô khi dời
  } else {
    const [tc, tr] = find(L, to.tile!)!;
    const row = L.rows[tc][tr];
    if (to.zone === 'left' || to.zone === 'right') {
      if (row.t.length >= 2) return null;
      row.t = to.zone === 'left' ? [id, row.t[0]] : [row.t[0], id];
      row.w = [0.5, 0.5];
      if (keepH > row.h) row.h = keepH;
    } else {
      L.rows[tc].splice(to.zone === 'top' ? tr : tr + 1, 0, R([id], keepH));
    }
  }
  return normalize(L);
}

/** cao nhỏ nhất của một hàng = ô cao nhất trong hàng */
export const rowMin = (row: Row) => Math.max(...row.t.map(t => MIN_H[t]));

const snapTo = (a: number, total: number, px = 8) => {
  for (const f of [1 / 3, 1 / 2, 2 / 3]) if (Math.abs(a - total * f) < px) return total * f;
  return a;
};

/** kéo khe ngang giữa hàng i và i+1 của cột c. hs = cao thực (px) mọi hàng lúc bắt đầu kéo, dy = độ lệch chuột */
export function dragRow(L0: Layout, c: 0 | 1, i: number, hs: number[], dy: number, mins?: number[]): Layout {
  const L = clone(L0); const rows = L.rows[c];
  const a0 = hs[i], b0 = hs[i + 1], tot = a0 + b0;
  const ma = Math.max(rowMin(rows[i]), mins?.[i] ?? 0), mb = Math.max(rowMin(rows[i + 1]), mins?.[i + 1] ?? 0);
  const a = Math.max(ma, Math.min(tot - mb, snapTo(a0 + dy, tot)));
  rows.forEach((r, k) => (r.h = hs[k]));   // cả cột thành trọng số theo px hiện tại → đúng y như đang thấy
  rows[i].h = a; rows[i + 1].h = tot - a;
  return normalize(L);
}

/** kéo khe dọc giữa 2 cột. W = bề rộng 2 cột (px, không tính khe), x0 = bề rộng cột trái lúc bắt đầu */
export function dragCol(L0: Layout, W: number, x0: number, dx: number): Layout {
  const L = clone(L0);
  const a = Math.max(MIN_COL, Math.min(W - MIN_COL, snapTo(x0 + dx, W)));
  L.cols = [a / W, 1 - a / W];
  return normalize(L);
}

/** kéo khe giữa 2 ô cùng hàng. W = bề rộng 2 ô, x0 = bề rộng ô trái lúc bắt đầu */
export function dragPair(L0: Layout, c: 0 | 1, r: number, W: number, x0: number, dx: number): Layout {
  const L = clone(L0); const row = L.rows[c][r];
  const a = Math.max(MIN_TILE_W, Math.min(W - MIN_TILE_W, snapTo(x0 + dx, W)));
  row.w = [a / W, 1 - a / W];
  return normalize(L);
}

/** đổi chỗ bằng bàn phím: lên / xuống trong cột, trái / phải sang cột kia */
export function nudge(L: Layout, id: TileId, dir: 'up' | 'down' | 'left' | 'right'): Layout | null {
  const at = find(L, id); if (!at) return null;
  const [c, r] = at; const rows = L.rows[c];
  if (dir === 'up' || dir === 'down') {
    const nr = dir === 'up' ? r - 1 : r + 1;
    if (nr < 0 || nr >= rows.length) return null;
    if (rows[r].t.length === 2) {   // cả hàng đôi đi cùng nhau
      const M = clone(L); const [x] = M.rows[c].splice(r, 1); M.rows[c].splice(nr, 0, x); return normalize(M);
    }
    return moveTile(L, id, { tile: rows[nr].t[0], zone: dir === 'up' ? 'top' : 'bottom' });
  }
  const oc = (1 - c) as 0 | 1;
  if ((dir === 'right') !== (c === 0)) return null;
  const o = L.rows[oc]; const tr = Math.min(r, o.length - 1);
  return moveTile(L, id, tr >= 0 ? { tile: o[tr].t[0], zone: 'top' } : { col: oc, zone: 'end' });
}

/** 1.0.23: bố cục lưu từ bản cũ chưa có ô 'tools' → chèn 1 hàng tự cao ngay dưới hàng có 'apps' */
export function addTools(L: any): any {
  try {
    if (!L?.rows || L.rows.some((rows: Row[]) => rows.some(r => r.t?.includes('tools')))) return L;
    const M = clone(L);
    for (const rows of M.rows as Row[][]) {
      const i = rows.findIndex(r => r.t.includes('apps'));
      if (i >= 0) { rows.splice(i + 1, 0, R(['tools'])); return M; }
    }
    M.rows[0].push(R(['tools'])); return M;
  } catch { return L; }
}

/** bố cục đọc từ localStorage có hợp lệ không (đủ 8 ô, mỗi ô 1 lần, không cột rỗng) */
export function valid(L: any): L is Layout {
  try {
    if (!L || !Array.isArray(L.cols) || L.cols.length !== 2 || !Array.isArray(L.rows) || L.rows.length !== 2) return false;
    const seen: string[] = [];
    for (const rows of L.rows) {
      if (!Array.isArray(rows) || !rows.length) return false;
      for (const r of rows) {
        if (!Array.isArray(r.t) || r.t.length < 1 || r.t.length > 2 || typeof r.h !== 'number' || r.h < 0) return false;
        seen.push(...r.t);
      }
    }
    return seen.length === ALL.length && ALL.every(t => seen.includes(t));
  } catch { return false; }
}

/** xếp 1 cột (cửa sổ hẹp): nối cột trái rồi cột phải, mọi hàng tự cao */
export const flat = (L: Layout): Row[] => [...L.rows[0], ...L.rows[1]];
