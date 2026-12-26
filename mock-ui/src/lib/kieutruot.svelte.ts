// Kiểu nút trượt tháo ổ (chọn trong Cài đặt › Giao diện), nhớ ở localStorage, dùng chung Trang chủ + khay.
export type SliderKind = 'dot' | 'zip' | 'coin' | 'eraser' | 'usb' | 'rocket' | 'chomp' | 'snake' | 'jump';
export const SLIDERS: { id: SliderKind; name: string; hint: string }[] = [
  { id: 'dot', name: 'Gốc', hint: 'Nút tròn, đổi màu theo chủ đề' },
  { id: 'chomp', name: 'Ăn chấm', hint: 'Nuốt sạch dòng chữ, con bọ đuổi theo' },
  { id: 'snake', name: 'Rắn săn mồi', hint: 'Ăn táo, càng kéo càng dài' },
  { id: 'jump', name: 'Chạy tới cờ', hint: 'Đội gạch ra xu, hạ cờ là tháo xong' },
  { id: 'zip', name: 'Khoá kéo', hint: 'Kéo khoá đóng lại, chữ lộ dần trên vải' },
  { id: 'coin', name: 'Đồng xu', hint: 'Lăn đồng xu vào khe' },
  { id: 'eraser', name: 'Cục tẩy', hint: 'Tẩy sạch dòng chữ' },
  { id: 'usb', name: 'Rút cáp', hint: 'Rút đầu cáp ra khỏi cổng' },
  { id: 'rocket', name: 'Tên lửa', hint: 'Bay từ bệ phóng lên mặt trăng' },
];
/** Động tác thật của từng kiểu: chữ trên rãnh phải nói đúng việc tay đang làm. */
const VERB: Record<SliderKind, string> = { dot: 'trượt', zip: 'kéo khoá', coin: 'lăn xu', eraser: 'tẩy', usb: 'rút cáp', rocket: 'phóng', chomp: 'ăn hết', snake: 'lùa rắn', jump: 'chạy' };
/** "Trượt để tháo" → "Kéo khoá để tháo"…; chữ trạng thái khác giữ nguyên. */
export const wording = (k: SliderKind, text: string) => text.replace(/trượt(?= để)/i, m => (m[0] === 'T' ? VERB[k][0].toUpperCase() + VERB[k].slice(1) : VERB[k]));
const KEY = 'synk.slider';
const read = (): SliderKind => { const v = localStorage.getItem(KEY); return SLIDERS.some(s => s.id === v) ? (v as SliderKind) : 'zip'; };
export const SL = $state({ kind: read() });
export function setSlider(k: SliderKind) { SL.kind = k; localStorage.setItem(KEY, k); }
addEventListener('storage', e => { if (e.key === KEY) SL.kind = read(); });
