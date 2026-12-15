// 0.9 B1 — Hút màu: định dạng màu + lịch sử 20 màu (localStorage chung giữa lớp phủ Chụp và cửa sổ chính, đồng bộ qua sự kiện storage).
import { isTauri } from './state.svelte';

export type Fmt = 'hex' | 'rgb' | 'hsl' | 'cmyk';
export const FMTS: Fmt[] = ['hex', 'rgb', 'hsl', 'cmyk'];
export const FMT_NAME: Record<Fmt, string> = { hex: 'HEX', rgb: 'RGB', hsl: 'HSL', cmyk: 'CMYK' };
export type RGB = [number, number, number];

const HKEY = 'synk.colors', FKEY = 'synk.colorFmt', MAX = 20;
const read = (): string[] => { try { const v = JSON.parse(localStorage.getItem(HKEY) || '[]'); return Array.isArray(v) ? v.filter(x => /^#[0-9A-F]{6}$/.test(x)).slice(0, MAX) : []; } catch { return []; } };
export const COL = $state({
  hist: (typeof localStorage !== 'undefined' ? read() : []) as string[],
  fmt: ((typeof localStorage !== 'undefined' && localStorage.getItem(FKEY)) || 'hex') as Fmt,
});
if (typeof window !== 'undefined') addEventListener('storage', e => {
  if (e.key === HKEY) COL.hist = read();
  if (e.key === FKEY && e.newValue) COL.fmt = e.newValue as Fmt;
});

export const hex = ([r, g, b]: RGB) => '#' + [r, g, b].map(v => v.toString(16).padStart(2, '0')).join('').toUpperCase();
export const fromHex = (h: string): RGB => { const n = parseInt(h.slice(1), 16); return [n >> 16 & 255, n >> 8 & 255, n & 255]; };
export function hsl([r, g, b]: RGB): [number, number, number] {
  const R = r / 255, G = g / 255, B = b / 255, mx = Math.max(R, G, B), mn = Math.min(R, G, B), l = (mx + mn) / 2, d = mx - mn;
  if (!d) return [0, 0, Math.round(l * 100)];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = mx === R ? ((G - B) / d) % 6 : mx === G ? (B - R) / d + 2 : (R - G) / d + 4;
  return [Math.round((h * 60 + 360) % 360), Math.round(s * 100), Math.round(l * 100)];
}
export function cmyk([r, g, b]: RGB): [number, number, number, number] {
  const k = 1 - Math.max(r, g, b) / 255;
  if (k >= 1) return [0, 0, 0, 100];
  const f = (v: number) => Math.round(((1 - v / 255 - k) / (1 - k)) * 100);
  return [f(r), f(g), f(b), Math.round(k * 100)];
}
export function fmt(c: RGB, f: Fmt = COL.fmt): string {
  if (f === 'rgb') return `rgb(${c[0]}, ${c[1]}, ${c[2]})`;
  if (f === 'hsl') { const [h, s, l] = hsl(c); return `hsl(${h}, ${s}%, ${l}%)`; }
  if (f === 'cmyk') { const [C, M, Y, K] = cmyk(c); return `cmyk(${C}%, ${M}%, ${Y}%, ${K}%)`; }
  return hex(c);
}
/** chữ đen hay trắng trên nền màu này */
export const ink = ([r, g, b]: RGB) => (0.299 * r + 0.587 * g + 0.114 * b) / 255 > 0.6 ? '#111' : '#fff';

export function nextFmt() { COL.fmt = FMTS[(FMTS.indexOf(COL.fmt) + 1) % FMTS.length]; localStorage.setItem(FKEY, COL.fmt); }
export function pushHist(h: string) { COL.hist = [h, ...COL.hist.filter(x => x !== h)].slice(0, MAX); localStorage.setItem(HKEY, JSON.stringify(COL.hist)); }
export function clearHist() { COL.hist = []; localStorage.setItem(HKEY, '[]'); }

export async function copyText(t: string) {
  if (isTauri) { const { invoke } = await import('@tauri-apps/api/core'); await invoke('clip_text', { text: t }); }
  else await navigator.clipboard?.writeText(t).catch(() => {});
}
