<script lang="ts">
  import { ask } from './dlg.svelte';
  // Tab Dọn dẹp — thiết kế lại 07/12 (người dùng yêu cầu "tối ưu, thông minh, đẹp hơn", đồng bộ tab Ổ đĩa).
  // Rust: cleanup.rs (quét / dọn / file lớn-trùng), startup.rs (app khởi động, app nặng). Trình duyệt: dữ liệu giả.
  import { S, isTauri } from './state.svelte';
  import Gi from './Gi.svelte';
  import { Tween } from 'svelte/motion';
  import { cubicOut } from 'svelte/easing';
  import { fly, scale } from 'svelte/transition';

  type Item = { path: string; bytes: number; group: number };
  type Cat = { id: string; name: string; desc: string; bytes: number; files: number; admin: boolean; blocked: string; list: boolean; on: boolean; items: Item[]; done?: boolean };
  type Res = { freed: number; files: number; skipped: number; log: string; notes: string[] };
  /** impact: ảnh hưởng khởi động (Task Manager) — bản thật chưa đọc được thì bỏ trống */
  type Su = { id: string; name: string; publisher: string; cmd: string; on: boolean; admin: boolean; hint: string; busy?: boolean; impact?: 'high' | 'mid' | 'low' };
  type Top = { name: string; exe: string; pids: number[]; ram: number; cpu: number; count: number; sent?: boolean };

  const GB = 2 ** 30;
  const gb = (b: number) => (b >= GB ? (b / GB).toFixed(b >= 100 * GB ? 0 : 1) + ' GB' : (b / 2 ** 20).toFixed(0) + ' MB').replace('.', ',');
  async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }
  const wait = (ms: number) => new Promise(r => setTimeout(r, ms));

  let toast = $state(''), toastT = 0;
  const say = (m: string, ms = 3200) => { toast = m; clearTimeout(toastT); toastT = setTimeout(() => (toast = ''), ms) as unknown as number; };

  /* ---------- màu + icon + nhóm cho từng loại rác ---------- */
  const META: Record<string, { c: string; g: 'safe' | 'think' | 'list'; ic: string; n: string }> = {
    adobe:   { c: '#d984f7', g: 'safe',  ic: 'M5 4h14v16H5zM9 8l3 8 3-8', n: 'Cache Adobe' },
    temp:    { c: '#64d5f0', g: 'safe',  ic: 'M12 7v5l3 2M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z', n: 'File tạm của bạn' },
    wintemp: { c: '#5d9cff', g: 'safe',  ic: 'M4 5l7-1v8H4zM13 4l7-1v9h-7zM4 13h7v7l-7-1zM13 13h7v8l-7-1z', n: 'File tạm Windows' },
    wu:      { c: '#7c8cff', g: 'safe',  ic: 'M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5', n: 'Cache Windows Update' },
    do:      { c: '#9aa7c7', g: 'safe',  ic: 'M12 4v11M7 10l5 5 5-5M5 20h14', n: 'Delivery Optimization' },
    logs:    { c: '#f5b544', g: 'safe',  ic: 'M7 3h7l5 5v13H7zM14 3v5h5M10 13h6M10 17h6', n: 'Báo lỗi + file dump + ảnh thu nhỏ' },
    recycle: { c: '#ff8fb8', g: 'think', ic: 'M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13', n: 'Thùng rác' },
    browser: { c: '#7ee2a0', g: 'think', ic: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18', n: 'Cache trình duyệt' },
    large:   { c: '#ffb38a', g: 'list',  ic: 'M4 20V10M10 20V4M16 20v-7M22 20H2', n: 'File lớn (> 1 GB)' },
    dups:    { c: '#c6ccff', g: 'list',  ic: 'M8 8h12v12H8zM4 16V4h12', n: 'File trùng nội dung' },
  };
  const meta = (id: string) => META[id] ?? { c: '#9aa7c7', g: 'safe' as const, ic: 'M4 4h16v16H4z', n: '' };
  const GROUPS = [
    { g: 'safe', t: 'Nên dọn', s: 'an toàn · app tự tạo lại khi cần' },
    { g: 'think', t: 'Cân nhắc', s: 'xoá hẳn hoặc cần đóng app trước' },
    { g: 'list', t: 'Chỉ liệt kê', s: 'S.ynk không tự xoá — bạn xem từng file' },
  ] as const;

  /* ---------- ổ hệ thống + file tạm ---------- */
  let disk = $state({ total: 0, free: 0, temp: 0 });
  async function loadDisk() {
    disk = isTauri ? await call('cl_disk') : { total: 930.4 * GB, free: 150.4 * GB, temp: 562 * 2 ** 20 };
  }
  loadDisk();

  /* ---------- 1.0.9: ổ C chia theo loại (kiểu "Bộ nhớ" trên điện thoại) ----------
     Rust: synk_core::cleanup::usage — cộng dung lượng các thư mục đặc trưng; "Khác" = đã dùng − các nhóm. */
  type Use = { id: string; n: string; c: string; b: number };
  const USE_META: Record<string, { n: string; c: string }> = {
    sys:   { n: 'Hệ thống',          c: '#8b7cf6' },
    app:   { n: 'Ứng dụng',          c: '#ff9f43' },
    game:  { n: 'Game',              c: '#f5d042' },
    media: { n: 'Ảnh & video',       c: '#ff5d73' },
    docs:  { n: 'Tài liệu & tải về', c: '#3ecf8e' },
    data:  { n: 'Dữ liệu app',       c: '#4aa8ff' },
    other: { n: 'Khác',              c: '#8a8f9c' },
  };
  let usage = $state<Use[]>([]), usageBusy = $state(false);
  async function loadUsage() {
    usageBusy = true;
    const r: Record<string, number> = isTauri ? await call('cl_usage') : (await wait(700), { sys: 41.2 * GB, app: 168 * GB, game: 96.5 * GB, media: 74.8 * GB, docs: 58.3 * GB, data: 203 * GB });
    usage = Object.entries(r).map(([id, b]) => ({ id, b, ...(USE_META[id] ?? { n: id, c: '#8a8f9c' }) }));
    usageBusy = false;
  }
  loadUsage();

  /* ---------- quét ---------- */
  let cats = $state<Cat[]>([]), scanning = $state(false), scanned = $state(false), cleaning = $state(false), scanT = $state(0);
  let open = $state<string | null>(null), confirmOpen = $state(false), lastRes = $state<Res | null>(null);
  const MOCK: Cat[] = [
    { id: 'adobe', name: 'Cache Adobe (Premiere · After Effects · Media Encoder)', desc: 'Media Cache + Peak Files · %APPDATA%\\Adobe\\Common', bytes: 38.4 * GB, files: 5120, admin: false, blocked: '', list: false, on: true, items: [] },
    { id: 'temp', name: 'File tạm của bạn (%TEMP%)', desc: 'file cũ hơn 1 ngày · file đang mở được bỏ qua', bytes: 4.2 * GB, files: 1830, admin: false, blocked: '', list: false, on: true, items: [] },
    { id: 'wintemp', name: 'File tạm Windows', desc: 'C:\\Windows\\Temp · file cũ hơn 1 ngày', bytes: 0.9 * GB, files: 220, admin: true, blocked: '', list: false, on: true, items: [] },
    { id: 'wu', name: 'Cache Windows Update', desc: 'file cập nhật đã tải', bytes: 6.8 * GB, files: 91, admin: true, blocked: '', list: false, on: true, items: [] },
    { id: 'do', name: 'Delivery Optimization', desc: 'bản cập nhật chia sẻ qua mạng', bytes: 0, files: 0, admin: true, blocked: '', list: false, on: false, items: [] },
    { id: 'recycle', name: 'Thùng rác', desc: '214 mục · xoá hẳn, không lấy lại được', bytes: 9.3 * GB, files: 214, admin: false, blocked: '', list: false, on: false, items: [] },
    { id: 'logs', name: 'Báo lỗi + file dump + ảnh thu nhỏ', desc: 'báo lỗi WER, file dump, cache ảnh thu nhỏ của Explorer', bytes: 1.9 * GB, files: 77, admin: false, blocked: '', list: false, on: true, items: [] },
    { id: 'browser', name: 'Cache trình duyệt (Chrome · Edge · Cốc Cốc)', desc: '9 thư mục cache · không đụng mật khẩu, lịch sử, cookie', bytes: 2.7 * GB, files: 9300, admin: false, blocked: 'đóng Chrome trước khi dọn', list: false, on: false, items: [] },
    { id: 'large', name: 'File lớn (> 1 GB)', desc: '3 file', bytes: 21 * GB, files: 3, admin: false, blocked: '', list: true, on: false,
      items: [{ path: 'C:\\Users\\bạn\\Videos\\vlog_hanoi_raw.mp4', bytes: 14 * GB, group: 0 }, { path: 'C:\\Users\\bạn\\Downloads\\Win11_24H2.iso', bytes: 5.4 * GB, group: 0 }, { path: 'C:\\Users\\bạn\\Downloads\\footage.zip', bytes: 1.6 * GB, group: 0 }] },
    { id: 'dups', name: 'File trùng nội dung (≥ 10 MB)', desc: '1 nhóm · thừa tính từ bản thứ 2', bytes: 0.8 * GB, files: 2, admin: false, blocked: '', list: true, on: false,
      items: [{ path: 'C:\\Users\\bạn\\Downloads\\font_pack.zip', bytes: 0.8 * GB, group: 1 }, { path: 'C:\\Users\\bạn\\Desktop\\font_pack (1).zip', bytes: 0.8 * GB, group: 1 }] },
  ];
  /** 09/12: quét hiện dần — mỗi loại rác "rơi" vào bản đồ ổ + thẻ hiện lần lượt, số GB đếm lên */
  let scanName = $state(''), hov = $state<string | null>(null);
  async function scan() {
    scanning = true; lastRes = null; scanT = 0; cats = []; scanned = false; open = null;
    const t0 = performance.now(), iv = setInterval(() => (scanT = Math.round((performance.now() - t0) / 1000)), 500);
    try {
      let all: Cat[];
      if (isTauri) {
        const names = Object.values(META).map(m => m.n); let k = 0;
        const rot = setInterval(() => (scanName = names[k++ % names.length]), 700);
        try { all = await call<Cat[]>('cl_scan'); } finally { clearInterval(rot); }
      } else all = structuredClone(MOCK);
      for (const c of all) { scanName = meta(c.id).n; await wait(isTauri ? 90 : 260); cats.push(c); }
      scanned = true;
    } catch (e) { say('Quét lỗi: ' + e); }
    clearInterval(iv); scanning = false; scanName = '';
  }
  const sel = $derived(cats.filter(c => c.on && !c.list && !c.blocked && !c.done && c.bytes > 0));
  const selBytes = $derived(sel.reduce((a, c) => a + c.bytes, 0));
  const selAdmin = $derived(sel.some(c => c.admin));
  /** có thể dọn = mọi mục không phải "chỉ liệt kê", chưa dọn */
  const canBytes = $derived(cats.filter(c => !c.list && !c.done).reduce((a, c) => a + c.bytes, 0));
  const maxCat = $derived(Math.max(1, ...cats.map(c => c.bytes)));
  const used = $derived(disk.total - disk.free);
  /** thanh ổ: các mục rác (đã quét) · phần đã dùng còn lại · trống */
  const segs = $derived.by(() => {
    if (!disk.total) return [];
    const junk = cats.filter(c => !c.list && c.bytes > 0).map(c => ({ id: c.id, c: meta(c.id).c, w: c.done ? 0 : c.bytes / disk.total, sel: c.on && !c.blocked && !c.done, name: meta(c.id).n || c.name, b: c.bytes }));
    const rest = Math.max(0, used / disk.total - junk.reduce((a, s) => a + s.w, 0));
    if (!usage.length) return [...junk, { id: 'used', c: '', w: rest, sel: false, name: 'Đã dùng (không phải rác)', b: rest * disk.total }];
    // phần đã dùng còn lại chia theo loại; tổng các loại lớn hơn phần còn lại (rác nằm trong AppData / Windows) → co tỉ lệ
    const restB = rest * disk.total, sum = usage.reduce((a, u) => a + u.b, 0), k = sum > restB ? restB / sum : 1;
    const parts = usage.map(u => ({ id: 'u-' + u.id, c: u.c, w: (u.b * k) / disk.total, sel: false, name: u.n, b: u.b * k }));
    const other = Math.max(0, restB - sum * k);
    return [...junk, ...parts, { id: 'u-other', c: USE_META.other.c, w: other / disk.total, sel: false, name: USE_META.other.n, b: other }];
  });
  const useSegs = $derived(segs.filter(s => s.id.startsWith('u-') && s.b > 0));
  const freePct = $derived(disk.total ? disk.free / disk.total : 0);
  const afterPct = $derived(disk.total ? Math.min(1, (disk.free + selBytes) / disk.total) : 0);
  const canT = new Tween(0, { duration: 900, easing: cubicOut });
  const selT = new Tween(0, { duration: 500, easing: cubicOut });
  const freedT = new Tween(0, { duration: 1400, easing: cubicOut });
  $effect(() => { canT.target = canBytes; });
  $effect(() => { selT.target = selBytes; });
  /** khối rác vừa dọn: co về 0 rồi biến mất (các khối còn lại giãn ra lấp chỗ) */
  function shrink(node: HTMLElement) {
    const w = node.offsetWidth;
    return { duration: 650, easing: cubicOut, css: (t: number) => `flex:0 0 ${t * w}px;min-width:0;opacity:${t};padding-left:${t * 8}px;padding-right:${t * 8}px` };
  }
  const segClick = (id: string) => { const c = cats.find(x => x.id === id); if (c) toggle(c); };
  const usedCls = $derived(disk.total && disk.free / disk.total < 0.1 ? 'bad' : disk.total && disk.free / disk.total < 0.2 ? 'warn' : 'ok');

  function toggle(c: Cat) {
    if (c.list) { open = open === c.id ? null : c.id; return; }
    if (c.blocked || c.done || !c.bytes) return;
    c.on = !c.on;
  }
  function pickGroup(g: string, on: boolean) { cats.filter(c => meta(c.id).g === g && !c.list && !c.blocked && !c.done && c.bytes).forEach(c => (c.on = on)); }
  async function clean() {
    confirmOpen = false; cleaning = true;
    const ids = sel.map(c => c.id);
    try {
      const r: Res = isTauri ? await call<Res>('cl_clean', { ids }) : (await wait(1200), { freed: selBytes, files: 3120, skipped: 12, log: 'C:\\Users\\bạn\\AppData\\Local\\S.ynk\\logs\\don-dep_2026-12-07.csv', notes: [] });
      lastRes = r; freedT.set(0, { duration: 0 }); freedT.target = r.freed;
      if (!isTauri) disk.free += r.freed;
      sel.forEach(c => (c.done = true));
      say(`Đã dọn ${gb(r.freed)} · ${r.files.toLocaleString('vi')} file${r.skipped ? ` · bỏ qua ${r.skipped} file đang mở` : ''}`, 5000);
      if (isTauri) loadDisk();
    } catch (e) { say('Dọn lỗi: ' + e); }
    cleaning = false;
  }
  async function reveal(p: string) { if (isTauri) call('cl_reveal', { path: p }); else say('Mở thư mục chứa file (bản thật)'); }
  async function recycle(c: Cat, it: Item) {
    if (!(await ask({ title: 'Chuyển vào Thùng rác?', list: [`${it.path} · ${gb(it.bytes)}`], body: 'Lấy lại được từ Thùng rác.', ok: 'Chuyển vào Thùng rác' }))) return;
    try {
      if (isTauri) await call('cl_recycle', { path: it.path });
      c.items = c.items.filter(x => x !== it); c.files = c.items.length; c.bytes = Math.max(0, c.bytes - it.bytes);
      say('Đã chuyển vào Thùng rác');
    } catch (e) { say(String(e)); }
  }

  /* ---------- Tăng tốc ---------- */
  let tops = $state<Top[]>([]), boosting = $state(false), boosted = $state(false), bStep = $state(0), bBefore = $state(0);
  async function boost() {
    boosting = true;
    try {
      const before = disk.temp; bBefore = before; bStep = 1;
      if (isTauri) await call<Res>('cl_clean', { ids: ['temp'] }); else await wait(900);
      if (isTauri) await loadDisk(); else disk.temp = 0;
      bStep = 2; if (!isTauri) await wait(600);
      tops = isTauri ? await call<Top[]>('cl_top') : [
        { name: 'Adobe Premiere Pro', exe: 'Adobe Premiere Pro.exe', pids: [1], ram: 5.8 * GB, cpu: 22, count: 1 },
        { name: 'Adobe Photoshop', exe: 'Photoshop.exe', pids: [2], ram: 3.1 * GB, cpu: 4, count: 1 },
        { name: 'Google Chrome', exe: 'chrome.exe', pids: [3], ram: 2.4 * GB, cpu: 6, count: 38 },
        { name: 'Claude', exe: 'claude.exe', pids: [4], ram: 1.1 * GB, cpu: 2, count: 6 },
      ];
      boosted = true;
      say(`Đã xoá ${gb(Math.max(0, before - disk.temp))} file tạm · RAM đang dùng ${S.ram.toFixed(0)} %`);
    } catch (e) { say('Lỗi: ' + e); }
    boosting = false; bStep = 0;
  }
  const maxTop = $derived(Math.max(1, ...tops.map(t => t.ram)));
  async function closeTop(t: Top) {
    if (!(await ask({ title: `Đóng ${t.name}${t.count > 1 ? ` (${t.count} tiến trình)` : ''}?`, body: 'Giống bấm ✕: app tự hỏi lưu nếu có file chưa lưu.', ok: 'Đóng' }))) return;
    const n = isTauri ? await call<number>('cl_close_app', { pids: t.pids }) : 1;
    t.sent = true;
    say(n ? `Đã gửi lệnh đóng — ${t.name} tự hỏi lưu nếu cần` : `${t.name} không có cửa sổ để đóng (chạy nền)`);
  }

  /* ---------- App khởi động cùng máy ---------- */
  let sus = $state<Su[]>([]), q = $state('');
  async function loadSu() {
    sus = isTauri ? await call<Su[]>('su_list') : [
      { id: 'a', name: 'Adobe Creative Cloud', publisher: 'Adobe Inc.', cmd: '', on: true, admin: false, hint: 'safe', impact: 'high' },
      { id: 'b', name: 'Steam', publisher: 'Valve', cmd: '', on: true, admin: false, hint: 'safe', impact: 'high' },
      { id: 'c', name: 'Microsoft OneDrive', publisher: 'Microsoft Corporation', cmd: '', on: true, admin: false, hint: '', impact: 'mid' },
      { id: 'd', name: 'Realtek HD Audio Universal Service', publisher: 'Realtek Semiconductor', cmd: '', on: true, admin: true, hint: 'warn', impact: 'low' },
      { id: 'e', name: 'NVIDIA Broadcast', publisher: 'NVIDIA Corporation', cmd: '', on: false, admin: true, hint: 'warn', impact: 'mid' },
      { id: 'f', name: 'Razer Cortex', publisher: 'Razer Inc.', cmd: '', on: true, admin: true, hint: 'safe', impact: 'mid' },
      { id: 'g', name: 'S.ynk', publisher: 'MHK', cmd: '', on: true, admin: false, hint: '', impact: 'low' },
    ];
  }
  loadSu();
  async function setSu(s: Su, on: boolean, quiet = false) {
    s.busy = true;
    try {
      if (isTauri) await call('su_set', { id: s.id, on, admin: s.admin });
      s.on = on;
      if (!quiet) say(`${s.name}: ${on ? 'bật lại' : 'tắt'} khi khởi động máy · Task Manager hiện giống vậy`);
    } catch (e) { say(String(e)); }
    s.busy = false;
  }
  /** gợi ý tắt: app an toàn để tắt, đang bật, không cần admin (tắt hàng loạt không hiện nhiều hộp UAC) */
  const sugg = $derived(sus.filter(s => s.on && s.hint === 'safe' && !s.admin));
  async function offSuggested() {
    const list = sugg.slice();
    if (!(await ask({ title: `Tắt ${list.length} app khởi động cùng máy?`, list: list.map(s => s.name), body: 'App vẫn mở bằng tay được. Bật lại bất cứ lúc nào ở đây hoặc trong Task Manager.', ok: `Tắt ${list.length} app` }))) return;
    for (const s of list) await setSu(s, false, true);
    say(`Đã tắt ${list.length} app khởi động — máy bật nhanh hơn ở lần sau`);
  }
  const rank = (s: Su) => (s.on && s.hint === 'safe' ? 0 : s.on ? (s.hint === 'warn' ? 2 : 1) : 3);
  const suView = $derived(sus.filter(s => !q || (s.name + ' ' + s.publisher).toLowerCase().includes(q.toLowerCase())).sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name)));
  const suOn = $derived(sus.filter(s => s.on).length);
  /** ước lượng giây làm chậm khởi động theo mức ảnh hưởng (Task Manager: Cao > 1 s CPU / 3 MB đĩa…) */
  const SEC = { high: 2.5, mid: 1, low: 0.3 } as const;
  const IMP = { high: 'Cao', mid: 'Vừa', low: 'Thấp' } as const;
  const hasImp = $derived(sus.some(s => s.impact));
  const bootSec = $derived(sus.filter(s => s.on && s.impact).reduce((a, s) => a + SEC[s.impact!], 0));
  const saveSec = $derived(sugg.filter(s => s.impact).reduce((a, s) => a + SEC[s.impact!], 0));
  const initial = (n: string) => (n.replace(/^(Microsoft|Adobe|Windows|Google|NVIDIA)\s+/i, '')[0] || '?').toUpperCase();
</script>

<div class="pane clean cl2 c3">
  <!-- ===== bản đồ ổ hệ thống ===== -->
  <div class="card c3-hero">
    <div class="h-l">
      <div class="ch-k"><svg viewBox="0 0 24 24"><rect x="3" y="7" width="18" height="10" rx="2.5"/><circle cx="17" cy="12" r="1.3"/></svg>Ổ hệ thống C: <span class="pill {usedCls}"><i></i>trống {gb(disk.free)}</span></div>
      <div class="ch-v"><b>{gb(used)}</b><span>/ {gb(disk.total)}</span>
        {#if selBytes > 0}<em in:fly={{ x: -6, duration: 200 }}>→ trống <b>{gb(disk.free + selT.current)}</b> sau khi dọn</em>{/if}
      </div>
      <div class="map" class:scan={scanning} role="group" aria-label="Bản đồ ổ C">
        {#each segs as s (s.id)}
          {#if s.id === 'used'}
            <i class="sg used" style="flex:0 0 {(s.w * 100).toFixed(2)}%" title="{s.name} · {gb(s.b)}"></i>
          {:else if s.id.startsWith('u-')}
            <i class="sg kind" class:dim={hov !== null && hov !== s.id} style="flex:0 0 {(s.w * 100).toFixed(2)}%;--c:{s.c}" title="{s.name} · {gb(s.b)}"
              onmouseenter={() => (hov = s.id)} onmouseleave={() => (hov = null)} role="img" aria-label={s.name}></i>
          {:else}
            <button class="sg" class:sel={s.sel} class:hov={hov === s.id} class:gone={s.w === 0} style="flex:0 0 {(s.w * 100).toFixed(2)}%;--c:{s.c}"
              in:scale={{ start: 0.2, duration: 380, easing: cubicOut }} onmouseenter={() => (hov = s.id)} onmouseleave={() => (hov = null)} onclick={() => segClick(s.id)}
              title="{s.name} · {gb(s.b)} — bấm để {s.sel ? 'bỏ chọn' : 'chọn'}" aria-label={s.name}></button>
          {/if}
        {/each}
        <i class="sg free" title="Trống · {gb(disk.free)}"></i>
        {#if scanning}<span class="sweep"></span>{/if}
      </div>
      <div class="leg2">
        {#each useSegs as u (u.id)}
          <span class="lk" class:hov={hov === u.id} onmouseenter={() => (hov = u.id)} onmouseleave={() => (hov = null)} role="none"><i style="background:{u.c}"></i>{u.name} <b>{gb(u.b)}</b></span>
        {/each}
        {#if !useSegs.length}<span><i class="u"></i>đã dùng <b>{gb(segs.find(s => s.id === 'used')?.b ?? used)}</b>{#if usageBusy}<em class="ub">· đang tính theo loại…</em>{/if}</span>{/if}
        <span><i class="j"></i>rác <b>{gb(segs.filter(s => s.id !== 'used' && !s.id.startsWith('u-')).reduce((a, s) => a + s.w * disk.total, 0))}</b></span>
        <span><i class="f"></i>trống <b>{gb(disk.free)}</b></span>
        {#if scanning}<span class="scanlbl"><span class="dotp"></span>đang quét <b>{scanName || '…'}</b> · {scanT} giây</span>{/if}
      </div>
      <!-- phóng to phần rác: mỗi loại 1 khối tỉ lệ theo dung lượng, bấm để chọn -->
      <div class="jmap" class:scan={scanning}>
        {#each segs.filter(s => s.id !== 'used' && !s.id.startsWith('u-') && s.w > 0) as s (s.id)}
          <button class="jb" class:sel={s.sel} class:hov={hov === s.id} style="flex:{s.b} 1 0;--c:{s.c}"
            in:scale={{ start: 0.4, duration: 360, easing: cubicOut }} out:shrink onmouseenter={() => (hov = s.id)} onmouseleave={() => (hov = null)} onclick={() => segClick(s.id)}
            title="{s.name} · {gb(s.b)} — bấm để {s.sel ? 'bỏ chọn' : 'chọn'}">
            <span class="jn">{s.name}</span><span class="jv">{gb(s.b)}</span>
          </button>
        {:else}
          <span class="jempty">{scanning ? 'đang tìm rác…' : 'Quét để thấy rác chiếm bao nhiêu trong ổ — mất 10–40 giây, chưa xoá gì.'}</span>
        {/each}
        {#if scanning}<span class="sweep"></span>{/if}
      </div>
    </div>

    <div class="h-r">
      <!-- vòng trống: phần đặc = trống bây giờ, phần sọc = trống thêm sau khi dọn -->
      <div class="gauge">
        <svg viewBox="0 0 160 92">
          <path class="g-tr" d="M14 84 A66 66 0 0 1 146 84" pathLength="100" />
          <path class="g-af" d="M14 84 A66 66 0 0 1 146 84" pathLength="100" style="stroke-dasharray:{(afterPct * 100).toFixed(1)} 100" />
          <path class="g-now {usedCls}" d="M14 84 A66 66 0 0 1 146 84" pathLength="100" style="stroke-dasharray:{(freePct * 100).toFixed(1)} 100" />
        </svg>
        <div class="g-c">
          {#if lastRes}
            <small>đã giải phóng</small><b class="ok">{gb(freedT.current)}</b>
          {:else if scanning}
            <small>tìm thấy</small><b>{gb(canT.current)}</b>
          {:else if cats.length}
            <small>có thể dọn</small><b class="ok">{gb(canT.current)}</b>
          {:else}
            <small>trống</small><b>{(freePct * 100).toFixed(0)}<span>%</span></b>
          {/if}
        </div>
      </div>
      <div class="g-sub">
        {#if lastRes}trống {(freePct * 100).toFixed(0)} % · {lastRes.files.toLocaleString('vi')} file{lastRes.skipped ? ` · bỏ qua ${lastRes.skipped}` : ''}
        {:else if selBytes > 0}trống {(freePct * 100).toFixed(0)} % → <b>{(afterPct * 100).toFixed(0)} %</b>{selAdmin ? ' · cần admin' : ''}
        {:else if cats.length && !scanning}chọn mục trên bản đồ hoặc thẻ bên dưới
        {:else}quét trước · bạn chọn rồi mới xoá{/if}
      </div>
      {#if scanning}
        <button class="btn pri wide" disabled><span class="spin sm"></span>Đang quét…</button>
      {:else if scanned}
        <div class="ch-btns">
          <button class="btn ghost" onclick={scan} disabled={cleaning}>Quét lại</button>
          <button class="btn pri" disabled={!sel.length || cleaning} onclick={() => (confirmOpen = true)}>{cleaning ? 'Đang dọn…' : sel.length ? `Dọn ${gb(selT.current)}` : 'Chọn mục để dọn'}</button>
        </div>
      {:else}
        <button class="btn pri wide" onclick={scan}>Quét ổ C:</button>
      {/if}
    </div>
  </div>

  <div class="cl-grid">
    <!-- ===== kết quả quét: thẻ ===== -->
    <div class="card cl-res">
      <div class="sec-row"><h3>Kết quả quét</h3><span class="sp"></span><span class="muted">{scanning ? `${cats.length} / ${Object.keys(META).length} loại` : cats.length ? 'bấm thẻ để chọn / bỏ' : 'chưa quét'}</span></div>
      {#each GROUPS as G}
        {@const list = cats.filter(c => meta(c.id).g === G.g)}
        {@const pend = Object.entries(META).filter(([id, m]) => m.g === G.g && !cats.some(c => c.id === id))}
        <div class="cg-h"><b>{G.t}</b><span>{G.s}</span><span class="sp"></span>
          {#if G.g !== 'list' && list.length && !scanning}<button class="lnk" onclick={() => pickGroup(G.g, !list.filter(c => !c.blocked && !c.done && c.bytes).every(c => c.on))}>{list.filter(c => !c.blocked && !c.done && c.bytes).every(c => c.on) ? 'bỏ chọn' : 'chọn hết'}</button>{/if}
        </div>
        <div class="tiles">
          {#each list as c (c.id)}
            {@const m = meta(c.id)}
            {@const on = c.on && !c.blocked && !c.done && c.bytes > 0}
            <button class="ctl" class:on class:done={c.done} class:blocked={!!c.blocked} class:empty={!c.bytes && !c.list} class:open={open === c.id} class:list={c.list} class:hov={hov === c.id}
              style="--c:{m.c}" in:fly={{ y: 10, duration: 320, easing: cubicOut }} onclick={() => toggle(c)} onmouseenter={() => (hov = c.id)} onmouseleave={() => (hov = null)} title={c.blocked || c.desc}>
              <span class="t-top">
                <span class="cic"><svg viewBox="0 0 24 24"><path d={m.ic}/></svg></span>
                {#if c.admin}<span class="adm" title="Cần quyền admin — Windows sẽ hỏi (UAC) khi dọn">admin</span>{/if}
                <span class="ck">{#if c.list}<Gi k={open === c.id ? 'minus' : 'plus'} />{:else if on || c.done}<Gi k="check" />{/if}</span>
              </span>
              <span class="t-n">{m.n || c.name}</span>
              <span class="t-v">{#if c.done}<s>{gb(c.bytes)}</s> <em>đã dọn</em>{:else}{c.bytes ? gb(c.bytes) : 'trống'}{/if}</span>
              <span class="t-b"><i style="width:{c.done ? 0 : (c.bytes / maxCat * 100).toFixed(1)}%"></i></span>
              <small>{c.blocked ? '⚠ ' + c.blocked : c.desc}{c.files && !c.done ? ` · ${c.files.toLocaleString('vi')} file` : ''}</small>
            </button>
            {#if c.list && open === c.id}
              <div class="flist" in:fly={{ y: -6, duration: 200 }}>
                {#each c.items as it}
                  <div class="fi" class:g2={it.group % 2 === 0 && it.group > 0}>
                    {#if it.group}<span class="grp">#{it.group}</span>{/if}
                    <span class="fbar" style="--w:{(it.bytes / c.items[0].bytes * 100).toFixed(0)}%;--c:{m.c}"></span>
                    <span class="fp" title={it.path}>{it.path}</span><span class="fs">{gb(it.bytes)}</span>
                    <button class="btn ghost" onclick={() => reveal(it.path)}>Mở thư mục</button>
                    <button class="btn ghost danger" onclick={() => recycle(c, it)}>Vào Thùng rác</button>
                  </div>
                {:else}<div class="muted" style="padding:8px">Không có file nào.</div>{/each}
              </div>
            {/if}
          {/each}
          {#each pend as [id, m] (id)}
            <div class="ctl ghost" class:run={scanning} style="--c:{m.c}"><span class="t-top"><span class="cic"><svg viewBox="0 0 24 24"><path d={m.ic}/></svg></span></span><span class="t-n">{m.n}</span><span class="sk"></span></div>
          {/each}
        </div>
      {/each}
      <div class="muted cl-foot">{lastRes ? `Nhật ký: ${lastRes.log}` : 'Ghi nhật ký từng file đã xoá · file đang mở được bỏ qua · cache trình duyệt chỉ dọn khi trình duyệt đã đóng'}</div>
      {#if lastRes?.notes.length}{#each lastRes.notes as n}<div class="ej-err" style="margin:8px 0 0"><i></i>{n}</div>{/each}{/if}
    </div>

    <div class="cl-side">
      <!-- ===== tăng tốc ===== -->
      <div class="card cl-boost">
        <div class="sec-row"><h3>Tăng tốc</h3><span class="sp"></span><span class="muted" title="Không ép RAM cho đẹp số, không tự tắt app">trung thực · không ép RAM</span></div>
        <div class="rings">
          {#each [
            { k: 'RAM đang dùng', v: S.ram.toFixed(0), u: '%', p: S.ram / 100, c: 'var(--c-ram,#7c8cff)' },
            { k: 'File tạm > 1 ngày', v: gb(disk.temp).split(' ')[0], u: gb(disk.temp).split(' ')[1], p: Math.min(1, disk.temp / (2 * GB)), c: 'var(--c-ssd,#64d5f0)' },
            { k: 'Khởi động cùng máy', v: String(suOn), u: `/ ${sus.length}`, p: sus.length ? suOn / sus.length : 0, c: 'var(--warn)' },
          ] as r}
            <div class="rng" style="--c:{r.c}">
              <svg viewBox="0 0 40 40"><circle class="r-tr" cx="20" cy="20" r="16" pathLength="100" /><circle class="r-v" cx="20" cy="20" r="16" pathLength="100" style="stroke-dasharray:{(r.p * 100).toFixed(1)} 100" /></svg>
              <div><span class="k">{r.k}</span><b>{r.v}<small>{r.u}</small></b></div>
            </div>
          {/each}
        </div>
        <button class="btn pri wide boostb" class:run={boosting} onclick={boost} disabled={boosting} style="--p:{bStep === 0 ? 0 : bStep === 1 ? 45 : 90}%">
          <span class="bfill"></span>
          <span class="bt">{boosting ? (bStep === 1 ? 'Đang xoá file tạm…' : 'Đang đọc app nặng…') : boosted ? 'Boost lại' : 'Boost — xoá file tạm + xem app nặng'}</span>
        </button>
        {#if boosted}
          <div class="bres" in:fly={{ y: 6, duration: 240 }}><span>File tạm</span><b class="mono">{gb(bBefore)}</b><span class="arr">→</span><b class="mono ok">{gb(disk.temp)}</b><span class="sp"></span><span>RAM {S.ram.toFixed(0)} %</span></div>
          <div class="tops">
            <div class="cg-h"><b>App dùng nhiều RAM nhất</b><span>đóng thì app tự hỏi lưu</span></div>
            {#each tops as t, i (t.name)}
              <div class="tp" class:sent={t.sent} in:fly={{ x: 10, duration: 260, delay: i * 70 }}>
                <span class="ai">{initial(t.name)}</span>
                <div class="cm"><div class="cn"><b>{t.name}</b><span>{t.count > 1 ? `${t.count} tiến trình · ` : ''}{t.cpu.toFixed(0)} % CPU</span></div><div class="cb"><i style="width:{(t.ram / maxTop * 100).toFixed(1)}%"></i></div></div>
                <span class="csz">{gb(t.ram)}</span>
                <button class="btn ghost" disabled={t.sent} onclick={() => closeTop(t)}>{t.sent ? 'Đã gửi' : 'Đóng'}</button>
              </div>
            {/each}
          </div>
        {/if}
      </div>

      <!-- ===== app khởi động ===== -->
      <div class="card cl-su">
        <div class="sec-row"><h3>App khởi động cùng máy</h3><span class="sp"></span><span class="muted">{suOn} / {sus.length} bật</span></div>
        {#if hasImp}
          <div class="boot">
            <div class="b-h"><span>Làm chậm khởi động khoảng</span><b class="mono">~{bootSec.toFixed(1).replace('.', ',')} s</b>{#if saveSec > 0}<span class="sv">tắt gợi ý → nhanh hơn ~{saveSec.toFixed(1).replace('.', ',')} s</span>{/if}</div>
            <div class="b-bar">
              {#each sus.filter(s => s.on && s.impact).sort((a, b) => SEC[b.impact!] - SEC[a.impact!]) as s (s.id)}
                <i class="{s.impact}" class:sg2={sugg.includes(s)} style="flex:{SEC[s.impact!]}" title="{s.name} · ảnh hưởng {IMP[s.impact!]}"></i>
              {/each}
            </div>
          </div>
        {/if}
        {#if sugg.length}
          <div class="sugg"><span><b>{sugg.length} app</b> an toàn để tắt — máy bật nhanh hơn, app vẫn mở bằng tay được.</span><button class="btn" onclick={offSuggested}>Tắt {sugg.length} app</button></div>
        {/if}
        <input class="su-q" placeholder="Tìm app…" bind:value={q} />
        <div class="su2">
          {#each suView as s (s.id)}
            <div class="sr" class:off={!s.on}>
              <span class="ai">{initial(s.name)}</span>
              <div class="cm"><b title={s.cmd}>{s.name}</b><span>{s.publisher || '—'}{#if s.hint === 'safe'} · <span class="safe">an toàn để tắt</span>{:else if s.hint === 'warn'} · <span class="warnx">driver / bảo mật — nên giữ</span>{/if}{#if s.admin} · <span class="adm">admin</span>{/if}</span></div>
              {#if s.impact}<span class="imp {s.impact}" title="Ảnh hưởng khởi động: {IMP[s.impact]}"><i></i><i></i><i></i><em>{IMP[s.impact]}</em></span>{/if}
              <button class="tg" class:on={s.on} disabled={s.busy} onclick={() => setSu(s, !s.on)} title={s.on ? 'Đang bật — bấm để tắt' : 'Đang tắt — bấm để bật'} aria-label="Bật/tắt {s.name}"></button>
            </div>
          {:else}<div class="muted" style="padding:8px">{sus.length ? 'Không có app nào khớp.' : 'Đang đọc…'}</div>{/each}
        </div>
      </div>
    </div>
  </div>

  {#if confirmOpen}
    <div class="modal-back" onclick={() => (confirmOpen = false)} role="none">
      <div class="modal" onclick={e => e.stopPropagation()} onkeydown={e => e.key === 'Escape' && (confirmOpen = false)} role="dialog" aria-modal="true" tabindex="-1">
        <h4>Dọn {gb(selBytes)}?</h4>
        <ul>{#each sel as c}<li><span><i class="dotc" style="background:{meta(c.id).c}"></i>{c.name}</span><b>{gb(c.bytes)}</b></li>{/each}</ul>
        {#if sel.some(c => c.id === 'recycle')}<div class="warnx">Thùng rác sẽ bị xoá hẳn, không lấy lại được.</div>{/if}
        {#if selAdmin}<div class="muted">Có mục cần quyền admin — Windows sẽ hiện hộp UAC.</div>{/if}
        <div class="muted">File đang mở được bỏ qua · nhật ký ghi từng file đã xoá.</div>
        <div class="sec-row" style="margin-top:6px"><span class="sp"></span><button class="btn ghost" onclick={() => (confirmOpen = false)}>Huỷ</button><button class="btn pri" onclick={clean}>Dọn</button></div>
      </div>
    </div>
  {/if}
  {#if toast}<div class="pill ok toast"><i></i>{toast}</div>{/if}
</div>

<style>
  /* 09/12 — Dọn dẹp v3: bản đồ ổ + vòng trống + thẻ rác + vòng chỉ số. Bo theo ui-standard (card 18 · hộp 8 · viên tròn). */
  .c3-hero{display:grid;grid-template-columns:minmax(0,1fr) 230px;gap:20px;align-items:stretch}
  .h-l{min-width:0;display:flex;flex-direction:column}
  .ch-v em{font:400 11px var(--ui);color:var(--t3);margin-left:6px;font-style:normal} .ch-v em b{font:600 12px var(--mono);color:var(--ok);letter-spacing:0}
  /* bản đồ ổ */
  .map{position:relative;display:flex;gap:2px;height:26px;padding:4px;border-radius:999px;background:var(--dot-off,#1b1d26);overflow:hidden}
  .sg{all:unset;box-sizing:border-box;display:block;height:100%;min-width:0;border-radius:999px;transition:flex-basis .9s cubic-bezier(.2,.8,.2,1),opacity .2s,transform .15s,filter .15s}
  button.sg{cursor:pointer;background:color-mix(in srgb,var(--c) 38%,transparent);min-width:6px}
  button.sg.sel{background:var(--c) repeating-linear-gradient(-45deg,transparent 0 6px,rgba(0,0,0,.16) 6px 12px);background-size:17px 17px;animation:c3-stripe 1.2s linear infinite}
  button.sg.hov,button.sg:hover{filter:brightness(1.25);transform:scaleY(1.08)}
  button.sg.gone{min-width:0;opacity:0}
  .sg.used{background:color-mix(in srgb,var(--t3) 55%,transparent)}
  .sg.kind{background:var(--c);min-width:3px;transition:flex-basis .9s cubic-bezier(.2,.8,.2,1),opacity .2s}
  .sg.kind.dim{opacity:.35}
  .leg2 .lk{cursor:default;border-radius:6px;padding:1px 4px;margin:0 -4px} .leg2 .lk.hov{background:var(--s3);color:var(--t1)}
  .leg2 .ub{font-style:normal;color:var(--t3)}
  .sg.free{flex:1 1 0;background:repeating-linear-gradient(90deg,transparent 0 5px,rgba(255,255,255,.035) 5px 6px);border:1px dashed var(--line2)}
  @keyframes c3-stripe{to{background-position:17px 0}}
  .map.scan .sg.used{animation:c3-pulse 1.4s ease-in-out infinite}
  @keyframes c3-pulse{50%{opacity:.55}}
  .sweep{position:absolute;inset:0;background:linear-gradient(90deg,transparent,color-mix(in srgb,var(--ok) 22%,transparent),transparent);width:30%;animation:c3-sweep 1.6s ease-in-out infinite;pointer-events:none}
  @keyframes c3-sweep{from{transform:translateX(-100%)}to{transform:translateX(340%)}}
  .leg2{display:flex;flex-wrap:wrap;align-items:center;gap:4px 14px;margin:7px 0 10px;font-size:10px;color:var(--t3)}
  .leg2 span{display:inline-flex;align-items:center;gap:6px} .leg2 b{font:500 10px var(--mono);color:var(--t2)}
  .leg2 i{width:8px;height:8px;border-radius:50%} .leg2 i.j{background:linear-gradient(90deg,#d984f7,#64d5f0,#f5b544)} .leg2 i.u{background:color-mix(in srgb,var(--t3) 55%,transparent)} .leg2 i.f{border:1px dashed var(--line2)}
  .leg2 .scanlbl{margin-left:auto}
  .jmap{position:relative;display:flex;gap:4px;height:58px;padding:4px;border-radius:14px;background:var(--dot-off,#1b1d26);overflow:hidden;margin-top:auto}
  .jb{all:unset;box-sizing:border-box;cursor:pointer;min-width:24px;display:flex;flex-direction:column;justify-content:flex-end;gap:1px;padding:6px 8px;border-radius:10px;overflow:hidden;background:color-mix(in srgb,var(--c) 22%,transparent);border:1px solid color-mix(in srgb,var(--c) 30%,transparent);transition:flex-grow .9s cubic-bezier(.2,.8,.2,1),filter .15s,transform .15s,opacity .3s,padding .3s}
  .jb.sel{background:var(--c) repeating-linear-gradient(-45deg,transparent 0 6px,rgba(0,0,0,.14) 6px 12px);background-size:17px 17px;animation:c3-stripe 1.2s linear infinite;border-color:transparent}
  .jb:hover,.jb.hov{filter:brightness(1.18);transform:translateY(-1px)}
  .jn{font-size:10px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:var(--t1)}
  .jv{font:500 12px var(--mono);white-space:nowrap;overflow:hidden;color:var(--t1)}
  .jb.sel .jn,.jb.sel .jv{color:#111}
  .jempty{align-self:center;padding:0 10px;font-size:10px;color:var(--t3)}
  .scanlbl{display:inline-flex;align-items:center;gap:7px;color:var(--t2)} .scanlbl b{color:var(--t1);font-weight:600}
  .dotp{width:7px;height:7px;border-radius:50%;background:var(--ok);animation:c3-pulse .9s ease-in-out infinite}
  /* vòng trống */
  .h-r{display:flex;flex-direction:column;gap:8px;justify-content:space-between;padding-left:20px;border-left:1px solid var(--line)}
  .gauge{position:relative;height:96px}
  .gauge svg{width:100%;height:100%;overflow:visible}
  .gauge path{fill:none;stroke-width:12;stroke-linecap:round;transition:stroke-dasharray 1s cubic-bezier(.2,.8,.2,1)}
  .g-tr{stroke:var(--dot-off,#1b1d26)}
  .g-af{stroke:color-mix(in srgb,var(--ok) 35%,transparent)}
  .g-now{stroke:var(--ok)} .g-now.warn{stroke:var(--warn)} .g-now.bad{stroke:var(--bad,#ff6b6b)}
  .g-c{position:absolute;left:0;right:0;bottom:0;text-align:center}
  .g-c small{display:block;font-size:10px;color:var(--t3)}
  .g-c b{display:block;font:500 24px var(--mono);letter-spacing:-.5px;line-height:1.15}
  .g-c b.ok{color:var(--ok)} .g-c b span{font-size:13px;color:var(--t3)}
  .g-sub{text-align:center;font-size:10px;color:var(--t3);min-height:14px} .g-sub b{color:var(--ok);font-weight:600}
  .spin.sm{width:13px;height:13px;border-width:2px;margin-right:6px}
  /* thẻ rác */
  .tiles{display:grid;grid-template-columns:repeat(auto-fill,minmax(170px,1fr));gap:8px}
  .ctl{all:unset;box-sizing:border-box;cursor:pointer;display:flex;flex-direction:column;gap:4px;min-width:0;padding:10px;border-radius:12px;background:var(--s1);border:1px solid var(--line);transition:background .15s,border-color .15s,transform .15s,box-shadow .15s}
  .ctl:hover,.ctl.hov{background:var(--s3);transform:translateY(-1px)}
  .ctl.on{border-color:color-mix(in srgb,var(--c) 55%,transparent);background:color-mix(in srgb,var(--c) 8%,var(--s1));box-shadow:0 0 0 1px color-mix(in srgb,var(--c) 25%,transparent) inset}
  .ctl.done,.ctl.empty{opacity:.5;cursor:default;transform:none}
  .ctl.blocked{cursor:not-allowed} .ctl.blocked small{color:var(--warn)}
  .ctl.open{background:var(--s3);border-color:var(--line2)}
  .t-top{display:flex;align-items:center;gap:6px}
  .cic{width:30px;height:30px;border-radius:9px;display:grid;place-items:center;background:color-mix(in srgb,var(--c) 15%,transparent)}
  .cic svg{width:16px;height:16px;fill:none;stroke:var(--c);stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
  .t-top .ck{margin-left:auto;width:18px;height:18px;border-radius:50%;border:1.5px solid var(--line2);display:grid;place-items:center;color:#111;font-size:11px;transition:background .15s,border-color .15s}
  .ctl.on .ck{background:var(--c);border-color:var(--c)}
  .ctl.done .ck{background:var(--ok);border-color:var(--ok)}
  .ctl.list .ck{border-style:dashed;color:var(--t2)}
  .adm{font:400 9px var(--mono);color:var(--t3);border:1px solid var(--line2);border-radius:999px;padding:0 5px}
  .t-n{font-size:11px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;margin-top:4px}
  .t-v{font:500 17px var(--mono);letter-spacing:-.4px;color:var(--t2)} .ctl.on .t-v{color:var(--c)}
  .t-v s{color:var(--t3);font-size:13px} .t-v em{font:400 10px var(--ui);font-style:normal;color:var(--ok)}
  .t-b{display:block;height:4px;border-radius:999px;background:var(--dot-off,#1b1d26);overflow:hidden}
  .t-b i{display:block;height:100%;border-radius:999px;background:var(--c);transition:width .9s cubic-bezier(.2,.8,.2,1)}
  .ctl small{font-size:10px;color:var(--t3);display:-webkit-box;-webkit-line-clamp:2;line-clamp:2;-webkit-box-orient:vertical;overflow:hidden;line-height:1.35}
  .ctl.ghost{cursor:default;opacity:.55} .ctl.ghost:hover{transform:none;background:var(--s1)}
  .ctl.ghost .cic{filter:grayscale(.7)}
  .ctl .sk{height:16px;width:60%;border-radius:999px;background:var(--s3);margin:3px 0 22px}
  .ctl.run .sk{background:linear-gradient(90deg,var(--s3) 0%,var(--line2) 50%,var(--s3) 100%);background-size:200% 100%;animation:cl-sh 1.2s linear infinite}
  .flist{grid-column:1/-1}
  .fbar{width:44px;height:6px;border-radius:999px;background:var(--dot-off,#1b1d26);position:relative;flex:none;overflow:hidden}
  .fbar::after{content:"";position:absolute;inset:0 auto 0 0;width:var(--w);background:var(--c);border-radius:999px}
  /* tăng tốc: vòng */
  .rings{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px}
  .rng{display:flex;align-items:center;gap:8px;min-width:0;padding:8px;border-radius:12px;background:var(--s1);border:1px solid var(--line)}
  .rng svg{width:38px;height:38px;flex:none;transform:rotate(-90deg)}
  .rng circle{fill:none;stroke-width:4.5;stroke-linecap:round}
  .r-tr{stroke:var(--dot-off,#1b1d26)} .r-v{stroke:var(--c);transition:stroke-dasharray 1s cubic-bezier(.2,.8,.2,1)}
  .rng div{min-width:0} .rng .k{display:block;font-size:10px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .rng b{font:500 17px var(--mono);letter-spacing:-.4px} .rng b small{font-size:10px;color:var(--t3);margin-left:2px}
  .boostb{position:relative;overflow:hidden}
  .bfill{position:absolute;inset:0 auto 0 0;width:var(--p);background:rgba(0,0,0,.14);transition:width .8s cubic-bezier(.2,.8,.2,1)}
  .bt{position:relative}
  .bres{display:flex;align-items:center;gap:6px;padding:7px 10px;border-radius:999px;background:color-mix(in srgb,var(--ok) 8%,transparent);border:1px solid color-mix(in srgb,var(--ok) 25%,transparent);font-size:10px;color:var(--t2)}
  .bres b{font-size:11px;color:var(--t1)} .bres b.ok{color:var(--ok)} .bres .arr{color:var(--t3)} .bres .sp{flex:1}
  /* khởi động */
  .boot{display:flex;flex-direction:column;gap:6px;padding:9px 10px;border-radius:12px;background:var(--s1);border:1px solid var(--line)}
  .b-h{display:flex;align-items:baseline;gap:6px;font-size:10px;color:var(--t3);flex-wrap:wrap}
  .b-h b{font-size:13px;color:var(--t1)} .b-h .sv{margin-left:auto;color:var(--ok)}
  .b-bar{display:flex;gap:2px;height:10px;border-radius:999px;overflow:hidden;background:var(--dot-off,#1b1d26)}
  .b-bar i{display:block;border-radius:999px;transition:flex .5s}
  .b-bar i.high{background:var(--bad,#ff6b6b)} .b-bar i.mid{background:var(--warn)} .b-bar i.low{background:var(--t3)}
  .b-bar i.sg2{background-image:repeating-linear-gradient(-45deg,transparent 0 4px,rgba(0,0,0,.25) 4px 8px)}
  .imp{display:inline-flex;align-items:flex-end;gap:2px;margin-right:8px;flex:none}
  .imp i{width:4px;border-radius:2px;background:var(--line2)} .imp i:nth-child(1){height:6px} .imp i:nth-child(2){height:9px} .imp i:nth-child(3){height:12px}
  .imp em{font:400 10px var(--ui);font-style:normal;color:var(--t3);margin-left:4px;width:28px}
  .imp.low i:nth-child(1){background:var(--t2)}
  .imp.mid i:nth-child(-n+2){background:var(--warn)}
  .imp.high i{background:var(--bad,#ff6b6b)}
  .c3 :global(.sr){grid-template-columns:28px minmax(0,1fr) auto auto}
  @container win (max-width:760px){ .c3-hero{grid-template-columns:1fr} .h-r{padding-left:0;border-left:0} .rings{grid-template-columns:1fr} }
</style>
