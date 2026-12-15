// 1.0.18 — nguồn âm thanh của Windows (loa / tai nghe / màn HDMI / Bluetooth / mic) cho trang chủ.
// Bản web: dữ liệu mẫu + mức tiếng giả. Bản GPUI: synk_core::periph::audio (list · set_volume · set_mute · set_default · peak).

export type AuKind = 'head' | 'spk' | 'hdmi' | 'bt' | 'digital' | 'mic';
export interface Au { id: string; name: string; capture: boolean; volume: number; muted: boolean; def: boolean; peak: number }

const MOCK: Au[] = [
  { id: 'r1', name: 'Speakers (Realtek(R) Audio)', capture: false, volume: 42, muted: false, def: false, peak: 0 },
  { id: 'r2', name: 'Headphones (TP35 Pro)', capture: false, volume: 50, muted: false, def: true, peak: 0 },
  { id: 'r3', name: 'Headphones (Razer Seiren V3 Chroma)', capture: false, volume: 78, muted: false, def: false, peak: 0 },
  { id: 'r4', name: 'LG ULTRAGEAR (NVIDIA High Definition Audio)', capture: false, volume: 100, muted: true, def: false, peak: 0 },
  { id: 'r5', name: 'Headphones (WH-1000XM4 Stereo)', capture: false, volume: 35, muted: false, def: false, peak: 0 },
  { id: 'c1', name: 'Microphone (Razer Seiren V3 Chroma)', capture: true, volume: 66, muted: false, def: true, peak: 0 },
  { id: 'c2', name: 'Microphone Array (Realtek(R) Audio)', capture: true, volume: 80, muted: false, def: false, peak: 0 },
];

export const A = $state({ list: MOCK.map(x => ({ ...x })), cap: false, msg: '' });

/** "Headphones (TP35 Pro)" → { dev: "TP35 Pro", port: "Headphones" } */
export function split(name: string): { dev: string; port: string } {
  const m = name.match(/^(.*?)\s*\((.*)\)\s*$/);
  if (!m) return { dev: name, port: '' };
  // "LG ULTRAGEAR (NVIDIA High Definition Audio)": phần ngoài ngoặc mới là tên thiết bị
  if (/nvidia|amd|intel|high definition/i.test(m[2])) return { dev: m[1], port: 'HDMI · ' + m[2].replace(/ High Definition Audio/i, '') };
  return { dev: m[2].replace(/\(R\)/g, ''), port: m[1] };
}

export function kind(a: Au): AuKind {
  const n = a.name.toLowerCase();
  if (a.capture) return 'mic';
  if (/hdmi|nvidia|amd high|displayport|display audio/.test(n)) return 'hdmi';
  if (/bluetooth|hands-free|stereo\)|wh-|airpods|buds/.test(n)) return 'bt';
  if (/spdif|digital|optical/.test(n)) return 'digital';
  if (/headphone|headset|tai nghe/.test(n)) return 'head';
  return 'spk';
}
export const KIND_NAME: Record<AuKind, string> = { head: 'Tai nghe', spk: 'Loa', hdmi: 'Màn hình', bt: 'Bluetooth', digital: 'Quang / số', mic: 'Micro' };

/** mặc định lên đầu → đang phát → tên */
export function sorted(cap: boolean): Au[] {
  return A.list.filter(a => a.capture === cap).sort((a, b) => (+b.def - +a.def) || (+(b.peak > 0.02) - +(a.peak > 0.02)) || a.name.localeCompare(b.name));
}

function say(m: string) { A.msg = m; setTimeout(() => { if (A.msg === m) A.msg = ''; }, 2200); }
const by = (id: string) => A.list.find(a => a.id === id);
export function setVol(id: string, v: number) { const a = by(id); if (a) { a.volume = Math.max(0, Math.min(100, Math.round(v))); if (a.muted && v > 0) a.muted = false; } }
export function toggleMute(id: string) { const a = by(id); if (a) { a.muted = !a.muted; say(`${split(a.name).dev}: ${a.muted ? 'đã tắt tiếng' : 'bật tiếng'}`); } }
export function setDefault(id: string) {
  const a = by(id); if (!a) return;
  for (const x of A.list) if (x.capture === a.capture) x.def = x.id === id;
  say(`${a.capture ? 'Mic' : 'Âm thanh'} mặc định → ${split(a.name).dev}`);
}

// mức tiếng giả: thiết bị mặc định đang "phát nhạc", Seiren tai nghe thỉnh thoảng có tiếng
let t = 0;
setInterval(() => {
  t += 0.12;
  for (const a of A.list) {
    const on = a.def || (a.id === 'r3' && Math.sin(t / 3) > 0.4);
    const base = on && !a.muted ? (0.35 + 0.3 * Math.abs(Math.sin(t * 2.3)) + 0.25 * Math.random()) * (a.volume / 100) : 0;
    a.peak = a.peak * 0.55 + base * 0.45;
  }
}, 90);
