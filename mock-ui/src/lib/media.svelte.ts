// 0.9 — Kiểm tra media trước khi về (Premiere). Quét .prproj sửa trong 14 ngày trên ổ USB, tìm file media nằm NGOÀI ổ
// (về máy kia sẽ "Media Offline"). Gom = chép vào <thư mục dự án>\_media-ngoai\ (bản gốc giữ nguyên, không sửa .prproj).
// Exe: Rust media.rs (mc_scan / mc_collect, event `media`). Trình duyệt: giả lập để chỉnh giao diện.
import { S, isTauri } from './state.svelte';

export type MFile = { path: string; size: number; state: 'out' | 'missing' | 'copied'; pick: boolean };
export type Proj = { name: string; path: string; modified: number; total: number; files: MFile[] };
export const M = $state({
  status: 'idle' as 'idle' | 'scanning' | 'done' | 'error' | 'collecting',
  at: 0,
  scanned: 0,              // số .prproj đã xem
  projects: [] as Proj[],  // chỉ dự án có file ngoài ổ / mất file
  open: false,             // bảng chi tiết
  prog: { done: 0, total: 0, bytes: 0, totalBytes: 0, cur: '' },
  err: '',
  justCollected: 0,        // số file vừa gom (hiện hướng dẫn relink)
});

export const outFiles = () => M.projects.flatMap(p => p.files.filter(f => f.state === 'out'));
export const outBytes = () => outFiles().reduce((a, f) => a + f.size, 0);
export const outProjects = () => M.projects.filter(p => p.files.some(f => f.state === 'out'));
export const pickedFiles = () => outFiles().filter(f => f.pick);
export const fsz = (b: number) => b <= 0 ? '0 MB' : b >= 1e9 ? (b / 1e9).toFixed(1).replace('.', ',') + ' GB' : b >= 1e6 ? Math.round(b / 1e6) + ' MB' : Math.max(1, Math.round(b / 1e3)) + ' KB';
export const fileName = (p: string) => p.split('\\').pop() || p;
export const folderOf = (p: string) => p.slice(0, p.lastIndexOf('\\')) || p;

async function call<T>(cmd: string, args?: unknown): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args as any);
}

/* ---------- giả lập ---------- */
const wait = (ms: number) => new Promise(r => setTimeout(r, ms));
const MB = 1e6;
function mock(L: string): Proj[] {
  const f = (path: string, mb: number, state: MFile['state'] = 'out'): MFile => ({ path, size: mb * MB, state, pick: state === 'out' });
  return [
    { name: 'vlog_hanoi_v3.prproj', path: `${L}:\\Projects\\vlog_hanoi\\vlog_hanoi_v3.prproj`, modified: Date.now() - 2 * 3600e3, total: 46, files: [
      f('C:\\Users\\User\\Downloads\\drone_hoankiem_4k.mp4', 1840), f('C:\\Users\\User\\Downloads\\drone_hoankiem_2.mp4', 960),
      f('D:\\Music\\Epidemic\\lofi_morning_v2.wav', 52), f('D:\\Music\\Epidemic\\whoosh_pack_03.wav', 4),
      f('C:\\Users\\User\\Desktop\\logo_intro.mov', 210), f('C:\\Users\\User\\Pictures\\S.ynk\\S.ynk_2026-12-07_2210.png', 1),
      f('D:\\Footage\\2026-11-30\\C0021.MP4', 0, 'missing'),
    ] },
    { name: 'reel_tet_2027.prproj', path: `${L}:\\Projects\\reel_tet\\reel_tet_2027.prproj`, modified: Date.now() - 3 * 86400e3, total: 21, files: [
      f('D:\\Stock\\firework_slowmo.mp4', 320), f('D:\\Stock\\lantern_loop.mp4', 88), f('C:\\Users\\User\\Downloads\\font_preview.png', 1),
    ] },
    { name: 'SCCTLM_Foto 02.prproj', path: `${L}:\\PLUGIN\\SCCTLM_Foto\\SCCTLM_Foto 02.prproj`, modified: Date.now() - 5 * 86400e3, total: 364, files: [
      f('D:\\SOURCE VIDEO\\2026\\1014.mp4', 0, 'missing'), f('C:\\Users\\Admin\\Downloads\\SFX post-copy.MP4', 0, 'missing'),
    ] },
  ];
}

export async function scanMedia() {
  if (!S.drive || M.status === 'scanning' || M.status === 'collecting') return;
  M.status = 'scanning'; M.err = '';
  if (isTauri) {
    try { const r = await call<{ projects: Proj[]; scanned: number }>('mc_scan', { letter: S.drive.letter, days: 14 }); M.projects = r.projects; M.scanned = r.scanned; }
    catch (e) { M.status = 'error'; M.err = String(e); return; }
  } else { await wait(900); M.projects = mock(S.drive.letter); M.scanned = 5; }
  M.at = Date.now(); M.status = 'done';
}

/** soát nhanh các dự án đã biết (lúc trượt tháo: không đi lại cả ổ ~30 s). Giữ lựa chọn tick của người dùng. */
export async function recheckMedia() {
  if (!isTauri || !S.drive || !M.projects.length || M.status === 'scanning' || M.status === 'collecting') return;
  const unpicked = new Set(M.projects.flatMap(p => p.files.filter(f => f.state === 'out' && !f.pick).map(f => p.path + '|' + f.path)));
  try {
    const ps = await call<Proj[]>('mc_recheck', { letter: S.drive.letter, paths: M.projects.map(p => p.path) });
    for (const p of ps) for (const f of p.files) if (unpicked.has(p.path + '|' + f.path)) f.pick = false;
    M.projects = ps;
  } catch { /* giữ kết quả cũ */ }
}
/** dự án có việc cần làm (file ngoài ổ / đã gom) — dự án chỉ thiếu file (làm ở máy khác) tách riêng */
export const mainProjects = () => M.projects.filter(p => p.files.some(f => f.state !== 'missing'));
export const onlyMissing = () => M.projects.filter(p => p.files.every(f => f.state === 'missing'));

/** chép file đã chọn vào <dự án>\_media-ngoai\ ; xong trả true */
export async function collectMedia(): Promise<boolean> {
  const jobs = M.projects.flatMap(p => p.files.filter(f => f.state === 'out' && f.pick).map(f => ({ p, f })));
  if (!jobs.length) return true;
  M.status = 'collecting';
  M.prog = { done: 0, total: jobs.length, bytes: 0, totalBytes: jobs.reduce((a, j) => a + j.f.size, 0), cur: '' };
  if (isTauri) {
    try { await call('mc_collect', { jobs: jobs.map(j => ({ project: j.p.path, file: j.f.path })) }); }   // tiến độ qua event `media-prog`
    catch (e) { M.status = 'error'; M.err = String(e); return false; }
    for (const j of jobs) j.f.state = 'copied';
  } else {
    for (const j of jobs) {
      M.prog.cur = fileName(j.f.path);
      await wait(Math.min(900, 120 + j.f.size / MB / 3));
      j.f.state = 'copied'; M.prog.done++; M.prog.bytes += j.f.size;
    }
  }
  M.justCollected = jobs.length;
  M.status = 'done';
  return true;
}

/** cắm ổ → quét ngầm; rút → xoá kết quả */
let lastLetter: string | null = null;
export function syncMediaDrive() {
  const L = S.drive?.letter ?? null;
  if (L === lastLetter) return;
  lastLetter = L;
  M.projects = []; M.status = 'idle'; M.justCollected = 0;
  if (L) setTimeout(scanMedia, 1500);
}
if (isTauri) import('@tauri-apps/api/event').then(({ listen }) =>
  listen<{ done: number; bytes: number; cur: string }>('media-prog', e => { M.prog.done = e.payload.done; M.prog.bytes = e.payload.bytes; M.prog.cur = e.payload.cur; }));
