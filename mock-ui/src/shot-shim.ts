// GĐ 2 (bản Rust): chế độ ảnh chuẩn — chỉ bật khi mở trên trình duyệt với ?shot=1 (exe Tauri không bao giờ có tham số này).
// Mọi thứ theo thời gian chạy trên ĐỒNG HỒ GIẢ: setTimeout/setInterval/requestAnimationFrame/performance.now/Date + Math.random
// theo hạt giống cố định. main.ts gọi window.__shotRun() sau khi mount → tua đúng `?t=` giây ảo (mặc định 30) theo bước 50 ms,
// rồi đóng băng hết → mỗi lần chụp ra đúng 1 ảnh, để so với bản GPUI (app-rs\tools\chuan-ui).
// Phải là import ĐẦU TIÊN trong main.ts để chạy trước mọi module khác.
const q = new URLSearchParams(location.search);
export const SHOT = q.has('shot') && !('__TAURI_INTERNALS__' in window);

if (SHOT) {
  // ---- số giả theo hạt giống (mulberry32) ----
  let a = Number(q.get('seed') || 20261208) >>> 0;
  Math.random = () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };

  // ---- đồng hồ giả ----
  const realTimeout = window.setTimeout.bind(window);
  const realRaf = window.requestAnimationFrame.bind(window);
  let vnow = 0, nextId = 1, frozen = false, frameT = 0;   // frameT: giờ truyền cho khung vẽ sau khi đóng băng (tăng dần để vòng giới hạn hình/giây vẫn vẽ)
  type T = { at: number; fn: Function; args: any[]; every: number | null };
  const timers = new Map<number, T>();
  let rafQ: [number, FrameRequestCallback][] = [];
  const add = (fn: any, ms: any, args: any[], every: boolean) => {
    const id = nextId++, d = Math.max(0, Number(ms) || 0);
    if (typeof fn === 'function') timers.set(id, { at: vnow + d, fn, args, every: every ? Math.max(1, d) : null });
    return id;
  };
  (window as any).setTimeout = (fn: any, ms?: any, ...args: any[]) => add(fn, ms, args, false);
  (window as any).setInterval = (fn: any, ms?: any, ...args: any[]) => add(fn, ms, args, true);
  (window as any).clearTimeout = (window as any).clearInterval = (id: number) => { timers.delete(id); };
  // đã đóng băng: vẫn vẽ khung thật (canvas bị ResizeObserver xoá thì vẽ lại) nhưng đồng hồ đứng yên → hình không đổi
  (window as any).requestAnimationFrame = (cb: FrameRequestCallback) => { const id = nextId++; if (frozen) realRaf(() => cb(vnow + (frameT += 100))); else rafQ.push([id, cb]); return id; };
  (window as any).cancelAnimationFrame = (id: number) => { rafQ = rafQ.filter(r => r[0] !== id); };
  performance.now = () => vnow;
  const base = Date.UTC(2026, 11, 8, 7, 0, 0);   // 08/12/2026 14:00 giờ VN
  const RealDate = Date;
  class FixedDate extends RealDate {
    constructor(...args: any[]) { if (args.length) super(...(args as [])); else super(base + vnow); }
    static now() { return base + vnow; }
  }
  (window as any).Date = FixedDate;

  const runDue = (until: number) => {
    for (let guard = 0; guard < 10000; guard++) {
      let best: [number, T] | null = null;
      for (const e of timers) if (e[1].at <= until && (!best || e[1].at < best[1].at)) best = e;
      if (!best) break;
      const [id, t] = best;
      vnow = Math.max(vnow, t.at);
      if (t.every) t.at += t.every; else timers.delete(id);
      try { t.fn(...t.args); } catch (e) { console.error(e); }
    }
    vnow = until;
  };
  const flushRaf = () => {
    const q2 = rafQ; rafQ = [];
    for (const [, cb] of q2) { try { cb(vnow); } catch (e) { console.error(e); } }
  };
  const yieldReal = () => new Promise<void>(r => realTimeout(r, 0));

  (window as any).__shotRun = async () => {
    const total = Number(q.get('t') || 30) * 1000, step = 50;
    await yieldReal();
    for (let t = step; t <= total; t += step) {
      runDue(t);
      flushRaf();
      await yieldReal();   // cho Svelte cập nhật DOM giữa các bước
    }
    flushRaf(); await yieldReal();
    frozen = true; timers.clear();
    const last = rafQ; rafQ = []; for (const [, cb] of last) realRaf(() => cb(vnow + (frameT += 100)));
    if (q.has('dump')) await dumpTree();
    document.documentElement.classList.add('shot-ready');
    document.title = 'SHOT_READY';
  };
  // ?dump=1: cây phần tử đang hiện + style đã tính (chuẩn để dựng bản GPUI) → <script id="shot-dump"> (Edge --dump-dom xuất ra)
  // Mỗi nút: [thẻ, lớp, x, y, w, h, {style khác mặc định / khác cha}, chữ trực tiếp, [con]]
  const PROPS = ['display', 'position', 'flex-direction', 'flex-wrap', 'align-items', 'justify-content', 'gap', 'row-gap', 'column-gap',
    'grid-template-columns', 'grid-template-rows', 'margin-top', 'margin-right', 'margin-bottom', 'margin-left',
    'flex-grow', 'flex-shrink', 'flex-basis', 'align-self', 'min-width', 'max-width', 'padding-top', 'padding-right', 'padding-bottom', 'padding-left',
    'border-top-width', 'border-right-width', 'border-bottom-width', 'border-left-width', 'border-top-color', 'border-style',
    'border-top-left-radius', 'border-top-right-radius', 'border-bottom-right-radius', 'border-bottom-left-radius',
    'background-color', 'background-image', 'box-shadow', 'opacity', 'overflow', 'backdrop-filter', 'outline', 'z-index',
    'color', 'font-family', 'font-size', 'font-weight', 'font-style', 'line-height', 'letter-spacing', 'text-align', 'text-transform',
    'white-space', 'text-overflow', 'fill', 'stroke', 'stroke-width', 'cursor', 'transform'];
  const INHERIT = new Set(['color', 'font-family', 'font-size', 'font-weight', 'font-style', 'line-height', 'letter-spacing', 'text-align',
    'text-transform', 'white-space', 'fill', 'stroke', 'stroke-width', 'cursor']);
  const DEF: Record<string, string[]> = {
    position: ['static'], 'flex-direction': ['row'], 'flex-wrap': ['nowrap'], 'align-items': ['normal'], 'justify-content': ['normal'],
    gap: ['normal'], 'row-gap': ['normal'], 'column-gap': ['normal'], 'grid-template-columns': ['none'], 'grid-template-rows': ['none'],
    'border-style': ['none'], 'background-color': ['rgba(0, 0, 0, 0)'], 'background-image': ['none'], 'box-shadow': ['none'], opacity: ['1'],
    'flex-grow': ['0'], 'flex-shrink': ['1'], 'flex-basis': ['auto'], 'align-self': ['auto'], 'min-width': ['auto', '0px'], 'max-width': ['none'],
    overflow: ['visible'], 'backdrop-filter': ['none'], 'z-index': ['auto'], 'text-overflow': ['clip'], transform: ['none'],
  };
  const dumpTree = async () => {
    const state = (window as any).__shotState ? await (window as any).__shotState() : null;   // main.ts: số liệu lúc đóng băng
    const walk = (el: Element, parent: CSSStyleDeclaration | null): any => {
      const cs = getComputedStyle(el), r = el.getBoundingClientRect();
      if (cs.display === 'none' || (r.width === 0 && r.height === 0 && el.tagName !== 'svg')) return null;
      const st: Record<string, string> = {};
      for (const p of PROPS) {
        const v = cs.getPropertyValue(p);
        if (!v || (DEF[p] && DEF[p].includes(v))) continue;
        if (/^(padding|margin|border-.*-width)/.test(p) && v === '0px') continue;
        if (/radius$/.test(p) && v === '0px') continue;
        if (p === 'border-top-color' && cs.borderTopWidth === '0px') continue;
        if (INHERIT.has(p) && parent && parent.getPropertyValue(p) === v) continue;
        st[p] = v;
      }
      const text = [...el.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent!.trim()).filter(Boolean).join(' ');
      const kids = el.tagName === 'svg' ? [] : [...el.children].map(c => walk(c, cs)).filter(Boolean);
      const cls = typeof (el as HTMLElement).className === 'string' ? (el as HTMLElement).className : el.getAttribute('class') || '';
      return [el.tagName.toLowerCase(), cls.trim(), Math.round(r.x * 10) / 10, Math.round(r.y * 10) / 10, Math.round(r.width * 10) / 10,
        Math.round(r.height * 10) / 10, st, text, kids];
    };
    const out = document.createElement('script');
    out.type = 'application/json'; out.id = 'shot-dump';
    const root = document.getElementById('app')!;
    out.textContent = JSON.stringify({ url: location.search, vw: innerWidth, vh: innerHeight, tree: walk(root, getComputedStyle(document.body)), state });
    document.body.appendChild(out);
  };

  document.documentElement.classList.add('shot');
  // hiệu ứng CSS chạy theo giờ thật → dừng ở khung đầu, tắt chuyển tiếp (chỉ trong chế độ ảnh chuẩn)
  const st = document.createElement('style');
  st.textContent = '*,*::before,*::after{animation-play-state:paused!important;animation-delay:0s!important;transition:none!important;caret-color:transparent!important}';
  document.head.appendChild(st);
}
