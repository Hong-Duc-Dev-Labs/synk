// Ổ Samsung trong khung thiết bị: T7 Shield 4 TB và T7 1 TB (bản web: số liệu giả).
// Bản thật: dung lượng / tốc độ lấy từ metrics.rs, nhiệt + tuổi thọ từ SMART NVMe qua USB, chính sách ghi từ Device Manager.
import { S, mockCtl } from './state.svelte';
import { E, tryEject, reconnect, active } from './eject.svelte';

export type SsdId = 't7s' | 't7';
export const isSsd = (id: string): id is SsdId => id === 't7s' || id === 't7';
type Opt = { nick: string; color: string; fonts: boolean; backup: boolean; open: boolean; remind: boolean; remindAt: string; hot: number; full: number; quick: boolean };
export type Ssd = { letter: string; model: string; cap: string; link: string; maxR: number; maxW: number; temp: number; life: number; written: string; hours: number; fw: string; opt: Opt };
const base = (nick: string, color: string, own: boolean): Opt => ({ nick, color, fonts: own, backup: own, open: false, remind: own, remindAt: '17:30', hot: 60, full: 90, quick: true });
const KEY = 'synk.ssd';
const saved = JSON.parse(localStorage.getItem(KEY) || '{}') as Partial<Record<SsdId, Partial<Opt>>>;
export const X = $state<Record<SsdId, Ssd>>({
  t7s: { letter: 'G', model: 'T7 Shield', cap: '4 TB', link: 'USB 3.2 Gen 2 · 10 Gb/s', maxR: 1050, maxW: 1000, temp: 41, life: 97, written: '38,4 TB', hours: 1260, fw: 'FXI7', opt: { ...base('Ổ dự án', '#32c879', true), ...saved.t7s } },
  t7: { letter: 'E', model: 'T7', cap: '1 TB', link: 'USB 3.2 Gen 2 · 10 Gb/s', maxR: 1050, maxW: 1000, temp: 36, life: 99, written: '6,2 TB', hours: 310, fw: 'FXG4', opt: { ...base('Ổ dự phòng', '#64d5f0', false), ...saved.t7 } },
});
export function ssdSet<K extends keyof Opt>(id: SsdId, k: K, v: Opt[K]) {
  X[id].opt[k] = v; localStorage.setItem(KEY, JSON.stringify({ t7s: X.t7s.opt, t7: X.t7.opt }));
}
export const tracked = (id: SsdId) => S.target === X[id].letter;
export const driveOf = (id: SsdId) => S.drives.find(d => d.letter === X[id].letter) ?? null;
export const usedPct = (id: SsdId) => { const d = driveOf(id); return d ? Math.round(((d.total - d.free) / d.total) * 100) : 0; };
/** đã ngắt an toàn, cáp còn cắm */
export const isOff = (id: SsdId) => tracked(id) && E.phase === 'done';
export function ssdStatus(id: SsdId): { t: string; low?: boolean; ssd?: { used: number; temp: number; full: number; hot: number } } {
  if (tracked(id) && E.phase !== 'live') return { t: E.phase === 'done' ? 'đã ngắt' : E.phase === 'ejecting' ? 'đang tháo…' : 'đang nối lại…' };
  const u = usedPct(id), x = X[id];
  return { t: '', low: u >= x.opt.full || x.temp >= x.opt.hot, ssd: { used: u, temp: x.temp, full: x.opt.full, hot: x.opt.hot } };
}
/** theo dõi ổ này: nút trượt, màn chấm và khay đi theo nó */
export function track(id: SsdId) {
  if (E.phase !== 'live') return;
  mockCtl.target = X[id].letter; S.target = X[id].letter; S.drive = driveOf(id);
}
export async function ssdEject(id: SsdId) { if (E.phase !== 'live') return; track(id); await tryEject(); }
export { reconnect as ssdReconnect };
export const ssdHeld = (id: SsdId) => (tracked(id) && E.phase === 'live' ? active().length : 0);
/** rút cáp / cắm lại (giả lập): cắm lại ổ vừa tháo thì nhận ngay, không phải mở lại app */
export function ssdPlug(id: SsdId, on: boolean) {
  const L = X[id].letter;
  mockCtl.out = on ? mockCtl.out.filter(x => x !== L) : [...mockCtl.out.filter(x => x !== L), L];
  if (on && E.phase === 'done' && E.letter === L) { E.phase = 'live'; mockCtl.phase = 'live'; mockCtl.target = L; E.ejText = 'Trượt để tháo'; E.note = ''; }
}
