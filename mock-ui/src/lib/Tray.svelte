<script lang="ts">
  // Khay hệ thống (flyout) — cửa sổ trong suốt riêng, Rust neo góc dưới phải. Kéo góc trên-trái để đổi cỡ.
  import { S, isTauri, driveName, type View } from './state.svelte';
  import Gi from './Gi.svelte';
  import { frameTray } from './frames';
  import { lcd } from './lcdAction';
  import TChip from './TChip.svelte';
  import CatIco from './CatIco.svelte';
  import { CAT } from './lcd';
  import Logo from './Logo.svelte';
  import Wordmark from './Wordmark.svelte';
  import Slider from './Slider.svelte';
  import { SL, wording } from './kieutruot.svelte';
  import TrayHold from './TrayHold.svelte';
  import Dialog from './Dialog.svelte';
  import TrayDevs from './TrayDevs.svelte';   // 09/12 thiết bị + pin + nút nhanh
  import TrayShots from './TrayShots.svelte';
  import ShotLayer from './ShotLayer.svelte';
  import { fakeCapture } from './gan-day.svelte';
  import { E, active, tryEject, reconnect, nudgeReconnect } from './eject.svelte';

  const TAG: Record<string, string> = { cpu: 'CPU · %', gpu: 'GPU · %', ram: 'RAM · %', net: 'Mạng · Mb/s' };
  function setTrayView(v: View) { S.trayView = v === S.trayView ? 'ssd' : v; }
  const mini = $derived([
    { id: 'cpu' as View, k: 'CPU', v: S.cpu.toFixed(0) + '%', t: S.cpuT, load: S.cpu },
    { id: 'gpu' as View, k: 'GPU', v: S.gpu.toFixed(0) + '%', t: S.gpuT, load: S.gpu },
    { id: 'ram' as View, k: 'RAM', v: S.ram.toFixed(0) + '%', t: S.ramT, load: S.ram },
    { id: 'ssd' as View, k: 'SSD', v: S.busy.toFixed(0) + '%', t: S.ssdT, load: S.busy },
    { id: 'net' as View, k: 'Mạng', v: S.netD.toFixed(0), t: S.pchT, load: Math.min(100, S.netD / 5) },
  ]);
  const d = $derived(S.drive);
  let msg = $state('');
  const meta = $derived(
    E.note ? E.note
    : E.phase === 'done' ? 'Đã ngắt · có thể rút cáp, hoặc bấm Kết nối lại'
    : E.phase === 'reconnecting' ? 'Đang kết nối lại…'
    : E.phase === 'ejecting' ? (E.steps.find(s => s.st === 'run')?.t ?? 'Đang tháo…')
    : !d ? 'Cắm ổ USB để theo dõi'
    : E.err ? E.err
    : active().length ? `${active().length} app đang giữ ổ, ${wording(SL.kind, 'trượt để dọn rồi tháo')}`
    : `ghi ${S.speed.toFixed(0)} · đọc ${S.read.toFixed(0)} MB/s · đệm ${S.dirty.toFixed(0)} MB`);

  async function grip(e: PointerEvent) {
    if (!isTauri) return; e.preventDefault();
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    getCurrentWindow().startResizeDragging('NorthWest');
  }
  /** mở cửa sổ chính; pane = tab cần mở (Main đọc synk.openPane từ localStorage chung) */
  async function openMain(pane?: string) {
    if (pane) localStorage.setItem('synk.openPane', pane);
    if (!isTauri) return;
    const { invoke } = await import('@tauri-apps/api/core');
    invoke('open_main');
  }
  /** 1.0.9: nút ✕ — ẩn khay (bấm icon khay để mở lại) */
  async function hideTray() {
    if (!isTauri) { document.querySelector('.flyout')?.classList.toggle('closed'); return; }
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    getCurrentWindow().hide();
  }
  /** chụp / quay từ khay: ẩn khay rồi mở lớp phủ khoanh vùng */
  async function cap(kind: 'img' | 'vid') {
    if (!isTauri) { fakeCapture(kind); return; }
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const { invoke } = await import('@tauri-apps/api/core');
    await getCurrentWindow().hide();
    invoke('cap_start', { mode: 'vung', kind });
  }
</script>

<div class="flyout">
  <div class="fly-grip" onpointerdown={grip} role="none" title="Kéo để đổi cỡ khay"></div>
  <div class="fly-head">
    <button class="fly-brand" onclick={() => openMain()} title="Mở cửa sổ chính (hoặc bấm đúp biểu tượng khay)"><Logo /><Wordmark /></button>
    <span style="flex:1"></span>
    <button class="fly-ic" onclick={() => cap('img')} title="Chụp vùng màn hình" aria-label="Chụp"><svg viewBox="0 0 24 24"><path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/><circle cx="12" cy="12" r="3.2"/></svg></button>
    <button class="fly-ic" onclick={() => cap('vid')} title="Quay vùng màn hình" aria-label="Quay"><svg viewBox="0 0 24 24"><rect x="3" y="6" width="13" height="12" rx="3"/><path d="M16 10.5l5-3v9l-5-3"/></svg></button>
    <button class="fly-ic boost" onclick={() => openMain('clean')} title="Tăng tốc · Dọn dẹp" aria-label="Tăng tốc"><svg viewBox="0 0 24 24"><path d="M2 10h4M1 12h5M2 14h4"/><path d="M8 12c2-3.6 5.4-5.3 10-5l4 5-4 5c-4.6.3-8-1.4-10-5z"/><circle cx="15.5" cy="12" r="1.8"/><path d="M11 8.2L9.5 5.5h2.8L14 7.1M11 15.8l-1.5 2.7h2.8l1.7-1.6"/></svg></button>
    <!-- 1.0.9: phóng to = mở Trang chủ (cửa sổ lớn) · ✕ = ẩn khay -->
    <button class="fly-ic" onclick={() => openMain()} title="Phóng to — mở Trang chủ" aria-label="Phóng to"><svg viewBox="0 0 24 24"><path d="M14 4h6v6M10 20H4v-6M20 4l-7 7M4 20l7-7"/></svg></button>
    <button class="fly-ic" onclick={hideTray} title="Đóng khung nhỏ" aria-label="Đóng"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg></button>
  </div>
  <div>
    {#if E.phase === 'done' || E.phase === 'reconnecting'}
      <div class="drive-name">{E.name || 'Ổ USB'}{#if E.letter}&nbsp;({E.letter}:){/if}</div>
    {:else}
      <div class="drive-name">{driveName(d)}{#if d}&nbsp;({d.letter}:){/if}</div>
    {/if}
    <div class="drive-meta">{msg || meta}</div>
  </div>
  <div class="lcd2box"><canvas id="lcd2" use:lcd={{ pitch: 6, frame: frameTray }}></canvas>
    {#if S.trayView !== 'ssd'}<div class="lcd2-tag"><span>{TAG[S.trayView]}</span><button onclick={() => setTrayView('ssd')} title="Về tốc độ ổ" aria-label="Đóng"><Gi k="x" size={11} /></button></div>{/if}
  </div>
  <div class="mini-sens">
    {#each mini as m}
      <div class:on={S.trayView === m.id} style="--c:{CAT[m.id]}" onclick={() => setTrayView(m.id)} role="none" title="Bấm để đưa {m.k} lên màn chấm của khay">
        <div class="k"><CatIco kind={m.id as any} load={m.load} size={11} solid color={S.trayView === m.id ? 'currentColor' : ''} /><span class="kt">{m.k}</span></div><div class="v">{m.v}</div><div><TChip kind={m.id} t={m.t} /></div>
      </div>
    {/each}
  </div>
  {#if !isTauri}<TrayShots all={() => openMain('cap')} />{/if}
  <TrayDevs open={openMain} />
  <TrayHold />
  {#if d || E.phase !== 'live'}
    <Slider label={E.ejText} blocked={active().length > 0 && E.phase === 'live'} done={E.phase === 'done'} busy={E.phase === 'ejecting' || E.phase === 'reconnecting'}
      flash={E.blockedFlash} onfull={tryEject} onlocked={() => E.phase === 'done' && nudgeReconnect()} />
    {#if E.phase === 'done'}<button class="btn pri" style="justify-content:center" onclick={reconnect}>Kết nối lại ổ</button>{/if}
  {:else}
    <Slider off label="Chưa cắm ổ USB" onfull={() => { msg = 'Cắm ổ USB để tháo'; setTimeout(() => (msg = ''), 2500); }} />
  {/if}
</div>
<ShotLayer />
<Dialog />
