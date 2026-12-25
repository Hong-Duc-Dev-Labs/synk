import { isSsd, ssdPlug, ssdStatus, type SsdId } from './ssd.svelte';
// 09/12 — tab Thiết bị (bản web để thử trước khi chuyển GPUI; dữ liệu giả). Bám hành vi bản Rust `crates\synk\src\thietbi.rs`:
// - mỗi lệnh ghi xếp hàng, chạy lần lượt (~0,6 s/lệnh như đo trên máy thật), thanh trên báo "còn N việc chờ";
// - kiểm giới hạn TRƯỚC khi gửi (DPI 100–35000, polling 125/500/1000/2000/4000/8000);
// - −/+ tính từ giá trị đọc lại lúc lệnh CHẠY (bấm nhanh vẫn cộng dồn đúng); ghi xong đọc lại xác nhận.
// v2 (09/12 tối): chuột thêm mức DPI kéo thả (bật/tắt, thêm/bớt mức), nguồn điện (ngủ khi rảnh, chế độ tiết kiệm, hao pin
// tính từ các lần đọc pin); Seiren V3 Chroma (mic: gain / tai nghe / nghe lại giọng, tần số lấy mẫu, lọc, cổng ồn; nút / núm;
// đèn); TP35 Pro EQ tham số kéo thả. Seiren + EQ TP35: bản Rust CHƯA có giao thức ghi → web chỉ là mẫu giao diện.

export const POLL = [125, 500, 1000, 2000, 4000, 8000] as const;
export const DPI_MIN = 100, DPI_MAX = 35000;

export type Mouse = {
  firmware: string; battery: number; charging: boolean; wired: boolean;
  dpi: number; stage: number; stagesOn: boolean; stages: number[]; polling: number;
  /** ngủ khi không dùng (phút, 1–15) · vào chế độ tiết kiệm khi pin dưới (%, 5–100) */
  sleepMin: number; lowPower: number;
};
export type Ep = { id: string; name: string; capture: boolean; volume: number; muted: boolean };
export type FType = 'PK' | 'LS' | 'HS' | 'LP' | 'HP';
export type Band = { f: number; g: number; q: number; t?: FType };
/** luồng đang phát vào DAC: UAC 1.0 / 2.0, PCM (kHz) hoặc DSD — quyết định màu đèn trên máy */
export type Stream = { uac: 1 | 2; dsd: boolean; rate: number; bits: number };
export type Dac = {
  firmware: string; filter: number; eqOn: boolean; preamp: number; bands: Band[]; preset: string;
  stream: Stream; led: boolean; gain: 'low' | 'high'; mode: 'H' | 'AB'; balance: number;
  micOffset: number; listen: boolean;
  /** 1.0.18: Loudness — bù trầm + bổng khi nghe nhỏ (0 nhẹ · 1 vừa · 2 mạnh) */
  loud: boolean; loudLv: 0 | 1 | 2;
};
/** 1.0.18: mức Loudness → [dB trầm dưới 100 Hz, dB bổng trên 10 kHz] */
export const LOUD: [string, number, number][] = [['Nhẹ', 3, 1.5], ['Vừa', 6, 3], ['Mạnh', 9, 4.5]];
export type Mic = {
  gain: number; head: number; monitor: number; rate: 44.1 | 48 | 96;
  hpf: boolean; advGain: boolean; radio: boolean; gate: boolean;
  dial: 'mic' | 'head'; multi: boolean;
  light: {
    on: boolean; brightness: number; effect: string; peak: boolean; peakColor: string; offWithDisplay: boolean;
    /** màu chính / phụ (Static, Starlight, Tidal), tốc độ 1–5, hướng chạy, mật độ sao 1–5 */
    color: string; color2: string; speed: number; dir: 'l' | 'r'; density: number;
    /** báo đỉnh khi vượt ngưỡng (dBFS) · chỉ báo âm lượng mic/tai nghe trên dải đèn · tắt đèn khi mic tắt tiếng */
    peakDb: number; volInd: boolean; volColor: string; offMuted: boolean;
  };
};
export const SWATCHES = ['#44d62c', '#00d1ff', '#3d6bff', '#a64dff', '#ff2bd6', '#ff3b30', '#ff9f0a', '#ffffff'];
/** hiệu ứng → thông số nào có ý nghĩa */
export const FX_PARAMS: Record<string, ('color' | 'color2' | 'speed' | 'dir' | 'density')[]> = {
  Fire: ['speed'], 'Spectrum Cycling': ['speed'], Starlight: ['color', 'color2', 'speed', 'density'],
  Static: ['color'], Tidal: ['color', 'color2', 'speed', 'dir'], Wave: ['speed', 'dir'], Wheel: ['speed', 'dir'],
};

export const EFFECTS = ['Fire', 'Spectrum Cycling', 'Starlight', 'Static', 'Tidal', 'Wave', 'Wheel'];
export const EQ_F = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
const flat = (): Band[] => EQ_F.map(f => ({ f, g: 0, q: 0.75, t: 'PK' as FType }));
export const FTYPES: [FType, string][] = [['PK', 'Đỉnh'], ['LS', 'Kệ trầm'], ['HS', 'Kệ bổng'], ['LP', 'Cắt cao'], ['HP', 'Cắt thấp']];

/** đèn RGB trên TP35 Pro (thẻ hướng dẫn trong hộp): màu theo chế độ USB + tần số mẫu */
export const LEDS = [
  { k: 'r', name: 'Đỏ', color: '#ff4a3d', label: '44,1 · 48 kHz' },
  { k: 'g', name: 'Xanh lá', color: '#35e07a', label: '88,2 · 96 kHz' },
  { k: 'b', name: 'Xanh dương', color: '#3d8bff', label: '176,4 · 192 kHz' },
  { k: 'y', name: 'Vàng chanh', color: '#d4f03c', label: '≥ 352,8 kHz' },
  { k: 'i', name: 'Xanh băng', color: '#8ff0ff', label: 'DSD' },
] as const;
export function ledOf(s: Stream): { k: string; color: string; name: string; blink: boolean } {
  if (s.uac === 1) return { k: 'u1', color: LEDS[0].color, name: 'Đỏ nháy chậm', blink: true };
  const L = s.dsd ? LEDS[4] : s.rate >= 352.8 ? LEDS[3] : s.rate >= 176.4 ? LEDS[2] : s.rate >= 88.2 ? LEDS[1] : LEDS[0];
  return { k: L.k, color: L.color, name: L.name, blink: false };
}
/** 5 bộ lọc số của DAC (thứ tự như web Walkplay) */
export const DAC_FILTERS = [
  { id: 'FAST-LL', name: 'Nhanh · trễ thấp', d: 'Tiếng dày, ấm, chắc — hợp giọng hát và nhạc chậm.' },
  { id: 'FAST-PC', name: 'Nhanh · bù pha', d: 'Tự nhiên, nhịp gọn — hợp nhạc tiết tấu nhanh, mạnh.' },
  { id: 'SLOW-LL', name: 'Chậm · trễ thấp', d: 'Âm trường rộng, nhiều chi tiết — hợp giao hưởng.' },
  { id: 'SLOW-PC', name: 'Chậm · bù pha', d: 'Trong, tự nhiên, thiên kiểm âm.' },
  { id: 'NON OS', name: 'Không nội suy', d: 'Giữ đúng tần số mẫu gốc, không lọc nội suy.' },
];
/** đáp ứng xung MINH HOẠ (không đo từ máy): dạng chuẩn của lọc pha tối thiểu / tuyến tính, dốc nhanh / chậm */
export function impulse(i: number, n = 600): number[] {
  const sinc = (u: number) => (u === 0 ? 1 : Math.sin(Math.PI * u) / (Math.PI * u));
  const out: number[] = [];
  for (let k = 0; k <= n; k++) {
    let h = 0;
    if (i === 0) { const u = (k - 70) / 26; h = u < -1 ? 0 : sinc(u) * Math.exp(-Math.max(u, 0) / 5); }
    else if (i === 1) { const u = (k - 300) / 16; h = sinc(u) * Math.exp(-Math.abs(u) / 4.5); }
    else if (i === 2) { const u = (k - 70) / 24; h = u < -1 ? 0 : sinc(u) * Math.exp(-Math.max(u, 0) / 0.9); }
    else if (i === 3) { const u = (k - 300) / 22; h = sinc(u) * Math.exp(-Math.abs(u) / 0.7); }
    else { const u = (k - 300) / 60; h = Math.abs(u) <= 1 ? (1 + Math.cos(Math.PI * u)) / 2 : u > 1 && u < 2.2 ? -0.06 * Math.sin((Math.PI * (u - 1)) / 1.2) : 0; }
    out.push(h);
  }
  return out;
}
/* 09/12 — mẫu EQ theo tình huống (10 dải 31 Hz … 16 kHz). Là ĐIỂM XUẤT PHÁT, không phải "chuẩn hãng":
   - game bắn súng: tiếng bước chân nằm ~1–4 kHz (nhiều hướng dẫn: SteelSeries, Joltfly…), tiếng "thịch" bước chân ~100–200 Hz;
     cắt bớt sub-bass < 100 Hz để tiếng nổ / xe không lấn; giảm nhẹ 8–16 kHz cho đỡ chói tiếng súng.
   - VALORANT: Elgato ghi bước chân ~100–125 Hz → giữ chút bass thấp + 1,5–2,5 kHz. PUBG: ~1,9–2,4 kHz. CS2: cắt < 100 Hz, +2–3 kHz.
   - Delta Force / Arena Breakout: không có số đo chính thức → dựa nhóm FPS chiến thuật (bước chân + tiếng nạp đạn 2–4 kHz). */
export type PresetGroup = 'game' | 'phim' | 'nhac' | 'co-ban';
export const PRESET_GROUPS: { k: PresetGroup; name: string }[] = [
  { k: 'game', name: 'Game' }, { k: 'phim', name: 'Phim' }, { k: 'nhac', name: 'Nhạc' }, { k: 'co-ban', name: 'Cơ bản' },
];
export const PRESET_INFO: { name: string; g: PresetGroup; why: string; b: number[] }[] = [
  { name: 'Delta Force', g: 'game', why: 'Bước chân + tiếng nạp đạn rõ (2–4 kHz), giảm ù tiếng nổ / xe (dưới 100 Hz)', b: [-4, -3, -1, 0, 0, 1.5, 3.5, 4, 1, -1] },
  { name: 'Arena Breakout', g: 'game', why: 'Nghe bước chân trong nhà (1–4 kHz), dịu tiếng súng chói (16 kHz)', b: [-4, -3, -1, -0.5, 0, 2, 4, 3.5, 0, -2] },
  { name: 'VALORANT', g: 'game', why: 'Giữ "thịch" bước chân (~125 Hz) + độ rõ 1,5–2,5 kHz, giảm chói skill', b: [-3, -1, 2, 1, 0, 1, 3.5, 2.5, -1, -2.5] },
  { name: 'CS2', g: 'game', why: 'Cắt sub-bass < 100 Hz, +2–3 kHz cho bước chân và hướng âm', b: [-5, -4, -2, 0, 0, 1.5, 3.5, 3, 0.5, -1] },
  { name: 'PUBG', g: 'game', why: 'Bước chân / xe từ xa ~1,9–2,4 kHz', b: [-3, -2, -1, 0, 0, 1, 4, 3, 0, -1.5] },
  { name: 'Game nhập vai', g: 'game', why: 'Không gian rộng, bass vừa, nhạc nền dày — cho game cốt truyện', b: [3, 2.5, 1, 0, -0.5, 0, 1, 2, 2, 1.5] },
  { name: 'Rạp phim', g: 'phim', why: 'Bass sâu cho cháy nổ, thoại rõ, không khí trong trẻo', b: [4, 3, 1.5, 0, -1, 0, 1.5, 1.5, 1, 1.5] },
  { name: 'Xem đêm', g: 'phim', why: 'Nén bass + đẩy thoại: vặn nhỏ vẫn nghe rõ lời, không giật mình tiếng nổ', b: [-4, -3, -1.5, 0, 1, 2, 2, 1, 0, -1] },
  { name: 'HiFi', g: 'nhac', why: 'Gần đường Harman: bass ấm nhẹ, trung trung tính', b: [3, 2.5, 1.5, 0, -0.5, 0, 0.5, 1, 0.5, 0] },
  { name: 'EDM', g: 'nhac', why: 'Sub-bass + treble sáng cho nhạc điện tử', b: [5, 4.5, 3, 0, -1, -1, 0, 1.5, 3, 3] },
  { name: 'Acoustic', g: 'nhac', why: 'Giọng hát + guitar mộc, mid ấm', b: [1, 1, 0.5, 0, 0.5, 1, 1.5, 1.5, 1, 0.5] },
  { name: 'Phẳng', g: 'co-ban', why: 'Tắt chỉnh — nghe đúng như bản gốc', b: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
  { name: 'Tăng bass', g: 'co-ban', why: 'Thêm trầm', b: [5, 4.5, 3.5, 1.5, 0, 0, 0, 0, 0, 0] },
  { name: 'Chữ V', g: 'co-ban', why: 'Trầm + bổng, lõm trung', b: [4, 3, 1.5, 0, -2, -2, 0, 1.5, 3, 3.5] },
  { name: 'Giọng nói', g: 'co-ban', why: 'Podcast, họp, video hướng dẫn', b: [-3, -2, -1, 0, 1.5, 3, 3.5, 2, 0, -1] },
  { name: 'Giảm chói', g: 'co-ban', why: 'Dịu dải cao cho tai nghe sáng', b: [0, 0, 0, 0, 0, 0, -1, -3, -4.5, -3] },
];
export const PRESETS: Record<string, number[]> = Object.fromEntries(PRESET_INFO.map(p => [p.name, p.b]));

export const D = $state({
  busy: false,
  msg: '',
  waiting: 0,
  mouse: null as Mouse | null,
  dac: null as Dac | null,
  mic: null as Mic | null,
  mx: null as Mx | null,
  /** thiết bị quét thấy lần đọc gần nhất — giao diện CHỈ hiện những cái này */
  found: [] as DevId[],
  audio: [] as [string, Ep[]][],
  /** các lần đọc pin chuột: [phút trước, %] — để tính hao pin */
  batHist: [] as [number, number][],
  log: [] as { ok: boolean; t: string }[],
  /** chỉ bản web: lệnh kế tiếp giả lập lỗi để xem giao diện báo lỗi */
  failNext: false,
});

/* ---------- "phần cứng" giả: giao diện chỉ thấy sau khi đọc lại ---------- */
const HW = {
  mouse: { firmware: '1.12', battery: 74, charging: false, wired: false, dpi: 1600, stage: 3, stagesOn: true, stages: [400, 800, 1600, 3200, 6400], polling: 1000, sleepMin: 2, lowPower: 30 } as Mouse,
  dac: {
    firmware: '1.7', filter: 0, eqOn: true, preamp: 0, bands: flat(), preset: 'Phẳng',
    stream: { uac: 2, dsd: false, rate: 96, bits: 24 }, led: true, gain: 'high', mode: 'H', balance: 0, micOffset: 0, listen: false, loud: false, loudLv: 1,
  } as Dac,
  mic: {
    gain: 60, head: 78, monitor: 0, rate: 96, hpf: false, advGain: false, radio: false, gate: false, dial: 'mic', multi: true,
    light: {
      on: true, brightness: 100, effect: 'Wave', peak: true, peakColor: '#ff3b30', offWithDisplay: false,
      color: '#44d62c', color2: '#00d1ff', speed: 3, dir: 'r', density: 3, peakDb: -3, volInd: true, volColor: '#ffffff', offMuted: true,
    },
  } as Mic,
  mx: {
    firmware: 'RBM16.00', battery: 85, charging: false, channel: 1,
    channels: [{ name: 'Máy này', conn: 'Bolt' }, { name: 'MacBook', conn: 'Bluetooth' }, { name: '', conn: '' }],
    apps: ['all', 'browser', 'ps', 'pr'],
    map: {
      all: { middle: 'middle', shift: 'shift', fwd: 'fwd', back: 'back', hscroll: 'hscroll', gesture: 'vdesk' },
      ps: { middle: 'pan', shift: 'shift', fwd: 'redo', back: 'undo', hscroll: 'brush', gesture: 'vdesk' },
      pr: { middle: 'pan', shift: 'shift', fwd: 'redo', back: 'undo', hscroll: 'timeline', gesture: 'vdesk' },
      edge: { middle: 'middle', shift: 'shift', fwd: 'fwd', back: 'back', hscroll: 'tabs', gesture: 'vdesk' },
      // 1.0.15: hồ sơ cho trình duyệt mặc định của Windows (Chrome / Edge / Cốc Cốc… — app tự đọc ProgId http)
      browser: { middle: 'middle', shift: 'shift', fwd: 'fwd', back: 'back', hscroll: 'tabs', gesture: 'vdesk' },
    },
    speed: 50, accel: true, smartShift: true, shiftAt: 12, natural: false, smooth: true, wheelSpeed: 50,
    hSpeed: 50, hInvert: false,
    flow: { on: false, edge: true, ctrl: false, clip: true, peers: ['MacBook'] },
  } as Mx,
  audio: [
    ['Razer Seiren V3 Chroma', [
      { id: 'sm', name: 'Microphone (Razer Seiren V3 Chroma)', capture: true, volume: 60, muted: false },
      { id: 'sh', name: 'Headphones (Razer Seiren V3 Chroma)', capture: false, volume: 78, muted: false }]],
    ['TP35 Pro', [{ id: 'tp', name: 'Speakers (TP35 Pro)', capture: false, volume: 50, muted: false }]],
  ] as [string, Ep[]][],
};
/** lịch sử pin giả: 6 giờ qua, mỗi 30 phút, hao ~3,3 %/giờ ở 1000 Hz */
const HIST: [number, number][] = Array.from({ length: 13 }, (_, i) => [360 - i * 30, Math.round(94 - i * 1.65)] as [number, number]);
const clone = <T>(x: T): T => JSON.parse(JSON.stringify(x));

/* ---------- hàng đợi (thietbi.rs run) ---------- */
/** 09/12: bản web đổi NGAY (trước: chờ 0,4–0,6 s giả lập rồi mới đổi, bấm liên tiếp phải xếp hàng → người dùng thấy
 *  "bấm không mượt / có nút không ăn"). Chỉ lần Quét thiết bị còn chờ cho giống thật. Bản GPUI ghi thật ở luồng nền. */
function run(what: string, job: () => string | void, ms = 600) {
  if (what === 'Quét thiết bị') {
    if (D.busy) return;
    D.busy = true; D.msg = what + '…';
    setTimeout(() => { finish(what, job); D.busy = false; }, ms);
    return;
  }
  finish(what, job);
}
function finish(what: string, job: () => string | void) {
  try {
    if (D.failNext) { D.failNext = false; throw new Error('thiết bị không trả lời (đầu thu đang ngủ?)'); }
    const r = job(); D.msg = `✓ ${what}${r ? ' ' + r : ''}`;
  } catch (e) { D.msg = `✗ ${what}: ${(e as Error).message}`; }
  D.log.unshift({ ok: !D.msg.startsWith('✗'), t: D.msg }); D.log.length = Math.min(D.log.length, 6);
}
let read = false;
export function refresh() {
  run('Quét thiết bị', () => {
    const on = (k: DevId) => SIM.plugged.includes(k);
    D.found = DEVICES.map(x => x.id).filter(on);
    D.mouse = on('viper') ? clone(HW.mouse) : null; D.dac = on('tp35') ? clone(HW.dac) : null;
    D.mic = on('seiren') ? clone(HW.mic) : null; D.mx = on('mx') ? clone(HW.mx) : null;
    D.audio = clone(HW.audio).filter(([n]) => (n.includes('Seiren') ? on('seiren') : on('tp35')));
    D.batHist = HW.mouse.charging ? [] : clone(HIST); read = true;
    return D.found.length ? `→ thấy ${D.found.length} thiết bị` : '→ chưa thấy thiết bị nào được hỗ trợ';
  }, 900);
}
export function ensureRead() { if (!read && !D.busy) refresh(); }

/* ---------- chuột ---------- */
const clampDpi = (d: number) => { if (d < DPI_MIN || d > DPI_MAX) throw new Error(`DPI ${d} ngoài ${DPI_MIN}–${DPI_MAX}`); return d; };
function mouseWrite(what: string, f: (m: Mouse) => string | void) { run(what, () => { const r = f(HW.mouse); D.mouse = clone(HW.mouse); return r; }); }
export const stepDpi = (s: number) => mouseWrite(`DPI ${s > 0 ? '+' : '−'}${Math.abs(s)}`, m => { m.dpi = clampDpi(m.dpi + s); return `→ ${m.dpi}`; });
export const setDpi = (d: number) => mouseWrite(`Đặt DPI ${d}`, m => { m.dpi = clampDpi(d); });
export const useStage = (i: number) => mouseWrite(`Dùng mức ${i + 1} (${HW.mouse.stages[i]} DPI)`, m => { m.dpi = m.stages[i]; m.stage = i + 1; });
/** kéo xong thanh trượt mức i → ghi mức đó (mức đang dùng thì DPI đổi theo) */
export const setStage = (i: number, dpi: number) => mouseWrite(`Mức ${i + 1} = ${dpi} DPI`, m => { m.stages[i] = clampDpi(dpi); if (m.stage === i + 1) m.dpi = dpi; });
export const addStage = () => mouseWrite('Thêm mức DPI', m => {
  if (m.stages.length >= 5) throw new Error('chuột giữ tối đa 5 mức');
  m.stages.push(Math.min(DPI_MAX, (m.stages.at(-1) ?? 800) * 2)); return `→ ${m.stages.length} mức`;
});
export const removeStage = (i: number) => mouseWrite(`Bỏ mức ${i + 1}`, m => {
  if (m.stages.length <= 1) throw new Error('cần ít nhất 1 mức');
  m.stages.splice(i, 1); if (m.stage > m.stages.length) m.stage = m.stages.length; m.dpi = m.stages[m.stage - 1];
});
export const setStagesOn = (on: boolean) => mouseWrite(on ? 'Bật các mức DPI' : 'Tắt các mức DPI (nút DPI không đổi mức)', m => { m.stagesOn = on; });
export const setPolling = (hz: number) => mouseWrite(`Đặt tần số gửi ${hz} Hz`, m => { m.polling = hz; });
export const setSleep = (min: number) => mouseWrite(`Ngủ sau ${min} phút không dùng`, m => { m.sleepMin = min; });
export const setLowPower = (pct: number) => mouseWrite(`Tiết kiệm pin khi dưới ${pct} %`, m => { m.lowPower = pct; });

/** hao pin từ các lần đọc (bỏ qua lúc sạc): %/giờ, còn bao lâu, dựa trên mấy giờ dữ liệu */
export function drain() {
  const h = D.batHist; if (h.length < 3 || D.mouse?.charging) return null;
  const [t0, p0] = h[0], [t1, p1] = h[h.length - 1], hours = (t0 - t1) / 60;
  if (hours < 0.5 || p0 <= p1) return null;
  const rate = (p0 - p1) / hours;
  return { rate, left: (D.mouse?.battery ?? 0) / rate, hours, n: h.length };
}

/* ---------- âm lượng Windows ---------- */
function audioWrite(what: string, id: string, f: (e: Ep) => void) {
  run(what, () => { for (const [, eps] of HW.audio) for (const e of eps) if (e.id === id) f(e); D.audio = clone(HW.audio); });
}
/** bám bậc 5 % như step_volume */
export const stepVol = (id: string, d: number) => audioWrite(`Âm lượng ${d > 0 ? '+' : '−'}${Math.abs(d)}`, id, e => { e.volume = Math.max(0, Math.min(100, Math.round((e.volume + d) / 5) * 5)); });
export const setVol = (id: string, v: number) => audioWrite(`Âm lượng ${v}%`, id, e => { e.volume = Math.max(0, Math.min(100, Math.round(v))); });
export const setMute = (id: string, on: boolean) => audioWrite(on ? 'Tắt tiếng' : 'Bật tiếng', id, e => { e.muted = on; });

/* ---------- Seiren V3 Chroma (mẫu giao diện) ---------- */
export function micSet<K extends keyof Mic>(what: string, k: K, v: Mic[K]) { run(what, () => { HW.mic[k] = v; D.mic = clone(HW.mic); }, 400); }
export function lightSet<K extends keyof Mic['light']>(what: string, k: K, v: Mic['light'][K]) { run(what, () => { HW.mic.light[k] = v; D.mic = clone(HW.mic); }, 400); }

/* ---------- TP35 Pro EQ (mẫu giao diện) ---------- */
/** ghi cả bộ EQ (sau khi thả điểm kéo / chọn mẫu) */
export function eqWrite(what: string, d: Partial<Dac>) { run(what, () => { Object.assign(HW.dac, clone(d)); D.dac = clone(HW.dac); }, 500); }
export const usePreset = (name: string, b?: Band[]) =>
  eqWrite(`EQ mẫu "${name}"`, { preset: name, bands: b ?? EQ_F.map((f, i) => ({ f, g: PRESETS[name][i], q: 0.75, t: 'PK' as FType })) });
/** chỉ bản web: đổi luồng phát giả để xem đèn trên máy đổi màu (bản thật đọc định dạng thiết bị từ Windows) */
/** chỉ bản web: các luồng phát giả lập cho TP35 */
export const SIM_STREAMS: [string, Stream][] = [
  ['UAC 1.0', { uac: 1, dsd: false, rate: 48, bits: 16 }],
  ['44,1 kHz', { uac: 2, dsd: false, rate: 44.1, bits: 16 }],
  ['48 kHz', { uac: 2, dsd: false, rate: 48, bits: 24 }],
  ['96 kHz', { uac: 2, dsd: false, rate: 96, bits: 24 }],
  ['192 kHz', { uac: 2, dsd: false, rate: 192, bits: 24 }],
  ['384 kHz', { uac: 2, dsd: false, rate: 384, bits: 32 }],
  ['DSD256', { uac: 2, dsd: true, rate: 11289.6, bits: 1 }],
];
/** TP35: jack đang cắm + có nhạc đang phát. Bản web = giả lập (cột trái › Giả lập).
 *  Bản thật (Rust): jack = IKsJackDescription::GetJackDescription của endpoint TP35 (IsConnected từng jack), hoặc báo cáo HID của máy nếu
 *  firmware gửi; mức tiếng = IAudioMeterInformation::GetChannelsPeakValues của endpoint phát TP35 (đúng trái / phải). */
export const TPX = $state({ jack: '44' as '35' | '44' | '', playing: true });
/** bấm ô màu → đổi tần số (bản thật: đặt định dạng mặc định của loa TP35 trong Windows — IPolicyConfig::SetDeviceFormat; DSD cần trình phát ASIO) */
export const LED_STREAM: Record<string, Stream> = {
  r: { uac: 2, dsd: false, rate: 48, bits: 24 }, g: { uac: 2, dsd: false, rate: 96, bits: 24 },
  b: { uac: 2, dsd: false, rate: 192, bits: 24 }, y: { uac: 2, dsd: false, rate: 384, bits: 32 }, i: { uac: 2, dsd: true, rate: 11289.6, bits: 1 },
};
export function simStream(s: Stream) { HW.dac.stream = { ...s }; if (D.dac) D.dac.stream = { ...s }; }
/** như phím trên máy: Vol+ & Vol− bấm cùng lúc = đổi gain; giữ 1 s = bật/tắt đèn */
export const setGain = (g: 'low' | 'high') => eqWrite(`Gain ra ${g === 'high' ? 'cao' : 'thấp'}`, { gain: g });
export const setLed = (on: boolean) => eqWrite(on ? 'Bật đèn trên máy' : 'Tắt đèn trên máy', { led: on });

/** đáp ứng (dB) của 1 bộ lọc RBJ (đỉnh / kệ / cắt) tại tần số f (fs 48 kHz) — vẽ đường EQ */
export function peakDb(b: Band, f: number, fs = 48000) {
  const A = Math.pow(10, b.g / 40), w0 = (2 * Math.PI * Math.min(b.f, fs / 2.05)) / fs, cw = Math.cos(w0), al = Math.sin(w0) / (2 * b.q);
  const sA = 2 * Math.sqrt(A) * al;
  let c: number[];
  switch (b.t ?? 'PK') {
    case 'LS': c = [A * (A + 1 - (A - 1) * cw + sA), 2 * A * (A - 1 - (A + 1) * cw), A * (A + 1 - (A - 1) * cw - sA), A + 1 + (A - 1) * cw + sA, -2 * (A - 1 + (A + 1) * cw), A + 1 + (A - 1) * cw - sA]; break;
    case 'HS': c = [A * (A + 1 + (A - 1) * cw + sA), -2 * A * (A - 1 + (A + 1) * cw), A * (A + 1 + (A - 1) * cw - sA), A + 1 - (A - 1) * cw + sA, 2 * (A - 1 - (A + 1) * cw), A + 1 - (A - 1) * cw - sA]; break;
    case 'LP': c = [(1 - cw) / 2, 1 - cw, (1 - cw) / 2, 1 + al, -2 * cw, 1 - al]; break;
    case 'HP': c = [(1 + cw) / 2, -(1 + cw), (1 + cw) / 2, 1 + al, -2 * cw, 1 - al]; break;
    default: c = [1 + al * A, -2 * cw, 1 - al * A, 1 + al / A, -2 * cw, 1 - al / A];
  }
  const [b0, b1, b2, a0, a1, a2] = c;
  const w = (2 * Math.PI * f) / fs, c1 = Math.cos(w), c2 = Math.cos(2 * w), s1 = Math.sin(w), s2 = Math.sin(2 * w);
  const nr = b0 + b1 * c1 + b2 * c2, ni = -(b1 * s1 + b2 * s2), dr = a0 + a1 * c1 + a2 * c2, di = -(a1 * s1 + a2 * s2);
  return 10 * Math.log10((nr * nr + ni * ni) / (dr * dr + di * di));
}


/* ---------- danh mục thiết bị hỗ trợ + quét (bản web: giả lập thiết bị nào đang cắm) ---------- */
export type DevId = 'mx' | 'viper' | 'seiren' | 'tp35' | SsdId;
export type Sec = { k: string; name: string; ico: string; d: string };
export const DEVICES: { id: DevId; name: string; brand: string; kind: string; img?: string; secs: Sec[] }[] = [
  { id: 'mx', name: 'MX Master 3', brand: 'Logitech', kind: 'Chuột', img: 'mx-master-3.png', secs: [
    { k: 'btn', name: 'Nút bấm', ico: 'command', d: 'Gán việc cho từng nút, theo từng app' },
    { k: 'point', name: 'Trỏ & cuộn', ico: 'pointer', d: 'Tốc độ trỏ, bánh xe, cuộn ngang' },
    { k: 'power', name: 'Pin & kết nối', ico: 'power', d: 'Pin, Easy-Switch 3 máy' },
    { k: 'flow', name: 'Flow', ico: 'expand', d: 'Dùng chung chuột giữa 2 máy' },
  ] },
  { id: 'viper', name: 'Viper V3 Pro', brand: 'Razer', kind: 'Chuột', img: 'viper-v3-pro.png', secs: [
    { k: 'dpi', name: 'Độ nhạy', ico: 'gauge', d: 'Các mức DPI' },
    { k: 'power', name: 'Pin & nguồn', ico: 'power', d: 'Pin, ngủ khi rảnh, tiết kiệm' },
    { k: 'poll', name: 'Tần số gửi', ico: 'pulse', d: 'Độ mượt con trỏ' },
  ] },
  { id: 'seiren', name: 'Seiren V3 Chroma', brand: 'Razer', kind: 'Micro', img: 'seiren-v3-chroma.png', secs: [
    { k: 'mic', name: 'Micro', ico: 'mic', d: 'Gain, tai nghe, lọc ồn' },
    { k: 'light', name: 'Đèn', ico: 'sparkle', d: 'Hiệu ứng, màu, độ sáng' },
    { k: 'alert', name: 'Báo đỉnh', ico: 'warn', d: 'Đèn báo khi nói quá to' },
    { k: 'knob', name: 'Núm & nút', ico: 'ring', d: 'Núm vặn, nút tắt tiếng' },
  ] },
  { id: 'tp35', name: 'TP35 Pro', brand: 'EPZ', kind: 'DAC', img: 'tp35-pro.png', secs: [
    { k: 'main', name: 'Máy', ico: 'dac', d: 'Âm lượng, gain, đèn' },
    { k: 'eq', name: 'EQ', ico: 'pulse', d: 'Chỉnh âm sắc' },
    { k: 'mic', name: 'Đang phát', ico: 'speaker', d: 'Mức âm lượng nhảy theo nhạc' },   // TP35 Pro không có mic → đồng hồ mức phát
    { k: 'flt', name: 'Bộ lọc DAC', ico: 'filter', d: 'Chất âm, cân bằng L/R' },
  ] },
  { id: 't7s', name: 'T7 Shield 4 TB', brand: 'Samsung', kind: 'Ổ SSD', secs: [
    { k: 'main', name: 'Ổ', ico: 'gauge', d: 'Tên, màu, cảnh báo' },
    { k: 'auto', name: 'Khi cắm và tháo', ico: 'power', d: 'Font, sao lưu, nhắc tháo' },
    { k: 'perf', name: 'Cách ghi', ico: 'pulse', d: 'Chính sách ghi, sức khoẻ' },
  ] },
  { id: 't7', name: 'T7 1 TB', brand: 'Samsung', kind: 'Ổ SSD', secs: [
    { k: 'main', name: 'Ổ', ico: 'gauge', d: 'Tên, màu, cảnh báo' },
    { k: 'auto', name: 'Khi cắm và tháo', ico: 'power', d: 'Font, sao lưu, nhắc tháo' },
    { k: 'perf', name: 'Cách ghi', ico: 'pulse', d: 'Chính sách ghi, sức khoẻ' },
  ] },
];
/** chỉ bản web: thiết bị nào "đang cắm" (máy công ty mặc định: MX Master 3 + TP35 + Seiren) */
export const SIM = $state({ plugged: JSON.parse(localStorage.getItem('synk.simPlugged2') || '["mx","tp35","seiren","t7s","t7"]') as DevId[] });
for (const k of ['t7s', 't7'] as const) if (!SIM.plugged.includes(k)) ssdPlug(k, false);
export function simPlug(k: DevId) {
  SIM.plugged = SIM.plugged.includes(k) ? SIM.plugged.filter(x => x !== k) : [...SIM.plugged, k];
  if (isSsd(k)) ssdPlug(k, SIM.plugged.includes(k));
  localStorage.setItem('synk.simPlugged2', JSON.stringify(SIM.plugged)); refresh();
}

/* ---------- Logitech MX Master 3 (mẫu giao diện; bản thật đi qua HID++ 2.0 của Logitech) ---------- */
export type MxBtn = 'middle' | 'shift' | 'fwd' | 'back' | 'hscroll' | 'gesture';
export type Mx = {
  firmware: string; battery: number; charging: boolean; channel: number;
  channels: { name: string; conn: '' | 'Bolt' | 'Unifying' | 'Bluetooth' }[];
  /** app có bộ nút riêng ('all' = mọi app) → nút → việc */
  apps: string[]; map: Record<string, Record<MxBtn, string>>;
  speed: number; accel: boolean; smartShift: boolean; shiftAt: number; natural: boolean; smooth: boolean; wheelSpeed: number;
  hSpeed: number; hInvert: boolean;
  flow: { on: boolean; edge: boolean; ctrl: boolean; clip: boolean; peers: string[] };
};
/** nút trên chuột: tên + vị trí chấm trên ảnh (% theo ảnh 1000×864) + phía đặt chú thích */
export const MX_BTNS: { k: MxBtn; name: string; x: number; y: number; side: 'l' | 'r' }[] = [
  { k: 'middle', name: 'Nút bánh xe', x: 55.5, y: 25, side: 'r' },
  { k: 'shift', name: 'Nút trên', x: 55.5, y: 41.5, side: 'r' },
  { k: 'hscroll', name: 'Bánh xe ngón cái', x: 39.3, y: 48, side: 'r' },
  { k: 'fwd', name: 'Nút tiến', x: 38.6, y: 39.5, side: 'l' },
  { k: 'back', name: 'Nút lùi', x: 39.8, y: 58, side: 'l' },
  { k: 'gesture', name: 'Nút ngón cái', x: 30.5, y: 56.8, side: 'l' },
];
/** app có thể thêm bộ nút riêng. 09/12: danh sách app CÓ TRÊN MÁY (bản thật: quét lối tắt Start Menu + registry Uninstall,
 *  app đang mở lên đầu); bản web = danh sách giả ~40 app thường gặp, chia nhóm, có ô tìm. */
export type MxApp = { name: string; short: string; color: string; g?: string; run?: boolean; exe?: string };
export const MX_GROUPS = ['Thiết kế', 'Video & âm thanh', 'Trình duyệt', 'Code', 'Văn phòng', 'Chat & họp', 'Game & giải trí', 'Hệ thống'];
export const MX_APPS: Record<string, MxApp> = $state({
  all: { name: 'Mọi ứng dụng', short: '', color: '' },
  ps: { name: 'Adobe Photoshop', short: 'Ps', color: '#31a8ff', g: 'Thiết kế', run: true, exe: 'Photoshop.exe' },
  pr: { name: 'Adobe Premiere Pro', short: 'Pr', color: '#9999ff', g: 'Video & âm thanh', run: true, exe: 'Adobe Premiere Pro.exe' },
  ai: { name: 'Adobe Illustrator', short: 'Ai', color: '#ff9a00', g: 'Thiết kế', exe: 'Illustrator.exe' },
  ae: { name: 'Adobe After Effects', short: 'Ae', color: '#d291ff', g: 'Video & âm thanh', exe: 'AfterFX.exe' },
  id: { name: 'Adobe InDesign', short: 'Id', color: '#ff3366', g: 'Thiết kế', exe: 'InDesign.exe' },
  lr: { name: 'Adobe Lightroom Classic', short: 'Lr', color: '#31a8ff', g: 'Thiết kế', exe: 'Lightroom.exe' },
  me: { name: 'Adobe Media Encoder', short: 'Me', color: '#9999ff', g: 'Video & âm thanh', exe: 'Adobe Media Encoder.exe' },
  au: { name: 'Adobe Audition', short: 'Au', color: '#00e4bb', g: 'Video & âm thanh', exe: 'Adobe Audition.exe' },
  figma: { name: 'Figma', short: 'F', color: '#a259ff', g: 'Thiết kế', run: true, exe: 'Figma.exe' },
  blender: { name: 'Blender', short: 'B', color: '#ea7600', g: 'Thiết kế', exe: 'blender.exe' },
  c4d: { name: 'Cinema 4D', short: 'C4', color: '#3b6fe0', g: 'Thiết kế', exe: 'Cinema 4D.exe' },
  canva: { name: 'Canva', short: 'Ca', color: '#00c4cc', g: 'Thiết kế', exe: 'Canva.exe' },
  resolve: { name: 'DaVinci Resolve', short: 'Dv', color: '#e8603c', g: 'Video & âm thanh', exe: 'Resolve.exe' },
  capcut: { name: 'CapCut', short: 'Cc', color: '#e6e6e6', g: 'Video & âm thanh', exe: 'CapCut.exe' },
  obs: { name: 'OBS Studio', short: 'O', color: '#9aa0b4', g: 'Video & âm thanh', exe: 'obs64.exe' },
  vlc: { name: 'VLC', short: 'V', color: '#ff8800', g: 'Video & âm thanh', exe: 'vlc.exe' },
  spotify: { name: 'Spotify', short: 'S', color: '#1ed760', g: 'Video & âm thanh', run: true, exe: 'Spotify.exe' },
  browser: { name: 'Trình duyệt mặc định', short: 'W', color: '#B8EE8A', g: 'Trình duyệt', run: true, exe: 'trình duyệt mặc định của Windows' },
  edge: { name: 'Microsoft Edge', short: 'E', color: '#2fc2e0', g: 'Trình duyệt', exe: 'msedge.exe' },
  chrome: { name: 'Google Chrome', short: 'C', color: '#f4c20d', g: 'Trình duyệt', run: true, exe: 'chrome.exe' },
  coccoc: { name: 'Cốc Cốc', short: 'Cc', color: '#3fb94e', g: 'Trình duyệt', exe: 'browser.exe' },
  firefox: { name: 'Firefox', short: 'Ff', color: '#ff7139', g: 'Trình duyệt', exe: 'firefox.exe' },
  arc: { name: 'Arc', short: 'A', color: '#ff5c8a', g: 'Trình duyệt', exe: 'Arc.exe' },
  vscode: { name: 'Visual Studio Code', short: 'VS', color: '#3ca5f0', g: 'Code', run: true, exe: 'Code.exe' },
  cursor: { name: 'Cursor', short: 'Cu', color: '#d6d6d6', g: 'Code', exe: 'Cursor.exe' },
  claude: { name: 'Claude', short: 'Cl', color: '#d97757', g: 'Code', run: true, exe: 'claude.exe' },
  terminal: { name: 'Windows Terminal', short: '>_', color: '#9aa0b4', g: 'Code', exe: 'WindowsTerminal.exe' },
  word: { name: 'Microsoft Word', short: 'W', color: '#2b7cd3', g: 'Văn phòng', exe: 'WINWORD.EXE' },
  excel: { name: 'Microsoft Excel', short: 'X', color: '#21a366', g: 'Văn phòng', exe: 'EXCEL.EXE' },
  ppt: { name: 'Microsoft PowerPoint', short: 'P', color: '#d35230', g: 'Văn phòng', exe: 'POWERPNT.EXE' },
  notion: { name: 'Notion', short: 'N', color: '#e6e6e6', g: 'Văn phòng', exe: 'Notion.exe' },
  obsidian: { name: 'Obsidian', short: 'Ob', color: '#a88bfa', g: 'Văn phòng', exe: 'Obsidian.exe' },
  acrobat: { name: 'Adobe Acrobat', short: 'Ac', color: '#ff4b4b', g: 'Văn phòng', exe: 'Acrobat.exe' },
  zalo: { name: 'Zalo', short: 'Z', color: '#0a7cff', g: 'Chat & họp', run: true, exe: 'Zalo.exe' },
  telegram: { name: 'Telegram', short: 'Tg', color: '#2aabee', g: 'Chat & họp', exe: 'Telegram.exe' },
  discord: { name: 'Discord', short: 'D', color: '#5865f2', g: 'Chat & họp', exe: 'Discord.exe' },
  messenger: { name: 'Messenger', short: 'M', color: '#a334fa', g: 'Chat & họp', exe: 'Messenger.exe' },
  zoom: { name: 'Zoom', short: 'Zm', color: '#2d8cff', g: 'Chat & họp', exe: 'Zoom.exe' },
  teams: { name: 'Microsoft Teams', short: 'T', color: '#7b83eb', g: 'Chat & họp', exe: 'ms-teams.exe' },
  steam: { name: 'Steam', short: 'St', color: '#66c0f4', g: 'Game & giải trí', exe: 'steam.exe' },
  df: { name: 'Delta Force', short: 'DF', color: '#c8d400', g: 'Game & giải trí', exe: 'DeltaForceClient-Win64-Shipping.exe' },
  valorant: { name: 'VALORANT', short: 'Va', color: '#ff4655', g: 'Game & giải trí', exe: 'VALORANT.exe' },
  explorer: { name: 'File Explorer', short: 'Fe', color: '#f6c544', g: 'Hệ thống', run: true, exe: 'explorer.exe' },
  synk: { name: 'S.ynk', short: 'S', color: '#5cfb78', g: 'Hệ thống', run: true, exe: 'synk.exe' },
});
/** thêm app ngoài danh sách (chọn file .exe) — bản web giả lập */
export function mxCustomApp(exe: string): string {
  const name = exe.replace(/\.exe$/i, ''), k = 'x_' + name.toLowerCase().replace(/[^a-z0-9]/g, '');
  MX_APPS[k] ??= { name, short: name.slice(0, 2), color: '#9aa0b4', g: 'Khác', exe };
  return k;
}
/** việc gán được cho nút — nhóm để dễ chọn */
export const MX_ACTS: { g: string; items: [string, string][] }[] = [
  { g: 'Mặc định', items: [['middle', 'Nút giữa'], ['shift', 'Đổi chế độ cuộn'], ['fwd', 'Tiến'], ['back', 'Lùi'], ['hscroll', 'Cuộn ngang'], ['vdesk', 'Cử chỉ · màn hình ảo']] },
  { g: 'Sửa', items: [['undo', 'Hoàn tác'], ['redo', 'Làm lại'], ['copy', 'Sao chép'], ['paste', 'Dán']] },
  { g: 'Theo app', items: [['pan', 'Kéo khung nhìn (giữ + rê)'], ['brush', 'Cỡ cọ'], ['timeline', 'Cuộn timeline ngang'], ['tabs', 'Chuyển tab'], ['zoom', 'Phóng to / thu nhỏ']] },
  { g: 'S.ynk', items: [['snap', 'Chụp màn hình (S.ynk)'], ['micmute', 'Tắt tiếng mic'], ['media', 'Phát / dừng nhạc']] },
  { g: 'Khác', items: [['none', 'Không làm gì']] },
];
export const actName = (a: string) => MX_ACTS.flatMap(g => g.items).find(([k]) => k === a)?.[1] ?? a;
function mxWrite(what: string, f: (m: Mx) => string | void, ms = 400) { run(what, () => { const r = f(HW.mx); D.mx = clone(HW.mx); return r; }, ms); }
export const mxMap = (app: string, b: MxBtn, act: string) =>
  mxWrite(`${MX_APPS[app]?.short || 'Mọi app'} · ${MX_BTNS.find(x => x.k === b)!.name} = ${actName(act)}`, m => { m.map[app][b] = act; });
export const mxAddApp = (app: string) => mxWrite(`Thêm bộ nút cho ${MX_APPS[app].name}`, m => {
  if (m.apps.includes(app)) return; m.apps.push(app); m.map[app] = { ...m.map.all };
});
export const mxDelApp = (app: string) => mxWrite(`Bỏ bộ nút ${MX_APPS[app].name}`, m => { m.apps = m.apps.filter(a => a !== app); delete m.map[app]; });
export function mxSet<K extends keyof Mx>(what: string, k: K, v: Mx[K]) { mxWrite(what, m => { m[k] = v; }); }
export function mxFlow<K extends keyof Mx['flow']>(what: string, k: K, v: Mx['flow'][K]) { mxWrite(what, m => { m.flow[k] = v; }); }

/* ---- 09/12: trạng thái gọn 1 thiết bị — dùng chung tab Thiết bị / thẻ trang chủ / khay ---- */
export type DevSt = { t: string; pct?: number; charging?: boolean; low?: boolean; led?: string; ssd?: { used: number; temp: number; full: number; hot: number } };
export function devStatus(id: DevId): DevSt {
  if (isSsd(id)) return ssdStatus(id);
  if (id === 'mx' && D.mx) return { t: `${D.mx.battery}%`, pct: D.mx.battery, charging: D.mx.charging, low: D.mx.battery <= 15 };
  if (id === 'viper' && D.mouse) return { t: `${D.mouse.battery}%`, pct: D.mouse.battery, charging: D.mouse.charging, low: !D.mouse.charging && D.mouse.battery <= 35 };
  if (id === 'seiren' && D.mic) { const m = D.audio.flatMap(a => a[1]).find(e => e.capture)?.muted ?? false; return { t: m ? 'tắt tiếng' : 'đang thu', low: m }; }
  if (id === 'tp35' && D.dac) return { t: D.dac.stream.dsd ? 'DSD' : `${String(D.dac.stream.rate).replace('.', ',')} kHz`, led: D.dac.led ? ledOf(D.dac.stream).color : undefined };
  return { t: '' };
}
/** trang chủ / khay bấm 1 thiết bị → nhớ thiết bị rồi để Main mở tab Thiết bị */
export function openDev(id: DevId) { localStorage.setItem('synk.devOpen', id); dispatchEvent(new Event('synk-dev-open')); }
