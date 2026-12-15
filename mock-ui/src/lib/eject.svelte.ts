import { ask, choose } from './dlg.svelte';
import { B, ready as bkReady, runBackup } from './backup.svelte';
import { M, outFiles, outProjects, outBytes, fsz, recheckMedia, collectMedia } from './media.svelte';
import { F, unloadFonts, loadFonts } from './fonts.svelte';
// Luồng tháo ổ — giai đoạn 3.
// - Trong exe (Tauri): Rust giữ trạng thái (src-tauri/src/eject.rs), gửi event `eject` cho cả cửa sổ chính lẫn khay.
// - Mở bằng trình duyệt: giả lập y hệt bản phác đã duyệt (demo/index.html) để chỉnh giao diện.
import { S, isTauri, mockCtl } from './state.svelte';

export type Phase = 'live' | 'ejecting' | 'done' | 'reconnecting';
export type Blocker = {
  id: string; pid?: number; name: string; short: string; bg: string; fg: string; why: string; files: string; act: string;
  write: number; kind?: string; busy?: boolean; resolved?: boolean; gone?: boolean; stuck?: boolean; msg?: string;
  /** giả lập: đóng lịch sự không được, hiện câu này + Buộc tắt */ simStuck?: string;
  /** đường dẫn đầu tiên (bấm để mở trong Explorer) */ path?: string;
  /** tiến trình nền này do app nào mở (vd Claude) */ parent?: string;
};
export type Step = { t: string; st: '' | 'run' | 'ok' | 'err' };

// 09/12: dữ liệu giả bám lần quét THẬT ổ E: ở máy công ty — Claude theo dõi 3179 thư mục của phiên Code,
// các tiến trình con (node/Vite, esbuild, bash, cargo…) trước bị gộp vào dòng Claude nên không tắt riêng được.
// kind: 'app' có cửa sổ · 'explorer' · 'host' (Claude / VS Code: ✕ chỉ thu xuống khay) · 'tool' (tiến trình nền dòng lệnh, TỰ TẮT khi trượt) · 'bg' (helper không cửa sổ)
const START: Blocker[] = [
  { id: 'pr', name: 'Adobe Premiere Pro', short: 'Pr', bg: '#2a1a4a', fg: '#c8a6ff', why: 'đang ghi media cache', files: 'G:\\Projects\\vlog_hanoi\\vlog_hanoi_v3.prproj  +3 file', act: 'Lưu & đóng', write: 1 },
  { id: 'ps', name: 'Adobe Photoshop', short: 'Ps', bg: '#0f2a44', fg: '#6cc4ff', why: 'mở 2 file', files: 'G:\\Design\\poster_tet\\poster_A2.psd  +1 file', act: 'Lưu & đóng', write: 0.4 },
  { id: 'ex', name: 'File Explorer', short: 'Ex', bg: '#33290f', fg: '#ffd166', why: 'đang mở thư mục', files: 'G:\\Design\\poster_tet', act: 'Đóng cửa sổ', write: 0, kind: 'explorer' },
  { id: 'cl', name: 'Claude', short: 'Cl', bg: '#3a1a22', fg: '#ff9db0', why: 'phiên Code đang mở trong ổ · theo dõi 3179 thư mục', files: 'G:\\DỰ ÁN CLAUDE\\S.ynk', act: 'Thoát hẳn', write: 0, kind: 'host' },
  { id: 'nd', name: 'node', short: 'nd', bg: '#1d2230', fg: '#9aa7c7', why: 'Vite — server xem trước', files: 'G:\\DỰ ÁN CLAUDE\\S.ynk\\app', act: 'Tắt', write: 0, kind: 'tool', parent: 'Claude' },
  { id: 'eb', name: 'esbuild', short: 'eb', bg: '#1d2230', fg: '#9aa7c7', why: 'chạy từ ổ', files: 'G:\\DỰ ÁN CLAUDE\\S.ynk\\app\\node_modules', act: 'Tắt', write: 0, kind: 'tool', parent: 'Claude' },
  { id: 'b1', name: 'bash', short: 'sh', bg: '#1d2230', fg: '#9aa7c7', why: 'đang ở thư mục trên ổ · 2 tiến trình', files: 'G:\\DỰ ÁN CLAUDE\\S.ynk\\app-rs', act: 'Tắt', write: 0, kind: 'tool', parent: 'Claude' },
  { id: 'cg', name: 'cargo', short: 'cg', bg: '#1d2230', fg: '#9aa7c7', why: 'đang build', files: 'G:\\DỰ ÁN CLAUDE\\S.ynk\\app-rs', act: 'Tắt', write: 0.2, kind: 'tool', parent: 'Claude' },
  { id: 'ix', name: 'Windows Search', short: 'Ws', bg: '#1d2230', fg: '#9aa7c7', why: 'đang lập chỉ mục', files: 'G:\\Footage\\2026-12-03\\*.mp4', act: 'Tạm dừng', write: 0.1, kind: 'bg' },
  { id: 'cp', name: 'Adobe Crash Processor', short: 'Cp', bg: '#1d2230', fg: '#9aa7c7', why: 'chạy từ ổ', files: 'G:\\Adobe\\Crash Processor.exe', act: 'Đóng', write: 0, kind: 'bg' },
];

for (const b of START) b.path ??= b.files.replace(/\s+\+\d+ (file|mục)$/, '');

export const E = $state({
  sim: !isTauri,
  phase: 'live' as Phase,
  blockers: (isTauri ? [] : START.map(b => ({ ...b }))) as Blocker[],
  steps: [] as Step[], stepsShow: false,
  ejText: 'Trượt để tháo', blockedFlash: 0, nudge: 0,
  /** câu báo tạm (bị chặn…) */ note: '',
  /** lỗi/ lý do từ Windows — giữ tới lần thử sau */ err: '',
  scanned: !isTauri, scanning: false, denied: 0, selfOnDrive: false,
  /** đang chạy "Đóng tất cả" */ closingAll: false,
  /** lần trượt gần nhất đã tự tắt những gì (hiện 1 dòng cho biết) */ cleaned: [] as string[],
  /** đang tự dọn trước khi tháo */ cleaning: false,
  letter: null as string | null, name: '',
});

export const active = () => E.blockers.filter(b => !b.resolved);
/** tiến trình nền dòng lệnh (node, esbuild, bash, git, cargo, python…): không chặn — trượt là tự tắt */
export const isTool = (b: Blocker) => b.kind === 'tool';
/** app thật sự cần người dùng để ý (không tính tiến trình nền tự tắt) */
export const blocking = () => active().filter(b => !isTool(b));
const wait = (ms: number) => new Promise(r => setTimeout(r, ms));
const curLetter = () => S.drive?.letter ?? E.letter ?? 'G';

/** trạng thái thẻ ổ: chữ trên viên + lớp màu */
export function pillOf(): { cls: string; txt: string } {
  if (E.phase === 'done') return { cls: 'ok', txt: 'Có thể rút cáp' };
  if (E.phase === 'ejecting') return { cls: 'warn blink', txt: 'Đang tháo…' };
  if (E.phase === 'reconnecting') return { cls: 'warn blink', txt: 'Đang kết nối lại…' };
  if (!S.drive) return { cls: 'idle', txt: 'Chưa cắm ổ' };
  if (S.speed > 2) return { cls: 'warn blink', txt: 'Đang ghi' };
  const n = active().length;
  if (n) return { cls: 'bad', txt: `Bị giữ bởi ${n} app` };
  if (!E.scanned) return { cls: 'idle', txt: 'Đang kiểm tra…' };
  return { cls: 'ok', txt: 'Sẵn sàng tháo' };
}

/* ============================ bản thật (Tauri) ============================ */
type RBlk = { pid: number; pids: number[]; exe: string; name: string; why: string; paths: string[]; kind: string; files: number; closing: boolean; stuck: boolean; msg: string };
type RState = {
  phase: Phase; letter: string | null; name: string; steps: Step[]; steps_show: boolean; note: string; blockers: RBlk[];
  scanning: boolean; scanned: boolean; denied: number; scan_ms: number; self_on_drive: boolean; blocked: number; closing_all: boolean;
};
const PAL = [['#2a1a4a', '#c8a6ff'], ['#0f2a44', '#6cc4ff'], ['#33290f', '#ffd166'], ['#12301f', '#7ee2a0'], ['#3a1a22', '#ff9db0'], ['#1d2230', '#9aa7c7']];
const hash = (s: string) => [...s].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);
function initials(n: string) {
  const w = n.replace(/^(Microsoft|Adobe|Windows|Google)\s+/i, '').split(/[\s._-]+/).filter(Boolean);
  return ((w[0]?.[0] ?? '?') + (w[1]?.[0] ?? w[0]?.[1] ?? '')).replace(/^(.)(.)$/, (_, a, b) => a.toUpperCase() + b.toLowerCase());
}
function toUi(b: RBlk): Blocker {
  const [bg, fg] = b.kind === 'explorer' ? PAL[2] : PAL[hash(b.exe) % PAL.length];
  const more = b.paths.length > 1 ? `  +${b.paths.length - 1} mục` : '';
  return {
    id: String(b.pid), pid: b.pid, name: b.name, short: b.kind === 'explorer' ? 'Ex' : initials(b.name), bg, fg,
    why: b.why, files: (b.paths[0] ?? '') + more, path: b.paths[0], kind: b.kind, write: b.files > 0 ? 1 : 0,
    act: b.kind === 'explorer' ? 'Đóng cửa sổ' : b.kind === 'console' || b.kind === 'bg' ? 'Đóng' : 'Lưu & đóng',
    busy: b.closing, stuck: b.stuck, msg: b.msg,
  };
}
let lastBlocked = -1;
function apply(s: RState) {
  E.phase = s.phase; E.steps = s.steps; E.stepsShow = s.steps_show; E.err = s.note;
  E.blockers = s.blockers.map(toUi);
  E.scanned = s.scanned; E.scanning = s.scanning; E.denied = s.denied; E.selfOnDrive = s.self_on_drive; E.closingAll = s.closing_all;
  E.letter = s.letter; E.name = s.name;
  E.ejText = s.phase === 'ejecting' ? 'Đang tháo…' : s.phase === 'done' ? 'Đã ngắt · rút cáp' : s.phase === 'reconnecting' ? 'Đang kết nối…' : E.ejText.startsWith('Bị chặn') ? E.ejText : 'Trượt để tháo';
  if (lastBlocked >= 0 && s.blocked > lastBlocked) flashBlocked(active().length || 0);
  lastBlocked = s.blocked;
}
async function call(cmd: string, args: Record<string, unknown> = {}) {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke(cmd, args);
}
let startedReal = false;
export async function startEject() {
  if (!isTauri || startedReal) return; startedReal = true;
  const { listen } = await import('@tauri-apps/api/event');
  await listen<RState>('eject', e => apply(e.payload));
  apply((await call('ej_state')) as RState);
  // quét app giữ ổ mỗi 4 s khi cửa sổ đang hiện (Rust bỏ qua nếu đang quét / đang tháo)
  const tick = () => { if (document.visibilityState === 'visible' && E.phase === 'live' && S.target) call('ej_scan', { letter: S.target }); };
  setTimeout(tick, 800); setInterval(tick, 4000);
  document.addEventListener('visibilitychange', tick);
}

/* ============================ thao tác (2 chế độ) ============================ */
export async function resolve(id: string) {
  const b = E.blockers.find(x => x.id === id); if (!b || b.resolved || b.busy) return;
  if (!E.sim) { b.busy = true; call('ej_close', { letter: curLetter(), pid: b.pid }); return; }
  b.busy = true; b.msg = ''; await wait(650);
  if (b.simStuck) { await wait(1800); b.busy = false; b.stuck = true; b.msg = b.simStuck; return; }
  b.busy = false; b.resolved = true; syncMock();
  await wait(1400); b.gone = true;
}
export async function kill(id: string) {
  const b = E.blockers.find(x => x.id === id); if (!b) return;
  const host = b.kind === 'host', tool = isTool(b);
  if (!tool && !(await ask(host
    ? { title: `Thoát hẳn ${b.name}?`, body: `${b.name} đang mở phiên trong ổ — ✕ chỉ thu xuống khay nên ổ vẫn bị giữ. Cuộc trò chuyện đã lưu; việc đang chạy dở sẽ dừng.`, ok: 'Thoát hẳn', danger: true }
    : { title: `Buộc tắt ${b.name}?`, body: 'Phần chưa lưu trong app sẽ mất. Chỉ dùng khi app treo hoặc không tự đóng được.', ok: 'Buộc tắt', danger: true }))) return;
  if (!E.sim) { b.busy = true; call('ej_kill', { letter: curLetter(), pid: b.pid }); return; }
  b.resolved = true; syncMock(); setTimeout(() => (b.gone = true), 1400);
}
/** tắt hết tiến trình nền ngay (không hỏi) */
export async function killTools() {
  const t = active().filter(isTool); if (!t.length) return;
  if (!E.sim) { t.forEach(b => call('ej_kill', { letter: curLetter(), pid: b.pid })); return; }
  t.forEach(b => (b.busy = true)); await wait(400);
  E.cleaned = t.map(b => b.name);
  t.forEach(b => { b.busy = false; b.resolved = true; }); syncMock();
  setTimeout(() => t.forEach(b => (b.gone = true)), 1400);
}
/** Bấm tên app được không (có cửa sổ để đưa lên) */
export const canFocus = (b: Blocker) => b.kind !== 'bg' && b.kind !== 'explorer' && !b.resolved;
/** Bấm tên app: đưa cửa sổ app lên trước. Trả câu báo cho toast. */
export async function focusApp(id: string): Promise<string> {
  const b = E.blockers.find(x => x.id === id); if (!b) return '';
  if (E.sim) return `Demo: đưa cửa sổ ${b.name} lên trước để bạn tự lưu`;
  const ok = (await call('ej_focus', { pid: b.pid })) as boolean;
  return ok ? '' : `${b.name} không có cửa sổ để mở`;
}
/** Bấm đường dẫn: mở Explorer chọn sẵn file. */
export async function revealPath(id: string): Promise<string> {
  const b = E.blockers.find(x => x.id === id); if (!b?.path) return '';
  if (E.sim) return `Demo: mở Explorer tại ${b.path}`;
  try { await call('ej_reveal', { path: b.path }); return ''; } catch (e) { return String(e); }
}

/** Lưu & đóng tất cả: chỉ đóng lịch sự, không buộc tắt */
export function closeAll() { active().filter(b => !b.stuck && !b.busy).forEach((b, i) => setTimeout(() => resolve(b.id), 300 + i * 350)); }

/** Đóng tất cả: hỏi 1 lần → đóng lịch sự mọi app, helper không cửa sổ tắt ngay, còn sót sau 8 s thì buộc tắt. */
export async function closeAllForce() {
  const list = active(); if (!list.length || E.closingAll) return;
  // (danh sách tên hiện trong hộp thoại)
  if (!(await ask({ title: `Đóng tất cả ${list.length} app đang giữ ổ?`, list: list.map(b => b.name),
    body: 'S.ynk bấm ✕ cho từng app (app tự hỏi lưu). App nào chưa thoát sau 8 giây sẽ bị buộc tắt — phần chưa lưu sẽ mất.\nExplorer chỉ đóng cửa sổ thư mục, không bị tắt.',
    ok: 'Đóng tất cả', danger: true }))) return;
  if (!E.sim) { E.closingAll = true; call('ej_close_all', { letter: curLetter() }); return; }
  E.closingAll = true;
  list.forEach(b => { b.busy = true; b.msg = ''; });
  await wait(900);
  // helper không cửa sổ / app tự đóng được → nhả ngay
  for (const b of list) if (!b.simStuck && !b.resolved) { b.busy = false; b.resolved = true; b.msg = b.kind === 'bg' ? 'Tiến trình chạy nền (không có cửa sổ) — đã tắt' : ''; }
  syncMock();
  await wait(2200);
  // còn sót (thu xuống khay, dòng lệnh không thoát) → buộc tắt
  for (const b of list) if (!b.resolved) { b.busy = false; b.resolved = true; b.msg = 'Không tự đóng sau 8 giây — đã buộc tắt'; }
  syncMock(); E.closingAll = false;
  await wait(1400); list.forEach(b => (b.gone = true));
}
/** Quét lại (giả lập: mở lại các app để chơi lại từ đầu) */
export function rescan() {
  if (!E.sim) { if (S.target) call('ej_scan', { letter: S.target }); return; }
  if (E.phase === 'live' && !active().length) { E.blockers = START.map(b => ({ ...b })); E.cleaned = []; E.note = ''; syncMock(); }
}
function syncMock() { mockCtl.holdWrite = E.blockers.some(b => !b.resolved && b.write > 0.3); }

function flashBlocked(n: number) {
  E.blockedFlash++;
  E.ejText = n ? `Bị chặn · ${n} app` : 'Bị chặn';
  E.note = n ? `Bị chặn: ${active().map(b => b.name).join(', ')}` : (E.err || 'Windows từ chối tháo');
  setTimeout(() => { if (E.phase === 'live') { E.ejText = 'Trượt để tháo'; E.note = ''; } }, 1800);
}

/** 09/12 (người dùng chốt) — Trượt = tự dọn rồi tháo:
 *  1. tiến trình nền (node, esbuild, bash, git, cargo, python…) + helper không cửa sổ: tắt luôn, không hỏi, ghi lại tên;
 *  2. Claude / VS Code ("host": ✕ chỉ thu xuống khay, theo dõi cả thư mục dự án): hỏi 1 lần "Thoát hẳn";
 *  3. app có cửa sổ + Explorer: đóng lịch sự (app tự hỏi lưu), chờ tối đa 8 s;
 *  còn app chưa đóng → dừng, báo tên, để người dùng lưu rồi trượt lại hoặc Buộc tắt. */
async function autoClean(): Promise<boolean> {
  const list = active(); if (!list.length) return true;
  const hosts = list.filter(b => b.kind === 'host');
  if (hosts.length) {
    const h = hosts[0];
    const ok = await ask({
      title: `Thoát hẳn ${hosts.map(x => x.name).join(', ')} để tháo ổ?`,
      body: `${h.name} đang mở phiên làm việc trong ổ (${h.files.replace(/\s+\+\d+ (file|mục)$/, '')}) và theo dõi mọi thư mục trong đó. Bấm ✕ chỉ thu xuống khay nên ổ vẫn bị giữ.
Cuộc trò chuyện đã lưu sẵn — cắm ổ lại rồi mở ${h.name} là làm tiếp được. Việc đang chạy dở trong phiên sẽ dừng.`,
      ok: 'Thoát hẳn & tháo', cancel: 'Huỷ', danger: true,
    });
    if (!ok) return false;
  }
  E.cleaning = true; E.ejText = 'Đang dọn…'; E.cleaned = [];
  const quiet = list.filter(b => isTool(b) || b.kind === 'bg' || b.kind === 'host');
  const polite = list.filter(b => !quiet.includes(b));
  // 1 + 2: tắt im lặng
  for (const b of quiet) { b.busy = true; b.msg = ''; }
  await wait(500);
  for (const b of quiet) {
    b.busy = false; b.resolved = true;
    b.msg = b.kind === 'host' ? 'Đã thoát hẳn' : b.id === 'ix' ? 'Đã tạm dừng lập chỉ mục' : 'Tiến trình nền — đã tắt';
    if (b.id !== 'ix') E.cleaned.push(b.name + (b.kind === 'host' ? ' (thoát hẳn)' : b.why.startsWith('Vite') ? ' (Vite)' : ''));
  }
  syncMock();
  // 3: đóng lịch sự, chờ tối đa 8 s
  polite.forEach(b => resolve(b.id));
  const t0 = performance.now();
  while (performance.now() - t0 < 8000 && polite.some(b => !b.resolved && !b.stuck)) await wait(200);
  setTimeout(() => list.filter(b => b.resolved).forEach(b => (b.gone = true)), 1400);
  E.cleaning = false; E.ejText = 'Trượt để tháo';
  const left = polite.filter(b => !b.resolved);
  if (left.length) { flashBlocked(left.length); E.note = `Còn ${left.map(b => b.name).join(', ')} chưa đóng — lưu rồi trượt lại, hoặc Buộc tắt`; return false; }
  return true;
}

export async function tryEject() {
  if (E.phase !== 'live' || E.cleaning) return;
  if (active().length) {
    if (!E.sim) { flashBlocked(active().length); return; }   // bản Rust: ej_clean (chưa port, chờ duyệt web)
    if (!(await autoClean())) return;
  }
  // 0.9: dự án Premiere còn dùng file ngoài ổ → hỏi Gom trước / Vẫn tháo (Esc = huỷ, không tháo)
  await recheckMedia();   // chỉ đọc lại các dự án đã biết (nhanh)
  const outs = outFiles();
  if (outs.length) {
    const ps = outProjects();
    const v = await choose({
      title: `${ps.length} dự án Premiere còn ${outs.length} file ngoài ổ`,
      list: ps.map(p => `${p.name} — ${p.files.filter(f => f.state === 'out').length} file`),
      body: 'Về máy kia mở sẽ báo Media Offline. Gom trước = chép các file đó vào ổ (thư mục _media-ngoai cạnh dự án), chép xong S.ynk tự tháo.',
      ok: `Gom trước · ${fsz(outBytes())}`, alt: 'Vẫn tháo', cancel: 'Huỷ',
    });
    if (v === 'cancel') return;
    if (v === 'ok') {
      M.open = true;
      if (!(await collectMedia())) return;
      await new Promise(r => setTimeout(r, 900));
      M.open = false;
      if (E.phase !== 'live' || active().length) return;
    }
  }
  // 0.9 A3: tự sao lưu trước khi tháo (dải tiến độ trên card: Bỏ qua = tháo luôn, Huỷ tháo = dừng)
  if (B.on && bkReady()) {
    B.forEject = true; E.ejText = 'Đang sao lưu…';
    const r = await runBackup();
    B.forEject = false; E.ejText = 'Trượt để tháo';
    if (r === 'cancelled' && !B.skipOnce) return;
    if (r === 'error' && !(await ask({ title: 'Sao lưu chưa xong', body: `${B.err}
Vẫn tháo ổ? Phần đã chép vẫn giữ ở nơi lưu.`, ok: 'Vẫn tháo', cancel: 'Huỷ' }))) return;
    if (E.phase !== 'live' || active().length) return;
  }
  if (!E.sim) { if (S.target) { E.err = ''; call('ej_eject', { letter: S.target }); } return; }
  runEject();
}

/* ---------- giả lập ---------- */
async function runSteps(list: string[], durs: number[], onStep?: (i: number) => void) {
  E.steps = list.map(t => ({ t, st: '' })); E.stepsShow = true;
  for (let i = 0; i < list.length; i++) {
    if (i > 0) E.steps[i - 1].st = 'ok';
    if (i === list.length - 1) { E.steps[i].st = 'ok'; break; }
    E.steps[i].st = 'run'; onStep?.(i);
    await wait(durs[i]);
  }
  setTimeout(() => (E.stepsShow = false), 2400);
}
async function runEject() {
  const L = curLetter();
  E.letter = L; E.name = S.drive?.product || S.drive?.label || '';
  E.phase = 'ejecting'; S.view = 'ssd'; E.ejText = 'Đang tháo…'; mockCtl.phase = 'ejecting';
  const nf = F.count;   // 0.9: font nạp từ ổ phải gỡ trước, không thì Windows giữ file font → ổ không khoá được
  await runSteps([...(nf ? [`Gỡ ${nf} font tạm của ổ`] : []), 'Ghi nốt bộ nhớ đệm xuống ổ', 'Kiểm tra lại app giữ file', `Khoá & gỡ volume ${L}:`, 'Ngắt thiết bị USB', 'Có thể rút cáp'],
    [...(nf ? [600] : []), 900, 600, 800, 700], i => { if (nf && i === 0) unloadFonts('eject'); if (i === (nf ? 1 : 0)) mockCtl.flushAt = performance.now(); });
  E.phase = 'done'; mockCtl.phase = 'done'; E.ejText = 'Đã ngắt · rút cáp';
}

export function nudgeReconnect() { E.nudge++; }

export async function reconnect() {
  if (E.phase !== 'done') return;
  if (!E.sim) { call('ej_reconnect'); return; }
  const L = curLetter();
  E.phase = 'reconnecting'; mockCtl.phase = 'reconnecting'; S.view = 'ssd'; E.ejText = 'Đang kết nối…';
  await runSteps(['Bật lại cổng USB của ổ (không cần rút cáp)', 'Chờ Windows nhận ổ', `Trả lại chữ ${L}: (như trước)`, 'Kiểm tra cờ lỗi ổ: sạch', `Đã kết nối lại · ${L}: sẵn sàng`],
    [900, 900, 700, 600]);
  E.phase = 'live'; mockCtl.phase = 'live'; E.ejText = 'Trượt để tháo';
  if (F.on) loadFonts();   // 0.9: cắm lại → nạp lại font của ổ
}

syncMock();
