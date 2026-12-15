// 0.9 — Sao lưu nhanh trước khi rút (A3). Chọn 1–3 thư mục trên ổ + nơi lưu (ổ C / ổ khác / NAS).
// Bản soi gương KHÔNG xoá: đích giữ cùng cây thư mục, chỉ chép file mới / đã sửa (so ngày sửa + dung lượng); file xoá trên ổ vẫn còn ở đích.
// Tự sao lưu khi trượt tháo (bật/tắt), chip trên card ổ (bấm = sao lưu ngay), mục trong Cài đặt.
// Exe: Rust backup.rs (bk_state / bk_set / bk_pick_src / bk_pick_dest / bk_run / bk_cancel / bk_open, event `backup`). Trình duyệt: giả lập.
import { S, isTauri } from './state.svelte';
import { say } from './dlg.svelte';

export type BStatus = 'idle' | 'scanning' | 'copying' | 'done' | 'cancelled' | 'error';
export type BLast = { at: number; copied: number; bytes: number; same: number; failed: number; ms: number };
export const B = $state({
  on: true,                          // tự sao lưu khi trượt tháo
  sources: [] as string[],           // thư mục tương đối trên ổ (theo ổ, không theo chữ cái)
  dest: '',                          // nơi lưu tuyệt đối; '' = mặc định
  status: 'idle' as BStatus,
  prog: { done: 0, total: 0, bytes: 0, totalBytes: 0, cur: '', seen: 0 },
  last: null as BLast | null,
  err: '',
  skipOnce: false,                   // bấm "Bỏ qua" lúc đang sao lưu trước khi tháo
  defRoot: 'C:\\Users\\User\\S.ynk Sao lưu',   // exe: Rust gửi %USERPROFILE%\S.ynk Sao lưu
  forEject: false,                  // đang sao lưu vì trượt tháo (dải hiện nút Bỏ qua / Huỷ tháo)
});

export const MAX_SRC = 3;
export const busy = () => B.status === 'scanning' || B.status === 'copying';
export const ready = () => B.sources.length > 0;
export const defaultDest = () => `${B.defRoot}\\${(S.drive?.label || '').replace(/[<>:"/\\|?*]/g, '').trim() || 'O ' + (S.drive?.letter ?? '')}`;
export const destOf = () => B.dest || defaultDest();
export const pct = () => B.prog.totalBytes ? Math.min(100, Math.round((B.prog.bytes / B.prog.totalBytes) * 100)) : 0;
export const fsz = (b: number) => b <= 0 ? '0 MB' : b >= 1e9 ? (b / 1e9).toFixed(1).replace('.', ',') + ' GB' : b >= 1e6 ? Math.round(b / 1e6) + ' MB' : Math.max(1, Math.round(b / 1e3)) + ' KB';
export function ago(t: number) {
  const m = (Date.now() - t) / 60e3;
  return m < 1 ? 'vừa xong' : m < 60 ? `${Math.round(m)} phút trước` : m < 1440 ? `${Math.round(m / 60)} giờ trước` : `${Math.round(m / 1440)} ngày trước`;
}

async function call<T>(cmd: string, args?: unknown): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args as any);
}

/* ---------- lưu cài đặt (giả lập: localStorage; exe: chup.txt qua Rust) ---------- */
const KEY = 'synk.backup';
function save() { if (!isTauri) localStorage.setItem(KEY, JSON.stringify({ on: B.on, sources: B.sources, dest: B.dest, last: B.last })); }
if (!isTauri) {
  try { const o = JSON.parse(localStorage.getItem(KEY) || 'null'); if (o) Object.assign(B, o); else { B.sources = ['DỰ ÁN CLAUDE', 'Projects']; B.last = { at: Date.now() - 2 * 3600e3, copied: 37, bytes: 1.24e9, same: 3120, failed: 0, ms: 41e3 }; } } catch { /* bỏ */ }
}

type RState = { on: boolean; sources: string[]; dest: string; defRoot: string; last: BLast | null; status: BStatus; err: string };
function apply(r: RState) { B.defRoot = r.defRoot; B.on = r.on; B.sources = r.sources; B.dest = r.dest; B.last = r.last; if (!busy()) { B.status = r.status; B.err = r.err; } }
if (isTauri) {
  import('@tauri-apps/api/event').then(({ listen }) => {
    listen<{ status: BStatus; done: number; total: number; bytes: number; totalBytes: number; cur: string; seen: number }>('backup', e => {
      const p = e.payload; B.status = p.status;
      B.prog = { done: p.done, total: p.total, bytes: p.bytes, totalBytes: p.totalBytes, cur: p.cur, seen: p.seen };
    });
  });
  call<RState>('bk_state').then(apply).catch(() => {});
}

export async function setBackupOn(v: boolean) { if (isTauri) { apply(await call<RState>('bk_set', { on: v, sources: B.sources, dest: B.dest })); return; } B.on = v; save(); }
export async function removeSource(i: number) {
  const s = B.sources.filter((_, k) => k !== i);
  if (isTauri) { apply(await call<RState>('bk_set', { on: B.on, sources: s, dest: B.dest })); return; }
  B.sources = s; save();
}
const MOCK_DIRS = ['DỰ ÁN CLAUDE', 'Projects', 'Design\\poster_tet', 'Footage\\2026-12'];
export async function addSource() {
  if (B.sources.length >= MAX_SRC || !S.drive) return;
  if (isTauri) { try { apply(await call<RState>('bk_pick_src', { letter: S.drive.letter })); } catch (e) { say({ title: 'Không thêm được thư mục', body: String(e) }); } return; }
  const n = MOCK_DIRS.find(d => !B.sources.includes(d)); if (n) { B.sources = [...B.sources, n]; save(); }
}
export async function pickDest() {
  if (isTauri) { try { apply(await call<RState>('bk_pick_dest', { letter: S.drive?.letter ?? null })); } catch (e) { say({ title: 'Không đổi được nơi lưu', body: String(e) }); } return; }
  B.dest = B.dest ? '' : '\\\\NAS\\backup\\T7'; save();
}
export async function openDest() {
  if (!isTauri) return;
  try { await call('bk_open', { letter: S.drive?.letter ?? null, label: S.drive?.label ?? null }); }
  catch (e) { say({ title: 'Không mở được nơi lưu', body: String(e) }); }
}

/* ---------- chạy ---------- */
const wait = (ms: number) => new Promise(r => setTimeout(r, ms));
let cancelReq = false;
/** sao lưu ngay. Trả 'ok' | 'cancelled' | 'error' | 'skip' (chưa đặt thư mục / không có ổ) */
export async function runBackup(): Promise<'ok' | 'cancelled' | 'error' | 'skip'> {
  if (!S.drive || !ready()) return 'skip';
  if (busy()) return 'skip';
  B.err = ''; B.skipOnce = false; cancelReq = false;
  B.status = 'scanning'; B.prog = { done: 0, total: 0, bytes: 0, totalBytes: 0, cur: '', seen: 0 };
  if (isTauri) {
    try { const r = await call<BLast>('bk_run', { letter: S.drive.letter, label: S.drive.label || null }); B.last = r; B.status = 'done'; return 'ok'; }
    catch (e) { const s = String(e); if (s.includes('huỷ')) { B.status = 'cancelled'; return 'cancelled'; } B.status = 'error'; B.err = s; return 'error'; }
  }
  // giả lập: đi cây thư mục (đếm file) rồi chép file đổi
  const t0 = Date.now();
  for (let i = 0; i < 12; i++) { if (cancelReq) { B.status = 'cancelled'; return 'cancelled'; } await wait(90); B.prog.seen += 287; B.prog.cur = B.sources[i % B.sources.length]; }
  const files = [['DỰ ÁN CLAUDE\\S.ynk\\app\\src\\lib\\backup.svelte.ts', 0.01], ['Projects\\vlog_hanoi\\vlog_hanoi_v3.prproj', 4], ['Projects\\vlog_hanoi\\_media-ngoai\\drone_hoankiem_4k.mp4', 1840], ['Projects\\vlog_hanoi\\export\\vlog_v3_draft.mp4', 620], ['DỰ ÁN CLAUDE\\S.ynk\\TIEP-TUC.md', 0.05]] as const;
  B.status = 'copying'; B.prog.total = files.length; B.prog.totalBytes = files.reduce((a, f) => a + f[1] * 1e6, 0);
  for (const [p, mb] of files) {
    B.prog.cur = p;
    const steps = Math.max(1, Math.round(mb / 200));
    for (let k = 0; k < steps; k++) { if (cancelReq) { B.status = 'cancelled'; return 'cancelled'; } await wait(160); B.prog.bytes += (mb * 1e6) / steps; }
    B.prog.done++;
  }
  B.last = { at: Date.now(), copied: files.length, bytes: B.prog.totalBytes, same: B.prog.seen - files.length, failed: 0, ms: Date.now() - t0 };
  B.status = 'done'; save();
  return 'ok';
}
export async function cancelBackup() { cancelReq = true; if (isTauri) await call('bk_cancel'); }
