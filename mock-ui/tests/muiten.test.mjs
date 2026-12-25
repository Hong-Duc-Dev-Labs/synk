import test from 'node:test';
import assert from 'node:assert/strict';
import { arrowLine, bendOf, trimEnd } from '../src/lib/muiten.ts';
test('mũi tên cong uốn theo phía tay kéo, đầu cuối giữ nguyên', () => {
  const a = [0, 0], b = [100, 0];
  const up = bendOf([[50, -30]], a, b), down = bendOf([[50, 30]], a, b);
  const mid = (k) => arrowLine(a, b, 'curve', k)[16];
  assert.ok(Math.abs(mid(up)[1] + 30) < 0.01 && Math.abs(mid(down)[1] - 30) < 0.01);
  assert.ok(mid(bendOf([[50, 1]], a, b))[1] < -15); // kéo thẳng: tự cong lên
  const l = arrowLine(a, b, 'curve', up); assert.deepEqual([l[0], l.at(-1)], [a, b]);
});
test('gấp khúc đi ngang rồi dọc, quá mảnh thì thành thẳng', () => {
  const l = arrowLine([0, 0], [100, 80], 'elbow');
  assert.ok(l.every(p => p[1] === 0 || p[0] > 80)); assert.equal(arrowLine([0, 0], [100, 2], 'elbow').length, 2);
});
test('cắt đuôi nét trước đầu nhọn', () => {
  const t = trimEnd([[0, 0], [100, 0]], 10); assert.deepEqual(t.pts.at(-1), [90, 0]); assert.equal(t.ang, 0);
  assert.ok(trimEnd([[0, 0], [2, 0]], 10).pts.every(p => p.every(Number.isFinite)));
});
