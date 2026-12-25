// Dữ liệu cho giao diện. Rust gửi event `metrics` mỗi 0,5 s (src-tauri/src/metrics.rs).
// Mở bằng trình duyệt thường (npm run dev, không có Tauri) → tự sinh dữ liệu giả để chỉnh giao diện.
import { C, clamp, clock, push as pushH } from './lcd';

const N = 60;                       // 60 điểm × 0,5 s = 30 s (Tốc độ Cao)
/** Tốc độ cập nhật biểu đồ (như Task Manager). Rust vẫn đo mỗi 0,5 s — số liệu, tháo ổ vẫn tức thời; chỉ biểu đồ thưa lại / đứng yên. */
export type Rate = 'cao' | 'thuong' | 'thap' | 'dung';
export const RATES: { id: Rate; label: string; every: number }[] = [
  { id: 'cao', label: 'Cao', every: 1 }, { id: 'thuong', label: 'Bình thường', every: 2 }, { id: 'thap', label: 'Thấp', every: 8 }, { id: 'dung', label: 'Đã tạm dừng', every: 0 }];
const savedRate = (typeof localStorage !== 'undefined' && localStorage.getItem('synk.rate')) as Rate | null;
export const UI = $state({ rate: (RATES.some(r => r.id === savedRate) ? savedRate : 'cao') as Rate });
export function setRate(r: Rate) {
  UI.rate = r; try { localStorage.setItem('synk.rate', r); } catch {}
  const e = RATES.find(x => x.id === r)!.every; if (e) clock.stepMs = 500 * e;
}
setRate(UI.rate);
/** 08/12: tốc độ sóng trên màn chấm (cửa sổ chính + khay) — số điểm hiện trên biểu đồ: ít điểm = sóng chạy nhanh, nhịp dày.
 *  Trục Y tự giãn theo dữ liệu đang hiện → sóng cao như biểu đồ trong bảng chi tiết. */
export const WAVES = [
  { pts: 60, label: 'Chậm', sec: 30 }, { pts: 44, label: 'Vừa', sec: 22 }, { pts: 32, label: 'Nhanh', sec: 16 },
  { pts: 22, label: 'Rất nhanh', sec: 11 }, { pts: 14, label: 'Tối đa', sec: 7 }];
// 09/12: người dùng muốn mặc định THẤP NHẤT (Chậm · 30 s = nhiều sóng nhất). Khoá lưu đổi synk.wave → synk.wave2 để bỏ mức cũ đã lưu.
const savedWave = typeof localStorage !== 'undefined' && localStorage.getItem('synk.wave2') != null ? Number(localStorage.getItem('synk.wave2')) : NaN;
export const WV = $state({ lv: savedWave >= 0 && savedWave < WAVES.length ? savedWave : 0 });
export function setWave(lv: number) { WV.lv = Math.max(0, Math.min(WAVES.length - 1, Math.round(lv))); try { localStorage.setItem('synk.wave2', String(WV.lv)); } catch {} }
export const wavePts = () => WAVES[WV.lv].pts;
let skip = 0;
const arr = () => new Array(N).fill(0);
export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export type Drive = { letter: string; label: string; fs: string; total: number; free: number; vendor: string; product: string; serial: string; bus: string; usb: boolean; system: boolean };
type Core = { eff: number; threads: number[] };
type Info = { cpu_name: string; threads: number; cores: Core[]; cpu_mhz: number; ram_total: number; gpu_name: string | null; vram_total: number | null; host: string; tick_ms: number };
type Gpu = { util: number; mem_util: number; enc: number; dec: number; temp: number | null; vram_used: number; power_w: number | null; clock_mhz: number | null; fan: number | null };
type Metrics = {
  cpu: number; threads: number[]; ram_used: number; ram_modified: number | null; ram_standby: number | null; gpu: Gpu | null;
  net_down: number; net_up: number; net_name: string; target: string | null; write: number; read: number; busy: number | null; dirty: number | null; drives: Drive[];
};

/** giá trị hiện tại — reactive (Svelte 5 $state). Nhiệt độ null = máy này không đọc được → hiện "—". */
export const S = $state({
  tick: 0, connected: false, info: null as Info | null,
  cpu: 0, cpuT: null as number | null, ghz: null as number | null,
  gpu: 0, gpuT: null as number | null, gpuX: null as Gpu | null,
  ram: 0, ramUsed: 0, ramTotal: 0, ramT: null as number | null, modMB: 0, standbyGB: 0,
  speed: 0, read: 0, dirty: 0, busy: 0, ssdT: null as number | null,
  netD: 0, netU: 0, netName: '', pchT: null as number | null,
  target: null as string | null, drive: null as Drive | null, drives: [] as Drive[],
  hybrid: false,
  view: 'cpu' as View, trayView: 'cpu' as View,   // 07/12: màn chấm cửa sổ chính mặc định CPU; 08/12: khay cũng mặc định CPU (người dùng chọn)
});
export type View = 'ssd' | 'cpu' | 'gpu' | 'ram' | 'net';

/** lịch sử + từng luồng: không reactive (canvas vẽ lại mỗi khung hình), đọc kèm S.tick khi cần cập nhật chữ */
export const H: Record<string, number[]> = {};
['cpu', 'cpuP', 'cpuE', 'gpu', 'ram', 'ramUseG', 'ramModG', 'ramCacheG', 'ssd', 'net', 'netU', 'rd', 'cpuT', 'gpuT', 'ramT', 'ssdT', 'pchT'].forEach(k => (H[k] = arr()));
export const D = {
  threads: [] as { u: number; h: number[]; p: boolean; core: number }[],
  eng: [
    { n: 'Lõi (3D / Compute)', k: 'util' as const, u: 0, h: arr() },
    { n: 'Bộ nhớ', k: 'mem_util' as const, u: 0, h: arr() },
    { n: 'Video Encode', k: 'enc' as const, u: 0, h: arr() },
    { n: 'Video Decode', k: 'dec' as const, u: 0, h: arr() },
  ],
};

const MB = 1024 * 1024, GB = MB * 1024;
const avg = (a: number[]) => (a.length ? a.reduce((s, v) => s + v, 0) / a.length : 0);

function setupThreads(n: number) {
  const info = S.info;
  const cores = info?.cores?.length ? info.cores : Array.from({ length: n }, (_, i) => ({ eff: 0, threads: [i] }));
  const maxEff = Math.max(...cores.map(c => c.eff));
  S.hybrid = cores.some(c => c.eff !== maxEff);
  D.threads = Array.from({ length: n }, () => ({ u: 0, h: arr(), p: true, core: 0 }));
  cores.forEach((c, ci) => c.threads.forEach(t => { if (D.threads[t]) { D.threads[t].p = c.eff === maxEff; D.threads[t].core = ci; } }));
}

function ingest(m: Metrics) {
  const every = RATES.find(r => r.id === UI.rate)!.every, put = every > 0 && ++skip >= every;
  if (put) { skip = 0; clock.lastTickAt = performance.now(); }
  const push = put ? pushH : () => {};
  if (D.threads.length !== m.threads.length) setupThreads(m.threads.length);
  m.threads.forEach((u, i) => { const t = D.threads[i]; t.u = u; push(t.h, u); });
  const P = D.threads.filter(t => t.p).map(t => t.u), E = D.threads.filter(t => !t.p).map(t => t.u);

  S.cpu = m.cpu;
  S.ghz = S.info?.cpu_mhz ? S.info.cpu_mhz / 1000 : null;
  S.ramTotal = S.info?.ram_total || 0;
  S.ramUsed = m.ram_used;
  S.ram = S.ramTotal ? (m.ram_used / S.ramTotal) * 100 : 0;
  S.modMB = (m.ram_modified || 0) / MB;
  S.standbyGB = (m.ram_standby || 0) / GB;
  S.gpuX = m.gpu;
  S.gpu = m.gpu?.util ?? 0;
  S.gpuT = m.gpu?.temp ?? null;
  D.eng.forEach(e => { e.u = m.gpu ? m.gpu[e.k] : 0; push(e.h, e.u); });
  S.netD = m.net_down / 1e6; S.netU = m.net_up / 1e6; S.netName = m.net_name;
  S.target = m.target; S.drives = m.drives;
  S.drive = m.drives.find(d => d.letter === m.target) || null;
  S.speed = m.write / MB; S.read = m.read / MB; S.busy = m.busy ?? 0; S.dirty = (m.dirty || 0) / MB;

  push(H.cpu, S.cpu); push(H.cpuP, avg(P)); push(H.cpuE, avg(E)); push(H.gpu, S.gpu); push(H.ram, S.ram);
  { // phân bổ RAM theo thời gian (GB) cho biểu đồ vùng chồng: đang dùng · chờ ghi · cache
    const tot = S.ramTotal / GB, used = S.ramUsed / GB, mod = Math.min(used, S.modMB / 1024);
    push(H.ramUseG, used - mod); push(H.ramModG, mod); push(H.ramCacheG, Math.min(S.standbyGB, Math.max(0, tot - used)));
  }
  push(H.ssd, S.speed); push(H.rd, S.read); push(H.net, S.netD); push(H.netU, S.netU);
  push(H.gpuT, S.gpuT ?? 0);
  S.connected = true;
  S.tick++;
}

/* ---------- dữ liệu giả khi mở bằng trình duyệt (cùng dạng với Rust) ---------- */
function mockInfo(): Info {
  const cores: Core[] = [];
  for (let i = 0; i < 8; i++) cores.push({ eff: 1, threads: [2 * i, 2 * i + 1] });
  for (let i = 0; i < 16; i++) cores.push({ eff: 0, threads: [16 + i] });
  return { cpu_name: '13th Gen Intel(R) Core(TM) i9-13900KF (dữ liệu giả)', threads: 32, cores, cpu_mhz: 3000, ram_total: 32 * GB, gpu_name: 'NVIDIA GeForce RTX 4070', vram_total: 12 * GB, host: 'trinh-duyet', tick_ms: 500 };
}
/** bản phác tháo ổ (eject.svelte.ts) điều khiển dữ liệu giả: còn app ghi thì ổ còn ghi, đang tháo thì xả đệm, đã ngắt thì về 0 */
export const mockCtl = { phase: 'live' as 'live' | 'ejecting' | 'done' | 'reconnecting', holdWrite: true, flushAt: 0, target: 'G', /** ổ USB đang rút (giả lập) */ out: [] as string[] };
let mk = { cpu: 30, gpu: 20, ram: 0.6, w: 0, net: 80, th: new Array(32).fill(20) };
function mockMetrics(): Metrics {
  const r = () => Math.random() - 0.5;
  mk.cpu = clamp(mk.cpu + r() * 10, 5, 95); mk.gpu = clamp(mk.gpu + r() * 8, 2, 90); mk.ram = clamp(mk.ram + r() * 0.01, 0.4, 0.9);
  mk.w = Math.random() < 0.08 ? (mk.w > 5 ? 0 : 120) : clamp(mk.w + r() * 30, 0, 200); mk.net = clamp(mk.net + r() * 80, 2, 900);
  let rd = 20, dirty = mk.w * 1.2;
  if (mockCtl.phase === 'live' && !mockCtl.holdWrite) { mk.w = Math.random() < 0.1 ? 1 : 0; rd = 0; dirty = 6; }
  if (mockCtl.phase === 'ejecting') { const k = Math.min(1, (performance.now() - mockCtl.flushAt) / 900); mk.w = mockCtl.flushAt && k < 1 ? 120 * (1 - k) : 0; rd = 0; dirty = mk.w * 0.5; }
  if (mockCtl.phase === 'done' || mockCtl.phase === 'reconnecting') { mk.w = 0; rd = 0; dirty = 0; }
  mk.th = mk.th.map((u, i) => clamp(u + (mk.cpu * (i < 16 ? 1.2 : 0.7) - u) * 0.3 + r() * 20, 0, 100));
  return {
    cpu: mk.cpu, threads: mk.th, ram_used: mk.ram * 32 * GB, ram_modified: 120 * MB, ram_standby: 9.4 * GB,
    gpu: { util: mk.gpu, mem_util: mk.gpu * 0.4, enc: 3, dec: 5, temp: Math.round(40 + mk.gpu * 0.38), vram_used: (3 + mk.gpu * 0.08) * GB, power_w: 18 + mk.gpu * 1.9, clock_mhz: Math.round(1920 + mk.gpu * 6.5), fan: 0 },
    net_down: mk.net * 1e6, net_up: 6e6, net_name: 'Ethernet', target: mockCtl.out.includes(mockCtl.target) ? null : mockCtl.target, write: mk.w * MB, read: rd * MB, busy: mk.w / 2, dirty: dirty * MB,
    drives: [
      { letter: 'C', label: '', fs: 'NTFS', total: 930 * GB, free: 370 * GB, vendor: '', product: 'NVMe SSD', serial: '', bus: 'NVMe', usb: false, system: true },
      { letter: 'D', label: 'Data', fs: 'NTFS', total: 1863 * GB, free: 1000 * GB, vendor: '', product: 'HDD', serial: '', bus: 'SATA', usb: false, system: false },
      { letter: 'G', label: 'T7 Shield', fs: 'exFAT', total: 3726 * GB, free: 580 * GB, vendor: 'Samsung', product: 'PSSD T7 Shield', serial: '', bus: 'USB', usb: true, system: false },
      { letter: 'E', label: 'T7', fs: 'exFAT', total: 931 * GB, free: 512 * GB, vendor: 'Samsung', product: 'PSSD T7', serial: '', bus: 'USB', usb: true, system: false },
    ].filter(d => !mockCtl.out.includes(d.letter)),
  };
}

let started = false;
export async function start() {
  if (started) return; started = true;
  if (isTauri) {
    const { invoke } = await import('@tauri-apps/api/core');
    const { listen } = await import('@tauri-apps/api/event');
    S.info = await invoke<Info>('sys_info');
    // cửa sổ có thể vừa được tạo lại (Rust huỷ cửa sổ ẩn lâu để tiết kiệm RAM) → nạp 30 s gần nhất cho đồ thị khỏi trống
    for (const m of await invoke<Metrics[]>('metrics_history')) ingest(m);
    await listen<Metrics>('metrics', e => ingest(e.payload));
  } else {
    S.info = mockInfo();
    for (let i = 0; i < N; i++) ingest(mockMetrics());
    setInterval(() => ingest(mockMetrics()), 500);
  }
}

/* ---------- định dạng ---------- */
export const fmtBytes = (b: number) => {
  const u = ['B', 'KB', 'MB', 'GB', 'TB']; let v = b, i = 0;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return v.toFixed(v >= 100 || i === 0 ? 0 : v >= 10 ? 1 : 2).replace('.', ',') + ' ' + u[i];
};
/** số kiểu Việt: dấu phẩy thập phân */
export const vn = (v: number, d = 0) => v.toFixed(d).replace('.', ',');
export const gb = (b: number, d = 1) => (b / GB).toFixed(d).replace('.', ',');
export const driveName = (d: Drive | null) => (d ? d.product || d.label || 'Ổ USB' : 'Chưa cắm ổ USB');
export { C };
