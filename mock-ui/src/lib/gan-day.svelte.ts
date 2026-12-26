// Recent screenshots / recordings shown in the tray (web mock: fake files, real image clipboard).
import { ask } from './dlg.svelte';

export type Shot = { id: string; name: string; kind: 'img' | 'vid'; bytes: number; time: number; w: number; h: number; dur?: number; url: string };
export type Menu = { shot: Shot; x: number; y: number };
export type Card = { shot: Shot; title: string };

function thumb(seed: number, vid: boolean) {
  const c = document.createElement('canvas'); c.width = 640; c.height = 360;
  const x = c.getContext('2d')!;
  const g = x.createLinearGradient(0, 0, 640, 360);
  g.addColorStop(0, `hsl(${(seed * 47) % 360} 42% 34%)`); g.addColorStop(1, `hsl(${(seed * 47 + 70) % 360} 46% 16%)`);
  x.fillStyle = g; x.fillRect(0, 0, 640, 360);
  x.fillStyle = 'rgba(255,255,255,.9)'; x.fillRect(56, 52, 528, 256);
  x.fillStyle = `hsl(${(seed * 47) % 360} 30% 30%)`; x.fillRect(56, 52, 528, 34);
  x.fillStyle = 'rgba(20,20,30,.22)';
  for (let k = 0; k < 6; k++) x.fillRect(84, 112 + k * 30, 420 - ((seed * 61 + k * 83) % 220), 14);
  if (vid) { x.fillStyle = 'rgba(20,20,30,.5)'; x.fillRect(400, 150, 150, 120); }
  return c.toDataURL('image/png');
}

const pad = (n: number) => String(n).padStart(2, '0');
function fileName(sec: number, kind: 'img' | 'vid') {
  const d = new Date(sec * 1000);
  return `S.ynk_${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}_${pad(d.getHours())}-${pad(d.getMinutes())}-${pad(d.getSeconds())}.${kind === 'vid' ? 'mp4' : 'png'}`;
}
let seq = 0;
function make(kind: 'img' | 'vid', ago: number, bytes: number, dur?: number): Shot {
  const time = Date.now() / 1000 - ago, seed = ++seq;
  return { id: 's' + seed, name: fileName(time, kind), kind, bytes, time, w: 1920, h: 1080, dur, url: thumb(seed, kind === 'vid') };
}

export const R = $state<{ list: Shot[]; menu: Menu | null; view: Shot | null; card: Card | null; copied: string }>({
  list: [], menu: null, view: null, card: null, copied: '',
});

export function loadShots() {
  if (R.list.length) return;
  R.list = [make('img', 120, 220e3), make('vid', 900, 48e6, 84), make('img', 2400, 510e3), make('img', 5200, 180e3), make('vid', 14000, 12e6, 19), make('img', 86400, 330e3)];
}

export const size = (b: number) => (b >= 1e6 ? `${(b / 1e6).toFixed(b >= 1e8 ? 0 : 1).replace('.', ',')} MB` : `${Math.round(b / 1024)} KB`);
export const mmss = (s: number) => `${Math.floor(s / 60)}:${pad(Math.floor(s % 60))}`;
export const hm = (t: number) => new Date(t * 1000).toLocaleTimeString('vi', { hour: '2-digit', minute: '2-digit' });

let cardTimer = 0, copiedTimer = 0;
export function showCard(shot: Shot, title: string) {
  R.card = { shot, title };
  holdCard(false);
}
/** the card stays while the pointer is over it */
export function holdCard(hold: boolean) {
  clearTimeout(cardTimer);
  if (!hold) cardTimer = window.setTimeout(() => (R.card = null), 5000);
}

/** images go to the clipboard as bitmaps; a browser cannot copy a file, so video is only simulated */
export async function copyShot(shot: Shot) {
  let title = shot.kind === 'vid' ? 'Đã chép file video vào bộ nhớ đệm' : 'Đã chép vào bộ nhớ đệm';
  if (shot.kind === 'img') {
    try {
      const png = await (await fetch(shot.url)).blob();
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]);
    } catch { title = 'Trình duyệt không cho chép ảnh'; }
  }
  R.copied = shot.id;
  clearTimeout(copiedTimer);
  copiedTimer = window.setTimeout(() => (R.copied = ''), 1400);
  showCard(shot, title);
}

export async function removeShot(shot: Shot) {
  const what = shot.kind === 'vid' ? 'video' : 'ảnh';
  if (!(await ask({ title: `Chuyển ${what} này vào Thùng rác?`, list: [shot.name], body: 'Lấy lại được từ Thùng rác.', ok: 'Chuyển vào Thùng rác' }))) return;
  R.list = R.list.filter(s => s.id !== shot.id);
  if (R.card?.shot.id === shot.id) R.card = null;
  if (R.view?.id === shot.id) R.view = null;
}

export function openShot(shot: Shot) { showCard(shot, shot.kind === 'vid' ? 'Mở bằng trình phát mặc định (giả lập)' : 'Mở bằng app xem ảnh (giả lập)'); }
export function revealShot(shot: Shot) { showCard(shot, 'Đã chỉ tới file trong Pictures\\S.ynk (giả lập)'); }

/** what happens after a capture: saved, copied, announced */
export function fakeCapture(kind: 'img' | 'vid') {
  const shot = make(kind, 0, kind === 'vid' ? 8.4e6 : 260e3, kind === 'vid' ? 12 : undefined);
  R.list = [shot, ...R.list];
  copyShot(shot);
}

export function openMenu(e: MouseEvent, shot: Shot) {
  e.preventDefault();
  e.stopPropagation();
  // the keyboard menu key reports 0,0: anchor on the element instead
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  R.menu = { shot, x: e.clientX || r.left + 8, y: e.clientY || r.top + 8 };
}
