// 09/12 — "Hiện phím / chuột" bản web (thử trước khi chuyển GPUI): chép logic `synk-core\src\inputviz.rs`, nghe phím/chuột của
// TRANG (không phải hook toàn máy). Cấu hình dùng đúng tên trường `Config` Rust (snake_case) → hienphim.json.
// Riêng tư như bản Rust: mặc định chỉ hiện phím tắt, không ghi phím ra đâu cả.

export type Config = {
  enabled: boolean; filter: 'shortcuts' | 'all'; linger_ms: number; max_history: number; show_press_count: boolean;
  anchor: 'top_left' | 'top_center' | 'top_right' | 'bottom_left' | 'bottom_center' | 'bottom_right';
  margin_x: number; margin_y: number; key_size: number; key_style: 'minimal' | 'keycap' | 'flat' | 'paper';
  /** 09/12 (kiểu Keyviz): hiệu ứng xuất hiện + thời gian (ms) */
  anim: 'none' | 'fade' | 'wham' | 'grow' | 'slide'; anim_ms: number;
  key_color: string; modifier_color: string; text_color: string; border_color: string;
  show_mouse: boolean; mouse_variant: 'outline' | 'wheel' | 'split' | 'shield'; mouse_size: number; mouse_offset_x: number; mouse_offset_y: number; mouse_offset_linked: boolean;
  show_clicks: boolean; mouse_events_in_keys: boolean; drag_threshold: number;
};
export const DEFAULT: Config = {
  enabled: false, filter: 'shortcuts', linger_ms: 2000, max_history: 3, show_press_count: true, anchor: 'bottom_right',
  margin_x: 40, margin_y: 40, key_size: 26, key_style: 'keycap', key_color: '#1c1c1ef0', modifier_color: '#2b2440f0', text_color: '#ffffff', border_color: '#ffffff33',
  show_mouse: true, mouse_variant: 'wheel', mouse_size: 64, mouse_offset_x: 40, mouse_offset_y: 40, mouse_offset_linked: true, show_clicks: true, mouse_events_in_keys: true, drag_threshold: 50,
  anim: 'wham', anim_ms: 240,
};
const KEY = 'synk.hienphim';
const load = (): Config => {
  try {
    const c: Config = { ...DEFAULT, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
    if (c.margin_x === 48 && c.margin_y === 72) { c.margin_x = 40; c.margin_y = 40; }   // 1.0.15: lề mặc định cũ → 40 × 40
    return c;
  } catch { return { ...DEFAULT }; }
};

type Group = { keys: [string, boolean][]; count: number; last: number; held: boolean; id: number };
export const KV = $state({
  cfg: load(),
  groups: [] as Group[],
  mouse: { x: -999, y: -999, left: false, right: false, middle: false, wheel: 0, wheelAt: 0 },
  clicks: [] as { x: number; y: number; at: number; id: number }[],
  now: 0,
  /** đang mở tab Hiện phím: khung xem trước nhận phím / chuột kể cả khi lớp phủ tắt */
  preview: false,
});
const live = () => KV.cfg.enabled || KV.preview;
const persist = () => localStorage.setItem(KEY, JSON.stringify(KV.cfg));
export function change(f: (c: Config) => void) { f(KV.cfg); persist(); wake(); }
export function reset() { KV.cfg = { ...DEFAULT, enabled: KV.cfg.enabled }; persist(); }
export function setEnabled(on: boolean) { change(c => (c.enabled = on)); if (!on) { KV.groups = []; KV.clicks = []; held.clear(); } }

/* ---------- tên phím (key_label của Rust) ---------- */
const MODS: Record<string, [string, number]> = { Control: ['Ctrl', 0], Meta: ['Win', 1], Alt: ['Alt', 2], Shift: ['Shift', 3] };
const NAMES: Record<string, string> = {
  Backspace: '⌫', Tab: 'Tab', Enter: 'Enter', NumpadEnter: 'Enter', Pause: 'Pause', CapsLock: 'Caps', Escape: 'Esc', Space: 'Space',
  PageUp: 'PgUp', PageDown: 'PgDn', End: 'End', Home: 'Home', ArrowLeft: '←', ArrowUp: '↑', ArrowRight: '→', ArrowDown: '↓',
  PrintScreen: 'PrtSc', Insert: 'Ins', Delete: 'Del', ContextMenu: 'Menu', Semicolon: ';', Equal: '=', Comma: ',', Minus: '-',
  Period: '.', Slash: '/', Backquote: '`', BracketLeft: '[', Backslash: '\\', BracketRight: ']', Quote: "'",
};
const SPECIAL = /^(Backspace|Tab|Enter|NumpadEnter|Escape|Space|PageUp|PageDown|End|Home|Arrow\w+|PrintScreen|Insert|Delete|F\d+)$/;
function label(code: string) {
  if (NAMES[code]) return NAMES[code];
  const m = code.match(/^Key([A-Z])$/) || code.match(/^Digit(\d)$/) || code.match(/^(F\d+)$/);
  if (m) return m[1];
  const n = code.match(/^Numpad(\d)$/); return n ? 'Num ' + n[1] : code;
}
const rank = (m: string) => Object.values(MODS).find(v => v[0] === m)![1];

const held = new Set<string>();
let gid = 0, down: { x: number; y: number; btn: 'left' | 'right' | 'middle' } | null = null;
const combo = (main: string | null): [string, boolean][] => {
  const o: [string, boolean][] = [...held].sort((a, b) => rank(a) - rank(b)).map(m => [m, true]);
  if (main) o.push([main, false]); return o;
};
function show(keys: [string, boolean][], isHeld = false) {
  const c = KV.cfg, now = performance.now(), sig = keys.map(k => k[0]).join('+'), last = KV.groups.at(-1);
  if (last && last.keys.map(k => k[0]).join('+') === sig && now - last.last < c.linger_ms) { last.count++; last.last = now; last.held = isHeld; wake(); return; }
  KV.groups.push({ keys, count: 1, last: now, held: isHeld, id: ++gid });
  while (KV.groups.length > c.max_history) KV.groups.shift();
  wake();
}
const hasMod = () => held.has('Ctrl') || held.has('Alt') || held.has('Win');
const release = () => { const g = KV.groups.at(-1); if (g) { g.held = false; g.last = performance.now(); } wake(); };
const BTN = ['left', 'middle', 'right'] as const;
const BL = { left: 'Click', right: 'Right Click', middle: 'Middle Click' };

function onKeyDown(e: KeyboardEvent) {
  if (!live()) return;
  const m = MODS[e.key]; if (m) { held.add(m[0]); return; }
  if ((e.target as HTMLElement)?.closest?.('.kv-pad') && !['F5', 'F12'].includes(e.key)) e.preventDefault();
  if (e.repeat) { const g = KV.groups.at(-1); if (g) g.last = performance.now(); return; }
  if (KV.cfg.filter === 'all' || hasMod() || SPECIAL.test(e.code)) show(combo(label(e.code)), true);
}
function onKeyUp(e: KeyboardEvent) { const m = MODS[e.key]; if (m) held.delete(m[0]); release(); }
function onDown(e: MouseEvent) {
  if (!live()) return;
  const b = BTN[e.button] ?? 'left';
  KV.mouse[b] = true; down = { x: e.clientX, y: e.clientY, btn: b };
  if (KV.cfg.show_clicks) KV.clicks.push({ x: e.clientX, y: e.clientY, at: performance.now(), id: ++gid });
  if (KV.cfg.mouse_events_in_keys && (hasMod() || held.has('Shift') || KV.cfg.filter === 'all')) show(combo(BL[b]), true);
  wake();
}
function onUp(e: MouseEvent) { KV.mouse[BTN[e.button] ?? 'left'] = false; down = null; release(); }
function onMove(e: MouseEvent) {
  KV.mouse.x = e.clientX; KV.mouse.y = e.clientY;
  if (!live()) return;
  if (down && Math.hypot(e.clientX - down.x, e.clientY - down.y) * devicePixelRatio >= KV.cfg.drag_threshold) {
    const g = KV.groups.at(-1);
    if (g && g.keys.at(-1)?.[0] === BL[down.btn]) g.keys[g.keys.length - 1] = ['Drag', false];
    down = null;
  }
  wake();
}
function onWheel(e: WheelEvent) {
  if (!live()) return;
  KV.mouse.wheel = e.deltaY < 0 ? 1 : -1; KV.mouse.wheelAt = performance.now();
  if (KV.cfg.mouse_events_in_keys && hasMod()) show(combo(e.deltaY < 0 ? 'Wheel ↑' : 'Wheel ↓'));
  wake();
}

/* ---------- đồng hồ: chỉ chạy khi có thứ đang hiện / mờ dần ---------- */
let raf = 0;
function wake() { if (!raf) raf = requestAnimationFrame(tick); }
function tick() {
  raf = 0;
  const now = performance.now(), c = KV.cfg;
  KV.now = now;
  if (KV.groups.some(g => !g.held && now - g.last >= c.linger_ms + 300)) KV.groups = KV.groups.filter(g => g.held || now - g.last < c.linger_ms + 300);
  if (KV.clicks.some(k => now - k.at >= 500)) KV.clicks = KV.clicks.filter(k => now - k.at < 500);
  if (KV.groups.length || KV.clicks.length || now - KV.mouse.wheelAt < 500) wake();
}
/** độ mờ: 300 ms cuối của linger mờ dần */
export const alpha = (g: Group) => g.held ? 1 : Math.max(0, Math.min(1, (KV.cfg.linger_ms + 300 - (KV.now - g.last)) / 300));

let started = false;
export function startKeyviz() {
  if (started) return; started = true;
  addEventListener('keydown', onKeyDown, true); addEventListener('keyup', onKeyUp, true);
  addEventListener('mousedown', onDown, true); addEventListener('mouseup', onUp, true);
  addEventListener('mousemove', onMove, true); addEventListener('wheel', onWheel, { capture: true, passive: true });
  addEventListener('blur', () => { held.clear(); KV.mouse.left = KV.mouse.right = KV.mouse.middle = false; });   // chống kẹt phím
}
