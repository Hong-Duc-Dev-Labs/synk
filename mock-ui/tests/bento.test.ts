// chạy: node --test tests/bento.test.ts   (node 22.6+ tự bỏ kiểu TS)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PRESETS, addTools, moveTile, find, canMove, dragRow, dragCol, dragPair, nudge, valid, flat, MIN_H, normalize } from '../src/lib/bento-core.ts';

const def = () => PRESETS[0].make();
const ids = (L: any) => L.rows.map((c: any) => c.map((r: any) => r.t.join('|')));

test('mọi bố cục mẫu hợp lệ', () => { for (const p of PRESETS) assert.ok(valid(p.make()), p.id); });

test('chen trên / dưới', () => {
  const L = moveTile(def(), 'net', { tile: 'hero', zone: 'top' })!;
  assert.deepEqual(ids(L), [['net', 'hero', 'apps', 'tools', 'sysdisk|mixer'], ['cpu|gpu', 'ram|ssd', 'drives']]);
  const M = moveTile(def(), 'drives', { tile: 'cpu', zone: 'bottom' })!;
  assert.deepEqual(ids(M)[1], ['cpu|gpu', 'drives', 'ram|ssd', 'net']);
  assert.ok(valid(L) && valid(M));
});

test('ghép trái / phải, tách hàng đôi', () => {
  const L = moveTile(def(), 'cpu', { tile: 'net', zone: 'left' })!;
  assert.deepEqual(ids(L)[1], ['gpu', 'ram|ssd', 'cpu|net', 'drives']);
  assert.deepEqual(L.rows[1][2].w, [0.5, 0.5]);
  assert.equal(L.rows[1][0].w, undefined);   // hàng còn 1 ô bỏ w
});

test('không ghép 3 ô', () => {
  assert.equal(moveTile(def(), 'net', { tile: 'cpu', zone: 'right' }), null);
  // đổi chỗ trong cùng hàng đôi thì được
  const L = moveTile(def(), 'cpu', { tile: 'gpu', zone: 'right' })!;
  assert.deepEqual(ids(L)[1][0], 'gpu|cpu');
});

test('thả cuối cột', () => {
  const L = moveTile(def(), 'hero', { col: 1, zone: 'end' })!;
  assert.deepEqual(ids(L), [['apps', 'tools', 'sysdisk|mixer'], ['cpu|gpu', 'ram|ssd', 'net', 'drives', 'hero']]);
});

test('không để cột rỗng', () => {
  let L = moveTile(def(), 'hero', { col: 1, zone: 'end' })!;
  for (const t of ['tools', 'sysdisk', 'mixer'] as const) L = moveTile(L, t, { col: 1, zone: 'end' })!;   // cột trái chỉ còn 'apps'
  assert.equal(canMove(L, 'apps', { tile: 'net', zone: 'top' }), false);
  assert.equal(moveTile(L, 'apps', { col: 1, zone: 'end' }), null);
  assert.equal(moveTile(def(), 'hero', { tile: 'hero', zone: 'top' }), null);
});

test('hàng trọng số giữ trọng số khi chuyển, trung bình 1', () => {
  const L = moveTile(def(), 'apps', { tile: 'drives', zone: 'top' })!;
  const r = L.rows[1].find(r => r.t[0] === 'apps')!;
  assert.ok(r.h > 0);
  const ws = L.rows[1].filter(r => r.h > 0).map(r => r.h);
  assert.ok(Math.abs(ws.reduce((a, b) => a + b, 0) / ws.length - 1) < 1e-3);
});

test('kéo khe ngang: tổng không đổi, kẹp cao nhỏ nhất', () => {
  const hs = [300, 400];
  const L = dragRow(def(), 0, 0, hs, 50);
  const [a, b] = L.rows[0].map(r => r.h);
  assert.ok(Math.abs(a / (a + b) - 350 / 700) < 0.02);   // 350 gần 1/2 → hít 350
  const M = dragRow(def(), 0, 0, hs, -999);
  const [c, d] = M.rows[0].map(r => r.h);
  assert.ok(Math.abs(c / (c + d) - MIN_H.hero / 700) < 1e-3);
});

test('kéo khe dọc + khe đôi kẹp và hít', () => {
  const L = dragCol(def(), 1000, 690, -3000);
  assert.ok(Math.abs(L.cols[0] - 0.26) < 1e-3);
  const M = dragCol(def(), 900, 445, 3);   // 448 ≈ 450 = 1/2 → hít
  assert.equal(M.cols[0], 0.5);
  const P = dragPair(def(), 1, 0, 300, 150, 100);
  assert.ok(Math.abs(P.rows[1][0].w![0] - 0.6) < 1e-3 || P.rows[1][0].w![0] <= 0.6);
});

test('bàn phím', () => {
  const L = nudge(def(), 'ram', 'up')!;
  assert.deepEqual(ids(L)[1].slice(0, 2), ['ram|ssd', 'cpu|gpu']);
  assert.equal(nudge(def(), 'hero', 'up'), null);
  assert.equal(nudge(def(), 'net', 'right'), null);
  const M = nudge(def(), 'net', 'left')!;
  assert.ok(find(M, 'net')![0] === 0 && valid(M));
});

test('valid từ chối dữ liệu hỏng', () => {
  assert.equal(valid(null), false);
  assert.equal(valid({ cols: [1, 1], rows: [[], []] }), false);
  const L = def(); L.rows[1][3].t = ['hero'] as any;
  assert.equal(valid(L), false);
});

test('xếp 1 cột', () => { assert.equal(flat(def()).length, 8); assert.ok(normalize(def())); });

test('cột toàn hàng tự cao → hàng cuối lấp đáy', () => {
  const L = moveTile(def(), 'drives', { tile: 'hero', zone: 'top' })!;
  assert.ok(L.rows[1][L.rows[1].length - 1].h > 0);
});

test('bố cục cũ (chưa có sysdisk / mixer) không hợp lệ → về mặc định', () => {
  const old = { cols: [0.69, 0.31], rows: [[{ t: ['hero'], h: 0 }, { t: ['apps'], h: 1 }], [{ t: ['cpu', 'gpu'], h: 0 }, { t: ['ram', 'ssd'], h: 0 }, { t: ['net'], h: 0 }, { t: ['drives'], h: 1 }]] };
  const L = addTools(old);
  assert.deepEqual(ids(L)[0], ['hero', 'apps', 'tools']);
  assert.equal(valid(L), false);
});

test('giữ cỡ ô khi dời (mang trọng số theo)', () => {
  const D = def();
  const h0 = D.rows[0][3].h / (D.rows[0].filter(r => r.h > 0).reduce((a, r) => a + r.h, 0) / 3);   // trọng số sau chuẩn hoá cột trái
  const L = moveTile(D, 'mixer', { tile: 'drives', zone: 'top' })!;
  const ws = L.rows[1].filter(r => r.h > 0);
  const mx = L.rows[1].find(r => r.t[0] === 'mixer')!;
  const net = L.rows[1].find(r => r.t[0] === 'net')!;
  assert.ok(Math.abs(mx.h / net.h - D.rows[0][3].h / D.rows[1][2].h) < 1e-3, 'mixer giữ tỉ lệ cao so với ô Mạng');
  assert.ok(valid(L) && h0 > 0 && ws.length === 5);
});
