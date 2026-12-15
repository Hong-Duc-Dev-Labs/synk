// 0.8.5: hộp thoại trong app thay confirm() / alert() của trình duyệt (WebView2 hiện hộp kiểu Edge "localhost says…").
// Dùng: if (!(await ask({ title, body, ok: 'Buộc tắt', danger: true }))) return;   ·   await say({ title, body })
// 0.9: choose() có thêm nút phụ `alt` → 'ok' | 'alt' | 'cancel' (Esc / bấm nền / Huỷ = 'cancel').
export type Dlg = {
  title: string;
  body?: string;          // chữ phụ, xuống dòng bằng \n
  list?: string[];        // danh sách gạch đầu dòng (tên app, file…)
  ok?: string;            // chữ nút chính (mặc định "Đồng ý")
  alt?: string;           // nút phụ ở giữa (vd "Vẫn tháo")
  cancel?: string | null; // null = chỉ 1 nút (kiểu alert)
  danger?: boolean;       // nút chính màu đỏ (thao tác mất dữ liệu)
};
export type Pick = 'ok' | 'alt' | 'cancel';
type Open = Dlg & { done: (v: Pick) => void };

export const DLG = $state<{ cur: Open | null }>({ cur: null });

export function choose(d: Dlg): Promise<Pick> {
  DLG.cur?.done('cancel');   // hộp cũ còn mở → coi như huỷ
  return new Promise(res => { DLG.cur = { ...d, done: v => { DLG.cur = null; res(v); } }; });
}
/** hỏi có / không → true khi bấm nút chính (Enter), false khi Huỷ / Esc / bấm nền */
export const ask = (d: Dlg) => choose(d).then(v => v === 'ok');
/** thông báo 1 nút */
export function say(d: Omit<Dlg, 'cancel' | 'danger' | 'alt'>): Promise<void> {
  return ask({ ok: 'Đã hiểu', ...d, cancel: null }).then(() => {});
}
