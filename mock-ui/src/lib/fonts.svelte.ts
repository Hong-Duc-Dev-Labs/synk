// 0.9 — Font đi theo ổ: font trong <ổ>:\Fonts được nạp tạm (AddFontResourceW + WM_FONTCHANGE), không cài vào Windows.
// Rút ổ / khởi động lại máy là hết; trước khi tháo S.ynk tự gỡ (font nạp từ ổ là 1 lý do ổ bị giữ).
// Exe: Rust giữ danh sách (fonts.rs — lệnh fn_state / fn_load / fn_unload / fn_set). Trình duyệt: giả lập để chỉnh giao diện.
import { S, isTauri } from './state.svelte';

export type Fam = { name: string; styles: string[] };
export type FStatus = 'off' | 'nodrive' | 'nodir' | 'empty' | 'loading' | 'loaded' | 'unloaded' | 'error';

const saved = JSON.parse(localStorage.getItem('synk.fonts') || '{}');
export const F = $state({
  on: saved.on ?? true,            // tự nạp khi cắm ổ
  dir: (saved.dir ?? 'Fonts') as string,   // thư mục tương đối trên ổ (chữ ổ đổi giữa 2 máy)
  status: 'nodrive' as FStatus,
  count: 0,                         // số file font đang nạp
  fams: [] as Fam[],
  at: 0,                            // lúc nạp (ms)
  err: '',
  skipped: 0,                       // file hỏng / không phải font
});
const persist = () => localStorage.setItem('synk.fonts', JSON.stringify({ on: F.on, dir: F.dir }));

export const fontDir = () => (S.drive ? `${S.drive.letter}:\\${F.dir}` : `<ổ>:\\${F.dir}`);
export const famCount = () => F.fams.length;

async function call<T>(cmd: string, args?: unknown): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args as any);
}
type RState = { status: FStatus; count: number; fams: Fam[]; at: number; err: string; skipped: number; on: boolean; dir: string };
function apply(r: RState) { F.status = r.status; F.count = r.count; F.fams = r.fams; F.at = r.at; F.err = r.err; F.skipped = r.skipped; F.on = r.on; F.dir = r.dir; }

/* ---------- giả lập (trình duyệt) ---------- */
const MOCK: Fam[] = [
  ['Be Vietnam Pro', 18], ['SVN-Gilroy', 12], ['Montserrat', 18], ['Inter', 9], ['Bebas Neue', 1], ['Playfair Display', 12],
  ['SF Pro Display', 9], ['Roboto Mono', 7], ['Anton', 1], ['Lexend', 9], ['UTM Avo', 4], ['DM Serif Display', 2],
  ['Space Grotesk', 5], ['Archivo Black', 1], ['Josefin Sans', 14], ['Oswald', 6], ['Poppins', 18], ['Fraunces', 9],
].map(([name, n]) => ({ name: name as string, styles: Array.from({ length: n as number }, (_, i) => ['Regular', 'Bold', 'Italic', 'Light', 'Medium', 'SemiBold', 'Black', 'Thin', 'ExtraBold'][i % 9]) }));
const wait = (ms: number) => new Promise(r => setTimeout(r, ms));
async function mockLoad() {
  F.status = 'loading'; F.err = '';
  await wait(700);
  F.fams = MOCK; F.count = MOCK.reduce((a, f) => a + f.styles.length, 0); F.at = Date.now(); F.skipped = 1; F.status = 'loaded';
}

/** nạp (lại) font từ thư mục trên ổ */
export async function loadFonts() {
  if (!S.drive) { F.status = 'nodrive'; return; }
  if (!isTauri) return mockLoad();
  F.status = 'loading';
  try { apply(await call<RState>('fn_load', { letter: S.drive.letter, dir: F.dir })); } catch (e) { F.status = 'error'; F.err = String(e); }
}
/** gỡ hết font đã nạp (trước khi tháo, hoặc bấm Gỡ hết) */
export async function unloadFonts(why: 'user' | 'eject' = 'user') {
  if (!isTauri) { if (F.count) await wait(why === 'eject' ? 0 : 300); F.count = 0; F.fams = []; F.status = F.on || why === 'user' ? 'unloaded' : 'off'; return; }
  try { apply(await call<RState>('fn_unload')); } catch (e) { F.err = String(e); }
}
export async function setFontsOn(on: boolean) {
  F.on = on; persist();
  if (isTauri) { if (on && S.drive) F.status = 'loading'; apply(await call<RState>('fn_set', { on, dir: F.dir })); return; }   // Rust tự nạp / gỡ
  if (on) await loadFonts(); else { await unloadFonts(); F.status = 'off'; }
}
export async function setFontDir(dir: string) {
  F.dir = dir.replace(/^[A-Za-z]:\\?/, '').replace(/^\\+|\\+$/g, '') || 'Fonts'; persist();
  if (isTauri) { if (F.on && S.drive) F.status = 'loading'; apply(await call<RState>('fn_set', { on: F.on, dir: F.dir })); return; }
  if (F.on) await loadFonts();
}
/** mở thư mục font trong Explorer (chưa có thì Rust tạo) */
export async function openFontDir() { if (isTauri && S.drive) call('fn_open', { letter: S.drive.letter, dir: F.dir }); }

/** cắm / rút ổ → tự nạp / dọn trạng thái (gọi từ Main mỗi khi S.drive đổi) */
let lastLetter: string | null = null;
export function syncFontsDrive() {
  const L = S.drive?.letter ?? null;
  if (L === lastLetter) return;
  lastLetter = L;
  if (isTauri) { call<RState>('fn_state').then(apply); return; }   // exe: Rust tự nạp khi cắm ổ (kể cả lúc cửa sổ đóng)
  if (!L) { F.count = 0; F.fams = []; F.status = 'nodrive'; return; }
  if (!F.on) { F.status = 'off'; return; }
  loadFonts();
}
if (isTauri) import('@tauri-apps/api/event').then(({ listen }) => listen<RState>('fonts', e => apply(e.payload)));
