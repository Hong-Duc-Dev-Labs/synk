// Trạng thái bento trang Ổ đĩa: bố cục hiện tại, mẫu đang dùng, hoàn tác, lưu localStorage (synk.bento).
import { PRESETS, valid, clone, addTools, type Layout } from './bento-core';

const KEY = 'synk.bento.124';   // bố cục mới (ô sysdisk, mixer) — không đọc bố cục cũ
type Saved = { preset: string; L: Layout };

function load(): Saved {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) || 'null');
    const L = s ? addTools(s.L) : null;   // 1.0.23: bố cục cũ chưa có ô tiện ích
    // đang dùng mẫu có sẵn (chưa tự chỉnh) → luôn lấy số mới nhất của mẫu, để sửa PRESETS là thấy ngay
    const p = s && PRESETS.find(x => x.id === s.preset);
    if (p) return { preset: p.id, L: p.make() };
    if (s && valid(L)) return { preset: typeof s.preset === 'string' ? s.preset : 'custom', L };
  } catch { /* hỏng → về mặc định */ }
  return { preset: 'def', L: PRESETS[0].make() };
}

const s0 = load();
// design = chế độ thiết kế (?thietke=1 hoặc menu Bố cục) — hiện tên + px từng ô, thanh Chép bố cục
export const B = $state({ L: s0.L, preset: s0.preset, canUndo: false, design: typeof location !== 'undefined' && new URLSearchParams(location.search).has('thietke') });
const undoStack: Layout[] = [];

const save = () => { try { localStorage.setItem(KEY, JSON.stringify({ preset: B.preset, L: B.L })); } catch { /* đầy / bị chặn */ } };

/** đặt bố cục mới. live = đang kéo khe (chưa ghi hoàn tác / chưa lưu, chỉ vẽ lại) */
export function setLayout(L: Layout, o: { live?: boolean; from?: Layout; preset?: string } = {}) {
  if (!o.live) {
    undoStack.push(clone(o.from ?? $state.snapshot(B.L) as Layout));
    if (undoStack.length > 20) undoStack.shift();
    B.canUndo = true;
    B.preset = o.preset ?? 'custom';
  }
  B.L = L;
  if (!o.live) save();
}

export function undo() {
  const L = undoStack.pop(); if (!L) return false;
  B.L = L; B.preset = 'custom'; B.canUndo = undoStack.length > 0; save();
  return true;
}

export function usePreset(id: string) {
  const p = PRESETS.find(x => x.id === id); if (!p) return;
  setLayout(p.make(), { preset: id });
}
