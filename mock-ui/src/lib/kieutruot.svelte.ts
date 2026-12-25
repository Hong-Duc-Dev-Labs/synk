// Kiểu nút trượt tháo ổ (chọn trong Cài đặt › Giao diện), nhớ ở localStorage, dùng chung Trang chủ + khay.
export type SliderKind = 'dot' | 'zip' | 'coin' | 'eraser' | 'usb' | 'rocket';
export const SLIDERS: { id: SliderKind; name: string; hint: string }[] = [
  { id: 'dot', name: 'Gốc', hint: 'Nút tròn, đổi màu theo chủ đề' },
  { id: 'zip', name: 'Khoá kéo', hint: 'Kéo khoá đóng lại, chữ lộ dần trên vải' },
  { id: 'coin', name: 'Đồng xu', hint: 'Lăn đồng xu vào khe' },
  { id: 'eraser', name: 'Cục tẩy', hint: 'Tẩy sạch dòng chữ' },
  { id: 'usb', name: 'Rút cáp', hint: 'Rút đầu cáp ra khỏi cổng' },
  { id: 'rocket', name: 'Tên lửa', hint: 'Bay từ bệ phóng lên mặt trăng' },
];
const KEY = 'synk.slider';
const read = (): SliderKind => { const v = localStorage.getItem(KEY); return SLIDERS.some(s => s.id === v) ? (v as SliderKind) : 'dot'; };
export const SL = $state({ kind: read() });
export function setSlider(k: SliderKind) { SL.kind = k; localStorage.setItem(KEY, k); }
addEventListener('storage', e => { if (e.key === KEY) SL.kind = read(); });
