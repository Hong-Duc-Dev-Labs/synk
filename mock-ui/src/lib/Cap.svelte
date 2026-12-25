<script lang="ts">
  import { ARROWS, arrowLine, bendOf, trimEnd, type ArrowStyle } from './muiten';
  // Cửa sổ phủ khi chụp (index.html?w=cap). Ảnh đứng hình từ Rust (capture.rs) → khoanh vùng / bấm cửa sổ / F = cả màn
  // → thanh vẽ nổi sát vùng. Mỗi lần ảnh đổi: tự vào clipboard + ghi file (Pictures\S.ynk). Esc / Enter = xong.
  // 07/12: thanh trên cùng kiểu Snipping Tool [Ảnh | Video] · [Vùng · Cửa sổ · Toàn màn]. Video: khoanh → Bắt đầu →
  // đếm 3-2-1 → cap_rec (Rust đóng lớp phủ, quay đúng vùng, hiện thanh nổi Dừng / Huỷ không lọt vào video).
  import { onMount, untrack } from 'svelte';
  import Gi from './Gi.svelte';
  import { isTauri } from './state.svelte';
  import Vu from './Vu.svelte';
  import ColorPick from './ColorPick.svelte';
  import { levels } from './vu';

  type R = { x: number; y: number; w: number; h: number };
  type Meta = { w: number; h: number; wins: R[]; monitors: R[]; id: number; mode?: string; cur?: P; kind?: string };
  type Kind = 'img' | 'vid' | 'col';   // 0.9 B1: col = hút màu + thước
  type ShapeMode = 'rect' | 'win' | 'full';
  const SHAPES: { id: ShapeMode; label: string; tip: string; d: string }[] = [
    { id: 'rect', label: 'Vùng', tip: 'Kéo để khoanh vùng chữ nhật (bấm = cửa sổ dưới chuột)', d: 'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5' },
    { id: 'win', label: 'Cửa sổ', tip: 'Bấm vào cửa sổ muốn chụp', d: 'M3 5h18v14H3zM3 9h18' },
    { id: 'full', label: 'Toàn màn', tip: 'Bấm vào màn hình muốn chụp', d: 'M3 4h18v13H3zM8 21h8M12 17v4' },
  ];
  type P = [number, number];
  type Shape =
    | { t: 'arrow' | 'rect' | 'ellipse' | 'blur'; a: P; b: P; c: string; w: number; st?: ArrowStyle; bend?: number }
    | { t: 'pen' | 'marker'; pts: P[]; c: string; w: number }
    | { t: 'text'; a: P; s: string; c: string; size: number; st: TStyle }
    | { t: 'num'; a: P; n: number; c: string; w: number };
  type Tool = 'sel' | 'arrow' | 'rect' | 'ellipse' | 'pen' | 'marker' | 'text' | 'num' | 'blur';
  /** kiểu chữ như story IG/FB: viền chữ · nền đặc bo tròn · nền mờ trong */
  type TStyle = 'outline' | 'box' | 'soft';
  const TSTYLES: { id: TStyle; tip: string }[] = [
    { id: 'outline', tip: 'Viền chữ' }, { id: 'box', tip: 'Nền đặc bo tròn' }, { id: 'soft', tip: 'Nền mờ trong' }];
  /** chữ đen hay trắng trên nền màu c (độ sáng cảm nhận) */
  const ink = (c: string) => { const n = parseInt(c.slice(1), 16), l = (0.299 * (n >> 16 & 255) + 0.587 * (n >> 8 & 255) + 0.114 * (n & 255)) / 255; return l > 0.6 ? '#111111' : '#ffffff'; };

  // bảng màu chuẩn SCCTLM + trắng / đen / đỏ (kế hoạch mục 1)
  const COLORS = ['#ff4d4d', '#B8EE8A', '#D984F7', '#64D5F0', '#EB947F', '#ffffff', '#111111'];
  const WIDTHS = [3, 5, 9];
  const TOOLS: { id: Tool; tip: string; d: string }[] = [
    { id: 'sel', tip: 'Chọn chữ (V) — kéo qua chữ để bôi đen · nháy đúp = 1 từ, nháy ba = cả dòng · Ctrl+A chọn hết · Ctrl+C chép', d: 'M9 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H9M15 4h-2a1 1 0 0 0-1 1M15 20h-2a1 1 0 0 1-1-1M9 12h6' },
    { id: 'arrow', tip: 'Mũi tên (A)', d: 'M5 19L19 5M19 5h-8M19 5v8' },
    { id: 'rect', tip: 'Khung (R) · giữ Shift = vuông', d: 'M4 6h16v12H4z' },
    { id: 'ellipse', tip: 'Elip (E) · giữ Shift = tròn', d: 'M12 6c4.4 0 8 2.7 8 6s-3.6 6-8 6-8-2.7-8-6 3.6-6 8-6z' },
    { id: 'pen', tip: 'Bút (P)', d: 'M4 20l4-1L19 8l-3-3L5 16l-1 4zM14 6l3 3' },
    { id: 'marker', tip: 'Bút dạ quang (H)', d: 'M9 15l-4 5h5l2-2M9 15l7-11 4 3-7 11-4-3z' },
    { id: 'text', tip: 'Chữ (T)', d: 'M5 6V4h14v2M12 4v16M9 20h6' },
    { id: 'num', tip: 'Số thứ tự ①②③ (N)', d: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM11 8l2-1v10' },
    { id: 'blur', tip: 'Làm mờ — che thông tin (B)', d: 'M4 4h4v4H4zM12 4h4v4h-4zM8 8h4v4H8zM16 8h4v4h-4zM4 12h4v4H4zM12 12h4v4h-4zM8 16h4v4H8zM16 16h4v4h-4z' },
  ];

  let cv: HTMLCanvasElement;
  let meta = $state<Meta | null>(null);
  let base = $state.raw<HTMLCanvasElement | null>(null);
  let phase = $state<'pick' | 'drag' | 'edit' | 'ready' | 'count'>('pick');
  let kind = $state<Kind>('img'), shape = $state<ShapeMode>('rect');
  let count = $state(0), countT = 0;
  /** chỉ bản web: chữ trên ảnh thử + câu dịch mẫu [chữ, x, y, cao] */
  const FAKE: [string, number, number, number][] = [['Eject your drive safely', 120, 120, 34], ['Close every app that is still using the drive,', 120, 180, 24], ['then slide the button to unplug it.', 120, 210, 24], ['Your files stay exactly where you left them.', 120, 270, 24]];
  const FAKE_VI: Record<string, string> = { 'Eject your drive safely': 'Tháo ổ đĩa an toàn', 'Close every app that is still using the drive, then slide the button to unplug it.': 'Đóng mọi ứng dụng còn đang dùng ổ, rồi trượt nút để rút ra.', 'Your files stay exactly where you left them.': 'File của bạn vẫn nằm nguyên chỗ cũ.' };
  type RO = { fps: number; audio: boolean; mic: boolean; mic_err?: string };
  let recOpt = $state<RO>({ fps: 30, audio: true, mic: false });
  /** mức âm trực tiếp (0..1) khi đang ở bảng Bắt đầu */
  let lv = $state({ sys: 0, mic: 0 });
  $effect(() => {
    if (phase !== 'ready' || kind !== 'vid') return;
    return levels((s, m) => (lv = { sys: s, mic: m }), true);
  });
  let sel = $state<R | null>(null);
  let hover: R | null = null, dragFrom: P | null = null, mouse: P = [0, 0];
  let shapes = $state<Shape[]>([]), redo: Shape[] = [];
  let cur: Shape | null = null;
  let tool = $state<Tool>('sel'), color = $state(COLORS[0]), wi = $state(1), tstyle = $state<TStyle>('box'), astyle = $state<ArrowStyle>('line'), path: P[] = [];
  let textAt = $state<{ x: number; y: number; p: P } | null>(null), textVal = $state('');
  let status = $state(''), statusT = 0;
  /* 0.7.0: Copy chữ (Windows OCR) · Dịch đè lên ảnh (Google Dịch) · Google Lens */
  type OWord = { text: string; x: number; y: number; w: number; h: number };
  type OLine = { text: string; x: number; y: number; w: number; h: number; words?: OWord[] };
  type OcrRes = { lines: OLine[]; lang: string; langs: string[] };
  type TrBlock = { x: number; y: number; w: number; h: number; lh: number; src: string; out: string; bg: string; fg: string };
  let tr = $state<{ blocks: TrBlock[]; show: boolean; to: string; src: string } | null>(null);
  let busy = $state<'' | 'ocr' | 'tr' | 'lens'>('');
  let trMenu = $state(false);
  /** thanh Chữ (như Text actions của Snipping Tool): chép hết · dịch / gốc · ngôn ngữ, dùng chung cho chữ gốc và bản dịch */
  let txt = $state(false);
  let trTo = $state(typeof localStorage !== 'undefined' ? localStorage.getItem('synk.trTo') ?? 'vi' : 'vi');
  const LANGS: Record<string, string> = { vi: 'Tiếng Việt', en: 'English', ja: 'tiếng Nhật', 'zh-CN': 'tiếng Trung', 'zh-TW': 'tiếng Trung', ko: 'tiếng Hàn', fr: 'tiếng Pháp', de: 'tiếng Đức', ru: 'tiếng Nga', th: 'tiếng Thái' };
  const langName = (l: string) => LANGS[l] ?? (l || '?');
  let saved = $state('');
  /** 0.7.2: Rust hiện cửa sổ trước khi có ảnh (cap-pre) → lớp tối CSS phủ màn thật, ảnh đóng băng tới thì thay vào */
  let wait = $state(false);
  /** OCR chạy ngầm ngay khi khoanh xong — bấm Copy chữ / Dịch không phải chờ */
  let ocrP: { key: string; p: Promise<OcrRes | null> } | null = null;
  let stage = $state('');
  /* 0.7.4: chọn chữ kiểu Live Text — từ OCR (toạ độ ảnh toàn màn, thứ tự đọc), đoạn đang bôi đen [đầu, cuối] */
  type LW = OWord & { li: number; wi: number; soft?: boolean };   // 09/12: mỗi phần tử = 1 ký tự (wi = số thứ tự từ)
  let words: LW[] = [];
  let tsel = $state<[number, number] | null>(null);
  let tAnchor = $state<number | null>(null);
  let overText = $state(false);
  let clickN = 0, lastDown = 0, lastDownP: P = [0, 0], wordsT = 0;
  let selTr = $state<{ out: string; src: string } | null>(null), selBusy = $state(false);
  const k = () => (meta ? meta.w / innerWidth : 1); // px ảnh / px CSS

  async function call<T>(cmd: string, args?: unknown): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args as any);
  }
  const say = (m: string) => { status = m; clearTimeout(statusT); statusT = setTimeout(() => (status = ''), 1800) as unknown as number; };

  /* ---------- nạp ảnh ---------- */
  async function load() {
    txt = false; phase = 'pick'; sel = null; shapes = []; redo = []; cur = null; textAt = null; saved = ''; hover = null; dragFrom = null; clearInterval(countT);
    tr = null; trMenu = false; busy = '';
    shape = 'rect'; // 0.6.2: y như Snipping Tool — mỗi lần bấm phím đều bắt đầu ở Chữ nhật, chưa có khung nào
    ocrP = null; stage = '';
    clearText();
    try { trTo = localStorage.getItem('synk.trTo') ?? trTo; } catch {} // 0.7.3: đổi ở Cài đặt (cửa sổ phủ giữ suốt)
    let m: Meta | null, bgra: Uint8Array;
    const t0 = performance.now();
    if (isTauri) {
      m = await call<Meta>('cap_meta');
      if (!m) { wait = false; return; }
      bgra = new Uint8Array(await call<ArrayBuffer>('cap_image'));
    } else { // trình duyệt: ảnh giả để chỉnh giao diện
      m = { w: innerWidth, h: innerHeight, wins: [{ x: 80, y: 60, w: 560, h: 380 }, { x: 420, y: 220, w: 620, h: 420 }], monitors: [{ x: 0, y: 0, w: innerWidth, h: innerHeight }], id: Date.now(), kind: new URLSearchParams(location.search).get('k') ?? 'img' };
      bgra = new Uint8Array(m.w * m.h * 4);
      for (let i = 0; i < bgra.length; i += 4) { const x = (i / 4) % m.w, y = Math.floor(i / 4 / m.w); bgra[i] = 60 + (x % 255) / 3; bgra[i + 1] = 40 + (y % 255) / 3; bgra[i + 2] = 50; bgra[i + 3] = 255; }
      const f = document.createElement('canvas'); f.width = m.w; f.height = m.h; const x = f.getContext('2d')!;
      x.putImageData(new ImageData(new Uint8ClampedArray(bgra.buffer), m.w, m.h), 0, 0);
      x.fillStyle = '#f4f4f2'; x.beginPath(); x.roundRect(90, 90, Math.min(620, m.w - 180), 300, 14); x.fill(); x.fillStyle = '#1d1d1f'; x.textBaseline = 'top';
      for (const [t, lx, ly, h] of FAKE) { x.font = `600 ${h * 0.82}px "Segoe UI",sans-serif`; x.fillText(t, lx, ly); }
      const d = x.getImageData(0, 0, m.w, m.h).data; for (let i = 0; i < d.length; i += 4) { bgra[i] = d[i + 2]; bgra[i + 1] = d[i + 1]; bgra[i + 2] = d[i]; }
      for (let i = 3; i < bgra.length; i += 4) bgra[i] = 255;
    }
    if (!m) { wait = false; return; }
    const t1 = performance.now();
    // 0.7.1: Rust gửi RGBA sẵn → đưa thẳng vào ImageData (trước đây lặp 8 triệu điểm ảnh 4K mất ~80 ms)
    if (!isTauri) for (let i = 0; i < bgra.length; i += 4) { const t = bgra[i]; bgra[i] = bgra[i + 2]; bgra[i + 2] = t; }
    const img = new ImageData(new Uint8ClampedArray(bgra.buffer as ArrayBuffer, bgra.byteOffset, m.w * m.h * 4), m.w, m.h);
    base = document.createElement('canvas'); base.width = m.w; base.height = m.h;
    base.getContext('2d')!.putImageData(img, 0, 0);
    meta = m; cv.width = m.w; cv.height = m.h;
    kind = m.kind === 'vid' ? 'vid' : m.kind === 'col' ? 'col' : 'img';
    if (kind === 'vid' && isTauri) call<RO>('rec_state').then(r => (recOpt = r));
    mouse = m.cur ?? [0, 0];
    // 0.7.2: tối ngay (lớp tối CSS đã hiện từ cap-pre) — vẽ ảnh + lớp tối cùng 1 khung rồi bỏ lớp CSS, không mờ dần
    draw(); wait = false;
    if (m.mode === 'full') { shape = 'full'; fullMonitor(); } // nút "Toàn màn" trong tab Chụp
    if (isTauri) {
      const t2 = performance.now();
      call('cap_perf', { file: 'chup', msg: `id=${m.id} giao diện: lấy ảnh ${Math.round(t1 - t0)}ms (${(m.w * m.h * 4 / 1048576).toFixed(0)} MB), vẽ ${Math.round(t2 - t1)}ms` });
    }
  }
  onMount(() => {
    load();
    let un: (() => void) | undefined;
    let un2: (() => void) | undefined;
    if (isTauri) import('@tauri-apps/api/event').then(({ listen }) => {
      listen('cap-new', () => load()).then(f => (un = f));
      // phím vừa bấm: lớp tối hiện ngay, bỏ trạng thái lượt cũ (ảnh tới sau ~0,1–0,2 s)
      listen('cap-pre', () => { clearText(); phase = 'pick'; sel = null; shapes = []; hover = null; dragFrom = null; textAt = null; tr = null; trMenu = false; shape = 'rect'; wait = true; }).then(f => (un2 = f));
    });
    return () => { un?.(); un2?.(); };
  });

  /** độ tối ngoài vùng chọn — phải khớp lớp CSS .cap-wait (app.css) để lúc thay ảnh vào không nháy */
  const dimA = 0.45;
  /* ---------- vẽ ---------- */
  const norm = (a: P, b: P): R => ({ x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), w: Math.abs(b[0] - a[0]), h: Math.abs(b[1] - a[1]) });
  function pixelate(ctx: CanvasRenderingContext2D, r: R) {
    if (!base || r.w < 2 || r.h < 2) return;
    const s = Math.max(6, Math.round(Math.min(r.w, r.h) / 14)), tw = Math.max(1, Math.round(r.w / s)), th = Math.max(1, Math.round(r.h / s));
    const t = document.createElement('canvas'); t.width = tw; t.height = th;
    t.getContext('2d')!.drawImage(base, r.x, r.y, r.w, r.h, 0, 0, tw, th);
    ctx.save(); ctx.imageSmoothingEnabled = false; ctx.drawImage(t, 0, 0, tw, th, r.x, r.y, r.w, r.h); ctx.restore();
  }
  /** khung chữ: đo hộp bao nét chữ thật (cả dấu tiếng Việt) → lề trên = dưới, trái = phải */
  function textBox(ctx: CanvasRenderingContext2D, t: string, size: number) {
    const m = ctx.measureText(t);
    const l = m.actualBoundingBoxLeft, asc = m.actualBoundingBoxAscent, iw = l + m.actualBoundingBoxRight, ih = asc + m.actualBoundingBoxDescent;
    const px = size * 0.42, py = size * 0.3, w = iw + px * 2, h = ih + py * 2;
    return { l, asc, px, py, w, h, r: Math.min(size * 0.38, h / 2) };
  }
  function paint(ctx: CanvasRenderingContext2D, s: Shape) {
    ctx.save(); ctx.lineCap = 'round'; ctx.lineJoin = 'round';
    if (s.t === 'blur') { pixelate(ctx, norm(s.a, s.b)); ctx.restore(); return; }
    ctx.strokeStyle = ctx.fillStyle = s.c;
    if (s.t === 'rect') { const r = norm(s.a, s.b); ctx.lineWidth = s.w; ctx.strokeRect(r.x, r.y, r.w, r.h); }
    else if (s.t === 'ellipse') { const r = norm(s.a, s.b); ctx.lineWidth = s.w; ctx.beginPath(); ctx.ellipse(r.x + r.w / 2, r.y + r.h / 2, r.w / 2, r.h / 2, 0, 0, 7); ctx.stroke(); }
    else if (s.t === 'arrow') {
      const st = s.st ?? 'line', hl = Math.max(12, s.w * 4.2), line = arrowLine(s.a, s.b, st, s.bend);
      const head = (tip: P, ang: number) => { ctx.beginPath(); ctx.moveTo(tip[0], tip[1]); for (const d of [-0.42, 0.42]) ctx.lineTo(tip[0] - hl * Math.cos(ang + d), tip[1] - hl * Math.sin(ang + d)); ctx.closePath(); ctx.fill(); };
      const e = trimEnd(line, hl * 0.6); let pts = e.pts, back: number | null = null;
      if (st === 'both') { const q = trimEnd([...pts].reverse(), hl * 0.6); pts = q.pts; back = q.ang; }
      ctx.lineWidth = s.w; ctx.beginPath(); pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y))); ctx.stroke();
      head(s.b, e.ang); if (back !== null) head(s.a, back);
    } else if (s.t === 'pen' || s.t === 'marker') {
      if (s.t === 'marker') { ctx.globalAlpha = 0.38; ctx.lineCap = 'square'; }
      ctx.lineWidth = s.t === 'marker' ? s.w * 3.2 : s.w; ctx.beginPath();
      s.pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y))); ctx.stroke();
    } else if (s.t === 'text') {
      ctx.font = `700 ${s.size}px "Be Vietnam Pro","Segoe UI",sans-serif`; ctx.textBaseline = 'alphabetic';
      const b = textBox(ctx, s.s, s.size), [x, y] = s.a, tx = x + b.px + b.l, ty = y + b.py + b.asc;
      if (s.st === 'box' || s.st === 'soft') {   // khối nền bo tròn sau chữ (kiểu nền chữ story), chữ nằm chính giữa
        ctx.fillStyle = s.st === 'box' ? s.c : 'rgba(17,17,17,.55)';
        ctx.beginPath(); ctx.roundRect(x, y, b.w, b.h, b.r); ctx.fill();
        ctx.fillStyle = s.st === 'box' ? ink(s.c) : s.c; ctx.fillText(s.s, tx, ty);
      } else {                                    // viền chữ dày, màu tương phản
        ctx.lineWidth = Math.max(3, s.size / 4.2); ctx.strokeStyle = ink(s.c) === '#111111' ? '#111111' : '#ffffff';
        if (s.c === '#ffffff') ctx.strokeStyle = '#111111';
        ctx.strokeText(s.s, tx, ty); ctx.fillText(s.s, tx, ty);
      }
    } else if (s.t === 'num') {
      const r = 10 + s.w * 2.2; ctx.beginPath(); ctx.arc(s.a[0], s.a[1], r, 0, 7); ctx.fill();
      ctx.fillStyle = s.c === '#ffffff' || s.c === '#B8EE8A' ? '#111' : '#fff';
      ctx.font = `700 ${r * 1.15}px "Be Vietnam Pro","Segoe UI",sans-serif`; ctx.textAlign = 'center'; ctx.textBaseline = 'middle'; ctx.fillText(String(s.n), s.a[0], s.a[1] + r * 0.05);
    }
    ctx.restore();
  }
  function draw() {
    if (!meta || !base || !cv) return;
    const ctx = cv.getContext('2d')!, K = k();
    ctx.drawImage(base, 0, 0);
    if (kind === 'col') return;   // chế độ Màu: ảnh sáng nguyên, không lớp tối
    const dim = `rgba(0,0,0,${dimA.toFixed(3)})`;
    const hole = phase === 'pick' ? hover : sel;
    ctx.fillStyle = dim;
    if (!hole) ctx.fillRect(0, 0, meta.w, meta.h);
    else {
      const { x, y, w, h } = hole;
      ctx.fillRect(0, 0, meta.w, y); ctx.fillRect(0, y + h, meta.w, meta.h - y - h); ctx.fillRect(0, y, x, h); ctx.fillRect(x + w, y, meta.w - x - w, h);
      if (phase !== 'pick') {
        ctx.save(); ctx.beginPath(); ctx.rect(x, y, w, h); ctx.clip();
        if (tr?.show) paintTr(ctx);
        for (const s of shapes) paint(ctx, s);
        if (cur) paint(ctx, cur);
        if (phase === 'edit' && tool === 'sel') paintSel(ctx);
        ctx.restore();
      }
      const vid = kind === 'vid' && phase !== 'pick';
      ctx.strokeStyle = vid ? '#ff5d5d' : phase === 'pick' ? 'rgba(255,255,255,.9)' : '#ffffff'; ctx.lineWidth = Math.max(1, (vid ? 2 : 1.5) * K);
      ctx.setLineDash(phase === 'pick' || vid ? [6 * K, 4 * K] : []); ctx.strokeRect(x + 0.5, y + 0.5, w - 1, h - 1); ctx.setLineDash([]);
      if (phase === 'edit' || phase === 'ready') {   // 8 tay nắm kéo lại vùng
        const r = 4.5 * K;
        ctx.fillStyle = '#fff'; ctx.strokeStyle = vid ? '#ff5d5d' : 'rgba(0,0,0,.55)'; ctx.lineWidth = 1.2 * K;
        for (const [hx, hy] of [[x, y], [x + w / 2, y], [x + w, y], [x + w, y + h / 2], [x + w, y + h], [x + w / 2, y + h], [x, y + h], [x, y + h / 2]]) {
          ctx.beginPath(); ctx.arc(hx, hy, r, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
        }
      }
      if (phase === 'drag' || phase === 'pick' || phase === 'ready') { // nhãn kích thước
        const t = `${w} × ${h}`; ctx.font = `600 ${12 * K}px Consolas,monospace`;
        const tw = ctx.measureText(t).width + 12 * K, ty = y > 26 * K ? y - 24 * K : y + 6 * K;
        ctx.fillStyle = 'rgba(17,17,17,.88)'; ctx.beginPath(); ctx.roundRect(x, ty, tw, 19 * K, 6 * K); ctx.fill();
        ctx.fillStyle = '#fff'; ctx.textBaseline = 'middle'; ctx.fillText(t, x + 6 * K, ty + 9.5 * K);
      }
    }
  }

  /* ---------- xuất ảnh → clipboard + file ---------- */
  let commitT = 0;
  function commitSoon(ms = 220) { clearTimeout(commitT); commitT = setTimeout(commit, ms) as unknown as number; }
  /** ảnh vùng chọn + lớp dịch + nét vẽ (đúng như đang thấy) */
  function composed(): HTMLCanvasElement | null {
    if (!sel || !base) return null;
    const o = document.createElement('canvas'); o.width = sel.w; o.height = sel.h;
    const c = o.getContext('2d')!;
    c.drawImage(base, sel.x, sel.y, sel.w, sel.h, 0, 0, sel.w, sel.h);
    c.translate(-sel.x, -sel.y);
    if (tr?.show) paintTr(c);
    for (const s of shapes) paint(c, s);
    c.setTransform(1, 0, 0, 1, 0, 0);
    return o;
  }

  /* ---------- Copy chữ · Dịch · Lens ---------- */
  /** đọc chữ trong vùng chọn (ảnh gốc, không có nét vẽ); ảnh nhỏ phóng ×2 cho OCR đọc chính xác hơn. Toạ độ trả về: ảnh toàn màn */
  async function ocrSel(): Promise<OcrRes | null> {
    if (!sel || !base) return null;
    const s0 = { ...sel };
    let r: OcrRes;
    if (isTauri) {
      r = await call<OcrRes>('cap_ocr', { x: s0.x, y: s0.y, w: s0.w, h: s0.h }); // 0.7.2: Rust cắt từ ảnh đang giữ
    } else { // trình duyệt: chữ giả để chỉnh giao diện
      const c = document.createElement('canvas').getContext('2d')!;
      const L = ([t, x, y, h]: (typeof FAKE)[number]) => {
        c.font = `600 ${h * 0.82}px "Segoe UI",sans-serif`; const ws: OWord[] = []; let pre = '';
        for (const wd of t.split(' ')) { ws.push({ text: wd, x: x - s0.x + c.measureText(pre).width, y: y - s0.y, w: c.measureText(wd).width, h }); pre += wd + ' '; }
        return { text: t, x: x - s0.x, y: y - s0.y, w: c.measureText(t).width, h, words: ws };
      };
      r = { lang: 'en-US', langs: ['en-US'], lines: FAKE.filter(f => f[1] >= s0.x && f[2] >= s0.y && f[2] + f[3] <= s0.y + s0.h).map(L) };
    }
    r.lines = r.lines.filter(l => l.text.trim()).map(l => ({ ...l, x: l.x + s0.x, y: l.y + s0.y, words: l.words?.map(w => ({ ...w, x: w.x + s0.x, y: w.y + s0.y })) }));
    return r;
  }
  const selKey = () => (sel ? `${sel.x},${sel.y},${sel.w},${sel.h}` : '');
  /** kết quả OCR của vùng hiện tại (dùng lại lượt chạy ngầm nếu vùng chưa đổi) */
  function getOcr(): Promise<OcrRes | null> {
    const key = selKey();
    if (!ocrP || ocrP.key !== key) ocrP = { key, p: ocrSel() };
    const p = ocrP.p;
    p.catch(() => { if (ocrP?.p === p) ocrP = null; }); // lỗi thì lần sau đọc lại
    return p;
  }
  const noText = (r: OcrRes | null) => r && !r.langs.some(l => l.startsWith('vi'))
    ? 'Không thấy chữ đọc được — Windows chỉ đọc chữ tiếng Anh. Chữ Việt / Trung / Nhật: Dịch ▾ › Dịch bằng Google Lens'
    : 'Không thấy chữ trong vùng này';
  /** gộp các dòng sát nhau, cùng cỡ, cùng lề trái thành đoạn (dịch cả câu cho tự nhiên) */
  function toBlocks(lines: OLine[]): TrBlock[] {
    const out: TrBlock[] = [];
    for (const l of lines) {
      const b = out.at(-1);
      if (b && l.y - (b.y + b.h) < l.h * 0.9 && l.y > b.y && Math.abs(l.h - b.lh) < b.lh * 0.45 && Math.abs(l.x - b.x) < l.h * 2.5) {
        const r = Math.max(b.x + b.w, l.x + l.w), bt = Math.max(b.y + b.h, l.y + l.h);
        b.x = Math.min(b.x, l.x); b.w = r - b.x; b.h = bt - b.y; b.src += ' ' + l.text;
      } else out.push({ x: l.x, y: l.y, w: l.w, h: l.h, lh: l.h, src: l.text, out: '', bg: '#ffffff', fg: '#111111' });
    }
    for (const b of out) { const [bg, fg] = sampleBg(b); b.bg = bg; b.fg = fg; }
    return out;
  }
  /** màu nền quanh khối chữ (trung vị viền ngoài) + màu chữ tương phản */
  function sampleBg(b: R): [string, string] {
    if (!base) return ['#fff', '#111'];
    const pad = 3, x = Math.max(0, Math.floor(b.x - pad)), y = Math.max(0, Math.floor(b.y - pad));
    const w = Math.min(base.width - x, Math.ceil(b.w + pad * 2)), h = Math.min(base.height - y, Math.ceil(b.h + pad * 2));
    if (w < 2 || h < 2) return ['#fff', '#111'];
    const d = base.getContext('2d')!.getImageData(x, y, w, h).data, R: number[] = [], G: number[] = [], B: number[] = [];
    const take = (i: number, j: number) => { const k = (j * w + i) * 4; R.push(d[k]); G.push(d[k + 1]); B.push(d[k + 2]); };
    for (let i = 0; i < w; i++) { take(i, 0); take(i, h - 1); }
    for (let j = 0; j < h; j++) { take(0, j); take(w - 1, j); }
    const med = (a: number[]) => a.sort((p, q) => p - q)[a.length >> 1];
    const r = med(R), g = med(G), bl = med(B), lum = (0.299 * r + 0.587 * g + 0.114 * bl) / 255;
    return [`rgb(${r},${g},${bl})`, lum > 0.55 ? '#111111' : '#ffffff'];
  }
  /** xếp chữ dịch vào khung: thu nhỏ cỡ chữ đến khi vừa (cho phép cao hơn khung gốc một chút) */
  function layoutTr(ctx: CanvasRenderingContext2D, b: TrBlock) {
    let fs = Math.max(9, b.lh * 0.92), lines: string[] = [];
    const wrap = (f: number) => {
      ctx.font = `600 ${f}px "Be Vietnam Pro","Segoe UI",sans-serif`;
      const out: string[] = []; let cur = '';
      for (const word of b.out.split(/\s+/).filter(Boolean)) {
        const t = cur ? cur + ' ' + word : word;
        if (ctx.measureText(t).width <= b.w || !cur) cur = t; else { out.push(cur); cur = word; }
        while (ctx.measureText(cur).width > b.w && cur.length > 1) { // từ quá dài / chữ không có dấu cách
          let k = cur.length - 1; while (k > 1 && ctx.measureText(cur.slice(0, k)).width > b.w) k--;
          out.push(cur.slice(0, k)); cur = cur.slice(k);
        }
      }
      if (cur) out.push(cur);
      return out;
    };
    for (; fs >= 8; fs *= 0.92) { lines = wrap(fs); if (lines.length * fs * 1.22 <= b.h + b.lh * 0.5) break; }
    return { fs, lines };
  }
  function paintTr(ctx: CanvasRenderingContext2D) {
    if (!tr) return;
    ctx.save(); ctx.textBaseline = 'top';
    for (const b of tr.blocks) {
      if (!b.out) continue;
      const { fs, lines } = layoutTr(ctx, b), th = lines.length * fs * 1.22, pad = Math.max(2, b.lh * 0.18);
      const h = Math.max(b.h, th), y0 = b.y + (b.h - h) / 2;
      ctx.fillStyle = b.bg; ctx.beginPath(); ctx.roundRect(b.x - pad, y0 - pad, b.w + pad * 2, h + pad * 2, Math.min(6, pad * 1.5)); ctx.fill();
      ctx.fillStyle = b.fg; ctx.font = `600 ${fs}px "Be Vietnam Pro","Segoe UI",sans-serif`;
      lines.forEach((t, i) => ctx.fillText(t, b.x, y0 + (h - th) / 2 + i * fs * 1.22 + fs * 0.08));
    }
    ctx.restore();
  }
  async function copyText() {
    if (tr?.show) { await copyTr(); return; }
    if (busy) return; busy = 'ocr';
    try {
      const r = await getOcr(), t = r?.lines.map(l => l.text).join('\n') ?? '';
      if (!t.trim()) { say(noText(r)); return; }
      if (isTauri) await call('clip_text', { text: t });
      say(`Đã chép ${r!.lines.length} dòng chữ vào bộ nhớ đệm (Ctrl+V để dán)`);
    } catch (e) { say('Lỗi đọc chữ: ' + e); } finally { busy = ''; }
  }
  async function translate(to = trTo) {
    if (busy) return;
    trMenu = false; txt = true; tool = 'sel'; pal = false;
    if (tr && tr.to === to) { if (!tr.show) { tr.show = true; reWords(); draw(); commitSoon(60); } return; }
    busy = 'tr';
    const t0 = performance.now(); let tO = 0;
    try {
      let bl = tr?.blocks.map(b => ({ ...b, out: '' }));
      if (!bl) {
        stage = 'Đọc chữ…';
        const r = await getOcr();
        tO = performance.now() - t0;
        if (!r?.lines.length) { say(noText(r)); return; }
        bl = toBlocks(r.lines);
      }
      stage = 'Đang dịch…';
      let res: { out: string[]; src: string };
      try { res = isTauri ? await call('cap_translate', { texts: bl.map(b => b.src), to }) : { out: bl.map(b => (to === 'vi' && FAKE_VI[b.src]) || b.src), src: 'en' }; }
      catch (e) { // dự phòng: Google Dịch bị đổi / chặn → mở trang Google Dịch, chữ nằm sẵn trong clipboard
        if (isTauri) { await call('clip_text', { text: bl.map(b => b.src).join('\n') }); await call('cap_open_translate', { to }); }
        say(`Google Dịch lỗi (${e}) — đã mở translate.google.com, chữ đã chép sẵn: Ctrl+V`); return;
      }
      bl.forEach((b, i) => (b.out = res.out[i] ?? ''));
      tr = { blocks: bl, show: true, to, src: res.src };
      reWords(); draw(); commitSoon(60);
      if (isTauri) call('cap_perf', { file: 'dich', msg: `bấm Dịch → hiện bản dịch: ${Math.round(performance.now() - t0)}ms (chờ OCR ${Math.round(tO)}ms)` });
      say(`Đã dịch ${langName(res.src)} → ${langName(to)}. Kéo chuột để chọn chữ, hoặc bấm Chép hết`);
    } catch (e) { say('Lỗi dịch: ' + e); } finally { busy = ''; stage = ''; }
  }
  function setTo(to: string) {
    trTo = to; try { localStorage.setItem('synk.trTo', to); } catch {}
    translate(to);
  }
  async function copyTr() {
    trMenu = false;
    if (!tr) return;
    const t = tr.blocks.map(b => b.out).filter(Boolean).join('\n');
    if (isTauri) await call('clip_text', { text: t });
    say('Đã chép bản dịch (Ctrl+V để dán)');
  }
  async function lens(mode: 'search' | 'translate') {
    if (busy || !sel) return;
    trMenu = false; busy = 'lens';
    try {
      const o = composed()!, k = Math.min(1, 1600 / Math.max(o.width, o.height));
      const t = document.createElement('canvas'); t.width = Math.round(o.width * k); t.height = Math.round(o.height * k);
      const c = t.getContext('2d')!; c.imageSmoothingQuality = 'high'; c.drawImage(o, 0, 0, t.width, t.height);
      const jpg = new Uint8Array(await (await new Promise<Blob>(r => t.toBlob(b => r(b!), 'image/jpeg', 0.92))).arrayBuffer());
      if (isTauri) {
        const { invoke } = await import('@tauri-apps/api/core');
        await invoke('cap_lens', jpg, { headers: { 'x-lens-mode': mode } });
      }
      busy = '';
      // 09/12: trình duyệt đã mở Lens → tự đóng khung chụp (ảnh vẫn chép + lưu như bấm Xong)
      await finish(false);
      return;
    } catch (e) { say('Lỗi mở Lens: ' + e); } finally { busy = ''; }
  }

  /* ---------- 0.7.4: chọn chữ kiểu Live Text ---------- */
  function clearText() { words = []; tsel = null; tAnchor = null; overText = false; selTr = null; clearTimeout(wordsT); }
  /** OCR vùng hiện tại (dùng chung lượt chạy ngầm) → danh sách từ để bôi đen */
  function loadWords(ms = 0) {
    clearTimeout(wordsT);
    if (tr?.show) { trWords(); return; }
    wordsT = setTimeout(() => {
      const key = selKey();
      getOcr().then(r => {
        if (!r || selKey() !== key) return;
        words = []; let wi = 0;
        r.lines.forEach((l, li) => {
          const ws = l.words?.length ? [...l.words].sort((a, b) => a.x - b.x) : [{ text: l.text, x: l.x, y: l.y, w: l.w, h: l.h }];
          for (const w of ws) if (w.text.trim()) splitChars(w, li, wi++);
        });
        draw();
      }).catch(() => {});
    }, ms) as unknown as number;
  }
  /** chữ của bản dịch đang vẽ đè → bôi đen và chép được như chữ gốc */
  function trWords() {
    if (!tr || !cv) return;
    const ctx = cv.getContext('2d')!; words = []; let li = 0, wi = 0;
    ctx.save();
    for (const b of tr.blocks) {
      if (!b.out) continue;
      const { fs, lines } = layoutTr(ctx, b), lh = fs * 1.22, y0 = b.y + (b.h - lines.length * lh) / 2;
      ctx.font = `600 ${fs}px "Be Vietnam Pro","Segoe UI",sans-serif`;
      lines.forEach((t, i) => {
        let pre = '', nw = false;
        for (const c of t) {
          const x = ctx.measureText(pre).width; pre += c;
          if (c === ' ') { nw = true; continue; }
          if (nw) { wi++; nw = false; }
          words.push({ text: c, x: b.x + x, y: y0 + i * lh, w: ctx.measureText(pre).width - x, h: lh, li, wi, soft: i > 0 });
        }
        li++; wi++;
      });
    }
    ctx.restore(); draw();
  }
  function reWords() { tsel = null; tAnchor = null; selTr = null; words = []; loadWords(); }
  /** mở / tắt thanh Chữ */
  function textMode() { if (txt) { closeText(); return; } txt = true; tool = 'sel'; pal = false; reWords(); }
  function closeText() { txt = false; trMenu = false; if (tr?.show) { tr.show = false; commitSoon(60); } reWords(); draw(); }
  function showOrig() { if (tr?.show) { tr.show = false; reWords(); draw(); commitSoon(60); } }
  /** 09/12: tách 1 từ OCR thành từng ký tự — bề rộng theo tỉ lệ đo bằng font hệ thống, kéo giãn cho khớp khung từ */
  let mctx: CanvasRenderingContext2D | null = null;
  function splitChars(w: OWord, li: number, wi: number) {
    const cs = [...w.text];
    if (cs.length < 2) { words.push({ ...w, li, wi }); return; }
    mctx ??= document.createElement('canvas').getContext('2d')!;
    mctx.font = '100px "Segoe UI", sans-serif';
    const ms = cs.map(c => Math.max(1, mctx!.measureText(c).width)), tot = ms.reduce((a, b) => a + b, 0);
    let x = w.x;
    cs.forEach((c, i) => { const cw = w.w * ms[i] / tot; words.push({ text: c, x, y: w.y, w: cw, h: w.h, li, wi }); x += cw; });
  }
  const cjk = (c: string) => /[\u3000-\u9fff\uac00-\ud7af\uff00-\uffef]/.test(c);
  /** từ nằm dưới chuột (nới 3 px cho dễ trúng), -1 nếu không có */
  function wordAt(p: P) {
    const pad = 3 * k();
    return words.findIndex(w => p[0] >= w.x - pad && p[0] <= w.x + w.w + pad && p[1] >= w.y - pad && p[1] <= w.y + w.h + pad);
  }
  /** từ gần nhất khi đang kéo — ưu tiên cùng dòng (lệch dọc nặng gấp 4 lệch ngang) */
  function nearestWord(p: P) {
    let best = -1, bs = Infinity;
    words.forEach((w, i) => {
      const dx = Math.max(0, w.x - p[0], p[0] - (w.x + w.w)), dy = Math.max(0, w.y - p[1], p[1] - (w.y + w.h)), sc = dy * 4 + dx;
      if (sc < bs) { bs = sc; best = i; }
    });
    return best;
  }
  /** dải bôi đen gộp theo dòng (như trình duyệt) + từ hơi sáng khi rê vào chữ */
  function paintSel(ctx: CanvasRenderingContext2D) {
    if (!words.length) return;
    ctx.save();
    if (tool === 'sel') {   // 09/12: như Google Lens — mọi dòng chữ có dải sáng nhẹ, rê vào thì đậm hơn
      ctx.fillStyle = overText || tAnchor !== null ? 'rgba(255,255,255,.16)' : 'rgba(255,255,255,.09)';
      for (const b of bands(0, words.length - 1)) { ctx.beginPath(); ctx.roundRect(b.x - 3, b.y - 2, b.w + 6, b.h + 4, 3); ctx.fill(); }
    }
    if (tsel) {
      ctx.fillStyle = 'rgba(56,132,255,.38)';
      for (const b of selBands()) { ctx.beginPath(); ctx.roundRect(b.x - 2, b.y - 2, b.w + 4, b.h + 4, 3); ctx.fill(); }
    }
    ctx.restore();
  }
  function selBands(): R[] { return tsel ? bands(tsel[0], tsel[1]) : []; }
  function bands(a: number, z: number): R[] {
    const out: (R & { li: number })[] = [];
    for (let i = a; i <= z; i++) {
      const w = words[i], b = out.at(-1);
      if (b && b.li === w.li) { const r = Math.max(b.x + b.w, w.x + w.w), bt = Math.max(b.y + b.h, w.y + w.h); b.x = Math.min(b.x, w.x); b.y = Math.min(b.y, w.y); b.w = r - b.x; b.h = bt - b.y; }
      else out.push({ x: w.x, y: w.y, w: w.w, h: w.h, li: w.li });
    }
    return out;
  }
  /** chữ đã chọn: cách giữa các từ, xuống dòng giữa các dòng, dòng trống giữa các khối cách xa */
  function selText() {
    if (!tsel) return '';
    let out = '';
    for (let i = tsel[0]; i <= tsel[1]; i++) {
      const w = words[i], pw = words[i - 1];
      if (i > tsel[0]) out += w.li === pw.li ? (w.wi === pw.wi || (cjk(w.text) && cjk(pw.text)) ? '' : ' ') : w.soft ? ' ' : w.y - (pw.y + pw.h) > Math.max(w.h, pw.h) * 1.2 ? '\n\n' : '\n';
      out += w.text;
    }
    return out;
  }
  function selectAllText() { if (!words.length) { say('Chưa thấy chữ trong vùng này'); return; } tool = 'sel'; tsel = [0, words.length - 1]; selTr = null; draw(); }
  async function copySel() {
    const t = selText(); if (!t) return;
    try { if (isTauri) await call('clip_text', { text: t }); say(`Đã chép ${[...t.replace(/\s+/g, '')].length} ký tự (Ctrl+V để dán)`); }
    catch (e) { say('Lỗi chép: ' + e); }
  }
  async function trSel() {
    const t = selText(); if (!t || selBusy) return;
    selBusy = true;
    try {
      const r: { out: string[]; src: string } = isTauri ? await call('cap_translate', { texts: [t.replace(/\n+/g, ' ')], to: trTo }) : { out: [(trTo === 'vi' && FAKE_VI[t.replace(/\n+/g, ' ')]) || `(bản thử) ${t}`], src: 'en' };
      selTr = { out: r.out[0] ?? '', src: r.src };
    } catch (e) { say('Google Dịch lỗi: ' + e); } finally { selBusy = false; }
  }
  async function searchSel() {
    const t = selText(); if (!t) return;
    try { if (isTauri) await call('cap_search', { text: t }); say('Đã mở Google trong trình duyệt'); } catch (e) { say('Lỗi mở Google: ' + e); }
  }
  async function copySelTr() { if (!selTr) return; if (isTauri) await call('clip_text', { text: selTr.out }); say('Đã chép bản dịch (Ctrl+V để dán)'); }
  // cầm bút / khung / mũi tên → tắt bôi chữ
  $effect(() => { if (tool !== 'sel') untrack(() => { txt = false; trMenu = false; if (tsel || overText) { tsel = null; tAnchor = null; overText = false; selTr = null; draw(); } }); });
  /** vị trí thanh nhỏ cạnh vùng bôi đen (px CSS): trên dòng đầu, không đủ chỗ thì dưới dòng cuối */
  const ltBar = $derived.by(() => {
    if (!tsel || tAnchor !== null || phase !== 'edit' || tool !== 'sel' || !meta) return null;
    const bands = selBands(); if (!bands.length) return null;
    const K = meta.w / innerWidth, f = bands[0], l = bands.at(-1)!;
    const x0 = Math.min(...bands.map(b => b.x)) / K, x1 = Math.max(...bands.map(b => b.x + b.w)) / K;
    const left = Math.max(120, Math.min((x0 + x1) / 2, innerWidth - 120));
    // đủ chỗ phía trên (thanh + bản dịch ~200 px) → neo đáy thanh trên dòng đầu, có bản dịch thì dãn lên, không che chữ
    return f.y / K > 210 && !txt ? { left, pos: `bottom:${innerHeight - f.y / K + 8}px` } : { left, pos: `top:${(l.y + l.h) / K + 10}px` };
  });

  async function commit() {
    if (!sel || !base || sel.w < 2 || sel.h < 2) return;
    const o = composed()!, c = o.getContext('2d')!;
    const rgba = c.getImageData(0, 0, sel.w, sel.h).data;
    const png = new Uint8Array(await (await new Promise<Blob>(r => o.toBlob(b => r(b!), 'image/png'))).arrayBuffer());
    const body = new Uint8Array(4 + png.length + 8 + rgba.length), dv = new DataView(body.buffer);
    dv.setUint32(0, png.length, true); body.set(png, 4);
    dv.setUint32(4 + png.length, sel.w, true); dv.setUint32(8 + png.length, sel.h, true); body.set(rgba, 12 + png.length);
    if (!isTauri) { say(`Đã chép vào bộ nhớ đệm · ${sel.w} × ${sel.h}`); return; }
    try { saved = await call<string>('cap_commit', body); say(`Đã chép vào bộ nhớ đệm · ${sel.w} × ${sel.h} · đã lưu`); }
    catch (e) { say('Lỗi: ' + e); }
  }
  /** chuyển sang quay đúng vùng đang khoanh */
  function toRec() { kind = 'vid'; phase = 'ready'; pal = false; trMenu = false; txt = false; tr = null; shapes = []; clearText(); draw(); }
  /** Lưu ra ổ đĩa / thư mục tự chọn (app: hộp chọn của Windows, nhớ thư mục lần trước) */
  async function saveAs() {
    if (!isTauri) { say('Bản thử: app sẽ mở hộp chọn ổ đĩa, thư mục rồi lưu ảnh'); return; }
    await commit(); await call('cap_save_as');
  }
  async function finish(discard = false) {
    clearTimeout(commitT);
    if (!discard && sel && phase === 'edit') await commit();
    // xoá ảnh trên màn trước khi ẩn: lần chụp sau cửa sổ hiện ngay, không lộ ảnh cũ
    clearInterval(countT);
    if (cv) cv.getContext('2d')!.clearRect(0, 0, cv.width, cv.height);
    phase = 'pick'; sel = null; shapes = [];
    if (isTauri) await call('cap_close', { discard });
    else { load(); }
  }

  /* ---------- chuột ---------- */
  const pt = (e: PointerEvent): P => { const K = k(); return [Math.round(e.clientX * K), Math.round(e.clientY * K)]; };
  const inside = (p: P, r: R | null) => !!r && p[0] >= r.x && p[0] <= r.x + r.w && p[1] >= r.y && p[1] <= r.y + r.h;
  function winAt(p: P) { return meta?.wins.find(w => inside(p, w)) ?? null; }
  function monAt(p: P) { return meta?.monitors.find(m => inside(p, m)) ?? (meta ? { x: 0, y: 0, w: meta.w, h: meta.h } : null); }
  /** đã chọn xong vùng: ảnh → vẽ + chép ngay; video → chờ bấm Bắt đầu */
  function chosen(r: R) {
    sel = clip(r);
    if (kind === 'img') {
      phase = 'edit'; draw(); commit();
      loadWords(); // OCR ngầm → bôi chữ được ngay (Copy chữ / Dịch dùng lại kết quả)
      if (isTauri) call('tr_warm').catch(() => {});
    }
    else { phase = 'ready'; draw(); }
  }
  function clip(r: R): R {
    if (!meta) return r;
    const x = Math.max(0, r.x), y = Math.max(0, r.y);
    return { x, y, w: Math.min(meta.w, r.x + r.w) - x, h: Math.min(meta.h, r.y + r.h) - y };
  }
  /* ---------- 08/12: kéo lại vùng chọn — 8 tay nắm (4 góc + 4 cạnh); video: kéo bên trong = dời vùng ---------- */
  let rz: { e: string; s0: R; p0: P } | null = null;
  let pal = $state(false);   // bảng màu + độ dày của thanh công cụ
  let edgeHov = $state('');
  const CUR: Record<string, string> = { n: 'ns-resize', s: 'ns-resize', e: 'ew-resize', w: 'ew-resize', ne: 'nesw-resize', sw: 'nesw-resize', nw: 'nwse-resize', se: 'nwse-resize', move: 'move' };
  function edgeAt(p: P): string {
    if (!sel || (phase !== 'edit' && phase !== 'ready')) return '';
    const t = 7 * k(), { x, y, w, h } = sel;
    if (p[0] < x - t || p[0] > x + w + t || p[1] < y - t || p[1] > y + h + t) return '';
    let e = '';
    if (Math.abs(p[1] - y) <= t) e += 'n'; else if (Math.abs(p[1] - (y + h)) <= t) e += 's';
    if (Math.abs(p[0] - x) <= t) e += 'w'; else if (Math.abs(p[0] - (x + w)) <= t) e += 'e';
    if (!e && phase === 'ready' && inside(p, sel)) e = 'move';
    return e;
  }
  function resizeTo(p: P) {
    if (!rz || !meta) return;
    const dx = p[0] - rz.p0[0], dy = p[1] - rz.p0[1], { x, y, w, h } = rz.s0;
    let x1 = x, y1 = y, x2 = x + w, y2 = y + h;
    if (rz.e === 'move') {
      const mx = Math.max(-x, Math.min(meta.w - x2, dx)), my = Math.max(-y, Math.min(meta.h - y2, dy));
      x1 += mx; x2 += mx; y1 += my; y2 += my;
    } else {
      if (rz.e.includes('w')) x1 += dx; if (rz.e.includes('e')) x2 += dx;
      if (rz.e.includes('n')) y1 += dy; if (rz.e.includes('s')) y2 += dy;
    }
    sel = clip(norm([x1, y1], [x2, y2])); draw();
  }
  function down(e: PointerEvent) {
    if (textAt) { textDone(true); return; }
    if (e.button !== 0 || wait) return;
    pal = false;
    { const ed = edgeAt(pt(e)); if (ed && sel) { cv.setPointerCapture(e.pointerId); rz = { e: ed, s0: { ...sel }, p0: pt(e) }; return; } }
    const p = pt(e); mouse = p;
    cv.setPointerCapture(e.pointerId);
    if (phase === 'pick') { dragFrom = p; return; }
    if (phase === 'ready') { sel = null; phase = 'pick'; dragFrom = p; draw(); return; } // khoanh lại
    if (phase === 'edit' && tool === 'sel') {
      const now = performance.now();
      clickN = now - lastDown < 450 && Math.hypot(p[0] - lastDownP[0], p[1] - lastDownP[1]) < 6 * k() ? clickN + 1 : 1;
      lastDown = now; lastDownP = p; selTr = null;
      const hit = inside(p, sel) ? wordAt(p) : -1;
      if (hit < 0) { tsel = null; tAnchor = null; draw(); return; }
      if (clickN === 2) { const wi = words[hit].wi; let a = hit, b = hit; while (a > 0 && words[a - 1].wi === wi) a--; while (b + 1 < words.length && words[b + 1].wi === wi) b++; tsel = [a, b]; tAnchor = null; }
      else if (clickN >= 3) { const li = words[hit].li; let a = hit, b = hit; while (a > 0 && words[a - 1].li === li) a--; while (b + 1 < words.length && words[b + 1].li === li) b++; tsel = [a, b]; tAnchor = null; }
      else { tsel = null; tAnchor = hit; }
      draw(); return;
    }
    if (phase === 'edit' && inside(p, sel)) {
      redo = [];
      if (tool === 'text') { textAt = { x: e.clientX, y: e.clientY, p }; textVal = ''; return; }
      if (tool === 'num') { shapes = [...shapes, { t: 'num', a: p, n: shapes.filter(s => s.t === 'num').length + 1, c: color, w: WIDTHS[wi] }]; draw(); commitSoon(); return; }
      if (tool === 'sel') return;   // Chọn chữ không vẽ hình
      cur = tool === 'pen' || tool === 'marker' ? { t: tool, pts: [p], c: color, w: WIDTHS[wi] } : { t: tool, a: p, b: p, c: color, w: WIDTHS[wi], ...(tool === 'arrow' ? { st: astyle } : {}) };
      path = [p];
    }
  }
  function move(e: PointerEvent) {
    const p = pt(e); mouse = p;
    if (rz) { resizeTo(p); return; }
    if (phase === 'edit' || phase === 'ready') { const ed = cur || tAnchor !== null ? '' : edgeAt(p); if (ed !== edgeHov) edgeHov = ed; if (ed) return; }
    if (phase === 'pick') {
      if (dragFrom && shape === 'rect' && (Math.abs(p[0] - dragFrom[0]) > 4 || Math.abs(p[1] - dragFrom[1]) > 4)) phase = 'drag';
      else if (!dragFrom) { const h = shape === 'full' ? monAt(p) : shape === 'win' ? winAt(p) : null; if (h !== hover) { hover = h; draw(); } return; }
      else return;
    }
    if (phase === 'drag' && dragFrom) {
      let b = p;
      if (e.shiftKey) { const s = Math.max(Math.abs(p[0] - dragFrom[0]), Math.abs(p[1] - dragFrom[1])); b = [dragFrom[0] + Math.sign(p[0] - dragFrom[0]) * s, dragFrom[1] + Math.sign(p[1] - dragFrom[1]) * s]; }
      sel = norm(dragFrom, b); draw(); return;
    }
    if (phase === 'edit' && tool === 'sel') {
      if (tAnchor !== null) {
        const n = nearestWord(p);
        if (n >= 0 && Math.hypot(p[0] - lastDownP[0], p[1] - lastDownP[1]) > 3 * k()) {
          const s2: [number, number] = [Math.min(tAnchor, n), Math.max(tAnchor, n)];
          if (!tsel || s2[0] !== tsel[0] || s2[1] !== tsel[1]) { tsel = s2; draw(); }
        }
        return;
      }
      const o = inside(p, sel) && wordAt(p) >= 0;
      if (o !== overText) { overText = o; draw(); }
      return;
    }
    if (cur) {
      if (cur.t === 'pen' || cur.t === 'marker') cur.pts.push(p);
      else if ('b' in cur) {
        let b = p;
        if (e.shiftKey && (cur.t === 'rect' || cur.t === 'ellipse' || cur.t === 'blur')) { const s = Math.max(Math.abs(p[0] - cur.a[0]), Math.abs(p[1] - cur.a[1])); b = [cur.a[0] + Math.sign(p[0] - cur.a[0]) * s, cur.a[1] + Math.sign(p[1] - cur.a[1]) * s]; }
        cur.b = b;
        if (cur.t === 'arrow' && cur.st === 'curve') { path.push(p); cur.bend = bendOf(path, cur.a, b); }
      }
      draw();
    }
  }
  function up(e: PointerEvent) {
    const p = pt(e);
    if (rz) {
      if (!sel || sel.w < 4 || sel.h < 4) sel = rz.s0;
      const moved = !!sel && (sel.x !== rz.s0.x || sel.y !== rz.s0.y || sel.w !== rz.s0.w || sel.h !== rz.s0.h);
      rz = null; draw();
      if (moved && phase === 'edit') { clearText(); commitSoon(150); loadWords(300); }
      return;
    }
    if (phase === 'pick' && dragFrom) { // bấm (không kéo): Chữ nhật = không làm gì (phải kéo); Cửa sổ / Toàn màn = chọn cái dưới chuột
      const w = shape === 'full' ? monAt(p) : shape === 'win' ? winAt(p) : null;
      dragFrom = null;
      if (w) chosen(w);
      return;
    }
    if (phase === 'drag') {
      dragFrom = null;
      if (sel && sel.w >= 4 && sel.h >= 4) chosen(sel);
      else { sel = null; phase = 'pick'; draw(); }
      return;
    }
    if (tAnchor !== null) { tAnchor = null; draw(); return; }
    if (cur) {
      const ok = cur.t === 'pen' || cur.t === 'marker' ? cur.pts.length > 1 : 'b' in cur && (Math.abs(cur.b[0] - cur.a[0]) > 2 || Math.abs(cur.b[1] - cur.a[1]) > 2);
      if (ok) { shapes = [...shapes, cur]; commitSoon(); }
      cur = null; draw();
    }
  }
  function textDone(keep = true) {
    if (textAt && keep && textVal.trim()) { shapes = [...shapes, { t: 'text', a: textAt.p, s: textVal.trim(), c: color, size: [20, 30, 44][wi] * k(), st: tstyle }]; commitSoon(); }
    textAt = null; draw();
  }
  function undo() { const s = shapes.at(-1); if (!s) return; redo.push(s); shapes = shapes.slice(0, -1); draw(); commitSoon(); }
  function redoIt() { const s = redo.pop(); if (!s) return; shapes = [...shapes, s]; draw(); commitSoon(); }
  function reselect() { txt = false; clearText(); sel = null; shapes = []; redo = []; tr = null; trMenu = false; phase = 'pick'; draw(); }
  function fullMonitor() {
    const m = meta?.monitors.find(m => inside(mouse, m)) ?? (meta ? { x: 0, y: 0, w: meta.w, h: meta.h } : null);
    if (m) chosen(m);
  }

  /* ---------- Ảnh / Video · kiểu khoanh ---------- */
  function setKind(k: Kind) {
    if (k === 'col') { clearText(); phase = 'pick'; sel = null; hover = null; shapes = []; }
    kind = k;
    if (k === 'vid' && isTauri) call<RO>('rec_state').then(r => (recOpt = r));
    if (k === 'img' && phase === 'ready' && sel) { phase = 'edit'; draw(); commit(); return; }
    draw();
  }
  function setShape(s: ShapeMode) {
    shape = s; hover = null;
    if (phase === 'ready') { sel = null; phase = 'pick'; }
    if (s !== 'rect') hover = s === 'full' ? monAt(mouse) : winAt(mouse); // tô sáng cái dưới chuột, bấm mới chọn
    draw();
  }
  async function toggleAudio() {
    const audio = !recOpt.audio;
    recOpt = isTauri ? await call<RO>('rec_opts', { audio }) : { ...recOpt, audio };
  }
  async function toggleMic() {
    const mic = !recOpt.mic;
    recOpt = isTauri ? await call<RO>('rec_opts', { mic }) : { ...recOpt, mic };
    if (mic && isTauri) setTimeout(async () => { recOpt = await call<RO>('rec_state'); if (recOpt.mic_err) say('Micro: ' + recOpt.mic_err); }, 400);
  }
  /** Bắt đầu → đếm 3-2-1 → Rust đóng lớp phủ và quay vùng */
  function startRec() {
    if (!sel || phase !== 'ready') return;
    if (sel.w < 32 || sel.h < 32) { say('Vùng quay quá nhỏ — kéo rộng hơn'); return; }
    phase = 'count'; count = 3; draw();
    countT = setInterval(() => {
      count--;
      if (count > 0) return;
      clearInterval(countT);
      const r = sel!;
      if (cv) cv.getContext('2d')!.clearRect(0, 0, cv.width, cv.height);
      phase = 'pick'; sel = null;
      if (isTauri) call('cap_rec', { x: r.x, y: r.y, w: r.w, h: r.h }).catch(e => { say('Lỗi: ' + e); load(); });
      else { say(`Bắt đầu quay ${r.w} × ${r.h} (bản thử)`); setTimeout(load, 1200); }
    }, 1000) as unknown as number;
  }

  /** thanh Chữ: trên vùng chọn, hết chỗ thì nằm trong mép trên */
  const txBar = $derived.by(() => {
    if (!sel || !meta || !bar) return null;
    const K = meta.w / innerWidth, y = sel.y / K, top = y - 54;
    return { left: Math.max(190, Math.min((sel.x + sel.w / 2) / K, innerWidth - 190)), top: top > 8 && bar.top > y ? top : y + 10 };
  });

  function key(e: KeyboardEvent) {
    if (kind === 'col') return;   // ColorPick tự nhận phím
    if (textAt) { if (e.key === 'Enter') textDone(true); else if (e.key === 'Escape') textDone(false); return; }
    const ctrl = e.ctrlKey || e.metaKey;
    if (e.key === 'Escape') {
      e.preventDefault();
      if (pal) { pal = false; return; }
      if (trMenu) { trMenu = false; return; }
      if (txt && !tsel) { closeText(); return; }
      if (tsel) { tsel = null; selTr = null; draw(); return; } // Esc bỏ chọn chữ trước, lần nữa mới đóng
      if (phase === 'count') { clearInterval(countT); phase = 'ready'; draw(); return; }
      finish(phase !== 'edit'); return;
    }
    if (e.key === 'Enter') { if (phase === 'ready') startRec(); else if (phase !== 'count') finish(false); return; }
    if (ctrl && e.key.toLowerCase() === 's') { e.preventDefault(); if (phase === 'edit') saveAs(); return; }
    if (ctrl && e.key.toLowerCase() === 'z') { e.preventDefault(); undo(); return; }
    if (ctrl && e.key.toLowerCase() === 'y') { e.preventDefault(); redoIt(); return; }
    if (ctrl && e.shiftKey && e.key.toLowerCase() === 'c') { e.preventDefault(); if (phase === 'edit') copyText(); return; }
    if (ctrl && e.key.toLowerCase() === 'c') { e.preventDefault(); if (tsel) copySel(); else if (phase === 'edit') finish(false); else commit(); return; } // 09/12: như Lightshot — Ctrl+C = chép ảnh + đóng
    if (ctrl && e.key.toLowerCase() === 'a' && phase === 'edit') { e.preventDefault(); selectAllText(); return; }
    if (phase === 'pick' && (e.key === 'f' || e.key === 'F')) { fullMonitor(); return; }
    if (phase === 'edit' && sel && e.key.startsWith('Arrow') && !shapes.length) { // chỉnh vùng từng px (Shift = 10)
      const d = e.shiftKey ? 10 : 1, s = { ...sel };
      if (e.key === 'ArrowLeft') s.x -= d; if (e.key === 'ArrowRight') s.x += d; if (e.key === 'ArrowUp') s.y -= d; if (e.key === 'ArrowDown') s.y += d;
      sel = clip(s); clearText(); draw(); commitSoon(400); loadWords(500); return;
    }
    const map: Record<string, Tool> = { v: 'sel', a: 'arrow', r: 'rect', e: 'ellipse', p: 'pen', h: 'marker', t: 'text', n: 'num', b: 'blur' };
    if (phase === 'edit' && !ctrl && map[e.key.toLowerCase()]) tool = map[e.key.toLowerCase()];
  }

  /* ---------- vị trí thanh công cụ (px CSS) ---------- */
  let barW = $state(0), barH = $state(46);   // bề rộng thanh đo thật → giữ thanh trong màn hình
  const bar = $derived.by(() => {
    if (!sel || (phase !== 'edit' && phase !== 'ready')) return null;
    const K = meta ? meta.w / innerWidth : 1, x = sel.x / K, y = sel.y / K, w = sel.w / K, h = sel.h / K, BH = barH || 46;
    const top = y + h + 10 + BH < innerHeight ? y + h + 10 : y - 10 - BH > 0 ? y - 10 - BH : y + h - BH - 8;
    const half = Math.min(barW, innerWidth - 16) / 2;
    return { left: Math.max(8 + half, Math.min(x + w / 2, innerWidth - 8 - half)), top };
  });
</script>

<svelte:window onkeydown={key} onresize={draw} />
<div class="cap" class:pick={phase !== 'edit'}>
  {#if wait}<div class="cap-wait"></div>{/if}
  <canvas bind:this={cv} onmousedown={e => e.preventDefault()} onpointerdown={down} onpointermove={move} onpointerup={up} style="cursor:{edgeHov ? CUR[edgeHov] : phase === 'edit' ? (tool === 'text' || (tool === 'sel' && (overText || tAnchor !== null)) ? 'text' : tool === 'sel' ? 'default' : 'crosshair') : 'crosshair'}"></canvas>
  {#if kind === 'col' && meta && base && !wait}<ColorPick {base} w={meta.w} h={meta.h} onclose={() => finish(true)} />{/if}
  {#if meta && (phase === 'pick' || phase === 'drag' || phase === 'ready')}
    <div class="cap-top">
      <div class="ct-seg">
        <button class:on={kind === 'img'} onclick={() => setKind('img')} title="Chụp ảnh"><svg viewBox="0 0 24 24"><path d="M4 8h3l2-3h6l2 3h3v11H4z" /><circle cx="12" cy="13" r="3.5" /></svg></button>
        <button class:on={kind === 'vid'} class="vid" onclick={() => setKind('vid')} title="Quay video"><svg viewBox="0 0 24 24"><rect x="3" y="6" width="13" height="12" rx="2" /><path d="M16 10l5-3v10l-5-3" /></svg></button>
        <button class:on={kind === 'col'} class="col" onclick={() => setKind('col')} title="Hút màu + thước pixel"><svg viewBox="0 0 24 24"><path d="M14.5 4.5l5 5M17 2.5a2.1 2.1 0 0 1 3 3l-2 2-3-3zM15 7.5L6 16.5 5 20l3.5-1 9-9" /></svg></button>
      </div>
      <span class="sep"></span>
      {#if kind === 'col'}
        <span class="ct-col">Hút màu &amp; thước</span>
      {:else}
      {#each SHAPES as sh}
        <button class="sh" class:on={shape === sh.id} title={sh.tip} onclick={() => setShape(sh.id)}><svg viewBox="0 0 24 24"><path d={sh.d} /></svg>{sh.label}</button>
      {/each}
      {/if}
      <span class="sep"></span>
      <button title="Đóng (Esc)" onclick={() => finish(true)} aria-label="Đóng"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
    </div>
    {#if phase === 'pick' && kind !== 'col'}
      <div class="cap-hint">
        {#if shape === 'rect'}Kéo chuột để khoanh vùng muốn {kind === 'vid' ? 'quay' : 'chụp'}{:else if shape === 'win'}Bấm vào cửa sổ muốn {kind === 'vid' ? 'quay' : 'chụp'}{:else}Bấm vào màn hình muốn {kind === 'vid' ? 'quay' : 'chụp'}{/if}
        · <b>Esc</b> huỷ
      </div>
    {/if}
  {/if}
  {#if phase === 'ready' && bar && sel}
    <div class="cap-bar cap-go" bind:clientWidth={barW} bind:clientHeight={barH} style="left:{bar.left}px;top:{bar.top}px">
      <span class="sz">{sel.w} × {sel.h} · {recOpt.fps} fps</span>
      <span class="sep"></span>
      <button class="au" class:on={recOpt.audio} onclick={toggleAudio} title="Ghi âm thanh của máy">
        <svg viewBox="0 0 24 24"><path d="M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6" />{#if !recOpt.audio}<path d="M3 3l18 18" />{/if}</svg>{recOpt.audio ? 'Tiếng máy' : 'Không tiếng máy'}<Vu level={lv.sys} off={!recOpt.audio} /></button>
      <button class="au" class:on={recOpt.mic} class:err={recOpt.mic && !!recOpt.mic_err} onclick={toggleMic} title={recOpt.mic_err ? 'Micro lỗi: ' + recOpt.mic_err : 'Thu micro (giọng nói), trộn cùng tiếng máy vào video'}>
        <svg viewBox="0 0 24 24"><path d="M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM6 11a6 6 0 0 0 12 0M12 17v4M9 21h6" />{#if !recOpt.mic}<path d="M3 3l18 18" />{/if}</svg>{recOpt.mic ? 'Micro' : 'Tắt micro'}<Vu level={lv.mic} off={!recOpt.mic} /></button>
      <button title="Khoanh lại" onclick={reselect}><svg viewBox="0 0 24 24"><path d="M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4" /></svg></button>
      <span class="sep"></span>
      <button class="rec" onclick={startRec} title="Bắt đầu quay (Enter) — đếm ngược 3 giây"><i></i>Bắt đầu</button>
      <button class="x" title="Thoát (Esc) — không quay" aria-label="Thoát" onclick={() => finish(true)}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
    </div>
  {/if}
  {#if phase === 'count' && sel && meta}
    {@const K = meta.w / innerWidth}
    <div class="cap-count" style="left:{(sel.x + sel.w / 2) / K}px;top:{(sel.y + sel.h / 2) / K}px">{#key count}<span>{count}</span>{/key}<small>Esc huỷ</small></div>
  {/if}
  {#if bar && phase === 'edit'}
    <!-- 08/12: thanh gọn — nhóm công cụ · nhóm chữ (Copy / Dịch / Lens) · 1 nút màu + độ dày · hoàn tác · Bỏ / Xong / X -->
    <div class="cap-bar cb2" bind:clientWidth={barW} bind:clientHeight={barH} style="left:{bar.left}px;top:{bar.top}px">
      <!-- 09/12: 2 dòng — trên: công cụ vẽ + màu · dưới: chữ · hoàn tác · Xong / X -->
      <div class="cb-r">
      <div class="cb-g">
        {#each TOOLS as t}
          <button class:on={tool === t.id} title={t.tip} onclick={() => (tool = t.id)}><svg viewBox="0 0 24 24"><path d={t.d} /></svg></button>
        {/each}
        {#if tool === 'text'}
          <span class="sep"></span>
          {#each TSTYLES as x}<button class="aa st-{x.id}" class:on={tstyle === x.id} title={x.tip} aria-label={x.tip} style="--sw:{color};--ink:{ink(color)}" onclick={() => (tstyle = x.id)}><span>Aa</span></button>{/each}
        {:else if tool === 'arrow'}
          <span class="sep"></span>
          {#each ARROWS as x}<button class:on={astyle === x.id} title={x.tip} aria-label={x.tip} onclick={() => (astyle = x.id)}><svg viewBox="0 0 24 24"><path d={x.d} /></svg></button>{/each}
        {/if}
      </div>
      <button class="pal-b" class:on={pal} title="Màu và độ dày nét" onclick={() => { pal = !pal; trMenu = false; }} style="--sw:{color}" aria-label="Màu và độ dày nét"><svg class="stk" viewBox="0 0 24 24"><path d="M4 15c3-9 6-9 8-3s5 5 8-3" style="stroke:{color};stroke-width:{[2, 3.4, 5][wi]}" /></svg><svg class="dn" viewBox="0 0 24 24"><path d="M7 10l5 5 5-5" /></svg></button>
      </div>
      <div class="cb-r">
      <div class="cb-g">
        <button class="tl" class:on={txt && !tr?.show} title="Chọn, chép chữ trong ảnh" onclick={() => (tr?.show ? showOrig() : textMode())} disabled={!!busy}>
          <svg viewBox="0 0 24 24"><path d="M4 7V4h3M17 4h3v3M20 17v3h-3M7 20H4v-3M8 9h8M8 12h8M8 15h5" /></svg>Chữ</button>
        <button class="tl" class:on={txt && tr?.show} class:busy={busy === 'tr'} title="Dịch chữ trong ảnh sang {langName(trTo)} rồi chọn, chép được (chữ được gửi lên Google Dịch)" onclick={() => (txt && tr?.show ? closeText() : translate())} disabled={!!busy}>
          <svg viewBox="0 0 24 24"><path d="M4 5h9M8.5 3v2M6 5c1 3.500 3.500 6 7 7.500M11 5c-1 3.500-3.500 6-7 7.500M13 21l4-9 4 9M14.500 18h5" /></svg>{busy === 'tr' ? 'Đang dịch' : 'Dịch'}</button>
        <button class:busy={busy === 'lens'} title="Tìm ảnh này bằng Google Lens (ảnh được gửi lên Google)" onclick={() => lens('search')} disabled={!!busy}>
          <svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="6" /><path d="M20 20l-4.5-4.5" /></svg></button>
      </div>
      <button class="rc" title="Quay video đúng vùng đang khoanh" onclick={toRec}><i></i>Quay</button>
      <span class="sep"></span>
      <button title="Hoàn tác (Ctrl+Z)" onclick={undo} disabled={!shapes.length}><svg viewBox="0 0 24 24"><path d="M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3" /></svg></button>
      <button title="Làm lại (Ctrl+Y)" onclick={redoIt}><svg viewBox="0 0 24 24"><path d="M15 14l5-5-5-5M20 9H10a6 6 0 0 0 0 12h3" /></svg></button>
      <button title="Khoanh vùng khác" onclick={reselect}><svg viewBox="0 0 24 24"><path d="M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4" /></svg></button>
      <button class="del" title="Bỏ ảnh này (xoá file vừa lưu)" onclick={() => finish(true)}><svg viewBox="0 0 24 24"><path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13" /></svg></button>
      <span class="sep"></span>
      <button class="sv" title="Lưu ra ổ đĩa hoặc thư mục bạn chọn (Ctrl+S)" onclick={saveAs}><svg viewBox="0 0 24 24"><path d="M12 4v10M8 10.500l4 4 4-4M4 16v2.500A1.500 1.500 0 0 0 5.500 20h13a1.500 1.500 0 0 0 1.500-1.500V16" /></svg>Lưu</button>
      <button class="ok" title="Copy ảnh (Enter), dán được ngay bằng Ctrl+V" onclick={() => finish(false)}><svg viewBox="0 0 24 24"><path d="M8 8h11v12H8zM5 16V4h11" /></svg>Copy</button>
      <button class="x" title="Thoát (Esc) — ảnh vẫn đã chép + lưu" aria-label="Thoát" onclick={() => finish(false)}><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
      </div>
    </div>
    {#if pal}
      <div class="cap-menu cap-pal" style="left:{bar.left}px;{bar.top > innerHeight / 2 ? `bottom:${innerHeight - bar.top + 8}px` : `top:${bar.top + barH + 8}px`}">
        <div class="pal-row">{#each COLORS as c}<button class="sw" class:on={color === c} style="--sw:{c}" title="Màu" onclick={() => (color = c)} aria-label="Màu {c}"></button>{/each}</div>
        <div class="pal-row">{#each WIDTHS as w, i}<button class="wd" class:on={wi === i} title="Độ dày {['mảnh', 'vừa', 'dày'][i] ?? i}" onclick={() => (wi = i)}><i style="width:{4 + i * 3}px;height:{4 + i * 3}px"></i></button>{/each}</div>
      </div>
    {/if}
  {/if}
  {#if txt && txBar && phase === 'edit'}
    <div class="cap-tx" style="left:{txBar.left}px;top:{txBar.top}px">
      <button onclick={copyText} disabled={!!busy} title="Chép toàn bộ {tr?.show ? 'bản dịch' : 'chữ trong ảnh'}"><svg viewBox="0 0 24 24"><path d="M8 8h11v12H8zM5 16V4h11" /></svg>Chép hết</button>
      <div class="tseg"><button class:on={!tr?.show} onclick={showOrig}>Bản gốc</button><button class:on={tr?.show} onclick={() => translate()} disabled={!!busy}>{busy === 'tr' ? 'Đang dịch' : 'Bản dịch'}</button></div>
      <button class="lg" class:on={trMenu} aria-expanded={trMenu} onclick={() => (trMenu = !trMenu)} title="Dịch sang ngôn ngữ nào">{langName(trTo)}<svg viewBox="0 0 24 24"><path d="M7 10l5 5 5-5" /></svg></button>
      <button class="tx-x" onclick={closeText} title="Đóng phần chữ (Esc)" aria-label="Đóng phần chữ"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
      {#if trMenu}<div class="cap-menu txm">
        {#each ['vi', 'en'] as l}<button class:on={trTo === l} onclick={() => setTo(l)}><i>{#if trTo === l}<Gi k="check" />{/if}</i>{langName(l)}</button>{/each}
        <hr />
        <button onclick={() => lens('translate')}><i></i>Mở bằng Google Lens<em>khi chữ Việt, Trung, Nhật đọc chưa đúng</em></button>
      </div>{/if}
    </div>
  {/if}
  {#if ltBar}
    <div class="cap-lt" style="left:{ltBar.left}px;{ltBar.pos}">
      <div class="lt-row">
        <button onclick={copySel} title="Chép phần chữ đã chọn (Ctrl+C)"><svg viewBox="0 0 24 24"><path d="M8 8h11v12H8zM5 16V4h11" /></svg>Chép</button>
        {#if !tr?.show}<button onclick={trSel} disabled={selBusy} title="Dịch phần chọn sang {langName(trTo)} (chữ được gửi lên Google Dịch)"><svg viewBox="0 0 24 24"><path d="M4 5h9M8.5 3v2M6 5c1 3.5 3.5 6 7 7.5M11 5c-1 3.5-3.5 6-7 7.5M13 21l4-9 4 9M14.5 18h5" /></svg>{selBusy ? 'Đang dịch…' : 'Dịch'}</button>{/if}
        <button onclick={searchSel} title="Tìm phần chữ này trên Google (mở trình duyệt)"><svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="6" /><path d="M20 20l-4.5-4.5" /></svg>Tìm Google</button>
      </div>
      {#if selTr}
        <div class="lt-out"><small>{langName(selTr.src)} → {langName(trTo)}</small><p>{selTr.out}</p><button onclick={copySelTr}>Chép bản dịch</button></div>
      {/if}
    </div>
  {/if}
  {#if textAt}
    <!-- svelte-ignore a11y_autofocus -->
    <input class="cap-text st-{tstyle}" style="left:{textAt.x}px;top:{textAt.y}px;--sw:{color};--ink:{ink(color)};font-size:{[20, 30, 44][wi]}px" bind:value={textVal} autofocus
      onblur={() => textDone(true)} placeholder="Gõ chữ, Enter" />
  {/if}
  {#if status}<div class="cap-toast">{status}</div>{/if}
</div>
