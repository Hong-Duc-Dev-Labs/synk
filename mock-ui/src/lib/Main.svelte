<script lang="ts">
  // Cửa sổ chính — bố cục từ demo/index.html (đã duyệt). Giai đoạn 2: số liệu thật, chưa tháo ổ.
  import { S, H, isTauri, gb, vn, driveName, type View } from './state.svelte';
  import Gi from './Gi.svelte';
  import { frameMain, meterColor, type Mark } from './frames';
  import { lcd } from './lcdAction';
  import TChip from './TChip.svelte';
  import WaveSpeed from './WaveSpeed.svelte';
  import CatIco from './CatIco.svelte';
  import EcoMenu from './EcoMenu.svelte';
  import Clean from './Clean.svelte';
  import DiskMap from './DiskMap.svelte';
  import Capture from './Capture.svelte';
  import { CAT, CAT2 } from './lcd';
  import Logo from './Logo.svelte';
  import Wordmark from './Wordmark.svelte';
  import Slider from './Slider.svelte';
  import Detail from './Detail.svelte';
  import Dialog from './Dialog.svelte';
  import { F, syncFontsDrive } from './fonts.svelte';
  import { M, outFiles, outBytes, outProjects, fsz, syncMediaDrive } from './media.svelte';
  import MediaCheck from './MediaCheck.svelte';
  import { B, busy as bkBusy, ready as bkReady, pct as bkPct, ago as bkAgo, fsz as bkSz, runBackup, cancelBackup } from './backup.svelte';
  import Bento from './Bento.svelte';
  import BentoMenu from './BentoMenu.svelte';
  import type { TileId } from './bento-core';
  import Settings from './Settings.svelte';
  import FontManager from './FontManager.svelte';   // 1.0.25 màn Quản lý font (font đã cài trong Windows)
  import { FM } from './fontmay.svelte';
  import Devices from './Devices.svelte';   // 09/12 thử trước bản GPUI
  import { D as DV, DEVICES, ensureRead as devRead, refresh as devRefresh, devStatus, openDev, type DevId } from './thietbi.svelte';
  import { IMG, CARD } from './devimg';
  import DevPic from './DevPic.svelte';
  import { xepThe } from './xep-the';
  import Pin from './Pin.svelte';
  import SsdStat from './SsdStat.svelte';
  import DevQuick from './DevQuick.svelte';
  import HomeAudio from './HomeAudio.svelte';   // 1.0.18
  import Mixer from './Mixer.svelte';
  import SysDisk from './SysDisk.svelte';
  import KeyViz from './KeyViz.svelte';
  import KeyPane from './KeyPane.svelte';   // 09/12 tab Hiện phím
  import PrPane from './PrPane.svelte';     // 1.0.10 tab Premiere (bản app đã có từ 1.0.7)
  import { startKeyviz, KV, setEnabled as kvSet } from './hienphim.svelte';
  startKeyviz();
  import { E, active, isTool, killTools, pillOf, resolve, kill, closeAll, closeAllForce, canFocus, focusApp, revealPath, rescan, tryEject, reconnect, nudgeReconnect } from './eject.svelte';

  let pane = $state<'drive' | 'cap' | 'clean' | 'disk' | 'dev' | 'keys' | 'pr' | 'set' | 'fm'>('drive');
  let detail = $state<View | null>(null);
  /** đổi tab: luôn đóng bảng chi tiết (CPU/GPU/RAM/SSD/Mạng) — nó phủ lên cả tab Chụp / Dọn dẹp */
  let setOpen = $state(false);   // Cài đặt là popup nổi trên tab đang mở
  const go = (p: typeof pane) => { if (p === 'set') { setOpen = true; return; } setOpen = false; pane = p; detail = null; };
  $effect(() => { S.drive?.letter; syncFontsDrive(); });   // 0.9 font đi theo ổ: cắm ổ → nạp, rút → dọn
  $effect(() => { S.drive?.letter; syncMediaDrive(); });   // 0.9 kiểm tra media Premiere: cắm ổ → quét ngầm
  const goFonts = () => go('fm');
  let setTab = $state('ui');
  const goSet = (t: string) => { setTab = t; go('set'); };
  const goBackup = () => goSet('backup');
  /** khay nhờ mở tab (vd. nút Tăng tốc → Dọn dẹp): đọc synk.openPane trong localStorage chung */
  const takePane = () => {
    const p = localStorage.getItem('synk.openPane');
    if (p) { localStorage.removeItem('synk.openPane'); if (['drive', 'cap', 'clean', 'disk', 'dev', 'keys', 'pr', 'set', 'fm'].includes(p)) go(p as typeof pane); }
  };
  $effect(() => {
    takePane();
    const st = (e: StorageEvent) => { if (e.key === 'synk.openPane' && e.newValue) takePane(); };
    addEventListener('storage', st); addEventListener('focus', takePane);
    return () => { removeEventListener('storage', st); removeEventListener('focus', takePane); };
  });
  let toast = $state(''), toastT = 0;
  const say = (m: string) => { toast = m; clearTimeout(toastT); toastT = setTimeout(() => (toast = ''), 2600) as unknown as number; };
  /* 09/12: thẻ Thiết bị trên trang chủ + nút chụp / quay nhanh */
  $effect(() => { devRead(); });
  const devs = $derived(DEVICES.filter(x => DV.found.includes(x.id)));
  function toDev(id: DevId) { openDev(id); go('dev'); }
  async function quick(kind: 'vung' | 'full' | 'vid') {
    if (!isTauri) { say(kind === 'vid' ? 'Quay màn hình — bản web chỉ minh hoạ' : kind === 'full' ? 'Chụp toàn màn — bản web chỉ minh hoạ' : 'Chụp vùng — bản web chỉ minh hoạ'); return; }
    const { invoke } = await import('@tauri-apps/api/core');
    invoke('cap_start', kind === 'vid' ? { mode: 'vung', kind: 'vid' } : { mode: kind });
  }

  const shortCpu = (n = '') => n.replace(/\(R\)|\(TM\)|\d+(st|nd|rd|th) Gen |Intel |AMD |Core |Processor|CPU|@.*$/gi, '').replace(/\s+/g, ' ').trim();
  const shortGpu = (n = '') => n.replace(/NVIDIA |GeForce /g, '');

  /* ---------- màn chấm sáng ---------- */
  let marks = $state<Mark[]>([]), marksKey = '';
  function frame(L: any) {
    const m: Mark[] = [];
    frameMain(L, m);
    const key = S.view + '|' + L.cols + '|' + m.map(x => Math.round(x[0]) + x[1]).join();
    if (key !== marksKey) { marksKey = key; marks = m.map(([c, t]) => [L.colX(c), t] as Mark); }   // cột → px
  }
  const VIEW_LEFT = $derived<Record<View, string>>({
    ssd: 'Tốc độ ghi · MB/s',
    cpu: S.hybrid ? `CPU · % · <b style="color:${CAT.cpu}" title="Nhân hiệu năng (Performance)">nhân P</b> <b style="color:${CAT2.cpu}" title="Nhân tiết kiệm điện (Efficiency)">nhân E</b>` : 'CPU · %',
    gpu: `GPU · % · <b style="color:${CAT2.gpu}">Encode</b> <b style="color:var(--temp)">nhiệt</b>`,
    ram: 'RAM · % đang dùng', net: `Mạng · <b style="color:${CAT.net}">xuống</b> <b style="color:${CAT2.net}">lên</b> · Mb/s`,
  });
  function setView(v: View) { S.view = v === S.view && v !== 'ssd' ? 'ssd' : v; }

  /* ---------- ô chỉ số ---------- */
  const sensors = $derived([
    { id: 'cpu' as View, k: 'CPU', val: S.cpu, temp: S.cpuT, sub: `${shortCpu(S.info?.cpu_name)} · ${S.info?.threads ?? '—'} luồng` },
    { id: 'gpu' as View, k: 'GPU', val: S.gpu, temp: S.gpuT,
      sub: S.gpuX ? `${shortGpu(S.info?.gpu_name ?? '')} · VRAM ${gb(S.gpuX.vram_used)}/${gb(S.info?.vram_total ?? 0, 0)} GB` : 'Không thấy GPU NVIDIA' },
    { id: 'ram' as View, k: 'RAM', val: S.ram, temp: S.ramT, sub: `${gb(S.ramUsed)} / ${gb(S.ramTotal, 0)} GB` },
    { id: 'ssd' as View, k: S.drive ? `SSD · ${S.drive.letter}:` : 'SSD', val: S.busy, unit: '% bận', temp: S.ssdT,
      sub: S.drive ? `ghi ${S.speed.toFixed(0)} · đọc ${S.read.toFixed(0)} MB/s` : 'chưa cắm ổ USB' },
  ]);

  /* ---------- ổ đang theo dõi ---------- */
  const d = $derived(S.drive);
  const used = $derived(d ? `${gb(d.total - d.free, 2)} / ${gb(d.total, 2)} ${'GB'}` : '');
  const tb = (b: number) => (b / 2 ** 40).toFixed(2).replace('.', ',');
  /** đã ngắt / đang kết nối lại: Windows không còn thấy ổ, giữ tên + chữ cũ để hiện */
  const off = $derived(E.phase === 'done' || E.phase === 'reconnecting');
  const dName = $derived(off ? E.name || 'Ổ USB' : driveName(d));
  const dLetter = $derived(off ? E.letter : d?.letter ?? null);
  const meta = $derived(off ? (E.phase === 'done' ? 'Đã ngắt khỏi máy · cáp vẫn cắm' : 'Đang kết nối lại…')
    : d ? `${d.bus || 'USB'} · ${d.fs || '—'} · ${d.total > 2 ** 40 ? `${tb(d.total - d.free)} / ${tb(d.total)} TB` : used}` : 'Cắm ổ USB (T7 Shield) để S.ynk theo dõi');
  const pill = $derived(pillOf());
  const nAct = $derived(active().length);
  const lcdRight = $derived(E.phase === 'done' ? 'đã ngắt khỏi máy' : E.phase === 'reconnecting' ? 'đang kết nối lại…' : '30 giây gần nhất');

  /* ---------- tháo ổ (bản phác giả lập) ---------- */
  let reBtn = $state<HTMLButtonElement>(), blkList = $state<HTMLDivElement>();
  let nudged = E.nudge, flashed = E.blockedFlash;
  $effect(() => { if (E.nudge !== nudged) { nudged = E.nudge; reBtn?.animate([{ transform: 'scale(1)' }, { transform: 'scale(1.08)' }, { transform: 'scale(1)' }], { duration: 420 }); } });
  $effect(() => { if (E.blockedFlash !== flashed) { flashed = E.blockedFlash; blkList?.querySelectorAll('.app:not(.resolved)').forEach(r => r.animate([{ background: 'rgba(255,107,107,.12)' }, { background: 'transparent' }], { duration: 1200 })); } });
  function skip(e: MouseEvent) { (e.currentTarget as HTMLElement).closest('.app')?.animate([{ opacity: 1 }, { opacity: 0.5 }, { opacity: 1 }], { duration: 400 }); }
  let reloading = $state(false);
  async function reloadAll() {
    if (reloading) return;
    reloading = true;
    try { devRefresh(); doRescan(); } finally { setTimeout(() => (reloading = false), 900); }
  }
  function doRescan() { rescan(); blkList?.animate([{ opacity: 0.3 }, { opacity: 1 }], { duration: 500 }); }
  const others = $derived(S.drives.filter(x => x.letter !== S.target));

  /* ---------- cửa sổ ---------- */
  async function win(act: 'min' | 'max' | 'close') {
    if (!isTauri) return;
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const w = getCurrentWindow();
    if (act === 'min') w.minimize(); else if (act === 'max') w.toggleMaximize(); else w.close();
  }
  function onkey(e: KeyboardEvent) {
    if (!detail) return;
    const order: View[] = ['cpu', 'gpu', 'ram', 'ssd', 'net'];
    if (e.key === 'Escape') detail = null;
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') { const i = order.indexOf(detail); detail = order[(i + (e.key === 'ArrowRight' ? 1 : 4)) % 5]; }
  }
  /* 1.0.15: thứ tự hàng tiện ích dưới thẻ Thiết bị — kéo thả để đổi */
  const H_ALL = ['font', 'clean', 'keys', 'cap', 'pr'];
  // 1.0.18: thẻ dưới trang chủ: Thiết bị | Âm thanh (nhớ lựa chọn)
  let hView = $state<'dev' | 'au'>(localStorage.getItem('synk.hview') === 'au' ? 'au' : 'dev');
  function setHView(v: 'dev' | 'au') { hView = v; localStorage.setItem('synk.hview', v); }
  let hOrder = $state<string[]>((() => { try { const v = JSON.parse(localStorage.getItem('synk.htools') || '[]'); return [...v.filter((x: string) => H_ALL.includes(x)), ...H_ALL.filter(x => !v.includes(x))]; } catch { return [...H_ALL]; } })());
  let hDrag = $state(''), hOver = $state('');
  function hMove(from: string, to: string) {
    if (!from || from === to) return;
    const o = hOrder.filter(x => x !== from); o.splice(o.indexOf(to), 0, from);
    hOrder = o; localStorage.setItem('synk.htools', JSON.stringify(o)); hDrag = ''; hOver = '';
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="win">
  <div class="titlebar" data-tauri-drag-region>
    <Logo />
    <Wordmark />
    <span class="ver" title="Phiên bản S.ynk — xem Có gì mới trong Cài đặt" data-tauri-drag-region>v{__APP_VERSION__}</span>
    <div class="tabs">
      <button class:on={pane === 'drive'} onclick={() => go('drive')} title="Trang chủ — ổ USB, tháo an toàn, CPU / GPU / RAM / mạng"><svg viewBox="0 0 24 24"><path d="M3.5 10.5l8.5-7 8.5 7v9a1 1 0 0 1-1 1h-4.5v-6a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v6H4.5a1 1 0 0 1-1-1z"/></svg><span>Trang chủ</span></button>
      <button class:on={pane === 'cap'} onclick={() => go('cap')} title="Chụp màn hình · quay video · lịch sử"><svg viewBox="0 0 24 24"><rect x="3" y="7" width="18" height="13.5" rx="3"/><path d="M8.5 7l1.4-2.5h4.2L15.5 7"/><circle cx="12" cy="13.7" r="3.4"/></svg><span>Chụp</span></button>
      <button class:on={pane === 'clean'} onclick={() => go('clean')} title="Dọn dẹp sâu · tăng tốc · app khởi động"><svg viewBox="0 0 24 24"><path d="M15 3.5l5.5 5.5M13 5.5l5.5 5.5-8 8H5v-5.5z"/><path d="M9 9.5l5.5 5.5"/></svg><span>Dọn dẹp</span></button>
      <button class:on={pane === 'disk'} onclick={() => go('disk')} title="Dung lượng — xem ổ và thư mục nào chiếm chỗ"><svg viewBox="0 0 24 24"><rect x="3" y="3" width="10" height="18" rx="2"/><rect x="16" y="3" width="5" height="9" rx="1.5"/><rect x="16" y="15" width="5" height="6" rx="1.5"/></svg><span>Dung lượng</span></button>
      <button class:on={pane === 'dev'} onclick={() => go('dev')} title="Thiết bị — chuột Razer, DAC TP35, âm lượng mic / loa"><svg viewBox="0 0 24 24"><rect x="5.5" y="3" width="9" height="15" rx="4.5"/><path d="M10 3v5M18 9.5a3.5 3.5 0 0 1 0 5M20 7.5a6.5 6.5 0 0 1 0 9M10 18v3"/></svg><span>Thiết bị</span></button>
      <button class:on={pane === 'keys'} onclick={() => go('keys')} title="Hiện phím / chuột khi quay màn hình hướng dẫn"><svg viewBox="0 0 24 24"><rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6 10h1M10 10h1M14 10h1M18 10h0M7 14h10"/></svg><span>Hiện phím</span></button>
      <button class:on={pane === 'pr'} onclick={() => go('pr')} title="Chuyển project Premiere Pr 2022 ⇄ Pr 2026"><svg viewBox="0 0 24 24"><path d="M14 3.5H7A1.5 1.5 0 0 0 5.5 5v14A1.5 1.5 0 0 0 7 20.5h10a1.5 1.5 0 0 0 1.5-1.5V8z"/><path d="M14 3.5V8h4.5M9 16.5l2-2-2-2M13 16.5h2.5"/></svg><span>Premiere</span></button>
    </div>
    <span class="sp" data-tauri-drag-region></span>
    <!-- cùng thứ tự với thanh đầu của Mạc Họa Kỳ Studio: hệ sinh thái · ủng hộ · tải lại · cập nhật · bố cục · cài đặt -->
    <div class="tbr">
    <EcoMenu />
    <button class="wbtn" onclick={() => goSet('give')} title="Ủng hộ nhóm làm app" aria-label="Ủng hộ"><svg viewBox="0 0 24 24"><path d="M12 20.300l-7.700-7.500a5 5 0 0 1 7.100-7.100l.6.6.6-.6a5 5 0 0 1 7.100 7.100z"/></svg></button>
    <button class="wbtn" class:turning={reloading} onclick={reloadAll} title="Tải lại — quét lại thiết bị, app đang giữ ổ và thông tin ổ" aria-label="Tải lại"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/></svg></button>
    <button class="wbtn" onclick={() => goSet('about')} title="Phiên bản và cập nhật" aria-label="Cập nhật"><svg viewBox="0 0 24 24"><path d="M12 15V3M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5"/></svg></button>
    {#if pane === 'drive'}<BentoMenu />{/if}
    <button class="wbtn gear" class:on={setOpen} onclick={() => (setOpen ? (setOpen = false) : goSet('ui'))} title="Cài đặt · phiên bản · có gì mới" aria-label="Cài đặt"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/></svg></button>
    <button class="wbtn" onclick={() => win('min')} title="Thu nhỏ" aria-label="Thu nhỏ"><svg class="wi" viewBox="0 0 16 16"><path d="M3 8h10"/></svg></button>
    <button class="wbtn" onclick={() => win('max')} title="Phóng to / thu lại" aria-label="Phóng to"><svg class="wi" viewBox="0 0 16 16"><rect x="3" y="3" width="10" height="10" rx="2"/></svg></button>
    <button class="wbtn x" onclick={() => win('close')} title="Ẩn xuống khay (S.ynk vẫn chạy)" aria-label="Đóng"><svg class="wi" viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>
    </div>
  </div>

  {#if pane === 'drive'}
  <div class="body bento-body"><Bento {tile} /></div>
  {:else if pane === 'clean'}
  <Clean />
  {:else if pane === 'disk'}
  <DiskMap />
  {:else if pane === 'dev'}
  <Devices />
  {:else if pane === 'keys'}
  <KeyPane />
  {:else if pane === 'pr'}
  <PrPane />
  {:else if pane === 'fm'}
  <FontManager onClose={() => go('drive')} />
  {:else}
  <Capture />
  {/if}

  {#if detail}<Detail bind:cur={detail} />{/if}
  <MediaCheck />
  <Dialog />
  {#if setOpen}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="sdlg-back" onclick={e => { if (e.target === e.currentTarget) setOpen = false; }}>
      <div class="sdlg" role="dialog" aria-modal="true" aria-label="Cài đặt">
        <Settings bind:tab={setTab} onClose={() => (setOpen = false)} onHienPhim={() => go('keys')} onFonts={() => go('fm')} onKeys={() => { go('cap'); setTimeout(() => document.querySelector('.cp-set')?.scrollIntoView({ behavior: 'smooth', block: 'start' }), 60); }} />
      </div>
    </div>
  {/if}
  {#if pane !== 'keys'}<KeyViz />{/if}
  {#if toast}<div class="pill warn toast"><i></i>{toast}</div>{/if}
</div>

{#snippet tile(id: TileId)}
  {#if id === 'hero'}
      <div class="card hero slim" id="hero">

        <div class="lcd-wrap">
          <canvas id="lcd" use:lcd={{ pitch: 9.6, frame }}></canvas>
          <span class="lcd-label" style="left:14px;top:9px" id="lcdLeft">{@html VIEW_LEFT[S.view]}</span>
          <div class="lcd-tools">
            {#if S.view === 'ssd'}<span id="lcdRight">{lcdRight}</span>
            {:else if S.view === 'cpu'}<TChip kind="cpu" t={S.cpuT} label="nóng nhất " />
            {:else if S.view === 'gpu'}<TChip kind="gpu" t={S.gpuT} />
            {:else if S.view === 'ram'}<TChip kind="ram" t={S.ramT} />
            {:else}<TChip kind="net" t={S.pchT} label="chipset " />{/if}
            <WaveSpeed />
            <button onclick={() => (detail = S.view)} title="Mở bảng đầy đủ của mục đang xem"><span class="ft">chi tiết</span><Gi k="expand" size={11} /></button>
            {#if S.view !== 'ssd'}<button onclick={() => setView('ssd')} title="Về tốc độ ổ" aria-label="Đóng"><Gi k="x" size={11} /></button>{/if}
          </div>
          <div>{#each marks as [c, t]}<span class="lcd-mark" style="left:{c}px">{@html t}</span>{/each}</div>
        </div>

      </div>
  {:else if id === 'apps'}
      <!-- 09/12: thẻ Thiết bị TO (người dùng: thay chỗ "Đang giữ ổ"; danh sách giữ ổ gọn sang cột phải) -->
      <div class="card hdev2">
        {#if devs.length}
          <div class="dgrid" class:many={devs.length > 3} class:n5={devs.length === 5}>
            {#each devs as x (x.id)}
              {@const st = devStatus(x.id)}
              <!-- bấm chỗ nào trên thẻ cũng mở trang thiết bị (trừ các nút nhanh); bàn phím đã có nút ảnh / tên -->
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <div class="dcard" use:xepThe={x.id} onclick={e => { if (!(e.target as HTMLElement).closest('button, .dq')) toDev(x.id); }}>
                <button class="pic" onclick={() => toDev(x.id)} title="{x.brand} {x.name} — mở trong tab Thiết bị"><DevPic id={x.id} /></button>
                <!-- 1.0.21: chữ + trạng thái + nút nhanh sang BÊN PHẢI ảnh (thẻ ngang, gọn) -->
                <div class="dinfo">
                  <button class="dn" onclick={() => toDev(x.id)}><b>{x.name}</b><span>{x.brand}</span></button>
                  <div class="dst" class:low={st.low}>
                    {#if st.pct != null}<Pin pct={st.pct} charging={st.charging} size={18} />{/if}
                    {#if st.led}<i class="ld" style="--c:{st.led}"></i>{/if}{#if st.ssd}<SsdStat {...st.ssd} />{:else}<span>{st.t}</span>{/if}
                  </div>
                  <DevQuick id={x.id} big />
                </div>
              </div>
            {/each}
          </div>
        {:else}<div class="empty" style="color:var(--t3)">{DV.busy ? 'Đang quét thiết bị…' : 'Chưa cắm thiết bị S.ynk hỗ trợ — cắm dây / đầu thu rồi chờ vài giây'}</div>{/if}
      </div>
  {:else if id === 'tools'}
      <!-- 1.0.23: hàng tiện ích = ô bento riêng (kéo thả / đổi bố cục như ô khác) -->
      <div class="card htcard">
        <!-- 1.0.9: hàng tiện ích lấp chỗ trống dưới thiết bị (ẩn khi thẻ thấp — @container) -->
        <!-- 1.0.15: hàng tiện ích LUÔN hiện + kéo thả để sắp xếp (thứ tự lưu synk.htools) -->
        <div class="htools">
          {#each hOrder as k (k)}
            {#if k === 'font'}
            <button class="ht" class:dragon={hDrag === k} class:dropon={hOver === k && hDrag !== k} draggable="true" ondragstart={() => (hDrag = k)} ondragend={() => { hDrag = ''; hOver = ''; }} ondragover={e => { e.preventDefault(); hOver = k; }} ondrop={e => { e.preventDefault(); hMove(hDrag, k); }} onclick={goFonts} title="Quản lý font — font đã cài trong Windows: tìm, xem kiểu, mở thư mục">
              <svg class="ag" viewBox="0 0 32 32" aria-hidden="true"><defs><linearGradient id="agRb2" x1="0" x2="1"><stop offset="0" stop-color="#b8ee8a"/><stop offset=".45" stop-color="#64d5f0"/><stop offset="1" stop-color="#d984f7"/></linearGradient></defs><rect x="2" y="4" width="28" height="27" rx="9" fill="url(#agRb2)"/><rect x="2" y="1" width="28" height="26" rx="9" fill="#fafafa"/><text x="16" y="20.5" text-anchor="middle" font-family="Arial,Helvetica,sans-serif" font-weight="700" font-size="15" letter-spacing="-.6" fill="#111">aA</text></svg>
              <span><b>Quản lý font</b><em>{FM.fams.length ? FM.fams.length + ' họ' : FM.status === 'scanning' ? 'đang quét…' : 'font máy'}</em></span>
            </button>
            {:else if k === 'clean'}
            <button class="ht" class:dragon={hDrag === k} class:dropon={hOver === k && hDrag !== k} draggable="true" ondragstart={() => (hDrag = k)} ondragend={() => { hDrag = ''; hOver = ''; }} ondragover={e => { e.preventDefault(); hOver = k; }} ondrop={e => { e.preventDefault(); hMove(hDrag, k); }} onclick={() => go('clean')} title="Dọn rác ổ C, tăng tốc, app khởi động">
              <i class="hi" style="--c:#ff9f43"><svg viewBox="0 0 24 24"><path d="M2 10h4M1 12h5M2 14h4"/><path d="M8 12c2-3.6 5.4-5.3 10-5l4 5-4 5c-4.6.3-8-1.4-10-5z"/><circle cx="15.5" cy="12" r="1.8"/></svg></i>
              <span><b>Dọn dẹp</b><em>rác · tăng tốc</em></span>
            </button>
            {:else if k === 'keys'}
            <div class="ht" class:dragon={hDrag === k} class:dropon={hOver === k && hDrag !== k} draggable="true" ondragstart={() => (hDrag = k)} ondragend={() => { hDrag = ''; hOver = ''; }} ondragover={e => { e.preventDefault(); hOver = k; }} ondrop={e => { e.preventDefault(); hMove(hDrag, k); }} role="none">
              <button class="hx" onclick={() => go('keys')} title="Mở tab Hiện phím"><i class="hi" style="--c:#64d5f0"><svg viewBox="0 0 24 24"><rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/></svg></i>
                <span><b>Hiện phím</b><em>{KV.cfg.enabled ? 'đang bật' : 'đang tắt'}</em></span></button>
              <button class="tg" class:on={KV.cfg.enabled} onclick={() => kvSet(!KV.cfg.enabled)} aria-label="Bật / tắt hiện phím" title={KV.cfg.enabled ? 'Tắt hiện phím' : 'Bật hiện phím'}></button>
            </div>
            {:else if k === 'cap'}
            <button class="ht" class:dragon={hDrag === k} class:dropon={hOver === k && hDrag !== k} draggable="true" ondragstart={() => (hDrag = k)} ondragend={() => { hDrag = ''; hOver = ''; }} ondragover={e => { e.preventDefault(); hOver = k; }} ondrop={e => { e.preventDefault(); hMove(hDrag, k); }} onclick={() => go('cap')} title="Chụp / quay màn hình, thư viện ảnh">
              <i class="hi" style="--c:#d984f7"><svg viewBox="0 0 24 24"><path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/><circle cx="12" cy="12" r="3.2"/></svg></i>
              <span><b>Chụp màn</b><em>ảnh · video · thư viện</em></span>
            </button>
            {:else if k === 'pr'}
            <button class="ht" class:dragon={hDrag === k} class:dropon={hOver === k && hDrag !== k} draggable="true" ondragstart={() => (hDrag = k)} ondragend={() => { hDrag = ''; hOver = ''; }} ondragover={e => { e.preventDefault(); hOver = k; }} ondrop={e => { e.preventDefault(); hMove(hDrag, k); }} onclick={() => go('pr')} title="Chuyển dự án Premiere Pr 2022 ⇄ Pr 2026">
              <i class="hi pr">Pr</i>
              <span><b>Premiere</b><em>chuyển .prproj</em></span>
            </button>
            {/if}
          {/each}
        </div>
      </div>
  {:else if id === 'net'}
    {@const f = Math.max(0, Math.min(1, S.netD / 1000))}
          <div class="sen" class:on={S.view === 'net'} style="--c:{CAT.net}" onclick={() => setView('net')} role="none" title="Bấm để đưa Mạng lên màn chấm sáng">
            <div class="k"><span class="kn"><CatIco kind="net" load={Math.min(100, S.netD / 5)} size={14} solid color={S.view === 'net' ? 'currentColor' : ''} />Mạng</span><span><TChip kind="net" t={S.pchT} label="chipset " /></span></div>
            <div class="v">↓ {vn(S.netD, S.netD < 10 ? 1 : 0)}<small> Mb/s</small> &nbsp;↑ {vn(S.netU, S.netU < 10 ? 1 : 0)}<small> Mb/s</small></div>
            <div class="meter"><div class="mbar"><b style="width:{(f * 100).toFixed(1)}%;background:{CAT.net}"></b></div></div>
            <div class="sub2">{S.netName || '—'} · card mạng không có cảm biến nhiệt</div>
          </div>
  {:else if id === 'drives'}
      <div class="rcol">
      <div class="card blk mini">
        <div class="ej-top">
          {#if d || off}
            <Slider label={E.phase === 'live' && nAct && E.ejText === 'Trượt để tháo' ? 'Trượt để dọn & tháo' : E.ejText} blocked={nAct > 0 && E.phase === 'live' && !E.sim} done={E.phase === 'done'} busy={E.phase === 'ejecting' || E.phase === 'reconnecting' || bkBusy()}
              flash={E.blockedFlash} onfull={tryEject} onlocked={() => E.phase === 'done' && nudgeReconnect()} />
          {:else}
            <Slider off label="Chưa cắm ổ USB" onfull={() => say('Cắm ổ USB (T7 Shield) để tháo')} />
          {/if}
          {#if E.phase === 'done'}
            <button class="btn pri" bind:this={reBtn} onclick={reconnect} title="Bật lại cổng USB của ổ — không cần rút cáp"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><path d="M21 12a9 9 0 1 1-3-6.7"/><path d="M21 4v5h-5"/></svg><span class="re-t">Kết nối lại</span></button>
          {/if}
        </div>
        {#if d && !off && bkBusy()}
          <div class="bk-strip">
            <div class="t"><b>{B.forEject ? 'Sao lưu trước khi tháo' : 'Đang sao lưu'} · {B.status === 'scanning' ? `đang so ${B.prog.seen.toLocaleString('vi-VN')} file…` : `${B.prog.done} / ${B.prog.total} file · ${bkPct()}%`}</b>
              <span title={B.prog.cur}>{B.status === 'copying' ? `${bkSz(B.prog.bytes)} / ${bkSz(B.prog.totalBytes)} · ${B.prog.cur}` : B.prog.cur}</span>
              <div class="mc-bar"><i style="width:{B.status === 'scanning' ? 0 : bkPct()}%"></i></div></div>
            {#if B.forEject}<button class="btn ghost sm" onclick={() => { B.skipOnce = true; cancelBackup(); }} title="Dừng sao lưu, tháo luôn (phần đã chép vẫn giữ)">Bỏ qua</button>{/if}
            <button class="btn ghost sm" onclick={cancelBackup} title={B.forEject ? 'Dừng sao lưu và không tháo' : 'Dừng sao lưu (phần đã chép vẫn giữ)'}>{B.forEject ? 'Huỷ tháo' : 'Dừng'}</button>
          </div>
        {/if}
        {#if d && !off && E.phase === 'live'}
          {#if M.status === 'scanning' && !M.projects.length}
            <div class="mc-strip sc"><i class="spin"></i><span>Đang kiểm tra dự án Premiere trên ổ…</span></div>
          {:else if outFiles().length}
            <button class="mc-strip warn" onclick={() => (M.open = true)} title="Các file này nằm ở máy này, không ở trên ổ — bấm để xem và gom vào ổ">
              <span class="mc-pr">Pr</span><span class="t"><b>{outProjects().length} dự án dùng {outFiles().length} file ngoài ổ</b><span>{fsz(outBytes())} · về máy kia sẽ báo Media Offline</span></span><em>Xem &amp; gom</em></button>
          {:else if M.justCollected}
            <button class="mc-strip ok" onclick={() => (M.open = true)}><i class="dot"></i><span class="t"><b>Đã gom {M.justCollected} file vào ổ</b><span>xem cách mở dự án ở máy kia</span></span></button>
          {/if}
        {/if}
        {#if E.err && E.phase !== 'ejecting' && E.phase !== 'reconnecting'}<div class="ej-err"><i></i>{E.err}</div>{/if}
        {#if E.note && E.phase === 'live'}<div class="ej-err"><i></i>{E.note}</div>{/if}
        {#if E.cleaned.length}<div class="ej-cln" title="S.ynk tự tắt các tiến trình chạy nền đang giữ ổ khi bạn trượt">Đã tự tắt: {E.cleaned.join(', ')}</div>{/if}

        <div class="steps" class:show={E.stepsShow}>
          {#each E.steps as s}<div class="step {s.st}"><i></i>{s.t}</div>{/each}
        </div>
        <div class="blk-head">
          <h3>Đang giữ ổ {dLetter ? dLetter + ':' : ''}</h3><span class="count" title="app cần đóng · tiến trình nền tự tắt khi trượt">{nAct && E.phase === 'live' ? `${active().filter(b => !isTool(b)).length} app${active().some(isTool) ? ` · ${active().filter(isTool).length} nền` : ''}` : ''}</span>
          <span class="sp"></span>
          {#if E.phase === 'live' && d}<button class="btn ghost" id="rescan" onclick={doRescan} title={E.sim ? 'Demo: mở lại các app để thử lại' : 'Quét lại app đang mở file trên ổ (tự quét mỗi 4 giây)'}>{E.scanning ? 'Đang quét…' : 'Quét lại'}</button>{/if}
          {#if nAct && E.phase === 'live'}<span class="blk-acts">
            <button class="btn ghost kill" onclick={closeAllForce} disabled={E.closingAll}
              title="Đóng lịch sự mọi app; app nào chưa thoát sau 8 giây sẽ bị buộc tắt (hỏi xác nhận 1 lần)">{E.closingAll ? 'Đang đóng…' : 'Đóng tất cả'}</button>
            <button class="btn" onclick={closeAll} disabled={E.closingAll} title="Lưu và đóng lịch sự mọi app đang giữ ổ, app tự hỏi lưu">Đóng hết</button>
          </span>{/if}
        </div>
        {#if E.selfOnDrive && E.phase === 'live'}
          <div class="ej-err"><i></i>S.ynk đang chạy từ chính ổ này nên tự chặn tháo — chép S.ynk.exe ra ổ C rồi mở lại.</div>
        {/if}
        <div class="blk-list" bind:this={blkList}>
          {#if E.phase === 'done'}
            <div class="empty"><span class="pill ok"><i></i>Ổ đã ngắt — không app nào còn giữ</span></div>
          {:else if !d && E.phase === 'live'}
            <div class="empty" style="color:var(--t3)">Chưa cắm ổ USB</div>
          {:else if !E.scanned}
            <div class="empty" style="color:var(--t3)">Đang tìm app giữ ổ…</div>
          {:else if E.blockers.every(b => b.gone)}
            <div class="empty"><span class="pill ok"><i></i>Không còn app nào giữ ổ</span>
              {#if E.denied && !E.sim}<span class="hint" title="Không xem được tiến trình của SYSTEM / dịch vụ khi chạy quyền thường. Nếu chúng giữ ổ, Windows sẽ từ chối và S.ynk báo lý do.">· {E.denied} tiến trình hệ thống không xem được</span>{/if}
            </div>
          {:else}
            {@const tools = E.blockers.filter(b => !b.gone && isTool(b))}
            {#each E.blockers.filter(b => !b.gone && !isTool(b)) as b (b.id)}
              <div class="app" class:resolved={b.resolved}>
                <div class="ic" style="background:{b.bg};color:{b.fg}">{b.short}</div>
                <div style="min-width:0"><div>{#if canFocus(b)}<button class="nm link" title="Mở cửa sổ {b.name} để tự lưu / đóng" onclick={async () => { const m = await focusApp(b.id); if (m) say(m); }}>{b.name}</button>{:else}<span class="nm">{b.name}</span>{/if}<span class="why" style="color:{b.write > 0.3 ? 'var(--warn)' : 'var(--t2)'}"><i class="sep">· </i>{b.why}</span></div>
                  {#if b.path && !b.msg && !b.resolved}<button class="fl link" title="Mở trong Explorer: {b.files}" onclick={async () => { const m = await revealPath(b.id); if (m) say(m); }}>{b.files}</button>
                  {:else}<div class="fl" title={b.files}>{b.msg || b.files}</div>{/if}</div>
                <div class="row">
                  {#if b.resolved}<span class="pill ok"><i></i>Đã nhả</span>
                  {:else}
                    {#if b.kind === 'host'}<button class="btn" onclick={() => kill(b.id)} title="✕ chỉ thu xuống khay — phải thoát hẳn mới nhả ổ">{b.busy ? 'Đang thoát…' : 'Thoát hẳn'}</button>
                    {:else}
                    {#if b.stuck}<button class="btn ghost kill" onclick={() => kill(b.id)} title="Tắt cưỡng bức — mất phần chưa lưu">Buộc tắt</button>
                    {:else}<button class="btn ghost" data-skip onclick={skip}>Bỏ qua</button>{/if}
                    <button class="btn" onclick={() => resolve(b.id)}>{b.busy ? 'Đang đóng…' : b.act}</button>
                    {/if}
                  {/if}
                </div>
              </div>
            {/each}
            {#if tools.length}
              {@const live = tools.filter(b => !b.resolved)}
              <details class="app tools" class:resolved={!live.length}>
                <summary>
                  <div class="ic" style="background:#1d2230;color:#9aa7c7">{'>_'}</div>
                  <div style="min-width:0"><div><span class="nm">Tiến trình nền</span><span class="why">· {tools.length} · tự tắt khi trượt</span></div>
                    <div class="fl">{tools.map(b => b.name + (b.parent ? ` (của ${b.parent})` : '')).join(', ')}</div></div>
                  <div class="row">{#if live.length}<button class="btn ghost" onclick={e => { e.preventDefault(); killTools(); }} title="Tắt ngay các tiến trình này (server xem trước, build, terminal…)">Tắt ngay</button>{:else}<span class="pill ok"><i></i>Đã tắt</span>{/if}</div>
                </summary>
                {#each tools as t (t.id)}<div class="tl" class:off={t.resolved}><b>{t.name}</b><span>{t.why}</span><em title={t.files}>{t.files}</em></div>{/each}
              </details>
            {/if}
          {/if}
        </div>
      </div>
      </div>
  {:else if id === 'sysdisk'}
      <SysDisk onScan={() => go('clean')} />
  {:else if id === 'mixer'}
      <Mixer />
  {:else}
    {@const s = sensors.find(x => x.id === id)!}
    {@const f = Math.max(0, Math.min(1, s.val / 100))}
          <div class="sen" class:on={S.view === s.id} style="--c:{CAT[s.id]}" onclick={() => setView(s.id)} role="none" title="Bấm để đưa {s.k} lên màn chấm sáng">
            <div class="k"><span class="kn"><CatIco kind={s.id as any} load={s.val} size={14} solid color={S.view === s.id ? 'currentColor' : ''} />{s.k}</span><span><TChip kind={s.id} t={s.temp} /></span></div>
            <div class="v">{s.val.toFixed(0)}<small>{s.unit || '%'}</small></div>
            <div class="meter"><div class="mbar"><b style="width:{(f * 100).toFixed(1)}%;background:{meterColor(f, CAT[s.id])}"></b><s style="left:85%"></s></div></div>
            <div class="sub2">{s.sub}</div>
          </div>
  {/if}
{/snippet}
