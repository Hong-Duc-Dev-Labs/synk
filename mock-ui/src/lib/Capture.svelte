<script lang="ts">
  import { ask } from './dlg.svelte';
  // Tab Chụp & Quay (thiết kế lại 07/12): 2 thẻ hành động (Chụp ảnh · Quay màn hình) → thư viện ảnh + video theo ngày → cài đặt phím.
  // Quay: rec.rs (Windows.Graphics.Capture + Media Foundation H.264 + WASAPI loopback). Phím: PrtSc (RegisterHotKey), Win+Shift+S/R (hook).
  import { onMount } from 'svelte';
  import HutMau from './HutMau.svelte';
  import { isTauri } from './state.svelte';
  import { fmt, fromHex, copyText } from './colors.svelte';

  type H = { path: string; name: string; bytes: number; time: number; kind: 'img' | 'vid'; thumb?: string | null; url?: string; dur?: number; w?: number; h?: number };
  type HK = { on: boolean; ok: boolean; win: boolean; win_ok: boolean };
  type Rec = { on: boolean; since: number; fps: number; audio: boolean; mic: boolean; mic_err?: string; err: string };
  type Bind = { id: string; label: string; keys: string[]; default: boolean };
  type HL = { binds: Bind[]; recording: string | null; ok: boolean; on: boolean; note: string; events?: number; err?: string };

  let hist = $state<H[]>([]), filter = $state<'all' | 'img' | 'vid'>('all');
  let hk = $state<HK>({ on: true, ok: true, win: true, win_ok: true });
  let rec = $state<Rec>({ on: false, since: 0, fps: 30, audio: true, mic: false, err: '' });
  let hl = $state<HL>({ binds: [
    { id: 'cap', label: 'Chụp vùng / cửa sổ', keys: ['Win', 'Shift', 'S'], default: true },
    { id: 'full', label: 'Chụp toàn màn', keys: [], default: true },
    { id: 'rec', label: 'Quay / dừng quay', keys: ['Win', 'Shift', 'R'], default: true },
    { id: 'hut', label: 'Hút màu', keys: ['Win', 'Shift', 'C'], default: true },
  ], recording: null, ok: true, on: true, note: '' });
  let now = $state(Date.now()), toast = $state(''), toastT = 0;
  let saveDir = $state('Pictures\\S.ynk'), prune = $state(true);
  const say = (m: string) => { toast = m; clearTimeout(toastT); toastT = setTimeout(() => (toast = ''), 2600) as unknown as number; };
  async function call<T>(cmd: string, args?: unknown): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args as any);
  }
  const urls: string[] = [];

  /* ---------- dữ liệu ---------- */
  function mockThumb(i: number, vid: boolean) {
    const c = document.createElement('canvas'); c.width = 320; c.height = 180; const x = c.getContext('2d')!;
    const g = x.createLinearGradient(0, 0, 320, 180); g.addColorStop(0, `hsl(${(i * 47) % 360} 35% 22%)`); g.addColorStop(1, `hsl(${(i * 47 + 60) % 360} 40% 12%)`);
    x.fillStyle = g; x.fillRect(0, 0, 320, 180); x.fillStyle = 'rgba(255,255,255,.08)';
    for (let k = 0; k < 5; k++) x.fillRect(20 + k * 8, 24 + k * 26, 180 - k * 20, 14);
    if (vid) { x.fillStyle = 'rgba(255,255,255,.12)'; x.fillRect(200, 40, 96, 100); }
    return c.toDataURL();
  }
  async function load() {
    if (!isTauri) {
      const t = Date.now() / 1000;
      hist = [
        { path: 'v1', name: 'S.ynk_2026-12-07_15-12-02.mp4', bytes: 48e6, time: t - 300, kind: 'vid', dur: 84_000 },
        { path: 'a1', name: 'S.ynk_2026-12-07_15-08-12.png', bytes: 220e3, time: t - 600, kind: 'img' },
        { path: 'a2', name: 'S.ynk_2026-12-07_14-51-40.png', bytes: 510e3, time: t - 1900, kind: 'img' },
        { path: 'v2', name: 'S.ynk_2026-12-07_11-20-00.mp4', bytes: 12e6, time: t - 14000, kind: 'vid', dur: 19_000 },
        { path: 'a3', name: 'S.ynk_2026-12-06_21-02-11.png', bytes: 180e3, time: t - 86400, kind: 'img' },
        { path: 'a4', name: 'S.ynk_2026-12-06_20-44-05.png', bytes: 330e3, time: t - 88000, kind: 'img' },
        { path: 'a5', name: 'S.ynk_2026-12-03_09-30-55.png', bytes: 140e3, time: t - 4 * 86400, kind: 'img' },
      ];
      hist.forEach((h, i) => (h.url = mockThumb(i, h.kind === 'vid')));
      return;
    }
    const list = await call<H[]>('cap_history');
    hist = list;
    for (const h of list.slice(0, 30)) { // ảnh nhỏ: 30 mục mới nhất
      try {
        if (h.kind === 'img') {
          const b = await call<ArrayBuffer>('cap_file', { path: h.path });
          const u = URL.createObjectURL(new Blob([b], { type: 'image/png' })); urls.push(u);
          const it = hist.find(x => x.path === h.path); if (it) it.url = u;
        } else if (h.thumb) {
          const b = new DataView(await call<ArrayBuffer>('cap_file', { path: h.thumb }));
          const w = b.getUint32(0, true), hh = b.getUint32(4, true), dur = b.getUint32(8, true);
          const c = document.createElement('canvas'); c.width = w; c.height = hh;
          const img = new ImageData(w, hh), d = img.data;
          for (let i = 0; i < d.length; i += 4) { d[i] = b.getUint8(12 + i + 2); d[i + 1] = b.getUint8(12 + i + 1); d[i + 2] = b.getUint8(12 + i); d[i + 3] = 255; }
          c.getContext('2d')!.putImageData(img, 0, 0);
          const it = hist.find(x => x.path === h.path); if (it) { it.url = c.toDataURL('image/jpeg', 0.8); it.dur = dur; }
        }
      } catch { /* file vừa bị xoá */ }
    }
  }
  onMount(() => {
    load();
    const un: (() => void)[] = [];
    if (isTauri) {
      call<HK>('cap_hotkey', {}).then(v => (hk = v));
      call<Rec>('rec_state').then(v => (rec = v));
      call<HL>('hk_list').then(v => (hl = v));
      call<{ save_dir: string; prune: boolean }>('set_get').then(v => { saveDir = v.save_dir; prune = v.prune; });
      import('@tauri-apps/api/event').then(({ listen }) => {
        listen('cap-history', () => { urls.splice(0).forEach(URL.revokeObjectURL); load(); }).then(f => un.push(f));
        listen<HL>('hotkey-bound', e => { hl = e.payload; if (hl.note) say(hl.note); }).then(f => un.push(f));
        listen<Rec>('rec-state', e => { const was = rec.on; rec = e.payload; if (was && !rec.on) say(rec.err ? 'Quay lỗi: ' + rec.err : 'Đã lưu video vào Pictures\\S.ynk'); }).then(f => un.push(f));
      });
    }
    const t = setInterval(() => (now = Date.now()), 500);
    return () => { un.forEach(f => f()); urls.forEach(URL.revokeObjectURL); clearInterval(t); };
  });

  /* ---------- hành động ---------- */
  function pickColor() {
    if (isTauri) call('cap_start', { mode: 'vung', kind: 'col' });
    else window.open('?w=cap&k=col', '_blank');
  }
  async function copyCol(c: string, asHex = false) { const t = asHex ? c : fmt(fromHex(c)); await copyText(t); say('Đã chép ' + t); }
  function shoot(mode: 'vung' | 'full', delay = 0) {
    if (isTauri) call('cap_start', { mode, delay });
    else if (delay) say(`Chụp sau ${delay / 1000} giây…`);
    else window.open('?w=cap', '_blank');
  }
  async function recToggle() {
    if (!isTauri) { rec = rec.on ? { ...rec, on: false, since: 0 } : { ...rec, on: true, since: Date.now() }; if (!rec.on) say('Đã lưu video vào Pictures\\S.ynk'); return; }
    if (rec.on) rec = await call<Rec>('rec_stop');
    else await call('cap_start', { mode: 'vung', kind: 'vid' }); // mở lớp phủ chế độ Video để khoanh vùng như Snipping Tool
  }
  async function recOpt(o: { fps?: number; audio?: boolean; mic?: boolean }) {
    rec = isTauri ? await call<Rec>('rec_opts', o) : { ...rec, ...o };
  }
  async function setPrt(v: boolean) {
    if (isTauri) hk = await call<HK>('cap_hotkey', { on: v }); else hk = { ...hk, on: v };
    say(v ? (hk.ok ? 'PrtSc → S.ynk chụp' : 'Đang đợi Windows nhả phím PrtSc…') : 'Đã trả phím PrtSc cho Windows');
  }
  async function setWin(v: boolean) {
    if (isTauri) hk = await call<HK>('cap_winkeys', { on: v }); else hk = { ...hk, win: v };
    hl = { ...hl, on: v };
    say(v ? 'Phím tắt riêng của S.ynk đang bật' : 'Đã tắt phím tắt riêng — Win + Shift + S về Snipping Tool');
  }

  /* ---------- đặt phím tắt: Rust (hook bàn phím) bắt tổ hợp kế tiếp, kể cả tổ hợp có phím Win ---------- */
  /** dự phòng: S.ynk đang được chọn thì bắt phím ngay trong giao diện (hook Rust bắt trước thì phím không tới đây) */
  let keyFallback: ((e: KeyboardEvent) => void) | null = null;
  function stopFallback() { if (keyFallback) removeEventListener('keydown', keyFallback, true); keyFallback = null; }
  $effect(() => { if (!hl.recording) stopFallback(); });
  async function record(id: string | null) {
    if (isTauri) {
      stopFallback();
      hl = await call<HL>('hk_record', { id });
      if (!id) return;
      keyFallback = async (e: KeyboardEvent) => {
        if (['Shift', 'Control', 'Alt', 'Meta', 'OS'].includes(e.key)) return;
        e.preventDefault(); e.stopPropagation();
        const vk = e.keyCode, m = (e.metaKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.ctrlKey ? 4 : 0) | (e.altKey ? 8 : 0);
        const solo = (vk >= 0x70 && vk <= 0x87) || vk === 0x2c || vk === 0x13 || vk === 0x91;
        if (!m && vk === 27) { stopFallback(); hl = await call<HL>('hk_record', { id: null }); say('Đã huỷ, giữ phím cũ'); return; }
        if (!m && !solo && vk !== 8 && vk !== 46) { say('Cần kèm Ctrl / Alt / Shift / Win (trừ F1–F24, PrtSc). Bấm lại…'); return; }
        // không gỡ bộ bắt phím trước: tổ hợp bị cấm thì Rust vẫn chờ phím; gán xong recording = null → $effect gỡ
        hl = await call<HL>('hk_bind', { id, combo: !m && (vk === 8 || vk === 46) ? 0 : (m << 16) | vk });
        if (hl.note) say(hl.note);
      };
      addEventListener('keydown', keyFallback, true);
      return;
    }
    hl = { ...hl, recording: id };
    if (!id) return;
    const onKey = (e: KeyboardEvent) => { // trình duyệt: bắt bằng keydown (không thấy được phím Win)
      if (['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
      e.preventDefault(); removeEventListener('keydown', onKey, true);
      if (e.key === 'Escape') { hl = { ...hl, recording: null }; say('Đã huỷ, giữ phím cũ'); return; }
      const ks = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.metaKey && 'Win', e.shiftKey && 'Shift', e.key.length === 1 ? e.key.toUpperCase() : e.key].filter(Boolean) as string[];
      hl = { ...hl, recording: null, binds: hl.binds.map(b => (b.id === id ? { ...b, keys: ks, default: false } : b)) };
      say(`${ks.join(' + ')} → ${hl.binds.find(b => b.id === id)?.label}`);
    };
    addEventListener('keydown', onKey, true);
  }
  async function resetKeys() {
    if (isTauri) { hl = await call<HL>('hk_reset'); say(hl.note); return; }
    hl = { ...hl, binds: hl.binds.map(b => ({ ...b, keys: b.id === 'cap' ? ['Win', 'Shift', 'S'] : b.id === 'rec' ? ['Win', 'Shift', 'R'] : b.id === 'hut' ? ['Win', 'Shift', 'C'] : [], default: true })) };
    say('Đã về phím mặc định');
  }
  const keysOf = (id: string) => hl.binds.find(b => b.id === id)?.keys ?? [];

  /** chép lại ảnh vào bộ nhớ đệm (PNG + DIB) */
  async function copy(h: H) {
    if (!h.url) return;
    if (!isTauri) { say('Đã chép lại ảnh vào bộ nhớ đệm'); return; }
    const img = new Image(); img.src = h.url; await img.decode();
    const c = document.createElement('canvas'); c.width = img.naturalWidth; c.height = img.naturalHeight;
    const x = c.getContext('2d')!; x.drawImage(img, 0, 0);
    const rgba = x.getImageData(0, 0, c.width, c.height).data;
    const png = new Uint8Array(await (await fetch(h.url)).arrayBuffer());
    const body = new Uint8Array(4 + png.length + 8 + rgba.length), dv = new DataView(body.buffer);
    dv.setUint32(0, png.length, true); body.set(png, 4); dv.setUint32(4 + png.length, c.width, true); dv.setUint32(8 + png.length, c.height, true); body.set(rgba, 12 + png.length);
    try { await call('clip_set', body); say(`Đã chép lại ảnh ${c.width} × ${c.height} vào bộ nhớ đệm`); } catch (e) { say('Lỗi: ' + e); }
  }
  async function open(h: H, e?: MouseEvent) {
    e?.stopPropagation();
    if (!isTauri) { say(h.kind === 'vid' ? 'Mở video bằng trình phát mặc định' : 'Mở ảnh bằng Photos'); return; }
    try { await call('cap_open', { path: h.path }); } catch (err) { say(String(err)); }
  }
  async function del(h: H, e: MouseEvent) {
    e.stopPropagation();
    if (!(await ask({ title: `Chuyển ${h.kind === 'vid' ? 'video' : 'ảnh'} này vào Thùng rác?`, list: [h.name], body: 'Lấy lại được từ Thùng rác.', ok: 'Chuyển vào Thùng rác' }))) return;
    try { if (isTauri) await call('cl_recycle', { path: h.path }); hist = hist.filter(x => x !== h); } catch (err) { say(String(err)); }
  }
  /** kéo ảnh ra Photoshop / Zalo / Explorer (kéo kiểu file) */
  function dragStart(h: H, e: DragEvent) {
    if (h.kind !== 'img' || !h.url || !e.dataTransfer) return;
    e.dataTransfer.setData('DownloadURL', `image/png:${h.name}:${h.url}`);
    e.dataTransfer.setData('text/uri-list', h.url);
  }

  /* ---------- hiển thị ---------- */
  const mmss = (ms: number) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  const size = (b: number) => (b >= 1e6 ? `${(b / 1e6).toFixed(b >= 1e8 ? 0 : 1).replace('.', ',')} MB` : `${Math.round(b / 1024)} KB`);
  const hm = (t: number) => new Date(t * 1000).toLocaleTimeString('vi', { hour: '2-digit', minute: '2-digit' });
  function dayOf(t: number) {
    const d = new Date(t * 1000), a = new Date(); a.setHours(0, 0, 0, 0);
    const diff = Math.round((a.getTime() - new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()) / 86400000);
    return diff <= 0 ? 'Hôm nay' : diff === 1 ? 'Hôm qua' : `${d.getDate()}/${d.getMonth() + 1}`;
  }
  const count = $derived({ all: hist.length, img: hist.filter(h => h.kind === 'img').length, vid: hist.filter(h => h.kind === 'vid').length });
  const groups = $derived.by(() => {
    const out: { day: string; items: H[] }[] = [];
    for (const h of hist) {
      if (filter !== 'all' && h.kind !== filter) continue;
      const d = dayOf(h.time), g = out.at(-1);
      if (g && g.day === d) g.items.push(h); else out.push({ day: d, items: [h] });
    }
    return out;
  });
  const elapsed = $derived(rec.on && rec.since ? now - rec.since : 0);
  const keysWin = $derived(hk.win);
  const allDefault = $derived(hl.binds.every(b => b.default));
</script>

{#snippet keys(ks: string[], off = false)}
  <span class="kc" class:off>{#each ks as k, i}{#if i}<i>+</i>{/if}<kbd>{k}</kbd>{/each}</span>
{/snippet}

<div class="pane cp2">
  <div class="cp-top">
    <!-- Chụp ảnh -->
    <section class="card cp-card">
      <div class="cp-h">
        <span class="cp-ic"><svg viewBox="0 0 24 24"><path d="M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4" /><circle cx="12" cy="12" r="3" /></svg></span>
        <div class="cp-t"><b>Chụp ảnh</b><small>ảnh vào bộ nhớ đệm ngay · tự lưu PNG</small></div>
      </div>
      <div class="cp-keys">
        {@render keys(['PrtSc'], !hk.on)}
        {#if keysOf('cap').length}{@render keys(keysOf('cap'), !keysWin)}{/if}
        {#if keysOf('full').length}<span class="kc-l">toàn màn</span>{@render keys(keysOf('full'), !keysWin)}{/if}
      </div>
      <div class="cp-tip">Khoanh xong là vẽ ngay: mũi tên, khung, chữ, số ①②③, làm mờ thông tin · <kbd>Enter</kbd> xong · <kbd>Esc</kbd> huỷ</div>
      <div class="cp-modes">
        <button class="md pri" onclick={() => shoot('vung')} title="Kéo khoanh vùng · bấm vào cửa sổ · F = cả màn">
          <svg viewBox="0 0 24 24"><path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5" stroke-dasharray="0" /><rect x="8" y="8" width="8" height="8" rx="1" /></svg>
          <b>Vùng / cửa sổ</b><small>kéo hoặc bấm</small>
        </button>
        <button class="md" onclick={() => shoot('full')} title="Chụp luôn màn hình đang có chuột">
          <svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="13" rx="2" /><path d="M8 21h8M12 17v4" /></svg>
          <b>Toàn màn</b><small>màn đang có chuột</small>
        </button>
        <button class="md" onclick={() => shoot('vung', 3000)} title="Chờ 3 giây rồi mới đứng hình — kịp mở menu, tooltip">
          <svg viewBox="0 0 24 24"><circle cx="12" cy="13" r="8" /><path d="M12 9v4l2.5 2M9 2h6" /></svg>
          <b>Hẹn 3 giây</b><small>kịp mở menu</small>
        </button>
      </div>
    </section>

    <!-- Quay màn hình -->
    <section class="card cp-card rec" class:live={rec.on}>
      <div class="cp-h">
        <span class="cp-ic"><svg viewBox="0 0 24 24"><rect x="3" y="6" width="13" height="12" rx="2" /><path d="M16 10l5-3v10l-5-3" /></svg></span>
        <div class="cp-t"><b>Quay màn hình</b><small>MP4 H.264 · {rec.fps} fps · {rec.audio ? 'có tiếng máy' : 'không tiếng'}</small></div>
        {#if rec.on}<span class="live-pill"><i></i>Đang quay</span>{/if}
      </div>
      {#if rec.on}
        <div class="rec-live">
          <b class="tm">{mmss(elapsed)}</b>
          <small>dừng bằng thanh nổi trên vùng quay, nút dưới đây hoặc phím tắt</small>
        </div>
        <button class="rec-btn stop" onclick={recToggle}><i></i>Dừng &amp; lưu</button>
        <div class="cp-keys">{#if keysOf('rec').length}{@render keys(keysOf('rec'), !keysWin)}{:else}<span class="muted">chưa đặt phím tắt</span>{/if}<span class="muted">bấm lại để dừng</span></div>
      {:else}
        <div class="cp-keys">{#if keysOf('rec').length}{@render keys(keysOf('rec'), !keysWin)}{:else}<span class="muted">chưa đặt phím tắt</span>{/if}</div>
        <div class="rec-opts">
          <div class="seg" role="group" aria-label="Số khung hình">
            <button class:on={rec.fps === 30} onclick={() => recOpt({ fps: 30 })}>30 fps</button>
            <button class:on={rec.fps === 60} onclick={() => recOpt({ fps: 60 })}>60 fps</button>
          </div>
          <label class="sw"><button class="tg" class:on={rec.audio} onclick={() => recOpt({ audio: !rec.audio })} aria-label="Âm thanh hệ thống"></button><svg class="swi" viewBox="0 0 24 24"><path d="M4 9v6h4l5 4V5L8 9zM16 9a4 4 0 0 1 0 6" /></svg>Âm thanh máy</label>
          <label class="sw" title={rec.mic_err ? 'Micro lỗi: ' + rec.mic_err : 'Thu giọng nói qua micro mặc định của Windows, trộn cùng tiếng máy'}><button class="tg" class:on={rec.mic} onclick={() => recOpt({ mic: !rec.mic })} aria-label="Micro"></button><svg class="swi" viewBox="0 0 24 24"><path d="M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM6 11a6 6 0 0 0 12 0M12 17v4M9 21h6" /></svg>Micro{#if rec.mic && rec.mic_err}<span class="warnx">lỗi</span>{/if}</label>
        </div>
        <button class="rec-btn" onclick={recToggle} title="Khoanh vùng / cửa sổ / toàn màn rồi bấm Bắt đầu"><i></i>Chọn vùng &amp; quay</button>
        {#if rec.err}<div class="rec-err">Lần trước lỗi: {rec.err}</div>{/if}
      {/if}
    </section>
  </div>

  <!-- 0.9 B1 → 09/12: Hút màu & thước kiểu Figma / Raycast -->
  <HutMau onPick={pickColor} {say} />
  <!-- Thư viện -->
  <section class="card cp-lib">
    <div class="sec-row">
      <h3>Thư viện</h3>
      <div class="chips">
        <button class:on={filter === 'all'} onclick={() => (filter = 'all')}>Tất cả <span>{count.all}</span></button>
        <button class:on={filter === 'img'} onclick={() => (filter = 'img')}>Ảnh <span>{count.img}</span></button>
        <button class:on={filter === 'vid'} onclick={() => (filter = 'vid')}>Video <span>{count.vid}</span></button>
      </div>
      <span class="sp"></span>
      <button class="btn ghost" onclick={() => (isTauri ? call('cap_open_folder') : say('Mở Pictures\\S.ynk'))}>Mở thư mục</button>
    </div>
    {#each groups as g (g.day)}
      <div class="day">{g.day}<span>{g.items.length}</span></div>
      <div class="grid">
        {#each g.items as h (h.path)}
          <div class="it" class:vid={h.kind === 'vid'} role="none" draggable={h.kind === 'img'} ondragstart={e => dragStart(h, e)}
            onclick={() => (h.kind === 'vid' ? open(h) : copy(h))} title={h.kind === 'vid' ? 'Bấm để mở video' : 'Bấm để chép lại vào bộ nhớ đệm · kéo ra app khác'}>
            <div class="th">
              {#if h.url}<img src={h.url} alt="" />{:else}<span class="ph"></span>{/if}
              {#if h.kind === 'vid'}<span class="play"><svg viewBox="0 0 24 24"><path d="M8 5v14l11-7z" /></svg></span>{#if h.dur}<span class="dur">{mmss(h.dur)}</span>{/if}{/if}
              <span class="acts">
                {#if h.kind === 'img'}<button title="Mở bằng app xem ảnh" onclick={e => open(h, e)}><svg viewBox="0 0 24 24"><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" /></svg></button>{/if}
                <button class="del" title="Vào Thùng rác" onclick={e => del(h, e)}><svg viewBox="0 0 24 24"><path d="M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13" /></svg></button>
              </span>
            </div>
            <div class="ft"><span>{hm(h.time)}</span><span>{size(h.bytes)}</span></div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="empty">
        <svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="2" /><circle cx="9" cy="10" r="2" /><path d="M21 16l-5-5-8 8" /></svg>
        <b>{filter === 'vid' ? 'Chưa có video nào' : filter === 'img' ? 'Chưa có ảnh nào' : 'Thư viện trống'}</b>
        <span>Bấm <kbd>PrtSc</kbd> để chụp, <kbd>Win</kbd> + <kbd>Shift</kbd> + <kbd>R</kbd> để quay.</span>
      </div>
    {/each}
  </section>

  <!-- Cài đặt -->
  <section class="card cp-set">
    <h3>Phím tắt &amp; lưu</h3>
    <div class="rows">
      <div class="r">
        <div><b>{@render keys(['PrtSc'])} mở S.ynk chụp</b>
          <span>{hk.on && !hk.ok ? 'Windows vẫn giữ PrtSc — nếu sau 30 giây chưa nhận, đăng xuất / khởi động lại máy một lần.' : 'Tắt công tắc “PrtSc mở Snipping Tool” của Windows; tắt ở đây là trả lại.'}</span></div>
        {#if hk.on && !hk.ok}<span class="warnx">chưa nhận</span>{/if}
        <button class="tg" class:on={hk.on} onclick={() => setPrt(!hk.on)} aria-label="PrtSc"></button>
      </div>
      <div class="r">
        <div><b>Phím tắt riêng của S.ynk</b>
          <span>{hl.on && !hl.ok ? `Windows chưa cho cài hook bàn phím${hl.err ? ` (${hl.err})` : ''} — khởi động lại S.ynk.` : hl.on && hl.events === 0 ? 'Hook đã cài nhưng chưa nhận phím nào — gõ thử vài phím rồi mở lại tab này; vẫn 0 thì báo lại.' : 'Chặn trước Windows (cả Win + Shift + S của Snipping Tool). Tắt = Windows dùng lại như cũ.'}</span></div>
        {#if hl.on && (!hl.ok || hl.events === 0)}<span class="warnx" title="Số lần hook nhận phím: {hl.events ?? '?'}">chưa nhận</span>{/if}
        <button class="tg" class:on={hl.on} onclick={() => setWin(!hl.on)} aria-label="Phím tắt riêng"></button>
      </div>
      <div class="binds" class:off={!hl.on}>
        {#each hl.binds as b (b.id)}
          <div class="bd" class:rec={hl.recording === b.id}>
            <span class="bl">{b.label}</span>
            {#if hl.recording === b.id}
              <span class="bw"><i></i>Bấm tổ hợp mới… <kbd>Esc</kbd> huỷ · <kbd>Del</kbd> bỏ</span>
              <button class="btn ghost sm" onclick={() => record(null)}>Huỷ</button>
            {:else}
              <span class="bk">{#if b.keys.length}{@render keys(b.keys)}{:else}<em>chưa đặt</em>{/if}</span>
              <button class="btn ghost sm" onclick={() => record(b.id)} disabled={!!hl.recording}>{b.keys.length ? 'Đổi' : 'Đặt phím'}</button>
            {/if}
          </div>
        {/each}
        <div class="bd-f">
          <span>Cần kèm Ctrl / Alt / Shift / Win — trừ F1–F24, PrtSc. Trùng phím với việc khác thì việc kia được bỏ.</span>
          {#if !allDefault}<button class="lnk" onclick={resetKeys}>Về mặc định</button>{/if}
        </div>
      </div>
      <div class="r">
        <div><b>Thư mục lưu</b><span title={saveDir}>{saveDir}{prune ? ' · tự xoá sau 30 ngày' : ''} — đổi ở Cài đặt (bánh răng góc trên).</span></div>
        <button class="btn ghost sm" onclick={() => isTauri && call('set_open', { which: 'save' })}>Mở</button>
      </div>
    </div>
  </section>
  {#if toast}<div class="pill ok toast" style="position:fixed"><i></i>{toast}</div>{/if}
</div>
